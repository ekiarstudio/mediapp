//! Helpers shared by the engine's tests: building workflows, starting a
//! queue with the test engine, and waiting for jobs.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use mediapp_engine::test_steps::TestEngine;
use mediapp_engine::{Config, Event, JobId, JobRecord, JobState, Limits, Queue, Registry, Value};
use serde_json::{Value as Json, json};

/// Room for every step of these tests to run at once.
pub const ROOMY: Limits = Limits {
    processor: 8,
    graphics: 1,
    network: 4,
};

/// One step at a time of each kind.
pub const ONE_EACH: Limits = Limits {
    processor: 1,
    graphics: 1,
    network: 1,
};

/// A time bound from the spec, widened on CI runners, which are slower and
/// shared. Set here and nowhere else.
pub fn bound(ms: u64) -> Duration {
    let factor = if std::env::var_os("CI").is_some() {
        3
    } else {
        1
    };
    Duration::from_millis(ms * factor)
}

/// A queue with the test engine registered.
pub fn start(limits: Limits) -> (Queue, Arc<TestEngine>) {
    start_with(limits, None)
}

pub fn start_with(
    limits: Limits,
    log: Option<Arc<mediapp_engine::Log>>,
) -> (Queue, Arc<TestEngine>) {
    let engine = Arc::new(TestEngine::new());
    let mut registry = Registry::new();
    registry.register(engine.clone());
    let queue = Queue::start(
        registry,
        Config {
            limits,
            log,
            ..Config::default()
        },
    );
    (queue, engine)
}

/// A step of a workflow, built up setting by setting.
pub struct Step(Json);

pub fn step(id: &str, capability: &str) -> Step {
    Step(json!({ "id": id, "capability": capability, "inputs": {}, "settings": {} }))
}

impl Step {
    /// A setting with a value written in the workflow.
    pub fn set(mut self, name: &str, value: impl Into<Json>) -> Step {
        self.0["settings"][name] = json!({ "value": value.into() });
        self
    }

    /// A setting taken from an input of the workflow.
    pub fn bind(mut self, name: &str, input: &str) -> Step {
        self.0["settings"][name] = json!({ "input": input });
        self
    }

    /// A step input taken from an input of the workflow.
    pub fn input_from(mut self, name: &str, input: &str) -> Step {
        self.0["inputs"][name] = json!({ "input": input });
        self
    }

    /// A step input taken from another step's result.
    pub fn step_result(mut self, name: &str, step: &str, result: &str) -> Step {
        self.0["inputs"][name] = json!({ "step": step, "result": result });
        self
    }
}

pub fn file_input(id: &str, kind: &str, files: &str) -> Json {
    json!({ "id": id, "name": id, "kind": kind, "files": files })
}

pub fn value_input(id: &str, kind: &str) -> Json {
    json!({ "id": id, "name": id, "kind": kind })
}

pub fn result(id: &str, step: &str, result: &str) -> Json {
    json!({ "id": id, "from": { "step": step, "result": result } })
}

/// A workflow file's text.
pub fn workflow(inputs: Vec<Json>, steps: Vec<Step>, results: Vec<Json>) -> String {
    json!({
        "format": "mediapp-workflow",
        "version": 1,
        "readableBy": "0.1.0",
        "name": "Test",
        "inputs": inputs,
        "steps": steps.into_iter().map(|step| step.0).collect::<Vec<_>>(),
        "results": results,
    })
    .to_string()
}

/// A workflow of one step with no inputs and no results.
pub fn one_step(step: Step) -> String {
    workflow(vec![], vec![step], vec![])
}

/// The values given for a workflow's inputs.
pub fn given<const N: usize>(pairs: [(&str, Value); N]) -> BTreeMap<String, Value> {
    pairs
        .into_iter()
        .map(|(id, value)| (id.to_owned(), value))
        .collect()
}

pub fn none() -> BTreeMap<String, Value> {
    BTreeMap::new()
}

/// Submits a workflow that must be accepted and make one job.
pub fn submit_one(queue: &Queue, text: &str, values: BTreeMap<String, Value>) -> JobId {
    let submitted = queue
        .submit(text, values)
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(submitted.jobs.len(), 1);
    submitted.jobs[0]
}

/// Waits until a job has ended, and returns its record.
pub fn ended(queue: &Queue, job: JobId, within: Duration) -> JobRecord {
    let start = Instant::now();
    loop {
        let record = queue.job(job).expect("the job exists");
        if !record.state.is_active() {
            return record;
        }
        assert!(
            start.elapsed() < within,
            "{job} has not ended after {within:?}: {:?}",
            record.state
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Waits until a job is running.
pub fn running(queue: &Queue, job: JobId, within: Duration) {
    let start = Instant::now();
    while queue.job(job).expect("the job exists").state == JobState::Waiting {
        assert!(start.elapsed() < within, "{job} has not started");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Every event received, kept so that a test can wait for one and look
/// back at the others.
pub struct Watch {
    receiver: Receiver<Event>,
    pub seen: Vec<Event>,
}

impl Watch {
    pub fn new(queue: &Queue) -> Watch {
        Watch {
            receiver: queue.watch(),
            seen: Vec::new(),
        }
    }

    /// Waits for an event, seen already or still to come.
    pub fn until(&mut self, within: Duration, wanted: impl Fn(&Event) -> bool) -> Event {
        if let Some(event) = self.seen.iter().find(|event| wanted(event)) {
            return event.clone();
        }
        let deadline = Instant::now() + within;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.receiver.recv_timeout(left) {
                Ok(event) => {
                    self.seen.push(event.clone());
                    if wanted(&event) {
                        return event;
                    }
                }
                Err(RecvTimeoutError::Timeout) => panic!("no such event within {within:?}"),
                Err(RecvTimeoutError::Disconnected) => panic!("the queue stopped"),
            }
        }
    }

    /// Waits for a job's end; the state it ended in and when.
    pub fn ended(&mut self, job: JobId, within: Duration) -> (JobState, Instant) {
        match self.until(within, |event| {
            matches!(event, Event::State { job: id, state, .. } if *id == job && !state.is_active())
        }) {
            Event::State { state, at, .. } => (state, at),
            _ => unreachable!(),
        }
    }

    /// Takes every event that has arrived so far.
    pub fn drain(&mut self) {
        while let Ok(event) = self.receiver.try_recv() {
            self.seen.push(event);
        }
    }

    /// The states reported for a job, in order.
    pub fn states(&self, job: JobId) -> Vec<JobState> {
        self.seen
            .iter()
            .filter_map(|event| match event {
                Event::State { job: id, state, .. } if *id == job => Some(*state),
                _ => None,
            })
            .collect()
    }
}

/// A new empty folder for one test.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mediapp-engine-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is created");
    dir
}

/// A path as a setting's text.
pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
