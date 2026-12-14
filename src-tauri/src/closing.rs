//! Closing the app while jobs are waiting or running (spec 003: R25 to R27,
//! R29, R31).
//!
//! [`CloseMachine`] decides what a close request, the interface's reports
//! and the jobs' ends do. It is plain Rust with the clock given to every
//! call, so it is tested without a window. [`Closing`] joins it to the
//! queue and to the channel the interface listens on.

use std::sync::{Arc, Mutex, Weak};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mediapp_engine::{Event, Queue, end_all_programs};
use serde::{Deserialize, Serialize};

/// How long the interface has to show the question before the close is
/// treated as keep working (S003-R26).
pub const ASK_WITHIN: Duration = Duration::from_secs(5);

/// How long quitting waits for the jobs' steps to stop and their files to
/// be removed, so that the app has quit within 3 seconds (S003-R26).
pub const QUIT_WAIT: Duration = Duration::from_secs(2);

/// How long the exit callback waits for the same (S003-R31).
pub const EXIT_WAIT: Duration = Duration::from_secs(2);

/// How often the closing thread looks at the clock.
const TICK: Duration = Duration::from_millis(250);

/// What the core tells the interface on the close channel: `{"open": n}`
/// opens the question for n jobs, `{"count": n}` updates its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CloseNotice {
    Open(usize),
    Count(usize),
}

/// The user's answer to the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Answer {
    /// Cancel the jobs and quit, or quit once the work has finished.
    Quit,
    /// Keep working: the window stays open.
    Keep,
}

/// Where the closing of the app stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// The question was sent; `shown` once the interface reports it on
    /// screen.
    Asking {
        shown: bool,
    },
    /// The question was not shown in time: the close was treated as keep
    /// working, and the next close quits without asking.
    TimedOut,
    Quitting,
}

/// What the window does with a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseAction {
    /// The window closes and the app exits (S003-R27).
    Close,
    /// The window stays: it is restored, shown and focused, and the
    /// question opens for this many jobs (S003-R25).
    Ask(usize),
    /// The window stays and is brought forward with its question.
    BringForward,
    /// The window stays while every job is cancelled; then the app exits
    /// (S003-R26).
    Quit,
    /// The window stays; nothing else happens (the app is quitting).
    Nothing,
}

/// The close state machine of plan 003.
#[derive(Debug)]
pub struct CloseMachine {
    phase: Phase,
    asked_at: Option<Instant>,
    /// The number the interface was last given.
    count: usize,
}

impl Default for CloseMachine {
    fn default() -> Self {
        CloseMachine::new()
    }
}

impl CloseMachine {
    pub fn new() -> Self {
        CloseMachine {
            phase: Phase::Idle,
            asked_at: None,
            count: 0,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The window was asked to close while `active` jobs wait or run.
    pub fn close_requested(&mut self, active: usize, now: Instant) -> CloseAction {
        self.tick(now);
        match self.phase {
            Phase::Idle if active == 0 => CloseAction::Close,
            Phase::Idle => {
                self.phase = Phase::Asking { shown: false };
                self.asked_at = Some(now);
                self.count = active;
                CloseAction::Ask(active)
            }
            Phase::Asking { .. } => CloseAction::BringForward,
            Phase::TimedOut if active == 0 => {
                self.phase = Phase::Idle;
                CloseAction::Close
            }
            Phase::TimedOut => {
                self.phase = Phase::Quitting;
                CloseAction::Quit
            }
            Phase::Quitting => CloseAction::Nothing,
        }
    }

    /// The interface reports the question on screen. Shown late, after the
    /// time ran out, it is asking again, and its number is brought up to
    /// date.
    pub fn question_shown(&mut self, now: Instant) -> Option<CloseNotice> {
        self.tick(now);
        match self.phase {
            Phase::Asking { shown: false } => {
                self.phase = Phase::Asking { shown: true };
                None
            }
            Phase::TimedOut => {
                self.phase = Phase::Asking { shown: true };
                Some(CloseNotice::Count(self.count))
            }
            _ => None,
        }
    }

    /// A question not shown within [`ASK_WITHIN`] counts as keep working
    /// (S003-R26).
    pub fn tick(&mut self, now: Instant) {
        if self.phase == (Phase::Asking { shown: false })
            && let Some(asked_at) = self.asked_at
            && now.saturating_duration_since(asked_at) >= ASK_WITHIN
        {
            self.phase = Phase::TimedOut;
        }
    }

    /// The number of jobs waiting or running changed. While asking, the
    /// question follows it; at zero it says the work has finished (S003-R25).
    pub fn count_changed(&mut self, active: usize, now: Instant) -> Option<CloseNotice> {
        self.tick(now);
        let changed = active != self.count;
        self.count = active;
        match self.phase {
            Phase::Asking { .. } if changed => Some(CloseNotice::Count(active)),
            Phase::TimedOut if active == 0 => {
                self.phase = Phase::Idle;
                None
            }
            _ => None,
        }
    }

    /// The user answered the question.
    pub fn answer(&mut self, answer: Answer, now: Instant) -> CloseAction {
        self.tick(now);
        match (self.phase, answer) {
            (Phase::Quitting, _) => CloseAction::Nothing,
            (_, Answer::Quit) => {
                self.phase = Phase::Quitting;
                CloseAction::Quit
            }
            (Phase::Asking { .. } | Phase::TimedOut, Answer::Keep) => {
                self.phase = Phase::Idle;
                CloseAction::Nothing
            }
            (Phase::Idle, Answer::Keep) => CloseAction::Nothing,
        }
    }
}

type Notify = Box<dyn Fn(CloseNotice) + Send + Sync>;

/// The close machine joined to the app's queue and to the interface.
pub struct Closing {
    queue: Arc<Queue>,
    machine: Mutex<CloseMachine>,
    notify: Mutex<Option<Notify>>,
}

impl Closing {
    pub fn new(queue: Arc<Queue>) -> Arc<Closing> {
        Arc::new(Closing {
            queue,
            machine: Mutex::new(CloseMachine::new()),
            notify: Mutex::new(None),
        })
    }

    pub fn queue(&self) -> &Arc<Queue> {
        &self.queue
    }

    pub fn phase(&self) -> Phase {
        self.machine().phase()
    }

    /// Sets where notices go: the interface's channel (`close_watch`).
    pub fn watch(&self, notify: impl Fn(CloseNotice) + Send + Sync + 'static) {
        *self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Box::new(notify));
    }

    /// Decides a close request. For a question, `bring_forward` restores,
    /// shows and focuses the window before the question is sent; it also
    /// runs when a question is already open.
    pub fn close_requested(&self, now: Instant, bring_forward: impl FnOnce()) -> CloseAction {
        // Read under the machine's lock, so a count read earlier can never
        // replace a newer one.
        let mut machine = self.machine();
        let active = self.queue.active();
        let action = machine.close_requested(active, now);
        drop(machine);
        match action {
            CloseAction::Ask(count) => {
                bring_forward();
                self.send(CloseNotice::Open(count));
            }
            CloseAction::BringForward => bring_forward(),
            CloseAction::Close | CloseAction::Quit | CloseAction::Nothing => {}
        }
        action
    }

    pub fn question_shown(&self, now: Instant) {
        let notice = self.machine().question_shown(now);
        if let Some(notice) = notice {
            self.send(notice);
        }
    }

    pub fn answer(&self, answer: Answer, now: Instant) -> CloseAction {
        self.machine().answer(answer, now)
    }

    pub fn tick(&self, now: Instant) {
        self.machine().tick(now);
    }

    /// Reads the number of active jobs and tells the machine.
    pub fn count_changed(&self, now: Instant) {
        let mut machine = self.machine();
        let active = self.queue.active();
        let notice = machine.count_changed(active, now);
        drop(machine);
        if let Some(notice) = notice {
            self.send(notice);
        }
    }

    /// Starts the thread that follows the jobs as they end and the clock.
    /// It stops once the app's closing state is gone.
    pub fn follow(self: &Arc<Self>) -> JoinHandle<()> {
        let events = self.queue.watch();
        let closing: Weak<Closing> = Arc::downgrade(self);
        thread::Builder::new()
            .name("mediapp-closing".into())
            .spawn(move || {
                loop {
                    let event = events.recv_timeout(TICK);
                    let Some(closing) = closing.upgrade() else {
                        return;
                    };
                    match event {
                        Ok(Event::State { .. }) => closing.count_changed(Instant::now()),
                        Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            closing.tick(Instant::now());
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            })
            .expect("the closing thread starts")
    }

    /// Cancels every job, ends every engine program at once, and waits at
    /// most `wait` for the steps inside the app to stop and the jobs' files
    /// to be removed. Returns how many jobs were still active then.
    pub fn shut_down(&self, wait: Duration) -> usize {
        let deadline = Instant::now() + wait;
        // Cancelled first, so that the programs' steps end as cancelled
        // rather than as programs that stopped.
        self.queue.cancel_all();
        end_all_programs();
        loop {
            let active = self.queue.active();
            if active == 0 || Instant::now() >= deadline {
                return active;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// The exit callback's work, for every exit, the end of the session
    /// included: nothing is asked (S003-R29, R31).
    pub fn on_exit(&self) -> usize {
        let left = self.shut_down(EXIT_WAIT);
        if left > 0 {
            eprintln!("{left} jobs had not ended when the app exited.");
        }
        left
    }

    fn machine(&self) -> std::sync::MutexGuard<'_, CloseMachine> {
        self.machine
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn send(&self, notice: CloseNotice) {
        if let Some(notify) = self
            .notify
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            notify(notice);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use mediapp_engine::test_steps::TestEngine;
    use mediapp_engine::{Config, JobId, JobState, Limits, Registry, Value};
    use serde_json::json;

    /// A spec time bound, widened on CI runners, as the engine's tests do.
    fn bound(ms: u64) -> Duration {
        let factor = if std::env::var_os("CI").is_some() {
            3
        } else {
            1
        };
        Duration::from_millis(ms * factor)
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mediapp-closing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder is created");
        dir
    }

    /// A queue with the test engine, joined to a closing state whose
    /// notices are kept.
    fn start() -> (Arc<Closing>, Arc<Mutex<Vec<CloseNotice>>>) {
        let mut registry = Registry::new();
        registry.register(Arc::new(TestEngine::new()));
        let queue = Queue::start(
            registry,
            Config {
                limits: Limits {
                    processor: 8,
                    graphics: 1,
                    network: 4,
                },
                ..Config::default()
            },
        );
        let closing = Closing::new(Arc::new(queue));
        let notices = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&notices);
        closing.watch(move |notice| kept.lock().unwrap().push(notice));
        (closing, notices)
    }

    /// Adds a job of one `test.hang` step: `honour` runs until cancelled;
    /// `ignore` ignores the cancel for `ms`. Its file is reserved first.
    fn hang(closing: &Closing, mode: &str, ms: u64, path: Option<&Path>) -> JobId {
        let mut settings = json!({ "mode": { "value": mode }, "ms": { "value": ms } });
        if let Some(path) = path {
            settings["path"] = json!({ "value": path.to_string_lossy() });
        }
        let workflow = json!({
            "format": "mediapp-workflow",
            "version": 1,
            "readableBy": "0.1.0",
            "name": "Hang",
            "inputs": [],
            "steps": [{ "id": "h", "capability": "test.hang", "inputs": {}, "settings": settings }],
            "results": [],
        });
        let submitted = closing
            .queue()
            .submit(&workflow.to_string(), BTreeMap::<String, Value>::new())
            .unwrap_or_else(|error| panic!("{error}"));
        submitted.jobs[0]
    }

    fn running(closing: &Closing, job: JobId) {
        let start = Instant::now();
        while closing.queue().job(job).expect("the job").state == JobState::Waiting {
            assert!(start.elapsed() < bound(2000), "{job} has not started");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn appears(path: &Path) {
        let start = Instant::now();
        while !path.exists() {
            assert!(
                start.elapsed() < bound(2000),
                "{} never appeared",
                path.display()
            );
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn sent(notices: &Mutex<Vec<CloseNotice>>) -> Vec<CloseNotice> {
        notices.lock().unwrap().clone()
    }

    #[test]
    fn s003_r25_close_with_jobs_asks() {
        // The machine: a close with jobs asks, giving their number; the
        // number follows the jobs as they end, down to zero.
        let now = Instant::now();
        let mut machine = CloseMachine::new();
        assert_eq!(machine.close_requested(2, now), CloseAction::Ask(2));
        assert_eq!(machine.phase(), Phase::Asking { shown: false });
        assert_eq!(machine.count_changed(2, now), None);
        assert_eq!(machine.count_changed(1, now), Some(CloseNotice::Count(1)));
        machine.question_shown(now);
        assert_eq!(machine.count_changed(0, now), Some(CloseNotice::Count(0)));
        // At zero the answers are quit and keep working.
        assert_eq!(machine.answer(Answer::Keep, now), CloseAction::Nothing);
        assert_eq!(machine.phase(), Phase::Idle);
        assert_eq!(machine.close_requested(0, now), CloseAction::Close);

        // With the queue: the window is brought forward before the
        // question opens, and the number follows the jobs.
        let (closing, notices) = start();
        let first = hang(&closing, "honour", 0, None);
        let second = hang(&closing, "honour", 0, None);
        running(&closing, first);
        running(&closing, second);
        let follower = closing.follow();
        let mut order = Vec::new();
        let action = closing.close_requested(Instant::now(), || {
            order.push(format!("forward after {} notices", sent(&notices).len()));
        });
        assert_eq!(action, CloseAction::Ask(2));
        assert_eq!(order, ["forward after 0 notices"]);
        assert_eq!(sent(&notices), [CloseNotice::Open(2)]);
        closing.question_shown(Instant::now());

        assert!(closing.queue().cancel(first));
        let start = Instant::now();
        while !sent(&notices).contains(&CloseNotice::Count(1)) {
            assert!(start.elapsed() < bound(1000), "{:?}", sent(&notices));
            thread::sleep(Duration::from_millis(5));
        }
        assert!(closing.queue().cancel(second));
        while !sent(&notices).contains(&CloseNotice::Count(0)) {
            assert!(start.elapsed() < bound(2000), "{:?}", sent(&notices));
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            sent(&notices),
            [
                CloseNotice::Open(2),
                CloseNotice::Count(1),
                CloseNotice::Count(0)
            ]
        );
        drop(closing);
        follower.join().unwrap();
    }

    #[test]
    fn s003_r25_close_while_shown_only_refocuses() {
        let now = Instant::now();
        let mut machine = CloseMachine::new();
        assert_eq!(machine.close_requested(3, now), CloseAction::Ask(3));
        assert_eq!(machine.question_shown(now), None);
        assert_eq!(machine.phase(), Phase::Asking { shown: true });
        // Long after, a second close only brings the question forward.
        let later = now + ASK_WITHIN * 3;
        assert_eq!(machine.close_requested(3, later), CloseAction::BringForward);
        assert_eq!(machine.phase(), Phase::Asking { shown: true });

        // With the queue: no second question is sent, the jobs carry on.
        let (closing, notices) = start();
        let job = hang(&closing, "honour", 0, None);
        running(&closing, job);
        let mut forward = 0;
        assert_eq!(
            closing.close_requested(Instant::now(), || forward += 1),
            CloseAction::Ask(1)
        );
        closing.question_shown(Instant::now());
        assert_eq!(
            closing.close_requested(Instant::now(), || forward += 1),
            CloseAction::BringForward
        );
        assert_eq!(forward, 2);
        assert_eq!(sent(&notices), [CloseNotice::Open(1)]);
        assert_eq!(closing.queue().job(job).unwrap().state, JobState::Running);
        closing.queue().cancel_all();
    }

    #[test]
    fn s003_r26_quit_ends_within_3s() {
        let dir = temp_dir("quit");
        let (closing, notices) = start();
        // One step stops when asked and has a file; the other ignores the
        // cancel for far longer than the app may take to quit.
        let kept = dir.join("honour.part");
        let late = dir.join("ignore.part");
        let honour = hang(&closing, "honour", 0, Some(&kept));
        let ignore = hang(&closing, "ignore", 10_000, Some(&late));
        running(&closing, honour);
        running(&closing, ignore);
        appears(&kept);

        assert_eq!(
            closing.close_requested(Instant::now(), || {}),
            CloseAction::Ask(2)
        );
        closing.question_shown(Instant::now());
        let asked = Instant::now();
        assert_eq!(closing.answer(Answer::Quit, asked), CloseAction::Quit);
        assert_eq!(closing.phase(), Phase::Quitting);
        let left = closing.shut_down(QUIT_WAIT);
        let took = asked.elapsed();

        assert_eq!(left, 0);
        assert!(took < bound(3000), "quitting took {took:?}");
        for job in [honour, ignore] {
            assert_eq!(closing.queue().job(job).unwrap().state, JobState::Cancelled);
        }
        assert!(!kept.exists(), "the job's file is left");
        // Nothing resumes: another close while quitting does nothing.
        assert_eq!(
            closing.close_requested(Instant::now(), || {}),
            CloseAction::Nothing
        );
        assert_eq!(sent(&notices), [CloseNotice::Open(2)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn s003_r26_no_answer_in_5s_keeps_working() {
        let now = Instant::now();
        let mut machine = CloseMachine::new();
        assert_eq!(machine.close_requested(1, now), CloseAction::Ask(1));
        machine.tick(now + ASK_WITHIN - Duration::from_millis(1));
        assert_eq!(machine.phase(), Phase::Asking { shown: false });
        // Not shown in 5 s: keep working, and the next close quits.
        machine.tick(now + ASK_WITHIN);
        assert_eq!(machine.phase(), Phase::TimedOut);
        assert_eq!(
            machine.close_requested(1, now + ASK_WITHIN * 2),
            CloseAction::Quit
        );

        // A close after the time ran out quits even if no tick came first.
        let mut machine = CloseMachine::new();
        assert_eq!(machine.close_requested(1, now), CloseAction::Ask(1));
        assert_eq!(
            machine.close_requested(1, now + Duration::from_secs(1)),
            CloseAction::BringForward
        );
        assert_eq!(
            machine.close_requested(1, now + ASK_WITHIN),
            CloseAction::Quit
        );

        // When the jobs end meanwhile, the next close asks nothing.
        let mut machine = CloseMachine::new();
        machine.close_requested(1, now);
        machine.tick(now + ASK_WITHIN);
        assert_eq!(machine.count_changed(0, now + ASK_WITHIN), None);
        assert_eq!(machine.phase(), Phase::Idle);
        assert_eq!(
            machine.close_requested(0, now + ASK_WITHIN),
            CloseAction::Close
        );

        // With the queue, through the closing thread's clock: the job keeps
        // running and no notice but the first is sent.
        let (closing, notices) = start();
        let job = hang(&closing, "honour", 0, None);
        running(&closing, job);
        let asked = Instant::now();
        assert_eq!(closing.close_requested(asked, || {}), CloseAction::Ask(1));
        closing.tick(asked + ASK_WITHIN);
        assert_eq!(closing.phase(), Phase::TimedOut);
        assert_eq!(closing.queue().job(job).unwrap().state, JobState::Running);
        assert_eq!(sent(&notices), [CloseNotice::Open(1)]);
        closing.queue().cancel_all();
    }

    #[test]
    fn s003_r26_late_shown_returns_to_asking() {
        let now = Instant::now();
        let mut machine = CloseMachine::new();
        machine.close_requested(2, now);
        machine.tick(now + ASK_WITHIN);
        assert_eq!(machine.phase(), Phase::TimedOut);
        // A job ended meanwhile: the late question is given the number now.
        assert_eq!(machine.count_changed(1, now + ASK_WITHIN), None);
        assert_eq!(
            machine.question_shown(now + ASK_WITHIN * 2),
            Some(CloseNotice::Count(1))
        );
        assert_eq!(machine.phase(), Phase::Asking { shown: true });
        // Asking again: a close brings it forward instead of quitting.
        assert_eq!(
            machine.close_requested(1, now + ASK_WITHIN * 2),
            CloseAction::BringForward
        );
        assert_eq!(machine.answer(Answer::Keep, now), CloseAction::Nothing);
        assert_eq!(machine.phase(), Phase::Idle);
    }

    #[test]
    fn s003_r27_close_without_jobs() {
        let mut machine = CloseMachine::new();
        assert_eq!(
            machine.close_requested(0, Instant::now()),
            CloseAction::Close
        );
        assert_eq!(machine.phase(), Phase::Idle);

        // With the queue: ended jobs do not count, and nothing is sent.
        let (closing, notices) = start();
        let job = hang(&closing, "honour", 0, None);
        running(&closing, job);
        closing.queue().cancel(job);
        let start = Instant::now();
        while closing.queue().active() > 0 {
            assert!(start.elapsed() < bound(1000));
            thread::sleep(Duration::from_millis(5));
        }
        let mut forward = 0;
        assert_eq!(
            closing.close_requested(Instant::now(), || forward += 1),
            CloseAction::Close
        );
        assert_eq!(forward, 0);
        assert_eq!(sent(&notices), []);
    }

    #[test]
    fn s003_r31_exit_cleans_up_without_asking() {
        let dir = temp_dir("exit");
        let (closing, notices) = start();
        let second_file = dir.join("second.part");
        let running_file = dir.join("running.part");
        let job = hang(&closing, "honour", 0, Some(&running_file));
        running(&closing, job);
        appears(&running_file);
        let other = hang(&closing, "honour", 0, Some(&second_file));

        let start = Instant::now();
        assert_eq!(closing.on_exit(), 0);
        assert!(start.elapsed() < bound(2000), "{:?}", start.elapsed());
        // Nothing was asked, every job is cancelled, no file is left.
        assert_eq!(sent(&notices), []);
        assert_eq!(closing.phase(), Phase::Idle);
        for id in [job, other] {
            assert_eq!(closing.queue().job(id).unwrap().state, JobState::Cancelled);
        }
        assert!(!running_file.exists());
        assert!(!second_file.exists());
        // A normal exit, with nothing left, passes at once.
        let again = Instant::now();
        assert_eq!(closing.on_exit(), 0);
        assert!(again.elapsed() < bound(100));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
