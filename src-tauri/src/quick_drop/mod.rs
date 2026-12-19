//! Quick Drop (spec 010): files dropped or chosen, read, offered the
//! actions that fit them as cards, and converted as batches of the queue.
//!
//! All of Quick Drop's state (waiting files, reading, batches, the line of
//! destination questions) is one [`State`] behind one lock. Every command,
//! the reading coordinator and the queue follower take that lock for each
//! change. The queue's own calls never wait for Quick Drop, so holding the
//! lock across one of them cannot deadlock.
//!
//! Three threads of its own, none of them the window's: the taker lists
//! dropped folders (R6 to R9), each take on a short-lived thread it waits
//! for, so takes keep their order, and abandons on Stop or Clear, so a
//! listing that never ends blocks nothing (R12, R15); the coordinator reads files through the
//! engine of `media.probe`, outside the queue (R10 to R15), and sends the
//! coalesced notices; the follower applies the queue's events to the
//! batches (R26 to R32). Each holds a weak reference and ends with Quick
//! Drop.
//!
//! Since spec 018 the waiting files are kept by place ([`place`]): Quick
//! Drop, each tool, and each drop on a pinned recipe. They share the
//! readers, the lock and the one list of batches.

pub mod actions;
pub mod batches;
pub mod cards;
pub mod place;
pub mod platform;
mod reading;
pub mod taking;
#[cfg(test)]
pub(crate) mod test_support;
pub mod tools;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, Weak};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_engine::{Event, JobId, Queue};
use serde::{Deserialize, Serialize};

use batches::{BatchView, Batches, Question, SlotView, Summary};
use cards::{Card, NoCard};
use place::{Files, Place, PlaceId, Tool};
use reading::Answer;
use taking::Taken;

/// How long a file may take to be read before it counts as not readable
/// (S010-R13).
pub const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// How long reading waits for the engine's check at start before it says
/// the engine is unavailable (S010-R14, N3).
pub const ENGINE_WAIT: Duration = Duration::from_secs(10);

/// The shortest time between two notices of one kind (S010-N2: at most ten
/// a second).
pub const NOTICE_EVERY: Duration = Duration::from_millis(100);

/// The most reading threads abandoned at their timeout and still blocked
/// that are kept; past it, no reader is started until one returns (R13).
pub const MAX_ABANDONED: usize = 32;

/// How often the taker looks for a Stop or Clear while a take is listed.
const LISTING_CHECK: Duration = Duration::from_millis(100);

/// The number of files read at once: `min(8, max(2, logical processors))`.
/// Reading mostly waits for a program to start and for the disk, so it
/// does not use the queue's processor limit.
pub fn reading_pool(logical_processors: usize) -> usize {
    logical_processors.clamp(2, 8)
}

/// Opens a file before it is read, to tell a file the system will not open
/// (S010-R13, edge cases). Tests give one that blocks.
pub type OpenFile = Arc<dyn Fn(&Path) -> std::io::Result<()> + Send + Sync>;

/// Lists a take's items, handing its files over a chunk at a time, and
/// gives how many were found ([`taking::list`]). Tests give one that blocks.
pub type ListFiles = Arc<dyn Fn(&[PathBuf], &mut dyn FnMut(Vec<Taken>)) -> usize + Send + Sync>;

/// How Quick Drop runs.
#[derive(Clone)]
pub struct Config {
    pub timeout: Duration,
    pub pool: usize,
    pub open_file: OpenFile,
    pub list: ListFiles,
    /// The most abandoned reading threads kept (R13).
    pub max_abandoned: usize,
    /// How long reading waits for an engine still checking (R14).
    pub engine_wait: Duration,
    /// How often the engine is asked while it is checking.
    pub engine_poll: Duration,
    /// How often it is asked once it said it is unavailable.
    pub engine_retry: Duration,
    pub notice_every: Duration,
}

impl Default for Config {
    fn default() -> Self {
        let logical = thread::available_parallelism().map_or(1, |count| count.get());
        Config {
            timeout: READ_TIMEOUT,
            pool: reading_pool(logical),
            open_file: Arc::new(open_as_file),
            list: Arc::new(|items: &[PathBuf], batch: &mut dyn FnMut(Vec<Taken>)| {
                taking::list(items, batch)
            }),
            max_abandoned: MAX_ABANDONED,
            engine_wait: ENGINE_WAIT,
            engine_poll: Duration::from_millis(100),
            engine_retry: Duration::from_secs(1),
            notice_every: NOTICE_EVERY,
        }
    }
}

/// Opens the file read-only and checks that it is a file.
fn open_as_file(path: &Path) -> std::io::Result<()> {
    let metadata = std::fs::File::open(path)?.metadata()?;
    if metadata.is_file() {
        Ok(())
    } else {
        Err(std::io::Error::other("not a file"))
    }
}

/// The system's file and folder pickers, parented to the window (R2, R23).
/// Each calls `done` once, with nothing when the picker was closed.
pub trait Pickers: Send + Sync {
    fn files(&self, done: Box<dyn FnOnce(Option<Vec<PathBuf>>) + Send>);
    fn folder(&self, done: Box<dyn FnOnce(Option<PathBuf>) + Send>);
}

/// Hands a result to the system: open it with its default app, or show it
/// selected in its folder (R29, N6).
pub trait Opener: Send + Sync {
    fn open(&self, path: &Path) -> Result<(), String>;
    fn reveal(&self, path: &Path) -> Result<(), String>;
}

/// The parts of the app Quick Drop is given.
pub struct Parts {
    /// True while the close question of S003-R25 is open (R5).
    pub close_open: Box<dyn Fn() -> bool + Send + Sync>,
    pub pickers: Arc<dyn Pickers>,
    pub opener: Arc<dyn Opener>,
}

/// A drag event of the window, as the system gives it (R3 to R5).
#[derive(Clone, Debug, PartialEq)]
pub enum DragEvent {
    Enter(Vec<PathBuf>),
    Over,
    Drop(Vec<PathBuf>),
    Leave,
}

/// What the interface is told of a drag over the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Drag {
    Enter,
    Leave,
    Drop,
}

/// The waiting files, as the interface draws them (R6 to R18, R20).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Waiting {
    /// Raised whenever the waiting files change; a pick names it (R19).
    pub revision: u64,
    pub read: usize,
    pub total: usize,
    /// True while any waiting file is not read yet, or a take is still
    /// being listed.
    pub reading: bool,
    /// The last take found no file at all (edge case).
    pub no_file_found: bool,
    /// The reason code when the reading capability is unavailable (R14).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reading_unavailable: Option<&'static str>,
    /// Empty until every waiting file is read (R16).
    pub cards: Vec<Card>,
    pub without_card: Vec<WithoutCard>,
}

/// Writes a path sent to the page as text, what is not Unicode replaced. A
/// name that is not valid Unicode (possible on Linux, and on Windows with a
/// lone surrogate) would otherwise make the whole notice fail (N6, R26).
/// The page only shows paths: every command names jobs and batches by id.
pub(crate) fn lossy_path<S: serde::Serializer>(path: &Path, out: S) -> Result<S::Ok, S::Error> {
    out.serialize_str(&path.to_string_lossy())
}

/// [`lossy_path`] for a path that may be absent; the field is left out when
/// it is.
pub(crate) fn lossy_path_option<S: serde::Serializer>(
    path: &Option<PathBuf>,
    out: S,
) -> Result<S::Ok, S::Error> {
    match path {
        Some(path) => out.serialize_some(&*path.to_string_lossy()),
        None => out.serialize_none(),
    }
}

/// A waiting file no card applies to, with its reason (R18).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WithoutCard {
    #[serde(serialize_with = "lossy_path")]
    pub path: PathBuf,
    pub name: String,
    pub reason: NoCard,
}

/// What the core sends on Quick Drop's channel. Messages carry codes,
/// never English text, so the language of the moment is used when they
/// are shown.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Notice {
    Drag(Drag),
    Waiting(Waiting),
    /// A tool's files changed (S018-R5).
    Files(Files),
    /// Where a drag is, in pixels of the window (S018-R33).
    DragAt {
        x: f64,
        y: f64,
    },
    /// Files were dropped there; the page says what is at that place with
    /// this number.
    Dropped {
        number: u64,
        x: f64,
        y: f64,
    },
    BatchAdded(Box<BatchView>),
    Jobs(Vec<SlotView>),
    BatchEnded(Summary),
    Question(Question),
    QuestionClosed {
        batch: u64,
    },
}

/// The whole of Quick Drop's state, as the interface starts from it (N3,
/// R33).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub waiting: Waiting,
    pub tools: Vec<Files>,
    pub batches: Vec<BatchView>,
    pub question: Option<Question>,
}

/// Why a command did not do what it was asked: a code the interface shows
/// in the user's language, and for a refusal of the queue its English text
/// for the log (R19 to R21, R30).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Refusal {
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Refusal {
    pub fn code(code: &str) -> Refusal {
        Refusal {
            code: code.to_owned(),
            text: None,
        }
    }
}

/// What a cancel names (R28).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CancelTarget {
    Job(u64),
    Batch(u64),
    All,
}

/// Messages to the coordinator.
pub(crate) enum Message {
    Answer(Answer),
    Wake,
}

/// Items to list for a place, at its generation then.
struct Take {
    place: PlaceId,
    generation: u64,
    paths: Vec<PathBuf>,
}

type Notify = Box<dyn Fn(Notice) + Send + Sync>;

/// Everything behind Quick Drop's lock.
pub(crate) struct State {
    /// The files waiting in each place; Quick Drop and the tools are always
    /// there.
    pub(crate) places: BTreeMap<PlaceId, Place>,
    /// The next file's id, never used twice in any place.
    pub(crate) next_file: u64,
    /// The last drop on a tile, and the last drop of all.
    pub(crate) next_tile: u64,
    pub(crate) next_drop: u64,
    /// A drop the page has not answered yet.
    pub(crate) held: Option<tools::Held>,
    pub(crate) last_position: Option<Instant>,
    pub(crate) stills: tools::Stills,
    pub(crate) last_jobs: Option<Instant>,
    /// True once an `enter` was sent for the drag going on.
    pub(crate) entered: bool,
    pub(crate) batches: Batches,
    /// Notices sent as soon as the lock's holder is done.
    pub(crate) outbox: Vec<Notice>,
}

/// Quick Drop's core.
pub struct QuickDrop {
    pub(crate) queue: Arc<Queue>,
    pub(crate) config: Config,
    pub(crate) state: Mutex<State>,
    notify: Mutex<Option<Notify>>,
    pub(crate) messages: Sender<Message>,
    /// Reading threads running now, abandoned ones included (R13).
    pub(crate) readers: Arc<AtomicUsize>,
    takes: Sender<Take>,
    parts: Parts,
}

impl QuickDrop {
    /// Starts Quick Drop for the app's queue, with its three threads.
    pub fn start(queue: Arc<Queue>, config: Config, parts: Parts) -> Arc<QuickDrop> {
        let (messages, coordinator_messages) = mpsc::channel();
        let (takes, taker_takes) = mpsc::channel();
        let events = queue.watch();
        let quick_drop = Arc::new(QuickDrop {
            queue,
            config,
            state: Mutex::new(State {
                places: Tool::ALL
                    .into_iter()
                    .map(PlaceId::Tool)
                    .chain([PlaceId::QuickDrop])
                    .map(|id| (id, Place::new(None)))
                    .collect(),
                next_file: 0,
                next_tile: 0,
                next_drop: 0,
                held: None,
                last_position: None,
                stills: BTreeMap::new(),
                last_jobs: None,
                entered: false,
                batches: Batches::default(),
                outbox: Vec::new(),
            }),
            notify: Mutex::new(None),
            messages,
            readers: Arc::new(AtomicUsize::new(0)),
            takes,
            parts,
        });
        let weak = Arc::downgrade(&quick_drop);
        spawn("mediapp-quick-drop-read", {
            let weak = weak.clone();
            move || coordinate(weak, coordinator_messages)
        });
        spawn("mediapp-quick-drop-take", {
            let weak = weak.clone();
            move || take_files(weak, taker_takes)
        });
        spawn("mediapp-quick-drop-queue", move || follow(weak, events));
        quick_drop
    }

    pub(crate) fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Sets where notices go, the interface's channel, and gives the whole
    /// state at this moment: no notice is lost between the two (N3, R33).
    pub fn watch(&self, notify: impl Fn(Notice) + Send + Sync + 'static) -> Snapshot {
        let mut state = self.state();
        *self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(notify));
        self.snapshot_of(&mut state)
    }

    /// The whole state now.
    pub fn snapshot(&self) -> Snapshot {
        let mut state = self.state();
        self.snapshot_of(&mut state)
    }

    fn snapshot_of(&self, state: &mut State) -> Snapshot {
        Snapshot {
            waiting: self.waiting_view(state.quick()),
            tools: Tool::ALL
                .into_iter()
                .filter_map(|tool| {
                    let place = state.place(PlaceId::Tool(tool))?;
                    Some(Files::of(tool, place))
                })
                .collect(),
            batches: state.batches.views(),
            question: state.batches.open_question(),
        }
    }

    /// Sends a notice; called under the lock, so notices keep their order.
    pub(crate) fn send(&self, notice: Notice) {
        if let Some(notify) = self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            notify(notice);
        }
    }

    /// Sends the notices a change left in the outbox.
    pub(crate) fn flush_outbox(&self, state: &mut State) {
        for notice in std::mem::take(&mut state.outbox) {
            self.send(notice);
        }
    }

    /// A take's listing ended, with how many files it found; none when it
    /// was abandoned or its thread failed.
    fn listing_ended(&self, place: PlaceId, generation: u64, found: Option<usize>) {
        let mut state = self.state();
        if let Some(place) = state.place(place)
            && place.generation == generation
        {
            place.listings = place.listings.saturating_sub(1);
            if found == Some(0) {
                place.no_file_found = true;
            }
            place.dirty = true;
        }
        drop(state);
        self.wake();
    }

    pub(crate) fn wake(&self) {
        let _ = self.messages.send(Message::Wake);
    }

    /// True while a question of the app is open: the close question, or a
    /// destination question (R5).
    fn question_open(&self, state: &State) -> bool {
        state.batches.open_question().is_some() || (self.parts.close_open)()
    }

    /// Adds dropped or chosen items to the waiting files. Answers at once:
    /// the listing runs on Quick Drop's own thread (R6, N2).
    pub fn take(&self, paths: Vec<PathBuf>) {
        self.take_to(PlaceId::QuickDrop, paths);
    }

    /// Like [`QuickDrop::take`], for any place.
    pub fn take_to(&self, id: PlaceId, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let generation = {
            let mut state = self.state();
            let Some(place) = state.place(id) else {
                return;
            };
            // A new drop clears "no file found" and asks the engine again.
            place.no_file_found = false;
            place.next_engine_ask = Instant::now();
            place.dirty = true;
            place.listings += 1;
            place.generation
        };
        let _ = self.takes.send(Take {
            place: id,
            generation,
            paths,
        });
        self.wake();
    }

    /// A drag event of the window (R3 to R5). A drag with no path, such as
    /// text, is ignored. While a question is open a drop is refused, and a
    /// `leave` follows an `enter` that was sent.
    pub fn drag(&self, event: DragEvent) {
        let mut state = self.state();
        let question = self.question_open(&state);
        let notice = match event {
            DragEvent::Enter(paths) if !paths.is_empty() && !question => {
                state.entered = true;
                Some(Drag::Enter)
            }
            DragEvent::Enter(_) | DragEvent::Over => None,
            DragEvent::Leave => std::mem::take(&mut state.entered).then_some(Drag::Leave),
            DragEvent::Drop(paths) => {
                let entered = std::mem::take(&mut state.entered);
                if question || paths.is_empty() {
                    entered.then_some(Drag::Leave)
                } else {
                    drop(state);
                    self.send(Notice::Drag(Drag::Drop));
                    self.take(paths);
                    return;
                }
            }
        };
        if let Some(drag) = notice {
            self.send(Notice::Drag(drag));
        }
    }

    /// Opens the system's picker for several files; the chosen files are
    /// taken as a drop. A closed picker adds nothing (R2).
    pub fn choose(self: &Arc<Self>) {
        self.choose_to(PlaceId::QuickDrop);
    }

    /// Like [`QuickDrop::choose`], for any place.
    pub fn choose_to(self: &Arc<Self>, place: PlaceId) {
        let weak = Arc::downgrade(self);
        self.parts.pickers.files(Box::new(move |chosen| {
            if let (Some(quick_drop), Some(paths)) = (weak.upgrade(), chosen) {
                quick_drop.take_to(place, paths);
            }
        }));
    }

    /// The result of a done job of a batch, checked to exist (R29, R30).
    fn result_of(&self, job: u64) -> Result<PathBuf, Refusal> {
        let state = self.state();
        let path = state
            .batches
            .result_of(JobId(job))
            .ok_or_else(|| Refusal::code("noResult"))?;
        drop(state);
        if std::fs::symlink_metadata(&path).is_err() {
            return Err(Refusal::code("notFound"));
        }
        Ok(path)
    }

    /// Opens a job's result in the system's default app (R29, R30).
    pub fn open(&self, job: u64) -> Result<(), Refusal> {
        let path = self.result_of(job)?;
        self.parts.opener.open(&path).map_err(|text| Refusal {
            code: "other".into(),
            text: Some(text),
        })
    }

    /// Shows a job's result selected in its folder (R29, R30, N6).
    pub fn show(&self, job: u64) -> Result<(), Refusal> {
        self.show_file(&self.result_of(job)?)
    }

    /// Shows a file of the app selected in its folder (S018-R31).
    pub fn show_file(&self, path: &Path) -> Result<(), Refusal> {
        show_with(self.parts.opener.as_ref(), path, cfg!(windows)).map_err(|text| Refusal {
            code: "other".into(),
            text: Some(text),
        })
    }
}

/// Shows a file selected in its folder. Where the system's file manager
/// cannot select it (macOS and Linux), its folder is opened instead (N6);
/// on Windows an error is reported as it is.
pub fn show_with(opener: &dyn Opener, path: &Path, windows: bool) -> Result<(), String> {
    match opener.reveal(path) {
        Ok(()) => Ok(()),
        Err(error) if windows => Err(error),
        Err(_) => {
            let folder = path.parent().unwrap_or(path);
            opener.open(folder)
        }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    thread::Builder::new()
        .name(name.into())
        .spawn(work)
        .expect("a Quick Drop thread starts");
}

/// The taker: lists each take's items and adds their files, a chunk at a
/// time, so the count grows while a large folder is listed (R6 to R9, R12).
/// Each take is listed on a thread of its own, waited for in turn so files
/// keep the order they were taken in. A Stop or Clear abandons it: a
/// folder on a dead share may never finish listing, and later takes must
/// not wait for it (R12, R15). Quick Drop's takes wait for each other; the
/// other places' do not wait for anything, as those show files by name.
fn take_files(weak: Weak<QuickDrop>, takes: Receiver<Take>) {
    while let Ok(take) = takes.recv() {
        if take.place == PlaceId::QuickDrop {
            take_one(&weak, take);
        } else {
            let weak = weak.clone();
            spawn("mediapp-place-take", move || take_one(&weak, take));
        }
    }
}

fn take_one(weak: &Weak<QuickDrop>, take: Take) {
    let Take {
        place,
        generation,
        paths,
    } = take;
    let current = |quick_drop: &QuickDrop| {
        quick_drop
            .state()
            .place(place)
            .is_some_and(|place| place.generation == generation)
    };
    {
        let Some(quick_drop) = weak.upgrade() else {
            return;
        };
        if !current(&quick_drop) {
            return;
        }
        let list = Arc::clone(&quick_drop.config.list);
        drop(quick_drop);
        let (done, finished) = mpsc::channel();
        let lister = weak.clone();
        let spawned = thread::Builder::new()
            .name("mediapp-quick-drop-list".into())
            .spawn(move || {
                let found = list(&paths, &mut |chunk| {
                    if let Some(quick_drop) = lister.upgrade() {
                        quick_drop.add_taken(place, generation, chunk);
                    }
                });
                let _ = done.send(found);
            });
        let found = match spawned {
            Ok(_) => loop {
                match finished.recv_timeout(LISTING_CHECK) {
                    Ok(found) => break Some(found),
                    Err(RecvTimeoutError::Disconnected) => break None,
                    Err(RecvTimeoutError::Timeout) => {
                        let Some(quick_drop) = weak.upgrade() else {
                            return;
                        };
                        if !current(&quick_drop) {
                            break None;
                        }
                    }
                }
            },
            Err(_) => None,
        };
        let Some(quick_drop) = weak.upgrade() else {
            return;
        };
        quick_drop.listing_ended(place, generation, found);
    }
}

/// The coordinator: reads files, enforces the timeout, waits for the
/// engine, and sends coalesced notices.
fn coordinate(weak: Weak<QuickDrop>, messages: Receiver<Message>) {
    let mut wait = Duration::from_millis(500);
    loop {
        let first = match messages.recv_timeout(wait) {
            Ok(message) => Some(message),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let Some(quick_drop) = weak.upgrade() else {
            return;
        };
        let mut answers = Vec::new();
        for message in first.into_iter().chain(messages.try_iter()) {
            if let Message::Answer(answer) = message {
                answers.push(answer);
            }
        }
        wait = quick_drop.tick(answers, Instant::now());
    }
}

/// The follower: applies the queue's events to the batches (R26 to R32).
fn follow(weak: Weak<QuickDrop>, events: Receiver<Event>) {
    loop {
        let event = match events.recv_timeout(Duration::from_millis(500)) {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let Some(quick_drop) = weak.upgrade() else {
            return;
        };
        if let Some(event) = event {
            quick_drop.on_event(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::test_support::*;
    use super::*;

    fn drags(h: &Harness) -> Vec<Drag> {
        h.all(|notice| match notice {
            Notice::Drag(drag) => Some(*drag),
            _ => None,
        })
    }

    #[test]
    fn s010_r2_choose_files_takes_the_picked_files() {
        let h = harness(config());
        let dir = temp_dir("r2-choose");
        let paths = files(&dir, &["a.mp4", "b.png"]);
        h.pickers
            .files
            .lock()
            .unwrap()
            .push_back(Some(paths.clone()));
        h.quick_drop.choose();
        let waiting = h.read_all(2);
        assert_eq!(waiting.cards.len(), 13);
        let taken: Vec<PathBuf> = h
            .quick_drop
            .outcomes()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(taken, paths);
        // A closed picker adds nothing.
        h.pickers.files.lock().unwrap().push_back(None);
        h.quick_drop.choose();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(h.quick_drop.snapshot().waiting.total, 2);
        assert_eq!(h.pickers.asked.load(Ordering::SeqCst), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r3_drag_enter_sent_when_no_question() {
        let h = harness(config());
        let dir = temp_dir("r3-drag");
        let paths = files(&dir, &["a.mp4"]);
        let drag = &h.quick_drop;
        drag.drag(DragEvent::Enter(paths.clone()));
        drag.drag(DragEvent::Over);
        drag.drag(DragEvent::Leave);
        // A drag with no path, such as text, is ignored, and so is its
        // leave.
        drag.drag(DragEvent::Enter(Vec::new()));
        drag.drag(DragEvent::Leave);
        assert_eq!(drags(&h), [Drag::Enter, Drag::Leave]);
        drag.drag(DragEvent::Enter(paths.clone()));
        drag.drag(DragEvent::Drop(paths.clone()));
        assert_eq!(
            drags(&h),
            [Drag::Enter, Drag::Leave, Drag::Enter, Drag::Drop]
        );
        h.read_all(1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r5_drop_refused_while_a_question_is_open() {
        let h = harness(config());
        let dir = temp_dir("r5-question");
        let paths = files(&dir, &["a.mp4"]);
        // The close question opens during a drag: the drop is refused and
        // the screen gets its leave.
        h.quick_drop.drag(DragEvent::Enter(paths.clone()));
        h.close_open.store(true, Ordering::SeqCst);
        h.quick_drop.drag(DragEvent::Over);
        h.quick_drop.drag(DragEvent::Drop(paths.clone()));
        assert_eq!(drags(&h), [Drag::Enter, Drag::Leave]);
        // A drag that starts while it is open is not announced.
        h.quick_drop.drag(DragEvent::Enter(paths.clone()));
        h.quick_drop.drag(DragEvent::Drop(paths.clone()));
        assert_eq!(drags(&h), [Drag::Enter, Drag::Leave]);
        h.close_open.store(false, Ordering::SeqCst);
        // The destination question counts too.
        let locked = files(&dir, &["locked.mp4"]);
        let waiting = h.take_and_read(&locked);
        let batch = h.quick_drop.pick("webp", waiting.revision, None).unwrap();
        wait_for(bound(5000), "the destination question", || {
            h.quick_drop
                .snapshot()
                .question
                .filter(|question| question.batch == batch)
        });
        h.quick_drop.drag(DragEvent::Enter(paths.clone()));
        h.quick_drop.drag(DragEvent::Drop(paths.clone()));
        assert_eq!(drags(&h), [Drag::Enter, Drag::Leave]);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(h.quick_drop.snapshot().waiting.total, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Converts one file and gives its job once done.
    fn done_job(h: &Harness, path: &Path) -> (u64, PathBuf) {
        let waiting = h.take_and_read(&[path.to_path_buf()]);
        let batch = h.quick_drop.pick("webp", waiting.revision, None).unwrap();
        let view = h.batch_ended(batch);
        let slot = &view.slots[0];
        assert_eq!(slot.state, "done");
        (slot.job, slot.result.clone().unwrap())
    }

    #[test]
    fn s010_r29_open_and_show_use_the_result() {
        let h = harness(config());
        let dir = temp_dir("r29-open");
        let (job, result) = done_job(&h, &files(&dir, &["a.mp4"])[0]);
        assert_eq!(result, dir.join("a.webp"));
        assert_eq!(h.quick_drop.open(job), Ok(()));
        assert_eq!(h.quick_drop.show(job), Ok(()));
        assert_eq!(
            *h.opener.calls.lock().unwrap(),
            [
                ("open".to_owned(), result.clone()),
                ("reveal".to_owned(), result)
            ]
        );
        // Only the result of a done job of Quick Drop.
        assert_eq!(h.quick_drop.open(9999), Err(Refusal::code("noResult")));
        let waiting = h.take_and_read(&files(&dir, &["long.mp4"]));
        let batch = h.quick_drop.pick("webp", waiting.revision, None).unwrap();
        let running = wait_for(bound(5000), "the job running", || {
            h.slots(batch)
                .into_iter()
                .find(|slot| slot.state == "running")
        });
        assert_eq!(
            h.quick_drop.show(running.job),
            Err(Refusal::code("noResult"))
        );
        h.quick_drop.cancel(CancelTarget::All);
        assert_eq!(h.opener.calls.lock().unwrap().len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r30_missing_result_is_file_not_found() {
        let h = harness(config());
        let dir = temp_dir("r30-missing");
        let (job, result) = done_job(&h, &files(&dir, &["a.mp4"])[0]);
        std::fs::remove_file(&result).unwrap();
        assert_eq!(h.quick_drop.open(job), Err(Refusal::code("notFound")));
        assert_eq!(h.quick_drop.show(job), Err(Refusal::code("notFound")));
        assert!(h.opener.calls.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_n6_show_falls_back_to_opening_the_folder() {
        let opener = FakeOpener::default();
        let file = Path::new("/results/a.webp");
        // Selecting works: nothing else is done.
        assert_eq!(show_with(&opener, file, false), Ok(()));
        // A file manager that cannot select the file: its folder opens.
        opener.reveal_fails.store(true, Ordering::SeqCst);
        assert_eq!(show_with(&opener, file, false), Ok(()));
        // On Windows the error is reported as it is.
        assert!(show_with(&opener, file, true).is_err());
        assert_eq!(
            *opener.calls.lock().unwrap(),
            [
                ("reveal".to_owned(), file.to_path_buf()),
                ("reveal".to_owned(), file.to_path_buf()),
                ("open".to_owned(), PathBuf::from("/results")),
                ("reveal".to_owned(), file.to_path_buf()),
            ]
        );
    }

    /// A path whose name is the stem, a part that is not valid Unicode (a
    /// lone surrogate on Windows, a byte that is not UTF-8 elsewhere), and
    /// `.mp4`.
    fn not_unicode(dir: &Path, stem: &str) -> PathBuf {
        #[cfg(windows)]
        let name = {
            use std::ffi::OsString;
            use std::os::windows::ffi::OsStringExt;
            let mut wide: Vec<u16> = stem.encode_utf16().collect();
            wide.push(0xD800);
            wide.extend(".mp4".encode_utf16());
            OsString::from_wide(&wide)
        };
        #[cfg(unix)]
        let name = {
            use std::os::unix::ffi::OsStringExt;
            let mut bytes = stem.as_bytes().to_vec();
            bytes.push(0xff);
            bytes.extend_from_slice(b".mp4");
            OsString::from_vec(bytes)
        };
        dir.join(name)
    }

    #[test]
    fn s010_n6_paths_that_are_not_unicode_reach_the_page() {
        // Every path sent to the page is written as text, with what is not
        // Unicode replaced, so one such name cannot stop a notice (N6, R26).
        let path = not_unicode(Path::new("/media/in"), "a");
        assert!(path.to_str().is_none());
        let shown = path.to_string_lossy().into_owned();
        let slot = SlotView {
            batch: 1,
            slot: 0,
            job: 1,
            source: path.clone(),
            name: "a".into(),
            folder: path.clone(),
            state: "done",
            progress: None,
            working: false,
            result: Some(path.clone()),
            result_name: None,
            failure: None,
        };
        let json = serde_json::to_value(Notice::Jobs(vec![slot])).expect("jobs written");
        let slot = &json["jobs"][0];
        for field in ["source", "folder", "result"] {
            assert_eq!(slot[field], shown.as_str(), "{field}");
        }
        let without = WithoutCard {
            path: path.clone(),
            name: "a".into(),
            reason: NoCard::NotUsable,
        };
        let json = serde_json::to_value(&without).expect("file written");
        assert_eq!(json["path"], shown.as_str());
        let question = Question {
            batch: 1,
            folder: path.clone(),
        };
        let json = serde_json::to_value(Notice::Question(question)).expect("question written");
        assert_eq!(json["question"]["folder"], shown.as_str());
        // A slot with no result leaves it out.
        let json = serde_json::to_value(empty_slot()).unwrap();
        assert!(json.get("result").is_none(), "{json}");
    }

    fn empty_slot() -> SlotView {
        SlotView {
            batch: 1,
            slot: 0,
            job: 1,
            source: PathBuf::new(),
            name: String::new(),
            folder: PathBuf::new(),
            state: "waiting",
            progress: None,
            working: false,
            result: None,
            result_name: None,
            failure: None,
        }
    }

    #[test]
    fn s010_n6_snapshot_with_a_name_not_unicode_is_sent() {
        // The whole state, with a waiting file whose name is not Unicode,
        // is written (N3, N6).
        let h = harness(config());
        let dir = temp_dir("n6-not-unicode");
        // The fake probe refuses a name starting with `text`: the file is
        // listed without a card, by its path.
        let odd = not_unicode(&dir, "text");
        if std::fs::write(&odd, "not media").is_err() {
            eprintln!("skipped: this file system refuses a name that is not Unicode");
            let _ = std::fs::remove_dir_all(dir);
            return;
        }
        let waiting = h.take_and_read(std::slice::from_ref(&odd));
        assert_eq!(waiting.without_card.len(), 1);
        serde_json::to_string(&h.quick_drop.snapshot()).expect("the snapshot is written");
        let sent = h.waitings();
        assert!(!sent.is_empty());
        for waiting in sent {
            serde_json::to_string(&Notice::Waiting(waiting)).expect("the notice is written");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r15_clear_frees_a_listing_that_hangs() {
        // A dropped folder on a dead network share never ends its listing;
        // Clear abandons it, and later drops are listed (R12, R15).
        let gate = Arc::new(AtomicBool::new(false));
        let h = harness(Config {
            list: gated_list(Arc::clone(&gate)),
            ..config()
        });
        let dir = temp_dir("r15-dead-share");
        let dead = dir.join("blocked share");
        std::fs::create_dir(&dead).unwrap();
        h.quick_drop.take(vec![dead]);
        std::thread::sleep(Duration::from_millis(200));
        // Still listing: reading, no card.
        let waiting = h.quick_drop.snapshot().waiting;
        assert!(waiting.reading && waiting.cards.is_empty(), "{waiting:?}");
        h.quick_drop.clear_waiting();
        let waiting = h.take_and_read(&files(&dir, &["a.mp4"]));
        assert_eq!(waiting.cards.len(), 13);
        gate.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r16_cards_and_pick_wait_for_listing() {
        // The first files are read while a folder is still being listed:
        // no card, and a pick is refused, until the listing ends (R16, R19).
        let gate = Arc::new(AtomicBool::new(false));
        let h = harness(Config {
            list: gated_list(Arc::clone(&gate)),
            ..config()
        });
        let dir = temp_dir("r16-listing");
        let first = files(&dir, &["a.mp4"]);
        let folder = dir.join("blocked folder");
        std::fs::create_dir(&folder).unwrap();
        files(&folder, &["b.png"]);
        h.quick_drop.take(vec![first[0].clone(), folder]);
        wait_for(bound(3000), "the first file read", || {
            (h.quick_drop.snapshot().waiting.read == 1).then_some(())
        });
        std::thread::sleep(Duration::from_millis(200));
        let waiting = h.quick_drop.snapshot().waiting;
        assert!(waiting.reading, "{waiting:?}");
        assert!(waiting.cards.is_empty() && waiting.without_card.is_empty());
        assert_eq!(
            h.quick_drop.pick("webp", waiting.revision, None),
            Err(Refusal::code("reading"))
        );
        assert!(
            h.waitings()
                .iter()
                .all(|waiting| waiting.reading || waiting.total == 0)
        );
        gate.store(true, Ordering::SeqCst);
        let waiting = h.read_all(2);
        assert_eq!(waiting.cards.len(), 13);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_n2_taking_answers_at_once_and_notices_are_coalesced() {
        let h = harness(Config::default());
        let dir = temp_dir("n2-many");
        let folder = dir.join("many");
        std::fs::create_dir(&folder).unwrap();
        let names: Vec<String> = (0..1000).map(|n| format!("clip {n:04}.mp4")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        files(&folder, &names);
        let times = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&times);
        h.quick_drop.watch(move |notice| {
            if let Notice::Waiting(waiting) = notice {
                kept.lock()
                    .unwrap()
                    .push((Instant::now(), waiting.read, waiting.total));
            }
        });
        let started = Instant::now();
        h.quick_drop.drag(DragEvent::Enter(vec![folder.clone()]));
        h.quick_drop.drag(DragEvent::Drop(vec![folder.clone()]));
        // The window's thread never waits for the listing or the reading.
        assert!(started.elapsed() < bound(50), "{:?}", started.elapsed());
        h.read_all(1000);
        let last = wait_for(bound(2000), "the last notice", || {
            times
                .lock()
                .unwrap()
                .last()
                .filter(|(_, read, _)| *read == 1000)
                .copied()
        });
        assert_eq!(last.2, 1000);
        let times = times.lock().unwrap();
        // At most ten a second.
        for pair in times.windows(2) {
            let gap = pair[1].0.saturating_duration_since(pair[0].0);
            assert!(
                gap >= Duration::from_millis(80),
                "two notices {gap:?} apart"
            );
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
