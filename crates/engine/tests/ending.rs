//! How jobs end: cancel, failure, retry, the files a job creates and the log
//! (spec 003: R7, R15, R18 to R21, R23, R24, R28).

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::test_steps::{FAIL_REASONS, TestEngine};
use mediapp_engine::workflow::{CapabilityDescription, Catalog, Unavailable};
use mediapp_engine::{
    CUT, Config, Engine, Event, Failure, JobId, JobState, LOG_FILE, LOG_LIMIT, Log, OLD_LOG_FILE,
    Outputs, Queue, Reason, Registry, RetryError, SECRET, StepContext, StepError, StepRun,
    SubmitError, TEXT_LIMIT, Value,
};

fn write_files(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, format!("original {name}")).unwrap();
            path
        })
        .collect()
}

/// A workflow that copies one image into a folder.
fn copy_into(folder: &Path, ms: u64) -> String {
    workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(folder))
                .set("ms", ms),
        ],
        vec![result("copy", "copy", "file")],
    )
}

/// Waits until a file exists.
fn appears(path: &Path, within: Duration) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < within,
            "{} never appeared",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Waits until a file is gone.
fn goes(path: &Path, within: Duration) {
    let start = Instant::now();
    while path.exists() {
        assert!(
            start.elapsed() < within,
            "{} is still there",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The folder's files, sorted.
fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn s003_r7_bad_input_file_fails_only_its_job() {
    let dir = temp_dir("bad-input");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let mut photos = write_files(&dir, &["a.png", "c.png"]);
    let missing = dir.join("b.png");
    photos.insert(1, missing.clone());
    let (queue, _) = start(ROOMY);
    let submitted = queue
        .submit(
            &copy_into(&out, 0),
            given([("photo", Value::Files(photos))]),
        )
        .unwrap();
    let records: Vec<_> = submitted
        .jobs
        .iter()
        .map(|job| ended(&queue, *job, bound(2000)))
        .collect();
    let states: Vec<JobState> = records.iter().map(|record| record.state).collect();
    assert_eq!(states, [JobState::Done, JobState::Failed, JobState::Done]);
    let failure = records[1].failure.as_ref().unwrap();
    assert_eq!(failure.reason, Reason::FileNotFound);
    assert_eq!(failure.file.as_deref(), Some(missing.as_path()));
    assert_eq!(failure.step, "copy");
    assert_eq!(listing(&out), ["a.png.copy", "c.png.copy"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r15_only_final_results_remain() {
    let dir = temp_dir("finals");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let between = dir.join("between.png");
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("draft", "test.write").set("path", text(&between)),
                step("copy", "test.copy")
                    .step_result("file", "draft", "file")
                    .set("folder", text(&out)),
            ],
            vec![result("final", "copy", "file")],
        ),
        none(),
    );
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Done);
    let final_file = out.join("between.png.copy");
    assert_eq!(record.results.len(), 1);
    assert_eq!(record.results["final"], Value::File(final_file.clone()));
    // The file passed between the steps is removed; the final one stays.
    assert!(!between.exists());
    assert_eq!(std::fs::read_to_string(&final_file).unwrap(), "written");
    assert_eq!(listing(&dir), ["out"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r18_cancel_within_one_second() {
    let dir = temp_dir("cancel");
    let part = dir.join("hang.part");
    let written = dir.join("written.png");
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("hang", "test.hang").set("path", text(&part)),
                step("write", "test.write")
                    .set("path", text(&written))
                    .set("ms", 5000),
            ],
            vec![],
        ),
        none(),
    );
    appears(&part, bound(1000));
    appears(&written, bound(1000));

    let asked = Instant::now();
    assert!(queue.cancel(job));
    let (state, at) = watch.ended(job, bound(2000));
    assert_eq!(state, JobState::Cancelled);
    assert!(at - asked < bound(1000), "{:?}", at - asked);
    // Every file the job created, finished or not, is gone.
    assert!(!part.exists() && !written.exists());
    assert!(listing(&dir).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r18_step_ignoring_cancel_still_reported() {
    let (queue, _) = start(ONE_EACH);
    let mut watch = Watch::new(&queue);
    let stubborn = submit_one(
        &queue,
        &one_step(step("h", "test.hang").set("mode", "ignore").set("ms", 2000)),
        none(),
    );
    let next = submit_one(&queue, &one_step(step("w", "test.wait")), none());
    running(&queue, stubborn, bound(1000));

    let asked = Instant::now();
    assert!(queue.cancel(stubborn));
    let (state, at) = watch.ended(stubborn, bound(2000));
    assert_eq!(state, JobState::Cancelled);
    assert!(at - asked < bound(1000), "{:?}", at - asked);

    // Its slot stays counted until the step returns.
    assert_eq!(queue.job(next).unwrap().state, JobState::Waiting);
    let next = ended(&queue, next, bound(4000));
    assert_eq!(next.state, JobState::Done);
    let stubborn = queue.job(stubborn).unwrap();
    assert_eq!(stubborn.state, JobState::Cancelled);
    assert!(next.steps[0].handed_off_at.unwrap() >= stubborn.steps[0].ended_at.unwrap());
}

#[test]
fn s003_r18_late_reservation_removed() {
    let dir = temp_dir("late");
    let late = dir.join("late.part");
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &one_step(
            step("h", "test.hang")
                .set("mode", "ignore")
                .set("ms", 1600)
                .set("path", text(&late)),
        ),
        none(),
    );
    running(&queue, job, bound(1000));
    assert!(queue.cancel(job));
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Cancelled);
    assert!(
        record.steps[0].ended_at.is_none(),
        "the step has not returned yet"
    );

    // The step reserves its file after the job was reported cancelled; the
    // file is removed once the step returns.
    let start = Instant::now();
    while queue.job(job).unwrap().steps[0].ended_at.is_none() {
        assert!(start.elapsed() < bound(3000));
        std::thread::sleep(Duration::from_millis(5));
    }
    goes(&late, bound(1000));
    assert_eq!(queue.job(job).unwrap().state, JobState::Cancelled);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r18_waiting_job_cancelled_stays_listed() {
    let (queue, _) = start(ONE_EACH);
    let busy = submit_one(
        &queue,
        &one_step(step("w", "test.wait").set("ms", 500)),
        none(),
    );
    let waiting = submit_one(&queue, &one_step(step("w", "test.wait")), none());
    running(&queue, busy, bound(1000));

    assert!(queue.cancel(waiting));
    // Cancelled at once: the answer comes after the scheduler has done it.
    let record = queue.job(waiting).unwrap();
    assert_eq!(record.state, JobState::Cancelled);
    assert_eq!(record.steps[0].handed_off_at, None);
    let list: Vec<(JobId, JobState)> = queue
        .jobs()
        .iter()
        .map(|record| (record.id, record.state))
        .collect();
    assert_eq!(
        list,
        [(busy, JobState::Running), (waiting, JobState::Cancelled)]
    );
    // A cancelled job is not cancelled again; the running one is unaffected.
    assert!(!queue.cancel(waiting));
    assert_eq!(ended(&queue, busy, bound(2000)).state, JobState::Done);
    assert_eq!(queue.job(waiting).unwrap().steps[0].handed_off_at, None);
}

#[test]
fn s003_r18_cancel_at_finish_is_done_or_cancelled() {
    let dir = temp_dir("at-finish");
    let (queue, _) = start(ROOMY);
    let mut outcomes = (0, 0);
    for round in 0..40u64 {
        let path = dir.join(format!("{round}.png"));
        let job = submit_one(
            &queue,
            &workflow(
                vec![],
                vec![
                    step("write", "test.write")
                        .set("path", text(&path))
                        .set("ms", 20),
                ],
                vec![result("file", "write", "file")],
            ),
            none(),
        );
        std::thread::sleep(Duration::from_millis(round * 2));
        queue.cancel(job);
        let record = ended(&queue, job, bound(2000));
        match record.state {
            JobState::Done => {
                outcomes.0 += 1;
                assert_eq!(record.results["file"], Value::File(path.clone()));
                assert!(path.exists());
            }
            JobState::Cancelled => {
                outcomes.1 += 1;
                assert!(record.results.is_empty());
                assert!(!path.exists());
            }
            other => panic!("{other:?}"),
        }
    }
    // Both ends happened, so the moment of finishing was crossed.
    assert!(outcomes.0 > 0 && outcomes.1 > 0, "{outcomes:?}");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r19_cancel_batch_and_all() {
    let dir = temp_dir("cancel-many");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let photos = write_files(&dir, &["a.png", "b.png", "c.png"]);
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let batch = queue
        .submit(
            &copy_into(&out, 5000),
            given([("photo", Value::Files(photos))]),
        )
        .unwrap();
    let alone = submit_one(&queue, &one_step(step("h", "test.hang")), none());
    let other = submit_one(&queue, &one_step(step("h", "test.hang")), none());
    for job in &batch.jobs {
        running(&queue, *job, bound(1000));
    }
    appears(&out.join("c.png.copy"), bound(1000));

    assert_eq!(queue.cancel_batch(batch.batch.unwrap()), 3);
    for job in &batch.jobs {
        assert_eq!(watch.ended(*job, bound(1000)).0, JobState::Cancelled);
    }
    assert!(listing(&out).is_empty());
    assert_eq!(queue.job(alone).unwrap().state, JobState::Running);

    assert_eq!(queue.cancel_all(), 2);
    for job in [alone, other] {
        assert_eq!(watch.ended(job, bound(1000)).0, JobState::Cancelled);
    }
    assert_eq!(queue.active(), 0);
    assert_eq!(queue.cancel_all(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// An engine for `test.wait` that always fails.
struct Broken {
    capabilities: Vec<CapabilityDescription>,
}

impl Engine for Broken {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _: &str) -> Result<(), Unavailable> {
        Ok(())
    }

    fn run(&self, _: &StepRun, _: &StepContext) -> Result<Outputs, StepError> {
        Err(StepError::new(Reason::EngineStopped, "broken"))
    }
}

#[test]
fn s003_r20_retry_goes_to_end_with_current_engines() {
    let first = Arc::new(TestEngine::new());
    let mut registry = Registry::new();
    registry.register(first.clone());
    let wait = registry.description("test.wait").unwrap().clone();
    registry.register(Arc::new(Broken {
        capabilities: vec![wait],
    }));
    let queue = Queue::start(
        registry,
        Config {
            limits: ONE_EACH,
            ..Config::default()
        },
    );
    let text = one_step(step("w", "test.wait").set("ms", 100));
    let failed = submit_one(&queue, &text, none());
    assert_eq!(ended(&queue, failed, bound(2000)).state, JobState::Failed);

    // The engine for the capability changes; two jobs are added after.
    let second = Arc::new(TestEngine::second());
    queue.register(second.clone());
    let after: Vec<JobId> = (0..2).map(|_| submit_one(&queue, &text, none())).collect();
    let retried = queue.retry(failed).unwrap();
    assert!(retried > after[1]);

    let retried = ended(&queue, retried, bound(3000));
    assert_eq!(retried.state, JobState::Done);
    assert_eq!(retried.retry_of, Some(failed));
    let last = ended(&queue, after[1], bound(3000));
    assert!(retried.steps[0].handed_off_at.unwrap() >= last.steps[0].handed_off_at.unwrap());
    assert_eq!((first.runs(), second.runs()), (0, 3));

    // A capability with no engine available now is refused as R5.
    second.make_unavailable("test.wait");
    assert!(matches!(
        queue.retry(failed),
        Err(RetryError::Refused(SubmitError::Workflow(_)))
    ));
}

#[test]
fn s003_r20_retry_not_in_batch() {
    let dir = temp_dir("retry-batch");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let photo = write_files(&dir, &["a.png"]).remove(0);
    let missing = dir.join("b.png");
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let submitted = queue
        .submit(
            &copy_into(&out, 0),
            given([("photo", Value::Files(vec![photo, missing.clone()]))]),
        )
        .unwrap();
    let batch = submitted.batch.unwrap();
    watch.until(bound(2000), |event| matches!(event, Event::BatchEnded(_)));

    std::fs::write(&missing, "now here").unwrap();
    let retried = queue.retry(submitted.jobs[1]).unwrap();
    let record = ended(&queue, retried, bound(2000));
    assert_eq!(record.state, JobState::Done);
    assert_eq!(record.batch, None);
    std::thread::sleep(Duration::from_millis(300));
    watch.drain();
    let summaries = watch
        .seen
        .iter()
        .filter(|event| matches!(event, Event::BatchEnded(_)))
        .count();
    assert_eq!(summaries, 1);
    let batch = queue.batch(batch).unwrap();
    assert_eq!(batch.jobs, submitted.jobs);
    assert_eq!(batch.summary.map(|summary| summary.failed), Some(1));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r20_old_job_unchanged_and_retryable() {
    let (queue, _) = start(ROOMY);
    let failed = submit_one(
        &queue,
        &one_step(step("f", "test.fail").set("reason", "cannot-read")),
        none(),
    );
    let before = ended(&queue, failed, bound(2000));
    let again = queue.retry(failed).unwrap();
    ended(&queue, again, bound(2000));

    let after = queue.job(failed).unwrap();
    assert_eq!(after.state, before.state);
    assert_eq!(after.failure, before.failure);
    assert_eq!(after.ended_at, before.ended_at);
    assert_eq!(after.steps, before.steps);
    assert_eq!(after.retry_of, None);

    // It may be retried again, and so may its retry.
    let third = queue.retry(failed).unwrap();
    let fourth = queue.retry(again).unwrap();
    assert!(fourth > third && third > again);
    assert_eq!(ended(&queue, third, bound(2000)).retry_of, Some(failed));
    assert_eq!(ended(&queue, fourth, bound(2000)).retry_of, Some(again));
}

#[test]
fn s003_r20_retry_missing_input_fails() {
    let dir = temp_dir("retry-missing");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let photo = write_files(&dir, &["a.png"]).remove(0);
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &copy_into(&out, 3000),
        given([("photo", Value::File(photo.clone()))]),
    );
    running(&queue, job, bound(1000));
    queue.cancel(job);
    assert_eq!(ended(&queue, job, bound(2000)).state, JobState::Cancelled);

    std::fs::remove_file(&photo).unwrap();
    let retried = queue.retry(job).unwrap();
    let record = ended(&queue, retried, bound(2000));
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::FileNotFound);
    assert_eq!(failure.file, Some(photo));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r20_only_failed_or_cancelled() {
    let (queue, _) = start(ONE_EACH);
    let done = submit_one(&queue, &one_step(step("w", "test.wait")), none());
    ended(&queue, done, bound(2000));
    let running_job = submit_one(&queue, &one_step(step("h", "test.hang")), none());
    let waiting = submit_one(&queue, &one_step(step("w", "test.wait")), none());
    running(&queue, running_job, bound(1000));

    assert_eq!(
        queue.retry(done),
        Err(RetryError::NotFailedOrCancelled(JobState::Done))
    );
    assert_eq!(
        queue.retry(running_job),
        Err(RetryError::NotFailedOrCancelled(JobState::Running))
    );
    assert_eq!(
        queue.retry(waiting),
        Err(RetryError::NotFailedOrCancelled(JobState::Waiting))
    );
    assert_eq!(queue.retry(JobId(999)), Err(RetryError::NoSuchJob));
    assert_eq!(queue.jobs().len(), 3);
    queue.cancel_all();
}

#[test]
fn s003_r21_failure_stops_job_others_continue() {
    let dir = temp_dir("failure");
    let hang_part = dir.join("hang.part");
    let fail_part = dir.join("fail.part");
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let other = submit_one(
        &queue,
        &one_step(step("w", "test.wait").set("ms", 800)),
        none(),
    );
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("hang", "test.hang").set("path", text(&hang_part)),
                step("fail", "test.fail")
                    .set("ms", 200)
                    .set("path", text(&fail_part))
                    .set("reason", "cannot-write"),
            ],
            vec![],
        ),
        none(),
    );
    let (state, at) = watch.ended(job, bound(2000));
    assert_eq!(state, JobState::Failed);
    let record = queue.job(job).unwrap();
    let failed_at = record.steps[1].ended_at.unwrap();
    // The rest of the job stopped within a second of the failure.
    assert!(at - failed_at < bound(1000), "{:?}", at - failed_at);
    assert!(record.steps[0].ended_at.unwrap() - failed_at < bound(1000));
    let failure = record.failure.unwrap();
    assert_eq!(
        (failure.step.as_str(), failure.reason),
        ("fail", Reason::CannotWrite)
    );
    assert_eq!(failure.file, None);
    assert!(listing(&dir).is_empty());
    // Another job carries on.
    assert_eq!(ended(&queue, other, bound(2000)).state, JobState::Done);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r21_reason_codes() {
    let dir = temp_dir("reasons");
    let photo = write_files(&dir, &["photo.png"]).remove(0);
    let (queue, _) = start(ROOMY);
    for (name, reason) in FAIL_REASONS {
        let Some(reason) = reason else { continue };
        let job = submit_one(
            &queue,
            &one_step(step("f", "test.fail").set("reason", name)),
            none(),
        );
        let failure = ended(&queue, job, bound(2000)).failure.unwrap();
        assert_eq!(failure.reason, reason, "{name}");
        assert_eq!(failure.step, "f");
        assert_eq!(failure.capability, "test.fail");
        // A job without files names none.
        assert_eq!(failure.file, None);
    }

    // The file the step names, or else the job's own input file.
    let named = dir.join("named.png");
    let job = submit_one(
        &queue,
        &one_step(step("f", "test.fail").set("file", text(&named))),
        none(),
    );
    assert_eq!(
        ended(&queue, job, bound(2000)).failure.unwrap().file,
        Some(named)
    );
    let with_input = workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(&dir)),
            step("f", "test.fail").set("reason", "no-space"),
        ],
        vec![],
    );
    let job = submit_one(
        &queue,
        &with_input,
        given([("photo", Value::File(photo.clone()))]),
    );
    let failure = ended(&queue, job, bound(2000)).failure.unwrap();
    assert_eq!(
        (failure.reason, failure.file),
        (Reason::NoSpace, Some(photo))
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r21_panic_is_other() {
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &one_step(step("f", "test.fail").set("reason", "panic")),
        none(),
    );
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::Other);
    assert!(failure.text.contains("panicked"), "{}", failure.text);
    // The queue keeps running.
    let next = submit_one(&queue, &one_step(step("w", "test.wait")), none());
    assert_eq!(ended(&queue, next, bound(2000)).state, JobState::Done);
}

fn log_lines(folder: &Path, name: &str) -> Vec<serde_json::Value> {
    std::fs::read_to_string(folder.join(name))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn s003_r23_log_entry_and_size_limit() {
    let dir = temp_dir("log");
    let folder = dir.join("logs");
    let photo = write_files(&dir, &["photo.png"]).remove(0);
    let log = Arc::new(Log::new(&folder));
    let (queue, _) = start_with(ROOMY, Some(log.clone()));
    let job = submit_one(
        &queue,
        &workflow(
            vec![file_input("photo", "image", "one")],
            vec![
                step("copy", "test.copy")
                    .input_from("file", "photo")
                    .set("folder", text(&dir)),
                step("f", "test.fail").set("reason", "no-space"),
            ],
            vec![],
        ),
        given([("photo", Value::File(photo.clone()))]),
    );
    assert_eq!(ended(&queue, job, bound(2000)).state, JobState::Failed);

    // One line: the time, the capability, the step, the file paths and the
    // engine's own text.
    let lines = log_lines(&folder, LOG_FILE);
    assert_eq!(lines.len(), 1);
    let entry = &lines[0];
    let time = entry["time"].as_str().unwrap();
    assert_eq!(time.len(), "2026-12-14T10:20:30.456Z".len());
    assert!(time.ends_with('Z') && time.as_bytes()[10] == b'T');
    assert_eq!(entry["capability"], "test.fail");
    assert_eq!(entry["step"], "f");
    assert_eq!(entry["reason"], "NoSpace");
    assert_eq!(entry["files"][0], text(&photo));
    assert!(entry["text"].as_str().unwrap().contains("test.fail failed"));

    // A long engine text is cut, with a marker.
    let failure = Failure {
        step: "s".into(),
        capability: "c".into(),
        file: None,
        reason: Reason::Other,
        text: "é".repeat(100_000),
    };
    log.failure(&failure, &[], &[]).unwrap();
    let cut = log_lines(&folder, LOG_FILE)[1]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(cut.ends_with(CUT));
    assert!(cut.len() <= TEXT_LIMIT + CUT.len() && cut.len() > TEXT_LIMIT - 4);

    // When full, the log starts again and keeps the earlier part, so the two
    // files stay under 2 MB; the log survives a restart of the app.
    let again = Log::new(&folder);
    for _ in 0..40 {
        again.failure(&failure, &[], &[]).unwrap();
    }
    let size = |name: &str| std::fs::metadata(folder.join(name)).unwrap().len();
    assert!(size(OLD_LOG_FILE) <= LOG_LIMIT);
    assert!(size(LOG_FILE) <= LOG_LIMIT);
    assert!(size(LOG_FILE) + size(OLD_LOG_FILE) < 2_000_000);
    assert!(!log_lines(&folder, LOG_FILE).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r23_secret_never_logged() {
    let dir = temp_dir("secret");
    let folder = dir.join("logs");
    let secret = "hunter2-token";
    let log = Arc::new(Log::new(&folder));
    let (queue, _) = start_with(ROOMY, Some(log));
    let job = submit_one(
        &queue,
        &workflow(
            vec![value_input("token", "text")],
            vec![
                step("f", "test.fail")
                    .bind("secret", "token")
                    .set("file", text(&dir.join(format!("{secret}.png")))),
            ],
            vec![],
        ),
        given([("token", Value::Text(secret.into()))]),
    );
    let record = ended(&queue, job, bound(2000));
    // The engine's text held the secret.
    assert!(record.failure.unwrap().text.contains(secret));

    let written = std::fs::read_to_string(folder.join(LOG_FILE)).unwrap();
    assert!(!written.contains(secret), "{written}");
    assert!(written.contains(SECRET));
    let entry = &log_lines(&folder, LOG_FILE)[0];
    assert!(entry["text"].as_str().unwrap().contains(SECRET));
    assert!(entry["files"][0].as_str().unwrap().contains(SECRET));
    let _ = std::fs::remove_dir_all(dir);
}

/// The content and last change of a file.
fn state_of(path: &Path) -> (Vec<u8>, std::time::SystemTime) {
    (
        std::fs::read(path).unwrap(),
        std::fs::metadata(path).unwrap().modified().unwrap(),
    )
}

#[test]
fn s003_r24_never_touches_inputs() {
    let dir = temp_dir("inputs");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let photo = write_files(&dir, &["photo.png"]).remove(0);
    let before = state_of(&photo);
    let (queue, _) = start(ROOMY);
    let photo_value = || given([("photo", Value::File(photo.clone()))]);

    // Done, cancelled and failed jobs that read the input.
    let done = submit_one(&queue, &copy_into(&out, 0), photo_value());
    assert_eq!(ended(&queue, done, bound(2000)).state, JobState::Done);
    std::fs::remove_file(out.join("photo.png.copy")).unwrap();
    let cancelled = submit_one(&queue, &copy_into(&out, 3000), photo_value());
    running(&queue, cancelled, bound(1000));
    queue.cancel(cancelled);
    assert_eq!(
        ended(&queue, cancelled, bound(2000)).state,
        JobState::Cancelled
    );
    let failing = workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(&out)),
            step("f", "test.fail")
                .set("ms", 100)
                .set("file", text(&photo)),
        ],
        vec![],
    );
    let failed = submit_one(&queue, &failing, photo_value());
    assert_eq!(
        ended(&queue, failed, bound(2000)).failure.unwrap().file,
        Some(photo.clone())
    );

    // A step that tries to create its file where the input is fails, and
    // the input stays.
    let over = submit_one(
        &queue,
        &one_step(step("w", "test.write").set("path", text(&photo))),
        none(),
    );
    assert_eq!(ended(&queue, over, bound(2000)).state, JobState::Failed);

    assert_eq!(state_of(&photo), before);
    assert!(listing(&out).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r24_undeletable_file_logged() {
    let dir = temp_dir("undeletable");
    let folder = dir.join("logs");
    let work = dir.join("work");
    std::fs::create_dir(&work).unwrap();
    let held = work.join("held.part");
    let (queue, _) = start_with(ROOMY, Some(Arc::new(Log::new(&folder))));
    let job = submit_one(
        &queue,
        &one_step(
            step("f", "test.fail")
                .set("path", text(&held))
                .set("ms", 500),
        ),
        none(),
    );
    appears(&held, bound(1000));

    // Another program holds the file so it cannot be removed.
    #[cfg(windows)]
    let holder = {
        use std::os::windows::fs::OpenOptionsExt;
        let start = Instant::now();
        loop {
            // The step closes its own handle right after writing.
            match std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&held)
            {
                Ok(file) => break file,
                Err(_) => {
                    assert!(start.elapsed() < Duration::from_millis(400));
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o555)).unwrap();
    }

    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Failed);
    let lines = log_lines(&folder, LOG_FILE);
    let named: Vec<&serde_json::Value> = lines
        .iter()
        .filter(|entry| entry["notRemoved"] == text(&held))
        .collect();
    assert_eq!(named.len(), 1, "{lines:?}");
    assert!(held.exists());

    #[cfg(windows)]
    drop(holder);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r28_reserve_refuses_existing_paths() {
    let dir = temp_dir("reserve");
    let out = dir.join("out");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::create_dir(&out).unwrap();
    std::fs::create_dir(dir.join("folder")).unwrap();
    let photo = write_files(&dir, &["photo.png"]).remove(0);
    let user = write_files(&dir, &["user.txt"]).remove(0);
    let (queue, _) = start(ROOMY);

    // Another job's input, while that job runs, and an earlier result.
    let reading = submit_one(
        &queue,
        &copy_into(&out, 3000),
        given([("photo", Value::File(photo.clone()))]),
    );
    let earlier = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![step("w", "test.write").set("path", text(&dir.join("earlier.png")))],
            vec![result("file", "w", "file")],
        ),
        none(),
    );
    assert_eq!(ended(&queue, earlier, bound(2000)).state, JobState::Done);

    let mut cases = vec![
        ("another job's input", photo.clone()),
        ("an earlier result", dir.join("earlier.png")),
        ("an existing file", user.clone()),
        (
            "the same file spelled differently",
            dir.join("sub").join("..").join("user.txt"),
        ),
        ("a folder", dir.join("folder")),
    ];
    if cfg!(windows) {
        cases.push(("the same file in other letters", dir.join("USER.TXT")));
    }
    for (case, path) in cases {
        let before = std::fs::read(&path).ok();
        let job = submit_one(
            &queue,
            &one_step(step("w", "test.write").set("path", text(&path))),
            none(),
        );
        let record = ended(&queue, job, bound(2000));
        assert_eq!(record.state, JobState::Failed, "{case}");
        let failure = record.failure.unwrap();
        assert_eq!(failure.reason, Reason::CannotWrite, "{case}");
        assert_eq!(failure.file, Some(path.clone()), "{case}");
        // Whatever was there is still there, unchanged.
        assert!(path.exists(), "{case}");
        assert_eq!(std::fs::read(&path).ok(), before, "{case}");
    }
    queue.cancel(reading);
    ended(&queue, reading, bound(2000));
    assert_eq!(
        std::fs::read_to_string(&photo).unwrap(),
        "original photo.png"
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r15_final_result_spelled_differently_stays() {
    let dir = temp_dir("spelled");
    let path = dir.join("result.png");
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("w", "test.write")
                    .set("path", text(&path))
                    .set("spell", "canonical"),
            ],
            vec![result("final", "w", "file")],
        ),
        none(),
    );
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Done);
    // The engine reported its result spelled as the system spells it; the
    // file it reserved under another spelling is still the final result.
    assert!(path.exists());
    let _ = std::fs::remove_dir_all(dir);
}
