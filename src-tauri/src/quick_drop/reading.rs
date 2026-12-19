//! Reading the waiting files (S010-R10 to R16).
//!
//! Not a job of the queue (R11): the coordinator reads each file through
//! the engine registered for `media.probe`, with a context made outside the
//! queue that can create no file. At most `pool` files are read at once,
//! in the order they were taken, each on a short-lived thread of its own
//! that can be abandoned: at the timeout the file's context is stopped,
//! the file counts as not readable, and its place in the pool is free
//! (R13). Answers of a file no longer being read, or of an older
//! generation, are dropped (R12, R15). Before reading, the coordinator
//! waits for the engine's check while its reason is `checking`, at most
//! `engine_wait`; otherwise the reason is reported in place of the cards
//! and the files stay waiting, unread (R14). So it is when the engine says
//! it is available but its program stopped or did not start: the file goes
//! back to waiting, and reading is tried again later.
//!
//! A reader abandoned at its timeout may stay blocked in the system for
//! ever (a cloud file not on the disk, a dead network share). At most
//! `max_abandoned` such readers are kept: past that, no reader is started,
//! and each file left waits until one returns or, after its own timeout,
//! counts as not readable, so reading always ends (R13).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};

use mediapp_engine::workflow::{Catalog, UnavailableCode};
use mediapp_engine::{Engine, Reason, StepContext, StepRun, Stop, Value};
use mediapp_ffmpeg::{CONVERT, MediaInfo, PROBE};

use super::actions;
use super::cards::{self, Outcome};
use super::place::{Files, Place, PlaceId};
use super::taking::{self, Taken};
use super::tools::DROP_WAIT;
use super::{Message, Notice, OpenFile, QuickDrop, State, Waiting, WithoutCard};

/// The stack each reading thread reserves; it is not used up front.
const READER_STACK: usize = 256 * 1024;

/// One waiting file.
pub(crate) struct WaitingFile {
    pub(crate) id: u64,
    pub(crate) path: PathBuf,
    pub(crate) key: OsString,
    pub(crate) state: FileState,
    /// What the probe read of it, when it read it.
    pub(crate) info: Option<Arc<MediaInfo>>,
    /// Since when it has waited for a reader past the cap of abandoned
    /// readers; it cannot be read once it has waited the timeout (R13).
    pub(crate) held_since: Option<Instant>,
}

pub(crate) enum FileState {
    /// Waiting for a place in the pool, or for the engine.
    Queued,
    Reading {
        started: Instant,
        stop: Stop,
    },
    Read(Outcome),
}

impl WaitingFile {
    pub(crate) fn outcome(&self) -> Option<&Outcome> {
        match &self.state {
            FileState::Read(outcome) => Some(outcome),
            FileState::Queued | FileState::Reading { .. } => None,
        }
    }
}

/// A reading thread's answer: what was found, or the reason reading is not
/// available now.
pub(crate) struct Answer {
    place: PlaceId,
    generation: u64,
    id: u64,
    outcome: Result<(Outcome, Option<MediaInfo>), UnavailableCode>,
}

/// Reads one file: opened first, then given to the engine. A file the
/// system will not open cannot be read; one that opens but that the probe
/// refuses, or that holds nothing to convert, is not usable.
///
/// The probe calls a file it cannot read "file cannot be read" or "file
/// not found" (S005-R8). A program that stopped, or a failure with the
/// reason "other" (its program did not start, or the engine has none), is
/// not about the file: reading is not available now (R14).
fn read_one(
    engine: &dyn Engine,
    open_file: &OpenFile,
    path: &Path,
    cx: &StepContext,
) -> Result<(Outcome, Option<MediaInfo>), UnavailableCode> {
    if open_file(path).is_err() {
        return Ok((Outcome::CannotRead, None));
    }
    let step = StepRun {
        step: "read".into(),
        capability: PROBE.into(),
        inputs: BTreeMap::from([("file".to_owned(), Value::File(path.to_path_buf()))]),
        settings: BTreeMap::new(),
        source: Some(path.to_path_buf()),
        destination: None,
        is_final: false,
    };
    match engine.run(&step, cx) {
        Ok(outputs) => Ok(match outputs.get("info") {
            Some(Value::Text(json)) => serde_json::from_str::<MediaInfo>(json)
                .map_or((Outcome::NotUsable, None), |info| {
                    (Outcome::of(&info, path), Some(info))
                }),
            _ => (Outcome::NotUsable, None),
        }),
        Err(error) if matches!(error.reason, Reason::EngineStopped | Reason::Other) => {
            Err(UnavailableCode::CannotRun)
        }
        Err(_) => Ok((Outcome::NotUsable, None)),
    }
}

/// Counts a reading thread for as long as it runs, abandoned or not.
struct Live(Arc<AtomicUsize>);

impl Live {
    fn new(readers: &Arc<AtomicUsize>) -> Live {
        readers.fetch_add(1, Ordering::SeqCst);
        Live(Arc::clone(readers))
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_reader(
    engine: Arc<dyn Engine>,
    open_file: OpenFile,
    path: PathBuf,
    cx: StepContext,
    answers: Sender<Message>,
    readers: &Arc<AtomicUsize>,
    place: PlaceId,
    generation: u64,
    id: u64,
) -> bool {
    // Counted before the thread starts; a thread that does not start drops
    // it at once.
    let live = Live::new(readers);
    thread::Builder::new()
        .name("mediapp-quick-drop-file".into())
        .stack_size(READER_STACK)
        .spawn(move || {
            let outcome = read_one(engine.as_ref(), &open_file, &path, &cx);
            // No longer counted before the answer wakes the coordinator.
            drop(live);
            let _ = answers.send(Message::Answer(Answer {
                place,
                generation,
                id,
                outcome,
            }));
        })
        .is_ok()
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
        .into_owned()
}

impl QuickDrop {
    /// Adds a chunk of a take, unless Stop or Clear came since the take
    /// began. Each file is taken once (R7); a folder that could not be
    /// listed is a file that cannot be read (R9).
    pub(crate) fn add_taken(&self, id: PlaceId, generation: u64, chunk: Vec<Taken>) {
        let mut guard = self.state();
        let state = &mut *guard;
        let Some(place) = state.places.get_mut(&id) else {
            return;
        };
        if place.generation != generation {
            return;
        }
        let new = taking::keep_new(&mut place.keys, chunk);
        if new.is_empty() {
            return;
        }
        for taken in new {
            let id = state.next_file;
            state.next_file += 1;
            place.files.push(WaitingFile {
                id,
                path: taken.path,
                key: taken.key,
                state: if taken.unreadable {
                    FileState::Read(Outcome::CannotRead)
                } else {
                    FileState::Queued
                },
                info: None,
                held_since: None,
            });
        }
        place.revision += 1;
        place.dirty = true;
        drop(guard);
        self.wake();
    }

    /// Stops the reading: every file not read yet leaves the waiting files,
    /// and its key with it, so a later drop can add it again; the files
    /// already read stay (R12, as amended).
    pub fn stop_reading(&self) {
        self.stop_reading_in(PlaceId::QuickDrop);
    }

    /// Like [`QuickDrop::stop_reading`], for any place.
    pub fn stop_reading_in(&self, id: PlaceId) {
        if let Some(place) = self.state().place(id) {
            place.stop_unread();
        }
        self.wake();
    }

    /// Stops the reading and forgets every waiting file; nothing on disk is
    /// touched (R15).
    pub fn clear_waiting(&self) {
        self.clear_place(PlaceId::QuickDrop);
    }

    /// Like [`QuickDrop::clear_waiting`], for any place.
    pub fn clear_place(&self, id: PlaceId) {
        if let Some(place) = self.state().place(id) {
            place.stop_unread();
            place.empty();
        }
        self.wake();
    }

    /// One turn of the coordinator: answers, timeouts, starting reads,
    /// notices. Gives how long it may wait before the next turn.
    pub(crate) fn tick(&self, answers: Vec<Answer>, now: Instant) -> Duration {
        let mut guard = self.state();
        let state = &mut *guard;
        for answer in answers {
            let Some(place) = state.places.get_mut(&answer.place) else {
                continue;
            };
            if answer.generation != place.generation {
                continue;
            }
            let Some(file) = place.files.iter_mut().find(|file| file.id == answer.id) else {
                continue;
            };
            if !matches!(file.state, FileState::Reading { .. }) {
                continue;
            }
            place.dirty = true;
            match answer.outcome {
                Ok((outcome, info)) => {
                    file.state = FileState::Read(outcome);
                    file.info = info.map(Arc::new);
                    // The program runs again: its reason is no longer shown.
                    if std::mem::take(&mut place.reading_failed) {
                        place.reading_unavailable = None;
                    }
                }
                // Its program stopped or did not start: the file waits
                // again, the reason is shown, and reading is tried again
                // later (R14).
                Err(code) => {
                    file.state = FileState::Queued;
                    file.held_since = None;
                    place.reading_failed = true;
                    place.reading_unavailable = Some(code);
                    place.next_engine_ask = now + self.config.engine_retry;
                }
            }
        }
        // A file not read in time cannot be read; its program is stopped
        // and its place freed (R13). So is a file that waited the timeout
        // for a reader past the cap of abandoned readers.
        let timeout = self.config.timeout;
        for place in state.places.values_mut() {
            for file in &mut place.files {
                let late = |since: &Instant| now.saturating_duration_since(*since) >= timeout;
                match &file.state {
                    FileState::Reading { started, stop } if late(started) => stop.stop(),
                    FileState::Queued if file.held_since.as_ref().is_some_and(late) => {}
                    _ => continue,
                }
                file.state = FileState::Read(Outcome::CannotRead);
                place.dirty = true;
            }
        }
        self.start_reading(state, now);
        self.run_tiles(state);
        if let Some(paths) = self.overdue_drop(state, now) {
            drop(guard);
            self.take(paths);
            return Duration::ZERO;
        }

        let every = self.config.notice_every;
        let due = |last: Option<Instant>| {
            last.is_none_or(|at| now.saturating_duration_since(at) >= every)
        };
        for (id, place) in &mut state.places {
            if !place.dirty || !due(place.last_notice) {
                continue;
            }
            let notice = match id {
                PlaceId::QuickDrop => Notice::Waiting(self.waiting_view(place)),
                PlaceId::Tool(tool) => Notice::Files(Files::of(*tool, place)),
                PlaceId::Tile(_) => continue,
            };
            place.dirty = false;
            place.last_notice = Some(now);
            self.send(notice);
        }
        if state.batches.has_pending() && due(state.last_jobs) {
            state.last_jobs = Some(now);
            for notice in state.batches.take_pending() {
                self.send(notice);
            }
        }

        // The next turn: soon while there is something to send or read.
        let mut wait = Duration::from_millis(500);
        if let Some(held) = &state.held {
            wait = wait.min(DROP_WAIT.saturating_sub(now.saturating_duration_since(held.since)));
        }
        let left = |last: Option<Instant>| {
            last.map_or(Duration::ZERO, |at| {
                every.saturating_sub(now.saturating_duration_since(at))
            })
        };
        for (id, place) in &state.places {
            if place.dirty && !matches!(id, PlaceId::Tile(_)) {
                wait = wait.min(left(place.last_notice).max(Duration::from_millis(5)));
            }
        }
        if state.batches.has_pending() {
            wait = wait.min(left(state.last_jobs).max(Duration::from_millis(5)));
        }
        // A queued file waits for an answer or a timeout while the pool is
        // full, so it adds a time only while the pool has a place: when the
        // engine is asked next, or when a file held past the cap of
        // abandoned readers times out.
        let reading = reading_count(state);
        let until = |since: Instant, after: Duration| {
            after
                .saturating_sub(now.saturating_duration_since(since))
                .max(Duration::from_millis(5))
        };
        for place in state.places.values() {
            for file in &place.files {
                match &file.state {
                    FileState::Reading { started, .. } => {
                        wait = wait.min(until(*started, timeout));
                    }
                    FileState::Queued => match file.held_since {
                        Some(held) => wait = wait.min(until(held, timeout)),
                        None if reading < self.config.pool => {
                            let ask = place.next_engine_ask.saturating_duration_since(now);
                            wait = wait.min(ask.max(Duration::from_millis(5)));
                        }
                        None => {}
                    },
                    FileState::Read(_) => {}
                }
            }
        }
        wait
    }

    /// Starts reading queued files while the pool has places and the engine
    /// is available (R14), one place after another.
    fn start_reading(&self, state: &mut State, now: Instant) {
        for id in state.places.keys().copied().collect::<Vec<_>>() {
            let reading = reading_count(state);
            if let Some(place) = state.places.get_mut(&id) {
                self.start_reading_in(id, place, reading, now);
            }
        }
    }

    /// `reading` is how many files of every place are being read.
    fn start_reading_in(&self, id: PlaceId, state: &mut Place, reading: usize, now: Instant) {
        let queued = state
            .files
            .iter()
            .any(|file| matches!(file.state, FileState::Queued));
        if !queued || reading >= self.config.pool || now < state.next_engine_ask {
            return;
        }
        let registry = self.queue.registry();
        let engine = match registry.available(PROBE) {
            Ok(()) => registry.engine(PROBE).cloned(),
            Err(unavailable) => {
                let since = *state.engine_wait_since.get_or_insert(now);
                let still_checking = unavailable.code == UnavailableCode::Checking
                    && now.saturating_duration_since(since) < self.config.engine_wait;
                if still_checking {
                    state.next_engine_ask = now + self.config.engine_poll;
                } else {
                    if state.reading_unavailable != Some(unavailable.code) {
                        state.reading_unavailable = Some(unavailable.code);
                        state.dirty = true;
                    }
                    state.next_engine_ask = now + self.config.engine_retry;
                }
                return;
            }
        };
        let Some(engine) = engine else {
            state.next_engine_ask = now + self.config.engine_retry;
            return;
        };
        state.engine_wait_since = None;
        // A reason from a program that stopped stays until a file is read.
        if !state.reading_failed && state.reading_unavailable.take().is_some() {
            state.dirty = true;
        }
        // Past the cap of abandoned readers, no reader is started: each
        // file left waits for one to return, at most the timeout (R13).
        let abandoned = self.readers.load(Ordering::SeqCst).saturating_sub(reading);
        if abandoned >= self.config.max_abandoned {
            for file in &mut state.files {
                if matches!(file.state, FileState::Queued) {
                    file.held_since.get_or_insert(now);
                }
            }
            return;
        }
        let generation = state.generation;
        let mut free = self.config.pool - reading;
        for file in &mut state.files {
            if free == 0 {
                break;
            }
            if !matches!(file.state, FileState::Queued) {
                continue;
            }
            let (cx, stop) = StepContext::outside_queue();
            let started = spawn_reader(
                Arc::clone(&engine),
                Arc::clone(&self.config.open_file),
                file.path.clone(),
                cx,
                self.messages.clone(),
                &self.readers,
                id,
                generation,
                file.id,
            );
            file.held_since = None;
            file.state = if started {
                FileState::Reading { started: now, stop }
            } else {
                FileState::Read(Outcome::CannotRead)
            };
            state.dirty = true;
            free -= 1;
        }
    }

    /// The waiting files as the interface draws them. The cards and the
    /// files without one wait until every file is read (R16); the cards
    /// carry the reason when the engine that converts is unavailable now
    /// (R20).
    pub(crate) fn waiting_view(&self, state: &Place) -> Waiting {
        let read = state
            .files
            .iter()
            .filter(|file| file.outcome().is_some())
            .count();
        // A take still being listed counts as reading: its files are not
        // all there yet (R16).
        let reading = state.reading();
        let (cards, without_card) = if reading || state.files.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            let unavailable = self
                .queue
                .registry()
                .available(CONVERT)
                .err()
                .map(|unavailable| unavailable.code);
            let outcomes: Vec<&Outcome> = state
                .files
                .iter()
                .filter_map(WaitingFile::outcome)
                .collect();
            let (mut cards, without) = cards::cards(&outcomes, unavailable);
            if cards.iter().any(|card| actions::joins(card.action)) {
                let mut images: Vec<PathBuf> = state
                    .files
                    .iter()
                    .filter(|file| {
                        matches!(file.outcome(), Some(Outcome::Usable { actions, .. })
                            if actions.iter().any(|action| actions::joins(action)))
                    })
                    .map(|file| file.path.clone())
                    .collect();
                actions::sort_to_join(&mut images);
                let name = images
                    .first()
                    .and_then(|first| first.file_stem())
                    .map(|stem| stem.to_string_lossy().into_owned());
                for card in &mut cards {
                    if actions::joins(card.action) {
                        card.suggested_name.clone_from(&name);
                    }
                }
            }
            let without = without
                .into_iter()
                .map(|(at, reason)| {
                    let path = state.files[at].path.clone();
                    WithoutCard {
                        name: file_name(&path),
                        path,
                        reason,
                    }
                })
                .collect();
            (cards, without)
        };
        Waiting {
            revision: state.revision,
            read,
            total: state.files.len(),
            reading,
            no_file_found: state.no_file_found,
            reading_unavailable: state.reading_unavailable.map(UnavailableCode::name),
            cards,
            without_card,
        }
    }
}

/// How many files are being read now.
fn reading_count(state: &State) -> usize {
    state.places.values().map(Place::being_read).sum()
}

#[cfg(test)]
impl QuickDrop {
    /// What reading found of each waiting file, in order.
    pub(crate) fn outcomes(&self) -> Vec<(PathBuf, Option<Outcome>)> {
        self.state()
            .quick()
            .files
            .iter()
            .map(|file| (file.path.clone(), file.outcome().cloned()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use mediapp_engine::{Reason, Registry};
    use mediapp_ffmpeg::FfmpegEngine;

    use super::super::test_support::*;
    use super::super::{Config, READ_TIMEOUT, reading_pool};
    use super::*;
    use crate::closing::{CloseAction, Closing};

    fn kind_of(outcome: &Option<Outcome>) -> Option<cards::Kind> {
        match outcome {
            Some(Outcome::Usable { kind, .. }) => Some(*kind),
            _ => None,
        }
    }

    /// Makes a test file with FFmpeg: `args` come before the output path.
    fn make(ffmpeg: &Path, path: &Path, args: &[&str]) -> PathBuf {
        let output = Command::new(ffmpeg)
            .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
            .args(args)
            .arg(path)
            .output()
            .expect("FFmpeg runs");
        assert!(
            output.status.success(),
            "{} was not made: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        path.to_path_buf()
    }

    #[test]
    fn s010_r10_kinds_of_generated_media() {
        let engine = Arc::new(FfmpegEngine::start());
        if let Err(why) = engine.wait_checked(Duration::from_secs(120)) {
            eprintln!("skipped: no usable FFmpeg: {}", why.reason);
            return;
        }
        let ffmpeg = engine.programs().unwrap().ffmpeg;
        let dir = temp_dir("r10-generated");
        let moving = ["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"];
        let sound = ["-f", "lavfi", "-i", "sine=frequency=440:duration=1"];
        let one = [&moving[..], &["-frames:v", "1", "-update", "1"]].concat();
        let mut made = vec![
            (
                make(&ffmpeg, &dir.join("one.gif"), &one),
                Some(cards::Kind::Image),
            ),
            (
                make(&ffmpeg, &dir.join("many.gif"), &moving),
                Some(cards::Kind::Animation),
            ),
            (
                make(&ffmpeg, &dir.join("still.png"), &one),
                Some(cards::Kind::Image),
            ),
            (
                make(&ffmpeg, &dir.join("still.jpg"), &one),
                Some(cards::Kind::Image),
            ),
            (
                make(
                    &ffmpeg,
                    &dir.join("still.webp"),
                    &[&one[..], &["-c:v", "libwebp"]].concat(),
                ),
                Some(cards::Kind::Image),
            ),
            (
                make(
                    &ffmpeg,
                    &dir.join("moving.png"),
                    &[&moving[..], &["-f", "apng"]].concat(),
                ),
                Some(cards::Kind::Video),
            ),
            (
                make(
                    &ffmpeg,
                    &dir.join("sound.mp4"),
                    &[
                        &moving[..],
                        &sound[..],
                        &["-pix_fmt", "yuv420p", "-shortest"],
                    ]
                    .concat(),
                ),
                Some(cards::Kind::Video),
            ),
            // A one-frame picture with sound is a video (R10 as amended).
            (
                make(
                    &ffmpeg,
                    &dir.join("cover.mp4"),
                    &[
                        &moving[..],
                        &sound[..],
                        &["-frames:v", "1", "-pix_fmt", "yuv420p"],
                    ]
                    .concat(),
                ),
                Some(cards::Kind::Video),
            ),
        ];
        let tone = make(
            &ffmpeg,
            &dir.join("tone.mp3"),
            &[&sound[..], &["-c:a", "libmp3lame"]].concat(),
        );
        let cover = make(
            &ffmpeg,
            &dir.join("song.mp3"),
            &[
                "-i",
                &tone.to_string_lossy(),
                "-i",
                &dir.join("still.png").to_string_lossy(),
                "-map",
                "0",
                "-map",
                "1",
                "-c:a",
                "copy",
                "-c:v",
                "png",
                "-disposition:v",
                "attached_pic",
            ],
        );
        std::fs::remove_file(&tone).unwrap();
        made.push((cover, Some(cards::Kind::Audio)));
        let notes = dir.join("notes.txt");
        std::fs::write(&notes, "a text file, not media\n").unwrap();
        made.push((notes, None));
        // FFmpeg 9 decodes animated WebP (D-047); an FFmpeg found on macOS
        // or Linux may be older (S005-N2).
        let decoders = Command::new(&ffmpeg)
            .args(["-hide_banner", "-decoders"])
            .output()
            .expect("FFmpeg runs");
        if mediapp_ffmpeg::has_encoder(&String::from_utf8_lossy(&decoders.stdout), "webp_anim") {
            let animated = make(
                &ffmpeg,
                &dir.join("moving.webp"),
                &[&moving[..], &["-c:v", "libwebp_anim", "-loop", "0"]].concat(),
            );
            made.push((animated, Some(cards::Kind::Animation)));
        } else {
            eprintln!("skipped animated WebP: this FFmpeg has no webp_anim decoder");
        }

        let mut registry = Registry::new();
        registry.register(engine);
        let convert = Arc::new(FakeConvert::new());
        registry.register(convert.clone());
        let h = harness_with(registry, config(), Arc::new(FakeProbe::new()), convert);
        let paths: Vec<PathBuf> = made.iter().map(|(path, _)| path.clone()).collect();
        h.take_and_read(&paths);
        let outcomes = h.quick_drop.outcomes();
        for (path, wanted) in &made {
            let (_, outcome) = outcomes
                .iter()
                .find(|(read, _)| read == path)
                .unwrap_or_else(|| panic!("{} was not taken", path.display()));
            assert_eq!(kind_of(outcome), *wanted, "{}: {outcome:?}", path.display());
        }
        let notes = outcomes
            .iter()
            .find(|(path, _)| path.ends_with("notes.txt"))
            .unwrap();
        assert_eq!(notes.1, Some(Outcome::NotUsable));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r11_reading_is_not_a_queue_job() {
        let h = harness(config());
        h.probe.slow_ms.store(300, Ordering::SeqCst);
        let dir = temp_dir("r11-not-a-job");
        let paths = files(&dir, &["slow-a.mp4", "slow-b.png"]);
        h.quick_drop.take(paths.clone());
        wait_for(bound(5000), "reading to start", || {
            (h.probe.runs.load(Ordering::SeqCst) >= 2).then_some(())
        });
        assert_eq!(h.queue.active(), 0);
        assert!(h.queue.jobs().is_empty());
        h.read_all(2);
        assert!(h.queue.jobs().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r11_reading_does_not_count_for_close() {
        let h = harness(config());
        let dir = temp_dir("r11-close");
        let paths = files(&dir, &["hang.mp4"]);
        h.quick_drop.take(paths);
        wait_for(bound(5000), "reading to start", || {
            (h.probe.runs.load(Ordering::SeqCst) >= 1).then_some(())
        });
        let closing = Closing::new(Arc::clone(&h.queue));
        let action = closing.close_requested(Instant::now(), || {});
        assert_eq!(action, CloseAction::Close);
        h.quick_drop.clear_waiting();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r12_counter_rises_to_total() {
        let h = harness(Config {
            pool: 2,
            ..config()
        });
        h.probe.slow_ms.store(150, Ordering::SeqCst);
        let dir = temp_dir("r12-counter");
        let names = [
            "slow-1.mp4",
            "slow-2.mp4",
            "slow-3.mp4",
            "slow-4.png",
            "slow-5.png",
            "slow-6.png",
        ];
        let paths = files(&dir, &names);
        h.quick_drop.take(paths);
        h.read_all(6);
        // The last notice is sent at most one notice period later.
        let last = wait_for(bound(2000), "the last waiting notice", || {
            h.waitings()
                .last()
                .filter(|waiting| !waiting.reading)
                .cloned()
        });
        assert_eq!((last.read, last.total), (6, 6));
        let reads: Vec<usize> = h.waitings().iter().map(|waiting| waiting.read).collect();
        assert!(reads.windows(2).all(|pair| pair[0] <= pair[1]), "{reads:?}");
        assert!(reads.iter().any(|read| (1..6).contains(read)), "{reads:?}");
        assert!(h.waitings().iter().all(|waiting| waiting.total <= 6));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r12_stop_drops_unread_files_and_keeps_read_ones() {
        let h = harness(config());
        let dir = temp_dir("r12-stop");
        let paths = files(
            &dir,
            &["a.mp4", "b.png", "hang-1.mp4", "hang-2.mp4", "hang-3.mp4"],
        );
        h.quick_drop.take(paths.clone());
        wait_for(bound(5000), "two files read", || {
            (h.quick_drop.snapshot().waiting.read == 2).then_some(())
        });
        h.quick_drop.stop_reading();
        let waiting = h.quick_drop.snapshot().waiting;
        assert_eq!(
            (waiting.read, waiting.total, waiting.reading),
            (2, 2, false)
        );
        // Cards for the files already read.
        let formats: Vec<&str> = waiting.cards.iter().map(|card| card.action).collect();
        assert!(
            formats.contains(&"webp") && formats.contains(&"webm"),
            "{formats:?}"
        );
        // The three files being read (a pool of four) were stopped.
        wait_for(bound(1000), "the reads being stopped", || {
            (h.probe.stopped.load(Ordering::SeqCst) == 3).then_some(())
        });
        // A file stopped before it was read can be added again.
        h.quick_drop.take(vec![paths[4].clone()]);
        wait_for(bound(2000), "the file added again", || {
            (h.quick_drop.snapshot().waiting.total == 3).then_some(())
        });
        h.quick_drop.clear_waiting();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r13_file_not_read_in_time_cannot_be_read() {
        let h = harness(Config {
            timeout: Duration::from_millis(300),
            ..config()
        });
        let dir = temp_dir("r13-timeout");
        let paths = files(&dir, &["a.mp4", "hang.mp4"]);
        h.quick_drop.take(paths.clone());
        let waiting = h.read_all(2);
        assert_eq!(waiting.without_card.len(), 1);
        assert_eq!(waiting.without_card[0].path, paths[1]);
        assert_eq!(waiting.without_card[0].reason, cards::NoCard::CannotRead);
        wait_for(bound(1000), "the read being stopped", || {
            (h.probe.stopped.load(Ordering::SeqCst) == 1).then_some(())
        });
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r13_timeout_is_ten_seconds() {
        assert_eq!(READ_TIMEOUT, Duration::from_secs(10));
        assert_eq!(Config::default().timeout, Duration::from_secs(10));
        // The pool: min(8, max(2, logical processors)).
        assert_eq!(reading_pool(1), 2);
        assert_eq!(reading_pool(4), 4);
        assert_eq!(reading_pool(24), 8);
    }

    #[test]
    fn s010_r13_hung_open_frees_its_place() {
        // Opening a file whose content is not on the disk can block for
        // ever; more such files than the pool has places.
        let release = Arc::new(AtomicBool::new(false));
        let held = Arc::clone(&release);
        let open_file: OpenFile = Arc::new(move |path: &Path| {
            let stuck = path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("stuck"));
            while stuck && !held.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        });
        let h = harness(Config {
            pool: 2,
            timeout: Duration::from_millis(300),
            open_file,
            ..config()
        });
        let dir = temp_dir("r13-hung-open");
        let paths = files(
            &dir,
            &[
                "stuck-1.mp4",
                "stuck-2.mp4",
                "stuck-3.mp4",
                "a.mp4",
                "b.png",
            ],
        );
        let started = Instant::now();
        h.quick_drop.take(paths.clone());
        let waiting = h.read_all(5);
        // Two rounds of the timeout for three stuck files, then the rest.
        assert!(started.elapsed() < bound(3000), "{:?}", started.elapsed());
        let stuck: Vec<&PathBuf> = waiting.without_card.iter().map(|file| &file.path).collect();
        assert_eq!(stuck, paths[..3].iter().collect::<Vec<_>>());
        assert!(
            waiting
                .without_card
                .iter()
                .all(|file| file.reason == cards::NoCard::CannotRead)
        );
        // The other files were read.
        assert!(!waiting.cards.is_empty());
        release.store(true, Ordering::SeqCst);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r14_unavailable_reading_reported_not_unusable() {
        let h = harness(config());
        h.probe.set_available(Some(UnavailableCode::Missing));
        let dir = temp_dir("r14-unavailable");
        let paths = files(&dir, &["a.mp4", "b.png"]);
        h.quick_drop.take(paths);
        let waiting = wait_for(bound(3000), "the reason being reported", || {
            h.waitings()
                .into_iter()
                .find(|waiting| waiting.reading_unavailable.is_some())
        });
        assert_eq!(waiting.reading_unavailable, Some("missing"));
        assert_eq!((waiting.read, waiting.total), (0, 2));
        assert!(waiting.cards.is_empty());
        // No file is called not usable.
        assert!(waiting.without_card.is_empty());
        assert_eq!(h.probe.runs.load(Ordering::SeqCst), 0);
        assert!(
            h.quick_drop
                .outcomes()
                .iter()
                .all(|(_, outcome)| outcome.is_none())
        );
        h.quick_drop.clear_waiting();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r14_reading_waits_for_engine_check() {
        let h = harness(config());
        h.probe.set_available(Some(UnavailableCode::Checking));
        let dir = temp_dir("r14-checking");
        let paths = files(&dir, &["a.mp4", "b.png"]);
        h.quick_drop.take(paths);
        std::thread::sleep(Duration::from_millis(400));
        h.probe.set_available(None);
        let waiting = h.read_all(2);
        assert_eq!(waiting.cards.len(), 13);
        // Never reported unavailable while the check ran.
        assert!(
            h.waitings()
                .iter()
                .all(|waiting| waiting.reading_unavailable.is_none())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r14_reading_starts_when_engine_becomes_ready() {
        let h = harness(config());
        h.probe.set_available(Some(UnavailableCode::Missing));
        let dir = temp_dir("r14-ready");
        let paths = files(&dir, &["a.mp4"]);
        h.quick_drop.take(paths);
        wait_for(bound(3000), "the reason being reported", || {
            h.waitings()
                .into_iter()
                .find(|waiting| waiting.reading_unavailable == Some("missing"))
        });
        let ready = Instant::now();
        h.probe.set_available(None);
        let waiting = h.read_all(1);
        // Asked again every second.
        assert!(ready.elapsed() < bound(2000), "{:?}", ready.elapsed());
        assert_eq!(waiting.reading_unavailable, None);
        assert_eq!(waiting.cards.len(), 13);
        let last = wait_for(bound(2000), "the notice refreshed", || {
            h.waitings()
                .last()
                .filter(|waiting| !waiting.reading)
                .cloned()
        });
        assert_eq!(last.reading_unavailable, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r14_program_that_stops_or_does_not_start_is_not_unusable() {
        // The engine says it is available, but its program stopped or did
        // not start (removed after the check): the files stay waiting, the
        // reason is shown in place of the cards, and no file is called not
        // usable. Reading goes on once the program runs again.
        for reason in [Reason::EngineStopped, Reason::Other] {
            let h = harness(Config {
                engine_retry: Duration::from_millis(300),
                ..config()
            });
            *h.probe.broken.lock().unwrap() = Some(reason);
            let dir = temp_dir("r14-broken");
            let paths = files(&dir, &["a.mp4", "b.png"]);
            h.quick_drop.take(paths);
            let waiting = wait_for(bound(3000), "the reason being reported", || {
                h.waitings()
                    .into_iter()
                    .find(|waiting| waiting.reading_unavailable.is_some())
            });
            assert_eq!(
                waiting.reading_unavailable,
                Some("cannot-run"),
                "{reason:?}"
            );
            assert_eq!((waiting.read, waiting.total), (0, 2));
            assert!(waiting.cards.is_empty() && waiting.without_card.is_empty());
            // Asked again, it fails again: the reason stays shown.
            let runs = h.probe.runs.load(Ordering::SeqCst);
            let until = Instant::now() + Duration::from_millis(800);
            while Instant::now() < until {
                let waiting = h.quick_drop.snapshot().waiting;
                assert_eq!(waiting.reading_unavailable, Some("cannot-run"));
                assert_eq!(waiting.read, 0);
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(h.probe.runs.load(Ordering::SeqCst) > runs, "asked again");
            assert!(
                h.quick_drop
                    .outcomes()
                    .iter()
                    .all(|(_, outcome)| outcome.is_none())
            );
            *h.probe.broken.lock().unwrap() = None;
            let waiting = h.read_all(2);
            assert_eq!(waiting.reading_unavailable, None);
            assert_eq!(waiting.cards.len(), 13);
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn s010_r12_queued_files_wait_without_spinning() {
        // A full pool with files queued behind it: the coordinator waits
        // for an answer or a timeout, not a few milliseconds.
        let h = harness(Config {
            pool: 2,
            ..config()
        });
        let dir = temp_dir("r12-no-spin");
        let paths = files(&dir, &["hang-1.mp4", "hang-2.mp4", "hang-3.mp4"]);
        h.quick_drop.take(paths);
        wait_for(bound(3000), "the pool full", || {
            (h.probe.runs.load(Ordering::SeqCst) == 2).then_some(())
        });
        // A turn a little later, so a pending notice is due and sent; the
        // next turn then has nothing to send.
        let later = Instant::now() + Duration::from_millis(200);
        h.quick_drop.tick(Vec::new(), later);
        let wait = h.quick_drop.tick(Vec::new(), later);
        assert!(wait >= Duration::from_millis(400), "{wait:?}");
        h.quick_drop.clear_waiting();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Opens files as the system would, except that a file whose name
    /// starts with `stuck` blocks until `release` is set; counts the opens.
    fn stuck_open(release: &Arc<AtomicBool>, opens: &Arc<AtomicUsize>) -> OpenFile {
        let held = Arc::clone(release);
        let opens = Arc::clone(opens);
        Arc::new(move |path: &Path| {
            opens.fetch_add(1, Ordering::SeqCst);
            let stuck = path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("stuck"));
            while stuck && !held.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        })
    }

    #[test]
    fn s010_r13_abandoned_readers_are_capped() {
        // Past the cap of readers abandoned at their timeout, no reader is
        // started: the files left count as not readable after their own
        // timeout, so reading still ends (R13).
        let release = Arc::new(AtomicBool::new(false));
        let opens = Arc::new(AtomicUsize::new(0));
        let h = harness(Config {
            pool: 2,
            timeout: Duration::from_millis(300),
            max_abandoned: 1,
            open_file: stuck_open(&release, &opens),
            ..config()
        });
        let dir = temp_dir("r13-capped");
        let paths = files(
            &dir,
            &["stuck-1.mp4", "stuck-2.mp4", "stuck-3.mp4", "a.mp4"],
        );
        let started = Instant::now();
        h.quick_drop.take(paths);
        let waiting = h.read_all(4);
        assert!(started.elapsed() < bound(3000), "{:?}", started.elapsed());
        assert_eq!(waiting.without_card.len(), 4);
        assert!(
            waiting
                .without_card
                .iter()
                .all(|file| file.reason == cards::NoCard::CannotRead)
        );
        // Two readers were started and abandoned; none after them.
        assert_eq!(opens.load(Ordering::SeqCst), 2);
        // Once the abandoned readers return, reading starts again.
        release.store(true, Ordering::SeqCst);
        h.quick_drop.clear_waiting();
        let more = files(&dir, &["b.mp4"]);
        let waiting = h.take_and_read(&more);
        assert_eq!(waiting.cards.len(), 13);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r13_held_file_starts_when_a_reader_returns() {
        let release = Arc::new(AtomicBool::new(false));
        let opens = Arc::new(AtomicUsize::new(0));
        let h = harness(Config {
            pool: 2,
            timeout: Duration::from_millis(600),
            max_abandoned: 1,
            open_file: stuck_open(&release, &opens),
            ..config()
        });
        let dir = temp_dir("r13-held");
        let paths = files(&dir, &["stuck-1.mp4", "stuck-2.mp4", "a.mp4"]);
        h.quick_drop.take(paths);
        wait_for(bound(3000), "the stuck files timed out", || {
            (h.quick_drop.snapshot().waiting.read == 2).then_some(())
        });
        // a.mp4 waits for a reader to return; one returns well within its
        // own timeout.
        release.store(true, Ordering::SeqCst);
        let waiting = h.read_all(3);
        assert_eq!(waiting.without_card.len(), 2);
        assert_eq!(waiting.cards.len(), 13);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn listing(dir: &Path) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let path = entry.unwrap().path();
                (
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    std::fs::read_to_string(&path).unwrap(),
                )
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn s010_r15_clear_while_reading_touches_no_file() {
        let h = harness(config());
        let dir = temp_dir("r15-clear");
        let paths = files(&dir, &["hang.mp4", "slow.png", "a.mp4"]);
        let before = listing(&dir);
        h.quick_drop.take(paths);
        wait_for(bound(5000), "reading to start", || {
            (h.probe.runs.load(Ordering::SeqCst) >= 2).then_some(())
        });
        h.quick_drop.clear_waiting();
        let waiting = h.quick_drop.snapshot().waiting;
        assert_eq!(
            (waiting.total, waiting.read, waiting.reading),
            (0, 0, false)
        );
        wait_for(bound(1000), "the read being stopped", || {
            (h.probe.stopped.load(Ordering::SeqCst) == 1).then_some(())
        });
        assert_eq!(listing(&dir), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r15_late_answers_after_clear_ignored() {
        let h = harness(config());
        h.probe.slow_ms.store(300, Ordering::SeqCst);
        let dir = temp_dir("r15-late");
        let first = files(&dir, &["slow-1.mp4", "slow-2.png"]);
        h.quick_drop.take(first);
        wait_for(bound(5000), "reading to start", || {
            (h.probe.runs.load(Ordering::SeqCst) >= 2).then_some(())
        });
        h.quick_drop.clear_waiting();
        let second = files(&dir, &["b.gif"]);
        h.quick_drop.take(second.clone());
        h.read_all(1);
        // The first files' answers would have come by now.
        std::thread::sleep(Duration::from_millis(500));
        let waiting = h.quick_drop.snapshot().waiting;
        assert_eq!((waiting.read, waiting.total), (1, 1));
        let paths: Vec<PathBuf> = h
            .quick_drop
            .outcomes()
            .into_iter()
            .map(|(path, _)| path)
            .collect();
        assert_eq!(paths, second);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r16_cards_wait_for_every_file() {
        let h = harness(config());
        h.probe.slow_ms.store(500, Ordering::SeqCst);
        let dir = temp_dir("r16-wait");
        let paths = files(&dir, &["a.mp4", "slow.png"]);
        h.quick_drop.take(paths);
        wait_for(bound(3000), "one file read", || {
            h.waitings().into_iter().find(|waiting| waiting.read == 1)
        });
        h.read_all(2);
        let last = wait_for(bound(2000), "the last notice", || {
            h.waitings()
                .last()
                .filter(|waiting| !waiting.reading)
                .cloned()
        });
        assert_eq!(last.cards.len(), 13);
        for waiting in h.waitings() {
            if waiting.reading {
                assert!(waiting.cards.is_empty() && waiting.without_card.is_empty());
            }
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The slowest the cards for 20 files may take (S010-N1). `bound` widens
    /// it on CI runners; that is the one place the CI widening is set.
    const N1_LIMIT_MS: u64 = 1000;

    #[test]
    fn s010_n1_cards_for_20_files_within_one_second() {
        let engine = Arc::new(FfmpegEngine::start());
        let started = Instant::now();
        if let Err(why) = engine.wait_checked(Duration::from_secs(120)) {
            eprintln!("skipped: no usable FFmpeg: {}", why.reason);
            return;
        }
        let checked = started.elapsed();
        let ffmpeg = engine.programs().unwrap().ffmpeg;
        let dir = temp_dir("n1-twenty");
        let one = ["-frames:v", "1", "-update", "1"];
        let mut paths = Vec::new();
        for number in 0..7 {
            paths.push(make(
                &ffmpeg,
                &dir.join(format!("video-{number}.mp4")),
                &[
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=size=1280x720:rate=25:duration=5",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=440:duration=5",
                    "-pix_fmt",
                    "yuv420p",
                    "-shortest",
                ],
            ));
            paths.push(make(
                &ffmpeg,
                &dir.join(format!("picture-{number}.png")),
                &[
                    &["-f", "lavfi", "-i", "testsrc=size=1920x1080:rate=1"][..],
                    &one[..],
                ]
                .concat(),
            ));
        }
        for number in 0..6 {
            paths.push(make(
                &ffmpeg,
                &dir.join(format!("moving-{number}.gif")),
                &[
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc=size=480x270:rate=10:duration=2",
                ],
            ));
        }
        assert_eq!(paths.len(), 20);

        let mut registry = Registry::new();
        registry.register(engine);
        let convert = Arc::new(FakeConvert::new());
        registry.register(convert.clone());
        // The pool the app would have on this machine (plan, T1 (c)).
        let h = harness_with(
            registry,
            Config::default(),
            Arc::new(FakeProbe::new()),
            convert,
        );
        let asked = Instant::now();
        h.quick_drop.take(paths);
        let cards = wait_for(Duration::from_secs(20), "the cards for 20 files", || {
            h.waitings().into_iter().find(|waiting| {
                !waiting.reading && waiting.total == 20 && !waiting.cards.is_empty()
            })
        });
        let took = asked.elapsed();
        eprintln!(
            "S010-N1: cards for 20 files after {took:?} (FFmpeg check took {checked:?}); {} cards",
            cards.cards.len()
        );
        assert_eq!(cards.read, 20);
        assert!(took <= bound(N1_LIMIT_MS), "{took:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_n3_ffmpeg_check_time_recorded() {
        // Recorded, not asserted: the check runs in the background and the
        // screen is ready without it (S010-N3, R14).
        let started = Instant::now();
        let engine = FfmpegEngine::start();
        let result = engine.wait_checked(Duration::from_secs(120));
        let took = started.elapsed();
        match result {
            Ok(_) => eprintln!("S010-N3: the FFmpeg check took {took:?}"),
            Err(why) => eprintln!("S010-N3: no usable FFmpeg after {took:?}: {}", why.reason),
        }
    }
}
