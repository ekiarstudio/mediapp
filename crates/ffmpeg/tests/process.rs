//! FFmpeg as a program of the app: below normal priority, ending with the
//! app (spec 005: R9). In a test program of its own, because ending every
//! engine program would stop the other tests' conversions; the tests here
//! take turns.

mod common;

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::{JobId, Queue, end_all_programs};

/// One test at a time: each looks at every FFmpeg this program started.
static TURN: Mutex<()> = Mutex::new(());

/// Starts a long conversion and waits until FFmpeg is writing its output.
fn converting(queue: &Queue, long: &Path) -> JobId {
    let job = submit(queue, &convert_to("webm"), long);
    let part = long.with_file_name("long.webm.part");
    let start = Instant::now();
    while std::fs::metadata(&part).map_or(0, |metadata| metadata.len()) == 0 {
        assert!(start.elapsed() < bound(20_000), "FFmpeg never wrote");
        std::thread::sleep(Duration::from_millis(10));
    }
    job
}

#[test]
fn s005_r9_runs_below_normal_priority() {
    if !cfg!(windows) {
        eprintln!("skipped: the priority of FFmpeg is read on Windows only (S005-N2)");
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r9-priority");
    let long = long_clip(&programs(&engine), &dir.join("long.mkv"), 60);
    let queue = queue(engine);
    let job = converting(&queue, &long);
    check_priority();
    assert!(queue.cancel(job));
    ended(&queue, job, bound(2000));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(windows)]
fn check_priority() {
    use common::processes::{BELOW_NORMAL_PRIORITY_CLASS, children_named, priority_class};
    let running = children_named("ffmpeg.exe");
    assert_eq!(running.len(), 1, "{running:?}");
    assert_eq!(
        priority_class(running[0]),
        Some(BELOW_NORMAL_PRIORITY_CLASS)
    );
}

#[cfg(not(windows))]
fn check_priority() {}

#[test]
fn s005_r9_ffmpeg_ends_with_app() {
    let _turn = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r9-ending");
    let long = long_clip(&programs(&engine), &dir.join("long.mkv"), 60);
    let queue = queue(engine);
    let job = converting(&queue, &long);
    // As when the app ends for any reason: on Windows every engine program
    // is in the app's job object, which ends FFmpeg at once (S003-R29).
    end_all_programs();
    still_running_none();
    // Elsewhere, the app's closing cancels the jobs, whose steps end FFmpeg
    // by force (S003-R26).
    queue.cancel_all();
    let record = ended(&queue, job, bound(2000));
    assert!(!record.state.is_active());
    holds_only(&dir, &["long.mkv"], bound(2000));
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(windows)]
fn still_running_none() {
    let start = Instant::now();
    while !common::processes::children_named("ffmpeg.exe").is_empty() {
        assert!(start.elapsed() < bound(1000), "FFmpeg is still running");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[cfg(not(windows))]
fn still_running_none() {}
