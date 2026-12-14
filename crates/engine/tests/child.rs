//! Engine programs that run as separate processes: priority, stopping,
//! crashes and ending with the app (spec 003: R12, R18, R22, R29).
//!
//! The steps here run `mediapp-test-step`, which speaks the engine's line
//! protocol as an engine program written for the app would.

mod common;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::test_steps::{ChildEngine, process_alive};
use mediapp_engine::{Config, JobState, Limits, Queue, Reason, Registry, Value};

/// The test program, built by Cargo for these tests.
const PROGRAM: &str = env!("CARGO_BIN_EXE_mediapp-test-step");

/// A queue whose `test.child` steps run the test program.
fn start_child(limits: Limits) -> Queue {
    let mut registry = Registry::new();
    registry.register(Arc::new(ChildEngine::new(PROGRAM)));
    Queue::start(
        registry,
        Config {
            limits,
            ..Config::default()
        },
    )
}

/// A step that runs the test program in a mode.
fn child_step(mode: &str) -> Step {
    step("c", "test.child").set("mode", mode)
}

/// The id of a process the test program started, from the file it writes
/// for its mode.
fn pid_in(dir: &Path, mode: &str, within: Duration) -> u32 {
    let path = dir.join(format!("{mode}.pid"));
    let start = Instant::now();
    loop {
        if let Ok(text) = std::fs::read_to_string(&path)
            && let Ok(pid) = text.trim().parse()
        {
            return pid;
        }
        assert!(
            start.elapsed() < within,
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until a process has ended.
fn gone(pid: u32, within: Duration) {
    let start = Instant::now();
    while process_alive(pid) {
        assert!(start.elapsed() < within, "process {pid} is still running");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn s003_r12_child_runs_below_normal_priority() {
    if !cfg!(any(windows, target_os = "linux", target_os = "macos")) {
        eprintln!("skipped: this system gives no way to lower a program's priority");
        return;
    }
    let queue = start_child(ROOMY);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![child_step("priority")],
            vec![result("priority", "c", "text")],
        ),
        none(),
    );
    let record = ended(&queue, job, bound(5000));
    assert_eq!(record.state, JobState::Done, "{:?}", record.failure);
    let Some(Value::Text(priority)) = record.results.get("priority") else {
        panic!("no priority: {:?}", record.results);
    };
    if cfg!(windows) {
        assert_eq!(priority, "below-normal");
    } else {
        // A nice value of 10 or more; a parent already lower than 10 stays
        // where it is, which is lower still.
        let nice: i32 = priority.parse().expect("a nice value");
        assert!(nice >= 10, "nice {nice}");
    }
}

#[test]
fn s003_r18_cancel_within_one_second() {
    // The child part (the in-app part is in ending.rs): one program stops
    // when its input closes; the other ignores that and is ended by force.
    let dir = temp_dir("child-cancel");
    let part = dir.join("hang.part");
    let queue = start_child(ROOMY);
    let mut watch = Watch::new(&queue);
    let polite = submit_one(
        &queue,
        &one_step(
            child_step("hang")
                .set("path", text(&part))
                .set("pids", text(&dir)),
        ),
        none(),
    );
    let stubborn = submit_one(
        &queue,
        &one_step(
            child_step("ignore")
                .set("ms", 30000)
                .set("pids", text(&dir)),
        ),
        none(),
    );
    // The file was reserved over the protocol before the program wrote it.
    let hang = pid_in(&dir, "hang", bound(5000));
    let ignore = pid_in(&dir, "ignore", bound(5000));
    let start = Instant::now();
    while std::fs::read_to_string(&part).unwrap_or_default() != "unfinished" {
        assert!(start.elapsed() < bound(5000), "the program never wrote");
        std::thread::sleep(Duration::from_millis(5));
    }
    running(&queue, stubborn, bound(1000));

    for (job, pid) in [(polite, hang), (stubborn, ignore)] {
        let asked = Instant::now();
        assert!(queue.cancel(job));
        let (state, at) = watch.ended(job, bound(2000));
        assert_eq!(state, JobState::Cancelled);
        assert!(at - asked < bound(1000), "{:?}", at - asked);
        // The program has ended: its step returned before the queue would
        // have reported the job without it, so a stubborn program was
        // ended by force 300 ms after its input closed.
        let returned = queue.job(job).unwrap().steps[0]
            .ended_at
            .expect("the step has returned");
        assert!(returned - asked < bound(800), "{:?}", returned - asked);
        gone(pid, bound(500));
    }
    // Every file the job created, finished or not, is gone.
    assert!(!part.exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r22_crashed_child_is_step_failure() {
    let queue = start_child(ROOMY);
    // A program that crashes, and one whose output ends before a result.
    let crash = submit_one(&queue, &one_step(child_step("crash")), none());
    let silent = submit_one(&queue, &one_step(child_step("silent")), none());
    // A program that reports its own failure gives its own reason.
    let fail = submit_one(&queue, &one_step(child_step("fail")), none());
    let fine = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![child_step("wait").set("ms", 200).set("text", "fine")],
            vec![result("text", "c", "text")],
        ),
        none(),
    );

    for job in [crash, silent] {
        let record = ended(&queue, job, bound(5000));
        assert_eq!(record.state, JobState::Failed);
        let failure = record.failure.unwrap();
        assert_eq!(failure.reason, Reason::EngineStopped, "{}", failure.text);
        assert_eq!(failure.step, "c");
    }
    let failure = ended(&queue, fail, bound(5000)).failure.unwrap();
    assert_eq!(failure.reason, Reason::CannotRead, "{}", failure.text);
    assert!(failure.text.contains("failed as told"), "{}", failure.text);

    // The app keeps running.
    let fine = ended(&queue, fine, bound(5000));
    assert_eq!(fine.state, JobState::Done, "{:?}", fine.failure);
    assert_eq!(fine.results["text"], Value::Text("fine".into()));
    let after = submit_one(&queue, &one_step(child_step("wait")), none());
    assert_eq!(ended(&queue, after, bound(5000)).state, JobState::Done);
}

#[test]
fn s003_r29_children_end_with_app() {
    // The test program plays the app: it runs a step through the engine
    // whose program starts a grandchild, and is then ended by force, as in
    // a crash.
    let dir = temp_dir("child-app");
    let mut app = Command::new(PROGRAM)
        .args(["app", "--pids"])
        .arg(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("the test program starts");
    let child = pid_in(&dir, "tree", bound(5000));
    let grandchild = pid_in(&dir, "ignore", bound(5000));
    assert!(process_alive(child) && process_alive(grandchild));

    app.kill().expect("the app is ended");
    app.wait().expect("the app has ended");

    // Windows ends the whole tree through the job object; Linux ends the
    // child through its death signal; macOS through its closed input. On
    // Linux and macOS a grandchild that ignores its input is the engine
    // program's own concern (spec N2), and this one ends by itself.
    gone(child, bound(2000));
    if cfg!(windows) {
        gone(grandchild, bound(2000));
    }
    let _ = std::fs::remove_dir_all(dir);
}

// The raw mode (spec 005), for programs that do not speak the line
// protocol, such as FFmpeg.

/// A `test.child-raw` step that runs the test program in a mode, with its
/// result.
fn raw_step(mode: &str) -> Step {
    step("c", "test.child-raw").set("mode", mode)
}

/// What a `test.child-raw` step reported: the lines, the exit status and
/// the end of the error output.
fn raw_result(record: &mediapp_engine::JobRecord) -> serde_json::Value {
    assert_eq!(record.state, JobState::Done, "{:?}", record.failure);
    let Some(Value::Text(text)) = record.results.get("text") else {
        panic!("no result: {:?}", record.results);
    };
    serde_json::from_str(text).expect("the result is JSON")
}

fn raw_workflow(step: Step) -> String {
    workflow(vec![], vec![step], vec![result("text", "c", "text")])
}

#[test]
fn s005_r6_raw_mode_hands_over_every_line() {
    let queue = start_child(ROOMY);
    let job = submit_one(
        &queue,
        &raw_workflow(raw_step("wait").set("ms", 100).set("text", "done")),
        none(),
    );
    let raw = raw_result(&ended(&queue, job, bound(5000)));
    let lines = raw["lines"].as_array().expect("lines");
    // Every line, as written, the last being the program's own result line,
    // which the raw mode does not read as a result.
    assert!(lines.len() >= 2, "{raw}");
    assert!(
        lines[0].as_str().unwrap().starts_with("{\"progress\":"),
        "{raw}"
    );
    assert_eq!(
        lines.last().unwrap().as_str().unwrap(),
        r#"{"result":{"text":{"text":"done"}}}"#
    );
    assert_eq!(raw["status"], 0);
}

#[test]
fn s005_r8_raw_mode_gives_status_and_error_tail() {
    let queue = start_child(ROOMY);
    // A failure status is not a step failure in raw mode: the engine
    // decides what it means, with the program's own messages.
    let job = submit_one(&queue, &raw_workflow(raw_step("crash")), none());
    let raw = raw_result(&ended(&queue, job, bound(5000)));
    assert_eq!(raw["status"], 101, "{raw}");
    assert_eq!(raw["errors"], "mediapp-test-step crashed as told");
    assert_eq!(raw["lines"][0], r#"{"progress":10}"#);
}

#[test]
fn s005_r7_raw_mode_cancel_within_one_second() {
    // A program that ignores its closed input, as FFmpeg run with -nostdin
    // does, is ended by force 300 ms after the cancel.
    let dir = temp_dir("child-raw-cancel");
    let queue = start_child(ROOMY);
    let mut watch = Watch::new(&queue);
    let job = submit_one(
        &queue,
        &raw_workflow(raw_step("ignore").set("ms", 30000).set("pids", text(&dir))),
        none(),
    );
    let pid = pid_in(&dir, "ignore", bound(5000));
    running(&queue, job, bound(1000));
    let asked = Instant::now();
    assert!(queue.cancel(job));
    let (state, at) = watch.ended(job, bound(2000));
    assert_eq!(state, JobState::Cancelled);
    assert!(at - asked < bound(1000), "{:?}", at - asked);
    let returned = queue.job(job).unwrap().steps[0]
        .ended_at
        .expect("the step has returned");
    assert!(returned - asked < bound(800), "{:?}", returned - asked);
    gone(pid, bound(500));
    let _ = std::fs::remove_dir_all(dir);
}
