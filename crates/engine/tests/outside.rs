//! An engine run by the app outside the queue, for reading that writes
//! nothing (S003-R28 as amended for spec 010: S010-R11, R12).
//!
//! The context refuses every file a step would create, and its stop ends
//! the step's program as a cancel does (S003-R18).

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::test_steps::{ChildEngine, process_alive};
use mediapp_engine::workflow::{Literal, Number};
use mediapp_engine::{Engine, OutputRequest, StepContext, StepRun, Value};

/// The test program, built by Cargo for these tests.
const PROGRAM: &str = env!("CARGO_BIN_EXE_mediapp-test-step");

#[test]
fn s010_r11_reading_context_reserves_nothing() {
    let dir = temp_dir("outside-reserves-nothing");
    let source = dir.join("clip.mp4");
    std::fs::write(&source, "source").unwrap();
    let (cx, _stop) = StepContext::outside_queue();

    // A plain reservation is refused, and nothing is created.
    let wanted = dir.join("new.part");
    assert!(cx.reserve(&wanted).is_err());
    assert!(!wanted.exists());
    // So are a named output and a scratch file.
    assert!(cx.output(&OutputRequest::new("mkv")).is_err());
    assert!(cx.scratch(&OutputRequest::new("mkv")).is_err());

    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["clip.mp4"]);
    assert_eq!(std::fs::read_to_string(&source).unwrap(), "source");
    // Not cancelled until asked.
    assert!(!cx.cancelled());
    let _ = std::fs::remove_dir_all(dir);
}

/// A step that runs the test program in a mode, through the engine as the
/// app runs it outside the queue.
fn child_step(mode: &str, pids: &std::path::Path) -> StepRun {
    StepRun {
        step: "read".into(),
        capability: "test.child".into(),
        inputs: BTreeMap::<String, Value>::new(),
        settings: BTreeMap::from([
            ("mode".to_owned(), Literal::Text(mode.into())),
            (
                "ms".to_owned(),
                Literal::Number(Number::from_f64(60_000.0).unwrap()),
            ),
            (
                "pids".to_owned(),
                Literal::Text(pids.to_string_lossy().into_owned()),
            ),
        ]),
        source: None,
        destination: None,
        is_final: false,
    }
}

#[test]
fn s010_r12_stop_ends_reading_programs_within_one_second() {
    let dir = temp_dir("outside-stop");
    let engine = ChildEngine::new(PROGRAM);
    let (cx, stop) = StepContext::outside_queue();
    let step = child_step("hang", &dir);
    let (sender, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let answer = engine.run(&step, &cx);
        let _ = sender.send(answer);
    });

    // The program runs: it wrote its process id.
    let pid_file: PathBuf = dir.join("hang.pid");
    let start = Instant::now();
    let pid: u32 = loop {
        if let Ok(text) = std::fs::read_to_string(&pid_file)
            && let Ok(pid) = text.trim().parse()
        {
            break pid;
        }
        assert!(start.elapsed() < bound(10_000), "the program never started");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(process_alive(pid));

    let stopped = Instant::now();
    stop.stop();
    let answer = ended
        .recv_timeout(bound(1000))
        .expect("the step returns within one second of the stop");
    assert!(answer.is_err(), "a stopped step gives no answer");
    while process_alive(pid) {
        assert!(
            stopped.elapsed() < bound(1000),
            "the program still runs one second after the stop"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = std::fs::remove_dir_all(dir);
}
