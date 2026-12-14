//! Output naming and safe writing, through the test capability
//! `test.output` (spec 004: R1 to R11, N2). The tests that need no queue are
//! in `src/output.rs`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::{
    JobRecord, JobState, Limits, Queue, Reason, RetryError, SubmitOptions, Value,
};

/// One input `photo`, one `test.output` step reading it, and its result.
fn single(configure: impl FnOnce(Step) -> Step) -> String {
    workflow(
        vec![file_input("photo", "image", "one")],
        vec![configure(
            step("o", "test.output").input_from("file", "photo"),
        )],
        vec![result("out", "o", "file")],
    )
}

fn plain() -> String {
    single(|step| step.set("ext", "mp4"))
}

fn source(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, "source").unwrap();
    path
}

fn photo(path: &Path) -> std::collections::BTreeMap<String, Value> {
    given([("photo", Value::File(path.to_path_buf()))])
}

/// Runs a workflow that must make one job, and waits for it.
fn run(queue: &Queue, text: &str, values: std::collections::BTreeMap<String, Value>) -> JobRecord {
    let job = submit_one(queue, text, values);
    ended(queue, job, bound(5000))
}

/// The one file a done job reports as its result.
fn made(record: &JobRecord) -> PathBuf {
    assert_eq!(record.state, JobState::Done, "{:?}", record.failure);
    match record.results.get("out") {
        Some(Value::File(path)) => path.clone(),
        other => panic!("no result file: {other:?}"),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| file_name(&entry.unwrap().path()))
        .collect();
    names.sort();
    names
}

/// Waits until something exists, for a test that looks at a job midway.
fn appears(path: &Path) {
    let start = Instant::now();
    while !path.exists() {
        assert!(
            start.elapsed() < bound(3000),
            "{} did not appear",
            path.display()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Whether this file system treats names that differ in case as the same.
fn ignores_case(dir: &Path) -> bool {
    let probe = dir.join("CaseProbe.tmp");
    fs::write(&probe, "").unwrap();
    let same = dir.join("caseprobe.tmp").exists();
    fs::remove_file(probe).unwrap();
    same
}

#[test]
fn s004_r1_output_beside_source() {
    let dir = temp_dir("r1-beside");
    let clip = source(&dir, "clip.mov");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("suffix", "speed_2x"));
    let record = run(&queue, &text, photo(&clip));
    assert_eq!(made(&record), dir.join("clip_speed_2x.mp4"));
    assert_eq!(record.source, Some(clip));
    assert_eq!(names(&dir), ["clip.mov", "clip_speed_2x.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_step_without_suffix_adds_nothing() {
    let dir = temp_dir("r2-nosuffix");
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip.mp4"));
    let _ = fs::remove_dir_all(dir);
}

/// `a` writes a scratch file with a suffix; `b` and `c` read it.
fn chain(b: impl FnOnce(Step) -> Step, c: Option<&dyn Fn(Step) -> Step>) -> String {
    let a = step("a", "test.output")
        .input_from("file", "photo")
        .set("mode", "scratch")
        .set("ext", "mp4")
        .set("suffix", "speed_2x");
    let b = b(step("b", "test.output").step_result("file", "a", "file"));
    let mut steps = vec![a, b];
    let mut results = vec![result("out", "b", "file")];
    if let Some(c) = c {
        steps.push(c(step("c", "test.output").step_result("file", "a", "file")));
        results.push(result("other", "c", "file"));
    }
    workflow(vec![file_input("photo", "image", "one")], steps, results)
}

#[test]
fn s004_r2_suffixes_in_step_order() {
    let dir = temp_dir("r2-order");
    let (queue, _) = start(ROOMY);
    let text = chain(|b| b.set("ext", "mp4").set("suffix", "muted"), None);
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip_speed_2x_muted.mp4"));
    // The scratch file of the first step is gone: only the source and the
    // final result remain.
    assert_eq!(names(&dir), ["clip.mov", "clip_speed_2x_muted.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_chained_steps_name_has_no_intermediate_number() {
    let dir = temp_dir("r2-chain-number");
    // The name the first step would have if it were final already exists.
    fs::write(dir.join("clip_speed_2x.mp4"), "theirs").unwrap();
    let (queue, _) = start(ROOMY);
    let text = chain(|b| b.set("ext", "mp4").set("suffix", "muted"), None);
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip_speed_2x_muted.mp4"));
    assert_eq!(fs::read(dir.join("clip_speed_2x.mp4")).unwrap(), b"theirs");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_scratch_without_suffix_does_not_number_the_final_name() {
    let dir = temp_dir("r2-scratch-same");
    let (queue, _) = start(ROOMY);
    // The last step has no suffix, so the final name is the scratch's name
    // without its unfinished ending: it must not become "(2)".
    let text = chain(|b| b.set("ext", "mp4"), None);
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip_speed_2x.mp4"));
    assert_eq!(names(&dir), ["clip.mov", "clip_speed_2x.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_sibling_branches_do_not_share_suffixes() {
    let dir = temp_dir("r2-siblings");
    let (queue, _) = start(ROOMY);
    let text = chain(
        |b| b.set("ext", "mp4").set("suffix", "muted"),
        Some(&|c| c.set("ext", "mp4").set("suffix", "gray")),
    );
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(record.state, JobState::Done, "{:?}", record.failure);
    let path = |id: &str| match &record.results[id] {
        Value::File(path) => file_name(path),
        other => panic!("{other:?}"),
    };
    assert_eq!(path("out"), "clip_speed_2x_muted.mp4");
    assert_eq!(path("other"), "clip_speed_2x_gray.mp4");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_typed_name_used() {
    let dir = temp_dir("r2-typed");
    let (queue, _) = start(ROOMY);
    // The typed name is cleaned and takes no suffix.
    let text = single(|step| {
        step.set("ext", "mp4")
            .set("suffix", "speed_2x")
            .set("name", "My: Movie?")
    });
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("My_ Movie_.mp4"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_scratch_step_cannot_write_a_named_output() {
    let dir = temp_dir("r2-scratch-misuse");
    let (queue, _) = start(ROOMY);
    // The first step feeds the second but asks for a named output.
    let text = chain(|b| b.set("ext", "mp4"), None).replace("\"scratch\"", "\"final\"");
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(record.state, JobState::Failed);
    assert_eq!(record.failure.as_ref().unwrap().reason, Reason::Other);
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_source_is_the_input_that_made_the_batch() {
    let dir = temp_dir("r2-source-batch");
    let overlay = source(&dir, "overlay.png");
    let first = source(&dir, "first.mov");
    let second = source(&dir, "second.mov");
    let (queue, _) = start(ROOMY);
    let text = workflow(
        vec![
            file_input("overlay", "image", "one"),
            file_input("photos", "image", "one"),
        ],
        vec![
            step("o", "test.output")
                .input_from("file", "photos")
                .set("ext", "mp4"),
        ],
        vec![result("out", "o", "file")],
    );
    let submitted = queue
        .submit(
            &text,
            given([
                ("overlay", Value::File(overlay)),
                ("photos", Value::Files(vec![first, second])),
            ]),
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 2);
    for job in submitted.jobs {
        assert_eq!(ended(&queue, job, bound(5000)).state, JobState::Done);
    }
    assert_eq!(
        names(&dir),
        [
            "first.mov",
            "first.mp4",
            "overlay.png",
            "second.mov",
            "second.mp4"
        ]
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_source_is_the_first_file_input_in_workflow_order() {
    let dir = temp_dir("r2-source-first");
    let (queue, _) = start(ROOMY);
    // "zeta" comes first in the workflow, though "alpha" sorts first.
    let text = workflow(
        vec![
            file_input("zeta", "image", "one"),
            file_input("alpha", "image", "one"),
        ],
        vec![
            step("o", "test.output")
                .input_from("file", "alpha")
                .set("ext", "mp4"),
        ],
        vec![result("out", "o", "file")],
    );
    let record = run(
        &queue,
        &text,
        given([
            ("alpha", Value::File(source(&dir, "alpha.mov"))),
            ("zeta", Value::File(source(&dir, "zeta.mov"))),
        ]),
    );
    assert_eq!(made(&record), dir.join("zeta.mp4"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r2_edge_names_from_the_source() {
    let dir = temp_dir("r2-edges");
    let (queue, _) = start(ROOMY);
    let cases = [
        // Only the last extension goes.
        ("my.holiday.mov", "my.holiday.mp4"),
        // A source without an extension gets the output's.
        ("clip", "clip.mp4"),
        // A number already in the name is part of it.
        ("clip (2).mov", "clip (2).mp4"),
    ];
    for (given_name, expected) in cases {
        let record = run(&queue, &plain(), photo(&source(&dir, given_name)));
        assert_eq!(file_name(&made(&record)), expected);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r3_clash_gets_next_number() {
    let dir = temp_dir("r3-clash");
    let clip = source(&dir, "clip.mov");
    fs::write(dir.join("clip.mp4"), "theirs").unwrap();
    let (queue, _) = start(ROOMY);
    let first = run(&queue, &plain(), photo(&clip));
    assert_eq!(made(&first), dir.join("clip (2).mp4"));
    let second = run(&queue, &plain(), photo(&clip));
    assert_eq!(made(&second), dir.join("clip (3).mp4"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r3_existing_file_unchanged() {
    let dir = temp_dir("r3-unchanged");
    let clip = source(&dir, "clip.mov");
    fs::write(dir.join("clip.mp4"), "theirs").unwrap();
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&clip));
    assert_eq!(made(&record), dir.join("clip (2).mp4"));
    assert_eq!(fs::read(dir.join("clip.mp4")).unwrap(), b"theirs");
    assert_eq!(fs::read(&clip).unwrap(), b"source");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r3_folder_with_the_name_counts_as_taken() {
    let dir = temp_dir("r3-folder");
    fs::create_dir(dir.join("clip.mp4")).unwrap();
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip (2).mp4"));
    assert!(dir.join("clip.mp4").is_dir());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r3_case_only_clash() {
    let dir = temp_dir("r3-case");
    fs::write(dir.join("CLIP.MP4"), "theirs").unwrap();
    let insensitive = ignores_case(&dir);
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&source(&dir, "clip.mov")));
    // Names are compared as this file system compares them (S004-N2).
    let expected = if insensitive {
        "clip (2).mp4"
    } else {
        "clip.mp4"
    };
    assert_eq!(file_name(&made(&record)), expected);
    assert_eq!(fs::read(dir.join("CLIP.MP4")).unwrap(), b"theirs");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_n2_case_comparison_follows_the_file_system() {
    let dir = temp_dir("n2-case");
    let insensitive = ignores_case(&dir);
    // The defaults: insensitive on Windows, sensitive on Linux; macOS may be
    // either, so it is only checked against the file system itself.
    if cfg!(windows) {
        assert!(insensitive);
    }
    if cfg!(target_os = "linux") {
        assert!(!insensitive);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r4_part_name_while_writing() {
    let dir = temp_dir("r4-part");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("ms", 600));
    let job = submit_one(&queue, &text, photo(&source(&dir, "clip.mov")));
    appears(&dir.join("clip.mp4.part"));
    // Unfinished: only the unfinished name exists.
    assert!(!dir.join("clip.mp4").exists());
    let record = ended(&queue, job, bound(5000));
    assert_eq!(made(&record), dir.join("clip.mp4"));
    assert_eq!(names(&dir), ["clip.mov", "clip.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r4_leftover_part_makes_the_number_taken() {
    let dir = temp_dir("r4-leftover");
    // A file left by an app that ended while writing.
    fs::write(dir.join("clip.mp4.part"), "unfinished").unwrap();
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&source(&dir, "clip.mov")));
    assert_eq!(made(&record), dir.join("clip (2).mp4"));
    assert_eq!(fs::read(dir.join("clip.mp4.part")).unwrap(), b"unfinished");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r4_cancelled_job_leaves_no_part() {
    let dir = temp_dir("r4-cancel");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("mode", "hold"));
    let job = submit_one(&queue, &text, photo(&source(&dir, "clip.mov")));
    appears(&dir.join("clip.mp4.part"));
    assert!(queue.cancel(job));
    let record = ended(&queue, job, bound(5000));
    assert_eq!(record.state, JobState::Cancelled);
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r5_final_name_taken_during_job() {
    let dir = temp_dir("r5-taken");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("ms", 600));
    let job = submit_one(&queue, &text, photo(&source(&dir, "clip.mov")));
    appears(&dir.join("clip.mp4.part"));
    // Someone makes the final name while the job runs.
    fs::write(dir.join("clip.mp4"), "theirs").unwrap();
    let record = ended(&queue, job, bound(5000));
    assert_eq!(made(&record), dir.join("clip (2).mp4"));
    assert_eq!(fs::read(dir.join("clip.mp4")).unwrap(), b"theirs");
    assert_eq!(
        names(&dir),
        ["clip (2).mp4", "clip.mov", "clip.mp4"],
        "the unfinished file is gone"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r5_finished_job_does_not_remove_files_it_no_longer_owns() {
    let dir = temp_dir("r5-owned");
    let (queue, _) = start(ROOMY);
    let first = run(&queue, &plain(), photo(&source(&dir, "clip.mov")));
    let second = run(&queue, &plain(), photo(&dir.join("clip.mov")));
    // Two done jobs, two results, none removed by the other's end.
    assert_eq!(made(&first), dir.join("clip.mp4"));
    assert_eq!(made(&second), dir.join("clip (2).mp4"));
    assert_eq!(names(&dir), ["clip (2).mp4", "clip.mov", "clip.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r6_batch_destination_used() {
    let dir = temp_dir("r6-destination");
    let out = dir.join("out");
    fs::create_dir(&out).unwrap();
    let (queue, _) = start(ROOMY);
    let clip = source(&dir, "clip.mov");
    let submitted = queue
        .submit_with(
            &plain(),
            photo(&clip),
            SubmitOptions {
                destination: Some(out.clone()),
            },
        )
        .unwrap();
    let record = ended(&queue, submitted.jobs[0], bound(5000));
    assert_eq!(made(&record), out.join("clip.mp4"));
    assert_eq!(record.destination, Some(out));
    assert_eq!(names(&dir), ["clip.mov", "out"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r6_destination_applies_to_every_job_of_the_batch() {
    let dir = temp_dir("r6-every");
    let out = dir.join("out");
    fs::create_dir(&out).unwrap();
    let (queue, _) = start(ROOMY);
    let clips: Vec<PathBuf> = ["a.mov", "b.mov", "c.mov"]
        .iter()
        .map(|name| source(&dir, name))
        .collect();
    let submitted = queue
        .submit_with(
            &plain(),
            given([("photo", Value::Files(clips))]),
            SubmitOptions {
                destination: Some(out.clone()),
            },
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 3);
    for job in submitted.jobs {
        assert_eq!(ended(&queue, job, bound(5000)).state, JobState::Done);
    }
    assert_eq!(names(&out), ["a.mp4", "b.mp4", "c.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

/// A workflow whose job has no input file: the first step writes a file
/// that the second step names an output for.
fn without_source(dir: &Path) -> String {
    workflow(
        vec![],
        vec![
            step("w", "test.write").set("path", text(&dir.join("made.png"))),
            step("o", "test.output")
                .step_result("file", "w", "file")
                .set("ext", "png"),
        ],
        vec![result("out", "o", "file")],
    )
}

#[test]
fn s004_r6_destination_without_source_uses_the_name_output() {
    let dir = temp_dir("r6-nosource");
    let work = temp_dir("r6-nosource-work");
    let (queue, _) = start(ROOMY);
    let submitted = queue
        .submit_with(
            &without_source(&work),
            none(),
            SubmitOptions {
                destination: Some(dir.clone()),
            },
        )
        .unwrap();
    let record = ended(&queue, submitted.jobs[0], bound(5000));
    assert_eq!(made(&record), dir.join("output.png"));
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(work);
}

#[test]
fn s004_r7_missing_destination_fails_naming_folder() {
    let dir = temp_dir("r7-missing");
    let gone = dir.join("gone");
    let (queue, _) = start(ROOMY);
    let submitted = queue
        .submit_with(
            &plain(),
            photo(&source(&dir, "clip.mov")),
            SubmitOptions {
                destination: Some(gone.clone()),
            },
        )
        .unwrap();
    let record = ended(&queue, submitted.jobs[0], bound(5000));
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::CannotWrite);
    assert_eq!(failure.file, Some(gone));
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r7_destination_that_is_a_file_fails_naming_it() {
    let dir = temp_dir("r7-file");
    let not_a_folder = source(&dir, "not-a-folder");
    let (queue, _) = start(ROOMY);
    let submitted = queue
        .submit_with(
            &plain(),
            photo(&source(&dir, "clip.mov")),
            SubmitOptions {
                destination: Some(not_a_folder.clone()),
            },
        )
        .unwrap();
    let failure = ended(&queue, submitted.jobs[0], bound(5000))
        .failure
        .unwrap();
    assert_eq!(failure.reason, Reason::CannotWrite);
    assert_eq!(failure.file, Some(not_a_folder));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r7_no_source_and_no_destination_fails() {
    let dir = temp_dir("r7-nothing");
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &without_source(&dir), none());
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::CannotWrite);
    assert!(failure.text.contains("no source file and no destination"));
    // The step that ran first made a file of its own, which was removed.
    assert!(names(&dir).is_empty(), "{:?}", names(&dir));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r7_retry_with_destination_succeeds() {
    let dir = temp_dir("r7-retry");
    let work = temp_dir("r7-retry-work");
    let (queue, _) = start(ROOMY);
    let failed = submit_one(&queue, &without_source(&work), none());
    assert_eq!(ended(&queue, failed, bound(5000)).state, JobState::Failed);
    let retried = queue.retry_with(failed, Some(dir.clone())).unwrap();
    let record = ended(&queue, retried, bound(5000));
    assert_eq!(made(&record), dir.join("output.png"));
    assert_eq!(record.retry_of, Some(failed));
    // A retry without one keeps the job's own, which is none here.
    let again = queue.retry(failed).unwrap();
    assert_eq!(ended(&queue, again, bound(5000)).state, JobState::Failed);
    assert_eq!(
        queue.retry_with(mediapp_engine::JobId(9999), None),
        Err(RetryError::NoSuchJob)
    );
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(work);
}

#[cfg(unix)]
fn set_mode(dir: &Path, mode: u32) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(mode)).is_ok()
}

#[cfg(not(unix))]
fn set_mode(_dir: &Path, _mode: u32) -> bool {
    false
}

/// Stops writes into a folder; false where this system cannot.
fn lock_folder(dir: &Path) -> bool {
    let locked = if cfg!(windows) {
        Command::new("icacls")
            .arg(dir)
            .args(["/deny", "*S-1-1-0:(WD,AD)"])
            .output()
            .is_ok_and(|output| output.status.success())
    } else {
        set_mode(dir, 0o555)
    };
    // A user who may write anyway (root) cannot test this.
    let probe = dir.join("probe.tmp");
    if fs::write(&probe, "").is_ok() {
        let _ = fs::remove_file(probe);
        unlock_folder(dir);
        return false;
    }
    locked
}

fn unlock_folder(dir: &Path) {
    if cfg!(windows) {
        let _ = Command::new("icacls")
            .arg(dir)
            .args(["/remove:d", "*S-1-1-0"])
            .output();
    } else {
        set_mode(dir, 0o755);
    }
}

#[test]
fn s004_r7_unwritable_folder_fails_before_any_file() {
    let dir = temp_dir("r7-readonly");
    let clip = source(&dir, "clip.mov");
    if !lock_folder(&dir) {
        eprintln!("skipped: this system cannot make a folder that refuses writes");
        let _ = fs::remove_dir_all(dir);
        return;
    }
    let (queue, _) = start(ROOMY);
    let record = run(&queue, &plain(), photo(&clip));
    unlock_folder(&dir);
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::CannotWrite);
    assert_eq!(failure.file, Some(dir.clone()));
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}

/// The length of a file name in what the file system limits.
fn length(name: &str) -> usize {
    if cfg!(windows) {
        name.encode_utf16().count()
    } else {
        name.len()
    }
}

#[test]
fn s004_r8_long_name_shortened() {
    let dir = temp_dir("r8-long");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("name", "é".repeat(400)));
    let clip = source(&dir, "clip.mov");
    let first = made(&run(&queue, &text, photo(&clip)));
    let second = made(&run(&queue, &text, photo(&clip)));
    let (first, second) = (file_name(&first), file_name(&second));
    assert!(length(&first) <= 255, "{}", length(&first));
    assert!(first.ends_with("é.mp4"), "{first}");
    // The number and the extension stay whole when the name is cut.
    assert!(length(&second) <= 255, "{}", length(&second));
    assert!(second.ends_with(" (2).mp4"), "{second}");
    assert_ne!(first, second);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r8_name_that_cannot_fit_fails_the_job() {
    let dir = temp_dir("r8-nofit");
    let (queue, _) = start(ROOMY);
    let text = single(|step| step.set("ext", "mp4").set("suffix", "s".repeat(300)));
    let record = run(&queue, &text, photo(&source(&dir, "clip.mov")));
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.unwrap();
    assert_eq!(failure.reason, Reason::CannotWrite);
    assert_eq!(failure.file, Some(dir.clone()));
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r9_same_name_as_input_numbered() {
    let dir = temp_dir("r9-same");
    let clip = source(&dir, "clip.png");
    let (queue, _) = start(ROOMY);
    // PNG to PNG: the name rule gives the input's own name.
    let text = single(|step| step.set("ext", "png"));
    let record = run(&queue, &text, photo(&clip));
    assert_eq!(made(&record), dir.join("clip (2).png"));
    assert_eq!(fs::read(&clip).unwrap(), b"source");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r10_parallel_jobs_get_different_names() {
    let dir = temp_dir("r10-parallel");
    let sources = temp_dir("r10-parallel-sources");
    let (queue, _) = start(Limits {
        processor: 16,
        ..ROOMY
    });
    // Twenty-four sources with one name, from different folders, into one.
    let clips: Vec<PathBuf> = (0..24)
        .map(|n| {
            let folder = sources.join(n.to_string());
            fs::create_dir(&folder).unwrap();
            source(&folder, "clip.mov")
        })
        .collect();
    let text = single(|step| step.set("ext", "mp4").set("ms", 50));
    let submitted = queue
        .submit_with(
            &text,
            given([("photo", Value::Files(clips))]),
            SubmitOptions {
                destination: Some(dir.clone()),
            },
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 24);
    let mut results = Vec::new();
    for job in submitted.jobs {
        results.push(made(&ended(&queue, job, bound(10_000))));
    }
    results.sort();
    results.dedup();
    assert_eq!(results.len(), 24, "two outputs got the same name");
    // Every file is there, none unfinished.
    assert_eq!(names(&dir).len(), 24);
    assert!(names(&dir).iter().all(|name| !name.ends_with(".part")));
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(sources);
}

#[test]
fn s004_r2_retry_keeps_the_batch_source() {
    let dir = temp_dir("r2-retry-source");
    let out = dir.join("out");
    let overlay = source(&dir, "overlay.png");
    let first = source(&dir, "first.mov");
    let second = source(&dir, "second.mov");
    let (queue, _) = start(ROOMY);
    let text = workflow(
        vec![
            file_input("overlay", "image", "one"),
            file_input("photos", "image", "one"),
        ],
        vec![
            step("o", "test.output")
                .input_from("file", "photos")
                .set("ext", "mp4"),
        ],
        vec![result("out", "o", "file")],
    );
    // The folder does not exist yet, so both jobs fail.
    let submitted = queue
        .submit_with(
            &text,
            given([
                ("overlay", Value::File(overlay)),
                ("photos", Value::Files(vec![first, second])),
            ]),
            SubmitOptions {
                destination: Some(out.clone()),
            },
        )
        .unwrap();
    for job in &submitted.jobs {
        assert_eq!(ended(&queue, *job, bound(5000)).state, JobState::Failed);
    }
    fs::create_dir(&out).unwrap();
    // A retry keeps the job's own destination and its source.
    let retried = queue.retry(submitted.jobs[1]).unwrap();
    let record = ended(&queue, retried, bound(5000));
    assert_eq!(made(&record), out.join("second.mp4"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s004_r5_output_removed_when_its_job_is_cancelled_later() {
    let dir = temp_dir("r5-cancel-later");
    let (queue, _) = start(ROOMY);
    // The first step finishes its output; the second waits to be cancelled.
    let text = workflow(
        vec![file_input("photo", "image", "one")],
        vec![
            step("a", "test.output")
                .input_from("file", "photo")
                .set("ext", "mp4")
                .set("suffix", "a"),
            step("b", "test.output")
                .step_result("file", "a", "file")
                .set("mode", "hold")
                .set("ext", "mp4")
                .set("suffix", "b"),
        ],
        // The first step gives a result too, so it writes a named output.
        vec![result("mid", "a", "file"), result("out", "b", "file")],
    );
    let job = submit_one(&queue, &text, photo(&source(&dir, "clip.mov")));
    appears(&dir.join("clip_a_b.mp4.part"));
    assert!(dir.join("clip_a.mp4").exists());
    assert!(queue.cancel(job));
    ended(&queue, job, bound(5000));
    assert_eq!(names(&dir), ["clip.mov"]);
    let _ = fs::remove_dir_all(dir);
}
