//! The measured targets of spec 003 (N1), with 1,000 jobs waiting and the
//! limits of this computer full. They use the scheduler's own timestamps and
//! are an approximation; the values that count are measured on the
//! reference machine before each public release.

mod common;

use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::{Event, JobId, JobRecord, JobState, Limits, ProgressReport, Queue, Value};

const FILES: usize = 1000;

/// The jobs in a state, oldest first.
fn in_state(queue: &Queue, state: JobState) -> Vec<JobId> {
    queue
        .jobs()
        .into_iter()
        .filter(|job| job.state == state)
        .map(|job| job.id)
        .collect()
}

/// Waits until this many jobs are running.
fn running_count(queue: &Queue, count: usize, within: Duration) {
    let start = Instant::now();
    while in_state(queue, JobState::Running).len() != count {
        assert!(
            start.elapsed() < within,
            "{count} jobs are not running after {within:?}"
        );
        thread::sleep(Duration::from_millis(2));
    }
}

/// How long a call to the queue took to answer.
fn timed<T>(call: impl FnOnce() -> T) -> (T, Duration) {
    let start = Instant::now();
    let answer = call();
    (answer, start.elapsed())
}

/// The time from the later of "step ready" and "slot free" to the hand-off
/// to the engine, for every step that was handed off. With the limit full,
/// a slot is free once the step before it in that slot has ended.
fn hand_offs(jobs: &[JobRecord]) -> Vec<Duration> {
    let mut ends: Vec<Instant> = jobs
        .iter()
        .flat_map(|job| job.steps.iter().filter_map(|step| step.ended_at))
        .collect();
    ends.sort();
    jobs.iter()
        .flat_map(|job| job.steps.iter())
        .filter_map(|step| {
            let handed = step.handed_off_at?;
            let ready = step.ready_at.expect("a handed-off step was ready");
            let freed = ends.iter().rev().find(|end| **end <= handed).copied();
            let later = freed.map_or(ready, |freed| freed.max(ready));
            Some(handed - later)
        })
        .collect()
}

#[test]
fn s003_n1_targets() {
    let dir = temp_dir("targets");
    let inputs: Vec<PathBuf> = (0..FILES)
        .map(|index| {
            let path = dir.join(format!("{index:04}.png"));
            std::fs::write(&path, b"x").unwrap();
            path
        })
        .collect();
    let limits = Limits::for_this_computer();
    let (queue, _) = start(limits);
    let mut watch = Watch::new(&queue);
    // One job per file; each copies its file, then works until cancelled.
    let text = workflow(
        vec![file_input("source", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "source")
                .set("folder", text(&dir))
                .set("ms", 600_000),
        ],
        vec![result("copy", "copy", "file")],
    );

    // Submitting 1,000 files answers within 100 ms.
    let (submitted, submit_took) =
        timed(|| queue.submit(&text, given([("source", Value::Files(inputs.clone()))])));
    let submitted = submitted.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(submitted.jobs.len(), FILES);
    assert!(submitted.batch.is_some());
    assert!(submit_took < bound(100), "submit took {submit_took:?}");

    // The limit fills up and the rest waits.
    running_count(&queue, limits.processor, bound(1000));
    assert_eq!(
        in_state(&queue, JobState::Waiting).len(),
        FILES - limits.processor
    );

    // A queue call is answered within 100 ms while full.
    let mut call_took = Vec::new();
    let (active, took) = timed(|| queue.active());
    assert_eq!(active, FILES);
    call_took.push(took);
    let (last, took) = timed(|| queue.job(submitted.jobs[FILES - 1]));
    assert_eq!(last.unwrap().state, JobState::Waiting);
    call_took.push(took);
    let (all, took) = timed(|| queue.jobs());
    assert_eq!(all.len(), FILES);
    call_took.push(took);
    for took in &call_took {
        assert!(*took < bound(100), "a queue call took {took:?}");
    }

    // Progress is sent between two and ten times a second.
    let first = in_state(&queue, JobState::Running)[0];
    thread::sleep(Duration::from_millis(1300));
    watch.drain();
    let reports: Vec<&ProgressReport> = watch
        .seen
        .iter()
        .filter_map(|event| match event {
            Event::Progress(report) if report.job == first => Some(report),
            _ => None,
        })
        .collect();
    assert!(reports.len() >= 3, "{} reports", reports.len());
    let mut gaps = Vec::new();
    for pair in reports.windows(2) {
        let gap = pair[1].at - pair[0].at;
        assert!(gap >= Duration::from_millis(100), "{gap:?}");
        assert!(gap <= bound(500), "{gap:?}");
        gaps.push(gap);
    }

    // A cancelled job is reported cancelled within one second, running or
    // waiting; each running one cancelled frees a slot for the next job.
    let mut cancel_took = Vec::new();
    for _ in 0..5 {
        let job = in_state(&queue, JobState::Running)[0];
        let asked = Instant::now();
        assert!(queue.cancel(job));
        let (state, at) = watch.ended(job, bound(2000));
        assert_eq!(state, JobState::Cancelled);
        cancel_took.push(at - asked);
        running_count(&queue, limits.processor, bound(1000));
    }
    let waiting = submitted.jobs[FILES - 1];
    let asked = Instant::now();
    assert!(queue.cancel(waiting));
    let (state, at) = watch.ended(waiting, bound(2000));
    assert_eq!(state, JobState::Cancelled);
    cancel_took.push(at - asked);
    for took in &cancel_took {
        assert!(*took < bound(1000), "a cancel took {took:?}");
    }

    // The hand-off to the engine takes under 50 ms from the later of "job
    // added" and "slot free".
    let handed = hand_offs(&queue.jobs());
    assert_eq!(handed.len(), limits.processor + 5);
    let slowest_hand_off = handed.iter().max().copied().unwrap();
    assert!(
        slowest_hand_off < bound(50),
        "a hand-off took {slowest_hand_off:?}"
    );

    // Cancelling all the rest: each is reported cancelled within one second.
    let asked = Instant::now();
    assert_eq!(queue.cancel_all(), FILES - 6);
    watch.until(bound(3000), |event| matches!(event, Event::BatchEnded(_)));
    let jobs = queue.jobs();
    assert!(jobs.iter().all(|job| job.state == JobState::Cancelled));
    let slowest_end = jobs
        .iter()
        .filter_map(|job| job.ended_at)
        .filter(|end| *end >= asked)
        .map(|end| end - asked)
        .max()
        .unwrap();
    assert!(slowest_end < bound(1000), "cancel all took {slowest_end:?}");
    // Only the input files are left.
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), FILES);

    println!(
        "N1 with {FILES} jobs and {} processor slots: submit {submit_took:?}, \
         slowest queue call {:?}, progress gaps {:?} to {:?}, slowest cancel {:?}, \
         slowest hand-off {slowest_hand_off:?}, cancel all {slowest_end:?}",
        limits.processor,
        call_took.iter().max().unwrap(),
        gaps.iter().min().unwrap(),
        gaps.iter().max().unwrap(),
        cancel_took.iter().max().unwrap(),
    );
    let _ = std::fs::remove_dir_all(dir);
}
