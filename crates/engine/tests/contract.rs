//! The engine contract and the registry (spec 003: R2, R10, R30).

mod common;

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use common::*;
use mediapp_engine::test_steps::TestEngine;
use mediapp_engine::workflow::{CapabilityDescription, Catalog, Unavailable, Work, read, write};
use mediapp_engine::{
    Config, Engine, JobState, Outputs, Queue, Registry, StepContext, StepError, StepRun, Value,
};

#[test]
fn s003_r2_engine_swap_keeps_workflow_file() {
    let dir = temp_dir("swap");
    let path = dir.join("greeting.json");
    let text = workflow(
        vec![],
        vec![step("hello", "test.wait").set("text", "hello")],
        vec![result("greeting", "hello", "text")],
    );
    // The file as the app writes it.
    let stored = write(&read(&text).unwrap());
    std::fs::write(&path, &stored).unwrap();

    let (queue, first) = start(ROOMY);
    let run = |queue: &Queue| {
        let text = std::fs::read_to_string(&path).unwrap();
        let job = submit_one(queue, &text, none());
        ended(queue, job, bound(2000))
    };
    let before = run(&queue);
    assert_eq!(before.state, JobState::Done);

    // A second engine for the same capabilities becomes the default.
    let second = Arc::new(TestEngine::second());
    queue.register(second.clone());
    let engine = queue.registry().engine("test.wait").cloned().unwrap();
    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&engine),
        Arc::as_ptr(&second)
    ));
    let after = run(&queue);
    assert_eq!(after.state, JobState::Done);

    assert_eq!((first.runs(), second.runs()), (1, 1));
    assert_eq!(after.results, before.results);
    assert_eq!(
        after.results.get("greeting"),
        Some(&Value::Text("hello".into()))
    );
    // The workflow names the capability only, so the file is unchanged.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), stored);
    assert!(!stored.contains("first") && !stored.contains("second"));
    let _ = std::fs::remove_dir_all(dir);
}

/// An engine whose capability does not declare its kind of work.
struct Plain {
    capabilities: Vec<CapabilityDescription>,
}

impl Engine for Plain {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _: &str) -> Result<(), Unavailable> {
        Ok(())
    }

    fn run(&self, _: &StepRun, _: &StepContext) -> Result<Outputs, StepError> {
        thread::sleep(Duration::from_millis(150));
        Ok(Outputs::new())
    }
}

#[test]
fn s003_r10_undeclared_kind_is_processor() {
    let plain = Arc::new(Plain {
        capabilities: vec![CapabilityDescription::new("plain.step")],
    });
    let mut registry = Registry::new();
    registry.register(plain);
    registry.register(Arc::new(TestEngine::new()));
    assert_eq!(registry.work("plain.step"), Some(Work::Processor));
    assert_eq!(registry.work("test.graphics"), Some(Work::Graphics));
    assert_eq!(registry.work("test.network"), Some(Work::Network));

    // With one processor step at a time and room for other kinds, two
    // undeclared steps never run together.
    let queue = Queue::start(
        registry,
        Config {
            limits: mediapp_engine::Limits {
                processor: 1,
                graphics: 4,
                network: 4,
            },
            ..Config::default()
        },
    );
    let text = one_step(step("p", "plain.step"));
    let first = submit_one(&queue, &text, none());
    let second = submit_one(&queue, &text, none());
    let first = ended(&queue, first, bound(2000));
    let second = ended(&queue, second, bound(2000));
    assert_eq!(
        (first.state, second.state),
        (JobState::Done, JobState::Done)
    );
    assert!(second.steps[0].handed_off_at.unwrap() >= first.steps[0].ended_at.unwrap());
}

/// The features `cargo tree` shows for the engine crate in a package's
/// normal build (no dev-dependencies).
fn engine_features(package: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new(env!("CARGO"))
        .current_dir(root)
        .args([
            "tree",
            "--locked",
            "--package",
            package,
            "--edges",
            "normal,build",
            "--prefix",
            "none",
            "--format",
            "{p} [{f}]",
        ])
        .output()
        .expect("cargo runs");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter(|line| line.starts_with("mediapp-engine "))
        .map(str::to_owned)
        .collect()
}

#[test]
fn s003_r30_release_knows_no_test_steps() {
    // The engine's normal build has no test steps: only its
    // dev-dependencies turn them on.
    let mut lines = engine_features("mediapp-engine");
    assert!(!lines.is_empty());
    // Nor does the app's normal build, whatever path brings in the engine.
    lines.extend(engine_features("mediapp"));
    for line in lines {
        assert!(!line.contains("test-steps"), "{line}");
    }

    // Without the test engine, a test step is an unknown capability (R5).
    let registry = Registry::new();
    assert!(registry.description("test.wait").is_none());
    let queue = Queue::start(registry, Config::default());
    let error = queue
        .submit(&one_step(step("w", "test.wait")), none())
        .unwrap_err();
    assert!(
        error.to_string().contains("\"test.wait\" is not known"),
        "{error}"
    );
    assert!(queue.jobs().is_empty());
}
