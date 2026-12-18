//! The job queue: what callers see. One scheduler thread owns every job;
//! each call sends it a message and waits only for it to read the message
//! and answer, never for a step or a disk (S003-R8, R13 to R20).

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use mediapp_workflow::{Work, Workflow, read};

use crate::output;
use crate::scheduler::{Message, NewJob, Scheduler};
use crate::submit::prepare;
use crate::{Engine, Log, Progress, Reason, Registry, SubmitError, Value};

/// A job, numbered in the order jobs were added: a smaller id was added
/// earlier (S003-R10).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct JobId(pub u64);

/// The jobs made from one submission of several files (S003-R9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BatchId(pub u64);

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "job {}", self.0)
    }
}

impl fmt::Display for BatchId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "batch {}", self.0)
    }
}

/// The states of a job, in the order a job goes through them (S003-R13).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum JobState {
    /// Until its first step starts.
    Waiting,
    Running,
    Done,
    Failed,
    Cancelled,
}

impl JobState {
    /// True for a job that is waiting or running.
    pub fn is_active(self) -> bool {
        matches!(self, JobState::Waiting | JobState::Running)
    }
}

/// How many steps of each kind of work run at once (S003-R10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub processor: usize,
    pub graphics: usize,
    pub network: usize,
}

/// The limits for a computer with this many logical processors: half of
/// them, rounded down and at least one, for processor work; one for the
/// graphics card; four for the network (S003-R10).
pub fn limits_for(logical_processors: usize) -> Limits {
    Limits {
        processor: (logical_processors / 2).max(1),
        graphics: 1,
        network: 4,
    }
}

impl Limits {
    /// The limits for this computer.
    pub fn for_this_computer() -> Limits {
        limits_for(thread::available_parallelism().map_or(1, |count| count.get()))
    }

    /// The limit of one kind of work.
    pub fn of(&self, work: Work) -> usize {
        match work {
            Work::Processor => self.processor,
            Work::Graphics => self.graphics,
            Work::Network => self.network,
        }
    }
}

/// How the queue runs.
#[derive(Clone, Debug)]
pub struct Config {
    pub limits: Limits,
    /// Where failures and files that could not be removed are written
    /// (S003-R23); none in tests that do not look at it.
    pub log: Option<Arc<Log>>,
    /// How often each running job's progress is sent (S003-R14).
    pub progress_every: Duration,
    /// How long after a cancel or a failure a job is reported ended even if
    /// a step has not stopped yet (S003-R18, R21).
    pub stop_wait: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            limits: Limits::for_this_computer(),
            log: None,
            progress_every: Duration::from_millis(250),
            stop_wait: Duration::from_millis(800),
        }
    }
}

/// Why a job failed (S003-R21).
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    /// The step's id in its workflow.
    pub step: String,
    pub capability: String,
    /// The file concerned: the one the step named, or else the job's first
    /// input file; none for a job without files.
    pub file: Option<PathBuf>,
    pub reason: Reason,
    /// The engine's own text, for the log.
    pub text: String,
}

/// When one step of a job became ready, was handed to its engine and ended
/// (S003-N1).
#[derive(Clone, Debug, PartialEq)]
pub struct StepRecord {
    pub id: String,
    pub ready_at: Option<Instant>,
    pub handed_off_at: Option<Instant>,
    pub ended_at: Option<Instant>,
}

/// What the queue keeps of a job for the session (S003-R17).
#[derive(Clone, Debug)]
pub struct JobRecord {
    pub id: JobId,
    pub batch: Option<BatchId>,
    /// The job this one retries (S003-R20).
    pub retry_of: Option<JobId>,
    pub state: JobState,
    /// The job's own copy of the workflow and the values given (S003-R8).
    pub workflow: Arc<Workflow>,
    pub values: Arc<BTreeMap<String, Value>>,
    /// The file that names the job's outputs (S004-R2).
    pub source: Option<PathBuf>,
    /// The folder the job's outputs go to instead of the source's folder
    /// (S004-R6).
    pub destination: Option<PathBuf>,
    /// The final results of a done job (S003-R15).
    pub results: BTreeMap<String, Value>,
    pub failure: Option<Failure>,
    pub added_at: Instant,
    pub started_at: Option<Instant>,
    pub ended_at: Option<Instant>,
    pub steps: Vec<StepRecord>,
}

impl JobRecord {
    /// The input files the job was given.
    pub fn files(&self) -> Vec<PathBuf> {
        self.values
            .values()
            .flat_map(|value| value.paths().iter().cloned())
            .collect()
    }

    /// How long the job took, from its first step to its end; for a job
    /// that ended before starting, from when it was added.
    pub fn took(&self) -> Option<Duration> {
        self.ended_at
            .map(|end| end.duration_since(self.started_at.unwrap_or(self.added_at)))
    }
}

/// What a submission may ask for besides the workflow and its values.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SubmitOptions {
    /// One folder for the outputs of every job of the submission, used
    /// instead of each source's folder (S004-R6).
    pub destination: Option<PathBuf>,
}

/// The jobs one submission made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Submitted {
    /// Present when several files made one job each (S003-R9).
    pub batch: Option<BatchId>,
    pub jobs: Vec<JobId>,
}

/// How a batch's jobs ended (S003-R16).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BatchSummary {
    pub batch: BatchId,
    pub done: usize,
    pub failed: usize,
    pub cancelled: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchRecord {
    pub id: BatchId,
    pub jobs: Vec<JobId>,
    /// Present once every job of the batch has ended.
    pub summary: Option<BatchSummary>,
}

/// One running step in a progress report.
#[derive(Clone, Debug, PartialEq)]
pub struct StepProgress {
    pub step: String,
    pub progress: Progress,
}

/// A running job's progress (S003-R14).
#[derive(Clone, Debug, PartialEq)]
pub struct ProgressReport {
    pub job: JobId,
    /// When the scheduler made the report.
    pub at: Instant,
    /// Every step running now.
    pub steps: Vec<StepProgress>,
    /// Steps finished, of the total.
    pub done: usize,
    pub total: usize,
    /// The average over all steps, never going down; working if a running
    /// step cannot tell its length.
    pub progress: Progress,
}

/// What watchers are told.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// A job's state changed (S003-R13).
    State {
        job: JobId,
        state: JobState,
        at: Instant,
    },
    Progress(ProgressReport),
    /// Every job of a batch has ended (S003-R16).
    BatchEnded(BatchSummary),
}

/// Why a retry was refused (S003-R20).
#[derive(Clone, Debug, PartialEq)]
pub enum RetryError {
    NoSuchJob,
    /// Only a failed or cancelled job is retried.
    NotFailedOrCancelled(JobState),
    /// The job's workflow does not pass the check against the engines set
    /// now (S003-R5).
    Refused(SubmitError),
}

impl fmt::Display for RetryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RetryError::NoSuchJob => write!(f, "There is no such job."),
            RetryError::NotFailedOrCancelled(state) => {
                write!(
                    f,
                    "Only a failed or cancelled job can be retried; this one is {state:?}."
                )
            }
            RetryError::Refused(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for RetryError {}

/// The one job queue of the app (article IV).
pub struct Queue {
    sender: Sender<Message>,
    registry: Arc<Mutex<Arc<Registry>>>,
    thread: Option<JoinHandle<()>>,
}

impl Queue {
    /// Starts the scheduler thread.
    pub fn start(registry: Registry, config: Config) -> Queue {
        let (sender, receiver) = mpsc::channel();
        let registry = Arc::new(Mutex::new(Arc::new(registry)));
        let scheduler = Scheduler::new(receiver, sender.clone(), Arc::clone(&registry), config);
        let thread = thread::Builder::new()
            .name("mediapp-queue".into())
            .spawn(move || scheduler.run())
            .expect("the queue's thread starts");
        Queue {
            sender,
            registry,
            thread: Some(thread),
        }
    }

    /// The engines set now.
    pub fn registry(&self) -> Arc<Registry> {
        Arc::clone(
            &self
                .registry
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()),
        )
    }

    /// Makes the engine the default for every capability it runs. Jobs
    /// already added keep the engines they were added with.
    pub fn register(&self, engine: Arc<dyn Engine>) {
        let mut current = self
            .registry
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut registry = Registry::clone(&current);
        registry.register(engine);
        *current = Arc::new(registry);
    }

    /// Reads a workflow file's text and submits it (S003-R5, R8).
    pub fn submit(
        &self,
        workflow: &str,
        values: BTreeMap<String, Value>,
    ) -> Result<Submitted, SubmitError> {
        self.submit_with(workflow, values, SubmitOptions::default())
    }

    /// Like [`Queue::submit`], with a destination folder for the batch
    /// (S004-R6).
    pub fn submit_with(
        &self,
        workflow: &str,
        values: BTreeMap<String, Value>,
        options: SubmitOptions,
    ) -> Result<Submitted, SubmitError> {
        let workflow = read(workflow)?;
        self.submit_workflow_with(&workflow, values, options)
    }

    /// Checks a workflow and the values given for its inputs, then adds one
    /// job per file of the input that makes a batch, or one job, and answers
    /// at once. A refusal adds nothing (S003-R5, R8, R9).
    pub fn submit_workflow(
        &self,
        workflow: &Workflow,
        values: BTreeMap<String, Value>,
    ) -> Result<Submitted, SubmitError> {
        self.submit_workflow_with(workflow, values, SubmitOptions::default())
    }

    /// Like [`Queue::submit_workflow`], with a destination folder for the
    /// batch (S004-R6).
    pub fn submit_workflow_with(
        &self,
        workflow: &Workflow,
        values: BTreeMap<String, Value>,
        options: SubmitOptions,
    ) -> Result<Submitted, SubmitError> {
        let registry = self.registry();
        let destination = options.destination.as_deref().map(output::absolute);
        let (plan, jobs) = prepare(workflow, &values, &registry)?;
        let workflow = Arc::new(workflow.clone());
        let plan = Arc::new(plan);
        let batch = jobs.len() > 1;
        let jobs = jobs
            .into_iter()
            .map(|job| NewJob {
                workflow: Arc::clone(&workflow),
                values: Arc::new(job.values),
                source: job.source,
                destination: destination.clone(),
                plan: Arc::clone(&plan),
                registry: Arc::clone(&registry),
            })
            .collect();
        Ok(self.ask(|reply| Message::Submit { jobs, batch, reply }))
    }

    /// Cancels a job that is waiting or running. False when there is no
    /// such job or it has already ended (S003-R18).
    pub fn cancel(&self, job: JobId) -> bool {
        self.ask(|reply| Message::Cancel { job, reply })
    }

    /// Cancels every job of a batch that has not ended; the number cancelled
    /// (S003-R19).
    pub fn cancel_batch(&self, batch: BatchId) -> usize {
        self.ask(|reply| Message::CancelBatch { batch, reply })
    }

    /// Cancels every job that has not ended; the number cancelled (S003-R19).
    pub fn cancel_all(&self) -> usize {
        self.ask(|reply| Message::CancelAll { reply })
    }

    /// Adds a failed or cancelled job again, as a new job at the end of the
    /// queue, run with the engines set now (S003-R20).
    pub fn retry(&self, job: JobId) -> Result<JobId, RetryError> {
        self.retry_with(job, None)
    }

    /// Like [`Queue::retry`], with a destination folder in place of the
    /// job's own, for a job that failed because its folder could not be
    /// written (S004-R7).
    pub fn retry_with(
        &self,
        job: JobId,
        destination: Option<PathBuf>,
    ) -> Result<JobId, RetryError> {
        let destination = destination.as_deref().map(output::absolute);
        self.ask(|reply| Message::Retry {
            job,
            destination,
            reply,
        })
    }

    /// Every job of the session, oldest first (S003-R17).
    pub fn jobs(&self) -> Vec<JobRecord> {
        self.ask(|reply| Message::Jobs { reply })
    }

    pub fn job(&self, job: JobId) -> Option<JobRecord> {
        self.ask(|reply| Message::Job { job, reply })
    }

    pub fn batch(&self, batch: BatchId) -> Option<BatchRecord> {
        self.ask(|reply| Message::Batch { batch, reply })
    }

    /// How many jobs are waiting or running.
    pub fn active(&self) -> usize {
        self.ask(|reply| Message::Active { reply })
    }

    /// Receives every event from now on.
    pub fn watch(&self) -> Receiver<Event> {
        let (sender, receiver) = mpsc::channel();
        self.send(Message::Watch { sender });
        receiver
    }

    fn send(&self, message: Message) {
        self.sender
            .send(message)
            .expect("the queue's thread is running");
    }

    fn ask<T>(&self, message: impl FnOnce(Sender<T>) -> Message) -> T {
        let (reply, answer) = mpsc::channel();
        self.send(message(reply));
        answer.recv().expect("the queue's thread answers")
    }
}

impl Drop for Queue {
    /// Stops the scheduler. Steps still running finish on their own threads.
    fn drop(&mut self) {
        let _ = self.sender.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
