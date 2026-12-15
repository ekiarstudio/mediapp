//! The queue: submission, batching, limits, states, progress and records
//! (spec 003: R4, R8 to R11, R13, R14, R16, R17).

mod common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::workflow::{Literal, Setting, read};
use mediapp_engine::{
    Event, JobRecord, JobState, Limits, Progress, ProgressReport, Reason, SubmitError, Value,
    limits_for,
};

#[test]
fn s003_r4_branch_merge_and_several_results_run() {
    let (queue, _) = start(ROOMY);
    // "a" branches into "b" and "c"; "d" merges them; three final results.
    let text = workflow(
        vec![value_input("x", "text")],
        vec![
            step("a", "test.wait").set("text", "a"),
            step("b", "test.join")
                .step_result("first", "a", "text")
                .step_result("second", "a", "text"),
            step("c", "test.join")
                .step_result("first", "a", "text")
                .input_from("second", "x"),
            step("d", "test.join")
                .step_result("first", "b", "text")
                .step_result("second", "c", "text"),
        ],
        vec![
            result("merged", "d", "text"),
            result("left", "b", "text"),
            result("right", "c", "text"),
        ],
    );
    let job = submit_one(&queue, &text, given([("x", Value::Text("x".into()))]));
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.state, JobState::Done);
    let results: Vec<(&str, &Value)> = record
        .results
        .iter()
        .map(|(id, value)| (id.as_str(), value))
        .collect();
    assert_eq!(
        results,
        vec![
            ("left", &Value::Text("aa".into())),
            ("merged", &Value::Text("aaax".into())),
            ("right", &Value::Text("ax".into())),
        ]
    );
}

#[test]
fn s003_r8_submit_answers_before_work_starts() {
    let (queue, _) = start(ONE_EACH);
    let long = one_step(step("w", "test.wait").set("ms", 1000));
    let first = submit_one(&queue, &long, none());
    running(&queue, first, bound(1000));

    // The processor is full: the answer comes at once, with the job waiting.
    let start = Instant::now();
    let second = submit_one(&queue, &long, none());
    assert!(start.elapsed() < bound(100), "{:?}", start.elapsed());
    let record = queue.job(second).unwrap();
    assert_eq!(record.state, JobState::Waiting);
    assert_eq!(queue.job(first).unwrap().state, JobState::Running);
    queue.cancel_all();
}

#[test]
fn s003_r8_job_keeps_its_copy() {
    let (queue, _) = start(ONE_EACH);
    let blocker = submit_one(
        &queue,
        &one_step(step("w", "test.wait").set("ms", 300)),
        none(),
    );
    let text = workflow(
        vec![value_input("words", "text")],
        vec![
            step("a", "test.wait").set("text", "kept"),
            step("b", "test.join")
                .step_result("first", "a", "text")
                .input_from("second", "words"),
        ],
        vec![result("out", "b", "text")],
    );
    let mut recipe = read(&text).unwrap();
    let mut values = given([("words", Value::Text("!".into()))]);
    let submitted = queue.submit_workflow(&recipe, values.clone()).unwrap();
    let job = submitted.jobs[0];
    let original = recipe.clone();
    let original_values = values.clone();

    // The recipe and the values change after the submission.
    recipe.name = "Changed".into();
    recipe.steps[0].settings.insert(
        "text".into(),
        Setting::Value(Literal::Text("changed".into())),
    );
    values.insert("words".into(), Value::Text("?".into()));

    let record = ended(&queue, job, bound(2000));
    assert_eq!(*record.workflow, original);
    assert_eq!(*record.values, original_values);
    assert_eq!(record.results["out"], Value::Text("kept!".into()));
    ended(&queue, blocker, bound(2000));
}

fn files(dir: &std::path::Path, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect()
}

#[test]
fn s003_r9_one_job_per_file_or_one_for_all() {
    let dir = temp_dir("batching");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let photos = files(&dir, &["a.png", "b.png", "c.png"]);
    let (queue, _) = start(ROOMY);

    // An input that takes one file: one job per file, as a batch, with the
    // other inputs the same in each.
    let one = workflow(
        vec![
            file_input("photo", "image", "one"),
            value_input("label", "text"),
        ],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(&out)),
        ],
        vec![result("copy", "copy", "file")],
    );
    let submitted = queue
        .submit(
            &one,
            given([
                ("photo", Value::Files(photos.clone())),
                ("label", Value::Text("same".into())),
            ]),
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 3);
    let batch = submitted.batch.expect("a batch");
    assert_eq!(queue.batch(batch).unwrap().jobs, submitted.jobs);
    for (job, photo) in submitted.jobs.iter().zip(&photos) {
        let record = ended(&queue, *job, bound(2000));
        assert_eq!(record.state, JobState::Done);
        assert_eq!(record.batch, Some(batch));
        assert_eq!(record.values["photo"], Value::File(photo.clone()));
        assert_eq!(record.values["label"], Value::Text("same".into()));
    }

    // An input that takes several files: one job with all of them.
    let several = workflow(
        vec![file_input("photos", "image", "several")],
        vec![step("count", "test.count").input_from("files", "photos")],
        vec![result("count", "count", "text")],
    );
    let submitted = queue
        .submit(&several, given([("photos", Value::Files(photos.clone()))]))
        .unwrap();
    assert_eq!(submitted.batch, None);
    assert_eq!(submitted.jobs.len(), 1);
    let record = ended(&queue, submitted.jobs[0], bound(2000));
    assert_eq!(record.results["count"], Value::Text("3".into()));
    assert_eq!(record.files(), photos);

    // One file given to a one-file input: one job, no batch.
    let submitted = queue
        .submit(
            &one,
            given([
                ("photo", Value::Files(vec![dir.join("a.png")])),
                ("label", Value::Text("x".into())),
            ]),
        )
        .unwrap();
    assert_eq!(submitted.batch, None);
    assert_eq!(submitted.jobs.len(), 1);
    ended(&queue, submitted.jobs[0], bound(2000));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r9_two_batching_inputs_refused() {
    let dir = temp_dir("two-batches");
    let photos = files(&dir, &["a.png", "b.png"]);
    let (queue, _) = start(ROOMY);
    let text = workflow(
        vec![
            file_input("left", "image", "one"),
            file_input("right", "image", "one"),
        ],
        vec![
            step("l", "test.copy")
                .input_from("file", "left")
                .set("folder", text(&dir.join("l"))),
            step("r", "test.copy")
                .input_from("file", "right")
                .set("folder", text(&dir.join("r"))),
        ],
        vec![],
    );
    let error = queue
        .submit(
            &text,
            given([
                ("left", Value::Files(photos.clone())),
                ("right", Value::Files(photos.clone())),
            ]),
        )
        .unwrap_err();
    assert_eq!(
        error,
        SubmitError::TwoBatches {
            first: "left".into(),
            second: "right".into()
        }
    );
    assert!(error.to_string().contains("\"left\"") && error.to_string().contains("\"right\""));
    // Nothing is queued.
    assert!(queue.jobs().is_empty());

    // Several files to one of them and one file to the other is a batch.
    let submitted = queue
        .submit(
            &text,
            given([
                ("left", Value::Files(photos.clone())),
                ("right", Value::File(photos[0].clone())),
            ]),
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 2);
    assert!(submitted.batch.is_some());
    queue.cancel_all();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r9_no_file_input_one_job() {
    let (queue, _) = start(ROOMY);
    let text = workflow(
        vec![value_input("words", "text"), value_input("size", "number")],
        vec![
            step("w", "test.wait")
                .bind("text", "words")
                .bind("ms", "size"),
        ],
        vec![result("words", "w", "text")],
    );
    let submitted = queue
        .submit(
            &text,
            given([
                ("words", Value::Text("hi".into())),
                ("size", Value::Number(10.0)),
            ]),
        )
        .unwrap();
    assert_eq!(submitted.batch, None);
    assert_eq!(submitted.jobs.len(), 1);
    let record = ended(&queue, submitted.jobs[0], bound(2000));
    assert_eq!(record.results["words"], Value::Text("hi".into()));
    assert!(record.files().is_empty());

    // A value its setting does not accept is refused, naming the input.
    let error = queue
        .submit(
            &text,
            given([
                ("words", Value::Text("hi".into())),
                ("size", Value::Number(-1.0)),
            ]),
        )
        .unwrap_err();
    assert!(matches!(error, SubmitError::NotAccepted { ref input, .. } if input == "size"));
    // So is a value of the wrong kind.
    let error = queue
        .submit(
            &text,
            given([("words", Value::Number(1.0)), ("size", Value::Number(1.0))]),
        )
        .unwrap_err();
    assert!(matches!(error, SubmitError::WrongValue { ref input, .. } if input == "words"));
    assert_eq!(queue.jobs().len(), 1);
}

#[test]
fn s003_r10_limits_formula() {
    let limits = |processor| Limits {
        processor,
        graphics: 1,
        network: 4,
    };
    assert_eq!(limits_for(0), limits(1));
    assert_eq!(limits_for(1), limits(1));
    assert_eq!(limits_for(2), limits(1));
    assert_eq!(limits_for(3), limits(1));
    assert_eq!(limits_for(8), limits(4));
    assert_eq!(limits_for(9), limits(4));
    assert_eq!(limits_for(32), limits(16));
}

/// The most steps of a capability that ran at the same time.
fn most_at_once(records: &[JobRecord], capability: &str) -> usize {
    let mut changes: Vec<(Instant, i32)> = Vec::new();
    for record in records {
        for (step, times) in record.workflow.steps.iter().zip(&record.steps) {
            if step.capability == capability {
                changes.push((times.handed_off_at.unwrap(), 1));
                changes.push((times.ended_at.unwrap(), -1));
            }
        }
    }
    // An end and a start at the same moment do not overlap.
    changes.sort();
    let mut now = 0;
    let mut most = 0;
    for (_, change) in changes {
        now += change;
        most = most.max(now);
    }
    most as usize
}

#[test]
fn s003_r10_limits_per_kind() {
    let (queue, _) = start(Limits {
        processor: 2,
        graphics: 1,
        network: 4,
    });
    let mut jobs = Vec::new();
    for (capability, count) in [("test.wait", 5), ("test.graphics", 3), ("test.network", 7)] {
        let text = one_step(step("s", capability).set("ms", 150));
        for _ in 0..count {
            jobs.push(submit_one(&queue, &text, none()));
        }
    }
    let records: Vec<JobRecord> = jobs
        .into_iter()
        .map(|job| ended(&queue, job, bound(5000)))
        .collect();
    assert!(records.iter().all(|record| record.state == JobState::Done));
    assert_eq!(most_at_once(&records, "test.wait"), 2);
    assert_eq!(most_at_once(&records, "test.graphics"), 1);
    assert_eq!(most_at_once(&records, "test.network"), 4);
}

#[test]
fn s003_r10_order_within_kind() {
    let (queue, _) = start(ONE_EACH);
    // Job A has two steps one after the other; job B, added later, has one.
    let a = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("a1", "test.wait").set("ms", 100),
                step("a2", "test.join")
                    .step_result("first", "a1", "text")
                    .step_result("second", "a1", "text")
                    .set("ms", 50),
            ],
            vec![],
        ),
        none(),
    );
    let b = submit_one(
        &queue,
        &one_step(step("b", "test.wait").set("ms", 50)),
        none(),
    );
    let a = ended(&queue, a, bound(2000));
    let b = ended(&queue, b, bound(2000));
    // A's second step became ready while B waited, and went first.
    let a2 = &a.steps[1];
    assert!(a2.ready_at.unwrap() > b.steps[0].ready_at.unwrap());
    assert!(b.steps[0].handed_off_at.unwrap() >= a2.ended_at.unwrap());
}

#[test]
fn s003_r10_kinds_do_not_block_each_other() {
    let (queue, _) = start(ONE_EACH);
    let busy = one_step(step("p", "test.wait").set("ms", 600));
    let first = submit_one(&queue, &busy, none());
    let waiting = submit_one(&queue, &busy, none());
    running(&queue, first, bound(1000));

    let graphics = submit_one(
        &queue,
        &one_step(step("g", "test.graphics").set("ms", 50)),
        none(),
    );
    let network = submit_one(
        &queue,
        &one_step(step("n", "test.network").set("ms", 50)),
        none(),
    );
    for job in [graphics, network] {
        let record = ended(&queue, job, bound(2000));
        assert_eq!(record.state, JobState::Done);
        let start = record.steps[0].handed_off_at.unwrap();
        assert!(
            start - record.added_at < bound(50),
            "{:?}",
            start - record.added_at
        );
    }
    // The second processor job is still waiting for the first.
    assert_eq!(queue.job(waiting).unwrap().state, JobState::Waiting);
    queue.cancel_all();
}

#[test]
fn s003_r11_independent_steps_run_together() {
    let (queue, _) = start(ROOMY);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("left", "test.wait").set("ms", 300).set("text", "l"),
                step("right", "test.wait").set("ms", 300).set("text", "r"),
                step("both", "test.join")
                    .step_result("first", "left", "text")
                    .step_result("second", "right", "text"),
            ],
            vec![result("both", "both", "text")],
        ),
        none(),
    );
    let record = ended(&queue, job, bound(2000));
    assert_eq!(record.results["both"], Value::Text("lr".into()));
    let (left, right) = (&record.steps[0], &record.steps[1]);
    assert!(left.handed_off_at.unwrap() < right.ended_at.unwrap());
    assert!(right.handed_off_at.unwrap() < left.ended_at.unwrap());
}

#[test]
fn s003_r13_states_in_order() {
    let (queue, _) = start(ONE_EACH);
    let mut watch = Watch::new(&queue);
    let done = submit_one(
        &queue,
        &one_step(step("w", "test.wait").set("ms", 100)),
        none(),
    );
    let failed = submit_one(&queue, &one_step(step("f", "test.fail")), none());
    let hang = submit_one(&queue, &one_step(step("h", "test.hang")), none());
    let waiting = submit_one(&queue, &one_step(step("w", "test.wait")), none());

    watch.ended(done, bound(2000));
    watch.ended(failed, bound(2000));
    running(&queue, hang, bound(2000));
    // The waiting job is cancelled before it starts; the running one after.
    assert!(queue.cancel(waiting));
    assert!(queue.cancel(hang));
    watch.ended(hang, bound(2000));
    watch.ended(waiting, bound(2000));

    use JobState::*;
    assert_eq!(watch.states(done), [Waiting, Running, Done]);
    assert_eq!(watch.states(failed), [Waiting, Running, Failed]);
    assert_eq!(watch.states(hang), [Waiting, Running, Cancelled]);
    assert_eq!(watch.states(waiting), [Waiting, Cancelled]);
}

/// The progress reports of one job, in order, until it ends.
fn reports(watch: &mut Watch, job: mediapp_engine::JobId) -> Vec<ProgressReport> {
    watch.ended(job, bound(5000));
    watch
        .seen
        .iter()
        .filter_map(|event| match event {
            Event::Progress(report) if report.job == job => Some(report.clone()),
            _ => None,
        })
        .collect()
}

fn percent(progress: Progress) -> f64 {
    match progress {
        Progress::Percent(value) => value,
        Progress::Working => panic!("working"),
    }
}

#[test]
fn s003_r14_progress_rate_and_average() {
    // As long as the widest gap allowed here needs for five reports: a slow
    // runner reports less often.
    let ms = |ms: u64| bound(ms).as_millis() as u64;
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("long", "test.wait").set("ms", ms(1200)),
                step("short", "test.wait").set("ms", ms(500)),
                step("both", "test.join")
                    .step_result("first", "long", "text")
                    .step_result("second", "short", "text")
                    .set("ms", ms(300)),
            ],
            vec![],
        ),
        none(),
    );
    let reports = reports(&mut watch, job);
    assert!(reports.len() >= 5, "{} reports", reports.len());

    // Between two and ten a second.
    for pair in reports.windows(2) {
        let gap = pair[1].at - pair[0].at;
        assert!(gap >= Duration::from_millis(100), "{gap:?}");
        assert!(gap <= bound(500), "{gap:?}");
    }
    // Each report lists the running steps; the job's value is the average
    // over all steps, a finished one counting 100 and one not started 0.
    for report in &reports {
        assert_eq!(report.total, 3);
        let running: f64 = report.steps.iter().map(|step| percent(step.progress)).sum();
        let average = (report.done as f64 * 100.0 + running) / 3.0;
        assert!(
            (percent(report.progress) - average).abs() < 1e-9,
            "{report:?}"
        );
        let names: Vec<&str> = report.steps.iter().map(|step| step.step.as_str()).collect();
        match report.done {
            0 => assert_eq!(names, ["long", "short"]),
            1 => assert_eq!(names, ["long"]),
            _ => assert_eq!(names, ["both"]),
        }
    }
    assert!(reports.iter().any(|report| report.done == 1));
    assert!(reports.iter().any(|report| report.done == 2));
}

#[test]
fn s003_r14_working_when_length_unknown() {
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let job = submit_one(
        &queue,
        &workflow(
            vec![],
            vec![
                step("unknown", "test.wait")
                    .set("ms", 700)
                    .set("mode", "working"),
                step("known", "test.wait").set("ms", 300),
            ],
            vec![],
        ),
        none(),
    );
    let reports = reports(&mut watch, job);
    assert!(reports.len() >= 2);
    for report in &reports {
        // Any running step that cannot tell its length makes the job
        // "working", with the count of steps finished.
        assert_eq!(report.progress, Progress::Working);
        assert!(
            report
                .steps
                .iter()
                .any(|step| step.step == "unknown" && step.progress == Progress::Working)
        );
    }
    assert!(
        reports
            .iter()
            .any(|report| report.done == 1 && report.steps.len() == 1)
    );
}

#[test]
fn s003_r14_never_goes_backwards() {
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let job = submit_one(
        &queue,
        &one_step(
            step("back", "test.wait")
                .set("ms", 1200)
                .set("mode", "backwards"),
        ),
        none(),
    );
    let reports = reports(&mut watch, job);
    let steps: Vec<f64> = reports
        .iter()
        .map(|report| percent(report.steps[0].progress))
        .collect();
    // The step itself goes from 80 down to 20...
    assert!(steps.contains(&80.0) && steps.contains(&20.0), "{steps:?}");
    // ...but the job's percentage never goes down.
    let job: Vec<f64> = reports
        .iter()
        .map(|report| percent(report.progress))
        .collect();
    for pair in job.windows(2) {
        assert!(pair[1] >= pair[0], "{job:?}");
    }
    assert_eq!(job.last(), Some(&80.0));
}

#[test]
fn s003_r16_batch_summary() {
    let dir = temp_dir("summary");
    let out = dir.join("out");
    std::fs::create_dir(&out).unwrap();
    let mut photos = files(&dir, &["done.png", "cancelled.png"]);
    photos.insert(1, dir.join("missing.png"));
    let (queue, _) = start(ROOMY);
    let mut watch = Watch::new(&queue);
    let text = workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(&out))
                .set("ms", 400),
        ],
        vec![result("copy", "copy", "file")],
    );
    let submitted = queue
        .submit(&text, given([("photo", Value::Files(photos))]))
        .unwrap();
    let batch = submitted.batch.unwrap();
    let jobs = submitted.jobs;
    running(&queue, jobs[2], bound(1000));
    assert!(queue.cancel(jobs[2]));

    let event = watch.until(bound(3000), |event| matches!(event, Event::BatchEnded(_)));
    let Event::BatchEnded(summary) = event else {
        unreachable!()
    };
    assert_eq!(
        (
            summary.batch,
            summary.done,
            summary.failed,
            summary.cancelled
        ),
        (batch, 1, 1, 1)
    );
    assert_eq!(queue.batch(batch).unwrap().summary, Some(summary));
    let states: Vec<JobState> = jobs
        .iter()
        .map(|job| queue.job(*job).unwrap().state)
        .collect();
    assert_eq!(
        states,
        [JobState::Done, JobState::Failed, JobState::Cancelled]
    );
    // The summary comes once, after the batch's last job ended.
    std::thread::sleep(Duration::from_millis(300));
    watch.drain();
    let summaries = watch
        .seen
        .iter()
        .filter(|event| matches!(event, Event::BatchEnded(_)))
        .count();
    assert_eq!(summaries, 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn s003_r17_session_list() {
    let dir = temp_dir("session");
    let photo = files(&dir, &["photo.png"]).remove(0);
    let (queue, _) = start(ROOMY);
    let copy = workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("copy", "test.copy")
                .input_from("file", "photo")
                .set("folder", text(&dir))
                .set("ms", 100),
        ],
        vec![result("copy", "copy", "file")],
    );
    let done = submit_one(
        &queue,
        &copy,
        given([("photo", Value::File(photo.clone()))]),
    );
    let failed = submit_one(
        &queue,
        &one_step(step("f", "test.fail").set("reason", "cannot-read")),
        none(),
    );
    ended(&queue, done, bound(2000));
    ended(&queue, failed, bound(2000));

    let list = queue.jobs();
    assert_eq!(
        list.iter().map(|record| record.id).collect::<Vec<_>>(),
        [done, failed]
    );
    let done = &list[0];
    assert_eq!(done.state, JobState::Done);
    assert_eq!(done.files(), [photo]);
    assert_eq!(
        done.results["copy"],
        Value::File(dir.join("photo.png.copy"))
    );
    assert!(done.took().unwrap() >= Duration::from_millis(100));
    let failed = &list[1];
    assert_eq!(failed.state, JobState::Failed);
    assert_eq!(failed.failure.as_ref().unwrap().reason, Reason::CannotRead);
    assert!(failed.took().is_some());
    let _ = std::fs::remove_dir_all(dir);
}
