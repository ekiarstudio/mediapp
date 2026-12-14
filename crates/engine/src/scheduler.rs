//! The scheduler thread: it owns every job, decides what runs next within the
//! limits, and hands steps and file removal to worker threads, so it never
//! waits for a step or a disk (S003-R8 to R21).

use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_workflow::{Source, Work, Workflow};

use crate::contract::StepShared;
use crate::output::{self, Scope};
use crate::queue::{
    BatchId, BatchRecord, BatchSummary, Config, Event, Failure, JobId, JobRecord, JobState,
    ProgressReport, RetryError, StepProgress, StepRecord, Submitted,
};
use crate::submit::{Plan, prepare};
use crate::{Log, Outputs, Progress, Reason, Registry, StepContext, StepError, StepRun, Value};

pub(crate) enum Message {
    Submit {
        jobs: Vec<NewJob>,
        batch: bool,
        reply: Sender<Submitted>,
    },
    Cancel {
        job: JobId,
        reply: Sender<bool>,
    },
    CancelBatch {
        batch: BatchId,
        reply: Sender<usize>,
    },
    CancelAll {
        reply: Sender<usize>,
    },
    Retry {
        job: JobId,
        /// Used in place of the job's own destination.
        destination: Option<PathBuf>,
        reply: Sender<Result<JobId, RetryError>>,
    },
    Jobs {
        reply: Sender<Vec<JobRecord>>,
    },
    Job {
        job: JobId,
        reply: Sender<Option<JobRecord>>,
    },
    Batch {
        batch: BatchId,
        reply: Sender<Option<BatchRecord>>,
    },
    Active {
        reply: Sender<usize>,
    },
    Watch {
        sender: Sender<Event>,
    },
    /// From a step's worker: the step has returned.
    StepEnded {
        job: JobId,
        step: usize,
        result: Result<Outputs, StepError>,
    },
    /// From a removal worker: the job's files are removed.
    Removed {
        job: JobId,
    },
    Stop,
}

/// A checked job, ready to be added.
pub(crate) struct NewJob {
    pub(crate) workflow: Arc<Workflow>,
    pub(crate) values: Arc<BTreeMap<String, Value>>,
    pub(crate) source: Option<PathBuf>,
    pub(crate) destination: Option<PathBuf>,
    pub(crate) plan: Arc<Plan>,
    pub(crate) registry: Arc<Registry>,
}

const KINDS: usize = 3;

fn kind(work: Work) -> usize {
    match work {
        Work::Processor => 0,
        Work::Graphics => 1,
        Work::Network => 2,
    }
}

enum Slot {
    /// Waits for a step it reads from.
    Waiting,
    /// In its kind's waiting line.
    Ready,
    Running(Arc<StepShared>),
    Done(Outputs),
    /// Failed, or dropped by a cancel or a failure.
    Stopped,
}

struct StepTimes {
    ready_at: Option<Instant>,
    handed_off_at: Option<Instant>,
    ended_at: Option<Instant>,
}

/// A job that is ending: done, failed or cancelled, but not reported yet, or
/// reported while a step had not stopped.
struct Ending {
    outcome: JobState,
    /// When the job is reported ended even if a step has not stopped.
    deadline: Instant,
    failure_logged: bool,
}

struct Job {
    id: JobId,
    batch: Option<BatchId>,
    retry_of: Option<JobId>,
    workflow: Arc<Workflow>,
    values: Arc<BTreeMap<String, Value>>,
    source: Option<PathBuf>,
    destination: Option<PathBuf>,
    plan: Arc<Plan>,
    registry: Arc<Registry>,
    /// The suffix each step has used for its outputs' names (S004-R2).
    suffixes: Arc<Mutex<BTreeMap<String, String>>>,
    slots: Vec<Slot>,
    times: Vec<StepTimes>,
    /// Every file the job's steps reserved and that is not removed yet.
    files: Arc<Mutex<Vec<PathBuf>>>,
    state: JobState,
    ending: Option<Ending>,
    removing: bool,
    failure: Option<Failure>,
    results: BTreeMap<String, Value>,
    added_at: Instant,
    started_at: Option<Instant>,
    ended_at: Option<Instant>,
    /// The highest percentage reported, so it never goes down (S003-R14).
    percent: f64,
}

impl Job {
    fn running(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| matches!(slot, Slot::Running(_)))
            .count()
    }

    fn has_files(&self) -> bool {
        !lock(&self.files).is_empty()
    }

    fn record(&self) -> JobRecord {
        JobRecord {
            id: self.id,
            batch: self.batch,
            retry_of: self.retry_of,
            state: self.state,
            workflow: Arc::clone(&self.workflow),
            values: Arc::clone(&self.values),
            source: self.source.clone(),
            destination: self.destination.clone(),
            results: self.results.clone(),
            failure: self.failure.clone(),
            added_at: self.added_at,
            started_at: self.started_at,
            ended_at: self.ended_at,
            steps: self
                .plan
                .steps
                .iter()
                .zip(&self.times)
                .map(|(step, times)| StepRecord {
                    id: step.id.clone(),
                    ready_at: times.ready_at,
                    handed_off_at: times.handed_off_at,
                    ended_at: times.ended_at,
                })
                .collect(),
        }
    }
}

struct Batch {
    jobs: Vec<JobId>,
    summary: Option<BatchSummary>,
}

/// The waiting lines and running counts, one per kind of work (S003-R10).
struct Lines {
    /// Ordered by job, then step: a ready step of an older job goes first.
    ready: [BTreeSet<(JobId, usize)>; KINDS],
    running: [usize; KINDS],
    limits: [usize; KINDS],
}

/// What worker threads need.
struct Shared {
    sender: Sender<Message>,
    log: Option<Arc<Log>>,
}

pub(crate) struct Scheduler {
    receiver: Receiver<Message>,
    shared: Shared,
    registry: Arc<Mutex<Arc<Registry>>>,
    progress_every: Duration,
    stop_wait: Duration,
    jobs: BTreeMap<JobId, Job>,
    /// Jobs not yet reported ended.
    active: BTreeSet<JobId>,
    batches: BTreeMap<BatchId, Batch>,
    lines: Lines,
    watchers: Vec<Sender<Event>>,
    next_job: u64,
    next_batch: u64,
    next_tick: Instant,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn tell(watchers: &mut Vec<Sender<Event>>, event: Event) {
    watchers.retain(|watcher| watcher.send(event.clone()).is_ok());
}

impl Scheduler {
    pub(crate) fn new(
        receiver: Receiver<Message>,
        sender: Sender<Message>,
        registry: Arc<Mutex<Arc<Registry>>>,
        config: Config,
    ) -> Self {
        let limits = &config.limits;
        Scheduler {
            receiver,
            shared: Shared {
                sender,
                log: config.log,
            },
            registry,
            progress_every: config.progress_every,
            stop_wait: config.stop_wait,
            jobs: BTreeMap::new(),
            active: BTreeSet::new(),
            batches: BTreeMap::new(),
            lines: Lines {
                ready: Default::default(),
                running: [0; KINDS],
                limits: [
                    limits.of(Work::Processor),
                    limits.of(Work::Graphics),
                    limits.of(Work::Network),
                ],
            },
            watchers: Vec::new(),
            next_job: 1,
            next_batch: 1,
            next_tick: Instant::now() + config.progress_every,
        }
    }

    pub(crate) fn run(mut self) {
        loop {
            let wait = self.next_wake().saturating_duration_since(Instant::now());
            match self.receiver.recv_timeout(wait) {
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(message) => self.handle(message),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.on_time(Instant::now());
            self.dispatch();
        }
    }

    /// The next progress tick, or an earlier deadline of an ending job.
    fn next_wake(&self) -> Instant {
        self.active
            .iter()
            .filter_map(|id| {
                let job = &self.jobs[id];
                match &job.ending {
                    Some(ending) if !job.removing => Some(ending.deadline),
                    _ => None,
                }
            })
            .fold(self.next_tick, Instant::min)
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Submit { jobs, batch, reply } => {
                let submitted = self.add(jobs, batch, None);
                let _ = reply.send(submitted);
            }
            Message::Cancel { job, reply } => {
                let _ = reply.send(self.cancel(job));
            }
            Message::CancelBatch { batch, reply } => {
                let jobs = self
                    .batches
                    .get(&batch)
                    .map(|batch| batch.jobs.clone())
                    .unwrap_or_default();
                let count = jobs.into_iter().filter(|job| self.cancel(*job)).count();
                let _ = reply.send(count);
            }
            Message::CancelAll { reply } => {
                let jobs: Vec<JobId> = self.active.iter().copied().collect();
                let count = jobs.into_iter().filter(|job| self.cancel(*job)).count();
                let _ = reply.send(count);
            }
            Message::Retry {
                job,
                destination,
                reply,
            } => {
                let _ = reply.send(self.retry(job, destination));
            }
            Message::Jobs { reply } => {
                let _ = reply.send(self.jobs.values().map(Job::record).collect());
            }
            Message::Job { job, reply } => {
                let _ = reply.send(self.jobs.get(&job).map(Job::record));
            }
            Message::Batch { batch, reply } => {
                let _ = reply.send(self.batches.get(&batch).map(|record| BatchRecord {
                    id: batch,
                    jobs: record.jobs.clone(),
                    summary: record.summary,
                }));
            }
            Message::Active { reply } => {
                let _ = reply.send(self.active.len());
            }
            Message::Watch { sender } => self.watchers.push(sender),
            Message::StepEnded { job, step, result } => self.step_ended(job, step, result),
            Message::Removed { job } => self.removed(job),
            Message::Stop => {}
        }
    }

    fn add(&mut self, jobs: Vec<NewJob>, batch: bool, retry_of: Option<JobId>) -> Submitted {
        let now = Instant::now();
        let batch = batch.then(|| {
            let id = BatchId(self.next_batch);
            self.next_batch += 1;
            id
        });
        let mut ids = Vec::with_capacity(jobs.len());
        for new in jobs {
            let id = JobId(self.next_job);
            self.next_job += 1;
            let steps = &new.plan.steps;
            let slots = steps
                .iter()
                .map(|step| {
                    if step.after.is_empty() {
                        Slot::Ready
                    } else {
                        Slot::Waiting
                    }
                })
                .collect::<Vec<_>>();
            let times = slots
                .iter()
                .map(|slot| StepTimes {
                    ready_at: matches!(slot, Slot::Ready).then_some(now),
                    handed_off_at: None,
                    ended_at: None,
                })
                .collect();
            for (index, step) in steps.iter().enumerate() {
                if step.after.is_empty() {
                    self.lines.ready[kind(step.work)].insert((id, index));
                }
            }
            self.jobs.insert(
                id,
                Job {
                    id,
                    batch,
                    retry_of,
                    workflow: new.workflow,
                    values: new.values,
                    source: new.source,
                    destination: new.destination,
                    plan: new.plan,
                    registry: new.registry,
                    suffixes: Arc::default(),
                    slots,
                    times,
                    files: Arc::default(),
                    state: JobState::Waiting,
                    ending: None,
                    removing: false,
                    failure: None,
                    results: BTreeMap::new(),
                    added_at: now,
                    started_at: None,
                    ended_at: None,
                    percent: 0.0,
                },
            );
            self.active.insert(id);
            ids.push(id);
            tell(
                &mut self.watchers,
                Event::State {
                    job: id,
                    state: JobState::Waiting,
                    at: now,
                },
            );
        }
        if let Some(batch) = batch {
            self.batches.insert(
                batch,
                Batch {
                    jobs: ids.clone(),
                    summary: None,
                },
            );
        }
        Submitted { batch, jobs: ids }
    }

    /// Starts ready steps, oldest job first, while each kind has room
    /// (S003-R10, R11).
    fn dispatch(&mut self) {
        for kind in 0..KINDS {
            while self.lines.running[kind] < self.lines.limits[kind] {
                let Some((job, step)) = self.lines.ready[kind].pop_first() else {
                    break;
                };
                self.start(job, step, kind);
            }
        }
    }

    fn start(&mut self, id: JobId, step: usize, kind: usize) {
        let now = Instant::now();
        let Some(job) = self.jobs.get_mut(&id) else {
            return;
        };
        let planned = &job.plan.steps[step];
        let run = match step_run(job, step) {
            Ok(run) => run,
            Err(error) => {
                job.slots[step] = Slot::Stopped;
                job.times[step].ended_at = Some(now);
                self.fail(id, step, error);
                return;
            }
        };
        let engine = job.registry.engine(&planned.capability).cloned();
        let shared = Arc::new(StepShared::new());
        job.slots[step] = Slot::Running(Arc::clone(&shared));
        job.times[step].handed_off_at = Some(now);
        self.lines.running[kind] += 1;
        if job.state == JobState::Waiting {
            job.state = JobState::Running;
            job.started_at = Some(now);
            tell(
                &mut self.watchers,
                Event::State {
                    job: id,
                    state: JobState::Running,
                    at: now,
                },
            );
        }

        let cx = StepContext::new(shared, Arc::clone(&job.files)).with_scope(Scope {
            step: run.step.clone(),
            source: job.source.clone(),
            destination: job.destination.clone(),
            inputs: Arc::new(
                job.values
                    .values()
                    .flat_map(|value| value.paths().iter().map(|path| output::absolute(path)))
                    .collect(),
            ),
            ancestors: planned.ancestors.clone(),
            suffixes: Arc::clone(&job.suffixes),
            feeds_only: !planned.is_final,
        });
        let sender = self.shared.sender.clone();
        let started = thread::Builder::new()
            .name("mediapp-step".into())
            .spawn(move || {
                let result = match engine {
                    Some(engine) => panic::catch_unwind(AssertUnwindSafe(|| engine.run(&run, &cx)))
                        .unwrap_or_else(|panic| Err(StepError::new(Reason::Other, said(&*panic)))),
                    None => Err(StepError::new(
                        Reason::Other,
                        "no engine runs this capability",
                    )),
                };
                let _ = sender.send(Message::StepEnded {
                    job: id,
                    step,
                    result,
                });
            });
        if let Err(error) = started {
            let _ = self.shared.sender.send(Message::StepEnded {
                job: id,
                step,
                result: Err(StepError::new(
                    Reason::Other,
                    format!("the step's thread did not start: {error}"),
                )),
            });
        }
    }

    fn step_ended(&mut self, id: JobId, step: usize, result: Result<Outputs, StepError>) {
        let now = Instant::now();
        let Some(job) = self.jobs.get_mut(&id) else {
            return;
        };
        self.lines.running[kind(job.plan.steps[step].work)] -= 1;
        job.times[step].ended_at = Some(now);
        job.slots[step] = Slot::Stopped;

        if job.ending.is_some() {
            // A step of a job that is already ending has now stopped; its
            // files are removed once no step of the job is left running.
            if job.running() == 0 && !job.removing {
                spawn_removal(job, &self.shared);
            }
            return;
        }

        let outputs = result.and_then(|outputs| {
            let planned = &job.plan.steps[step];
            let description =
                mediapp_workflow::Catalog::description(job.registry.as_ref(), &planned.capability);
            let missing = description.and_then(|description| {
                description
                    .results
                    .iter()
                    .find(|port| !outputs.contains_key(&port.name))
            });
            match missing {
                Some(port) => Err(StepError::new(
                    Reason::Other,
                    format!("the engine gave no result \"{}\"", port.name),
                )),
                None => Ok(outputs),
            }
        });
        match outputs {
            Ok(outputs) => {
                job.slots[step] = Slot::Done(outputs);
                for (index, planned) in job.plan.steps.iter().enumerate() {
                    let waiting = matches!(job.slots[index], Slot::Waiting);
                    if waiting
                        && planned.after.contains(&step)
                        && planned
                            .after
                            .iter()
                            .all(|before| matches!(job.slots[*before], Slot::Done(_)))
                    {
                        job.slots[index] = Slot::Ready;
                        job.times[index].ready_at = Some(now);
                        self.lines.ready[kind(planned.work)].insert((id, index));
                    }
                }
                if job.slots.iter().all(|slot| matches!(slot, Slot::Done(_))) {
                    self.finish(id);
                }
            }
            Err(error) => self.fail(id, step, error),
        }
    }

    /// Every step is done: the job keeps its final results only (S003-R15).
    fn finish(&mut self, id: JobId) {
        let now = Instant::now();
        let job = self.jobs.get_mut(&id).expect("the job exists");
        let mut results = BTreeMap::new();
        for result in &job.workflow.results {
            let index = job
                .plan
                .steps
                .iter()
                .position(|step| step.id == result.from.step);
            if let Some(Slot::Done(outputs)) = index.map(|index| &job.slots[index])
                && let Some(value) = outputs.get(&result.from.result)
            {
                results.insert(result.id.clone(), value.clone());
            }
        }
        let finals: Vec<PathBuf> = results
            .values()
            .flat_map(|value| value.paths().iter().cloned())
            .collect();
        // Compared by the file itself, not by spelling: an engine may report
        // its result spelled differently from how it reserved it.
        lock(&job.files).retain(|path| !finals.iter().any(|last| same_file(path, last)));
        job.results = results;
        job.ending = Some(Ending {
            outcome: JobState::Done,
            deadline: now,
            failure_logged: true,
        });
        if job.has_files() {
            spawn_removal(job, &self.shared);
        } else {
            self.report_end(id);
        }
    }

    /// A step failed: the rest of the job stops (S003-R21).
    fn fail(&mut self, id: JobId, step: usize, error: StepError) {
        let job = self.jobs.get_mut(&id).expect("the job exists");
        let file = error.file.clone().or_else(|| {
            job.values
                .values()
                .flat_map(|value| value.paths().iter())
                .next()
                .cloned()
        });
        job.failure = Some(Failure {
            step: job.plan.steps[step].id.clone(),
            capability: job.plan.steps[step].capability.clone(),
            file,
            reason: error.reason,
            text: error.text,
        });
        self.end(id, JobState::Failed);
    }

    /// Cancels a job that has not started ending. A waiting job is cancelled
    /// at once (S003-R18).
    fn cancel(&mut self, id: JobId) -> bool {
        let Some(job) = self.jobs.get(&id) else {
            return false;
        };
        if job.ending.is_some() || !job.state.is_active() {
            return false;
        }
        self.end(id, JobState::Cancelled);
        true
    }

    /// Stops a job: running steps are asked to stop, waiting ones dropped.
    /// Its files are removed once no step is left running, or at the
    /// deadline, and then it is reported ended.
    fn end(&mut self, id: JobId, outcome: JobState) {
        let job = self.jobs.get_mut(&id).expect("the job exists");
        job.ending = Some(Ending {
            outcome,
            deadline: Instant::now() + self.stop_wait,
            failure_logged: outcome != JobState::Failed,
        });
        for (index, slot) in job.slots.iter_mut().enumerate() {
            match slot {
                Slot::Running(shared) => shared.cancel(),
                Slot::Ready => {
                    self.lines.ready[kind(job.plan.steps[index].work)].remove(&(id, index));
                    *slot = Slot::Stopped;
                }
                Slot::Waiting => *slot = Slot::Stopped,
                Slot::Done(_) | Slot::Stopped => {}
            }
        }
        if job.running() == 0 {
            if outcome == JobState::Failed || job.has_files() {
                spawn_removal(job, &self.shared);
            } else {
                self.report_end(id);
            }
        }
    }

    fn removed(&mut self, id: JobId) {
        let Some(job) = self.jobs.get_mut(&id) else {
            return;
        };
        job.removing = false;
        if job.running() == 0 && job.has_files() {
            // A step reserved a file while the last removal ran.
            spawn_removal(job, &self.shared);
        }
        if job.state.is_active() {
            self.report_end(id);
        }
    }

    /// Reports the end of a job, and the batch's summary when it was the
    /// batch's last job (S003-R13, R16).
    fn report_end(&mut self, id: JobId) {
        let now = Instant::now();
        let job = self.jobs.get_mut(&id).expect("the job exists");
        let outcome = job
            .ending
            .as_ref()
            .map_or(JobState::Cancelled, |ending| ending.outcome);
        job.state = outcome;
        job.ended_at = Some(now);
        let batch = job.batch;
        self.active.remove(&id);
        tell(
            &mut self.watchers,
            Event::State {
                job: id,
                state: outcome,
                at: now,
            },
        );
        let Some(batch_id) = batch else {
            return;
        };
        let Some(batch) = self.batches.get_mut(&batch_id) else {
            return;
        };
        let states: Vec<JobState> = batch.jobs.iter().map(|job| self.jobs[job].state).collect();
        if states.iter().any(|state| state.is_active()) {
            return;
        }
        let count = |wanted: JobState| states.iter().filter(|state| **state == wanted).count();
        let summary = BatchSummary {
            batch: batch_id,
            done: count(JobState::Done),
            failed: count(JobState::Failed),
            cancelled: count(JobState::Cancelled),
        };
        batch.summary = Some(summary);
        tell(&mut self.watchers, Event::BatchEnded(summary));
    }

    /// A failed or cancelled job is added again, alone, at the end of the
    /// queue, checked against the engines set now (S003-R20).
    fn retry(&mut self, id: JobId, destination: Option<PathBuf>) -> Result<JobId, RetryError> {
        let job = self.jobs.get(&id).ok_or(RetryError::NoSuchJob)?;
        if !matches!(job.state, JobState::Failed | JobState::Cancelled) {
            return Err(RetryError::NotFailedOrCancelled(job.state));
        }
        let registry = Arc::clone(&lock(&self.registry));
        let (plan, mut prepared) =
            prepare(&job.workflow, &job.values, &registry).map_err(RetryError::Refused)?;
        let new = NewJob {
            workflow: Arc::clone(&job.workflow),
            values: Arc::new(prepared.pop().map(|job| job.values).unwrap_or_default()),
            // The same source, even for a job made from a batch's file.
            source: job.source.clone(),
            destination: destination.or_else(|| job.destination.clone()),
            plan: Arc::new(plan),
            registry,
        };
        let submitted = self.add(vec![new], false, Some(id));
        Ok(submitted.jobs[0])
    }

    fn on_time(&mut self, now: Instant) {
        // Jobs whose steps did not stop in time are reported ended anyway;
        // their slots stay counted until the steps return (S003-R18).
        let late: Vec<JobId> = self
            .active
            .iter()
            .copied()
            .filter(|id| {
                let job = &self.jobs[id];
                !job.removing
                    && job
                        .ending
                        .as_ref()
                        .is_some_and(|ending| ending.deadline <= now)
            })
            .collect();
        for id in late {
            let job = self.jobs.get_mut(&id).expect("the job exists");
            spawn_removal(job, &self.shared);
        }

        if now >= self.next_tick {
            // Counted from now, so two reports never come closer than one
            // period apart, even after a late wake.
            self.next_tick = now + self.progress_every;
            if !self.watchers.is_empty() {
                self.send_progress(now);
            }
        }
    }

    /// Sends each running job's progress (S003-R14).
    fn send_progress(&mut self, now: Instant) {
        let mut reports = Vec::new();
        for id in &self.active {
            let job = self.jobs.get_mut(id).expect("the job exists");
            if job.state != JobState::Running || job.ending.is_some() {
                continue;
            }
            let mut steps = Vec::new();
            let mut done = 0;
            let mut sum = 0.0;
            let mut working = false;
            for (slot, planned) in job.slots.iter().zip(&job.plan.steps) {
                match slot {
                    Slot::Done(_) => done += 1,
                    Slot::Running(shared) => {
                        let progress = shared.progress();
                        match progress {
                            Progress::Percent(value) => sum += value,
                            Progress::Working => working = true,
                        }
                        steps.push(StepProgress {
                            step: planned.id.clone(),
                            progress,
                        });
                    }
                    _ => {}
                }
            }
            let total = job.slots.len();
            let average = (done as f64 * 100.0 + sum) / total as f64;
            job.percent = job.percent.max(average);
            reports.push(ProgressReport {
                job: *id,
                at: now,
                steps,
                done,
                total,
                progress: if working {
                    Progress::Working
                } else {
                    Progress::Percent(job.percent)
                },
            });
        }
        for report in reports {
            tell(&mut self.watchers, Event::Progress(report));
        }
    }
}

/// The step as its engine runs it: its inputs taken from the job's values
/// and from the results of the steps it reads from.
fn step_run(job: &Job, step: usize) -> Result<StepRun, StepError> {
    let planned = &job.plan.steps[step];
    let mut inputs = BTreeMap::new();
    for (name, source) in &planned.inputs {
        let value = match source {
            Source::Input(id) => job.values.get(id).cloned().or_else(|| {
                job.workflow
                    .inputs
                    .iter()
                    .find(|input| &input.id == id)
                    .and_then(|input| input.default.as_ref())
                    .and_then(Value::from_literal)
            }),
            Source::Step(from) => job
                .plan
                .steps
                .iter()
                .position(|step| step.id == from.step)
                .and_then(|index| match &job.slots[index] {
                    Slot::Done(outputs) => outputs.get(&from.result).cloned(),
                    _ => None,
                }),
        };
        let value = value.ok_or_else(|| {
            StepError::new(Reason::Other, format!("the input \"{name}\" has no value"))
        })?;
        inputs.insert(name.clone(), value);
    }
    Ok(StepRun {
        step: planned.id.clone(),
        capability: planned.capability.clone(),
        inputs,
        settings: planned.settings.clone(),
        source: job.source.clone(),
        destination: job.destination.clone(),
        is_final: planned.is_final,
    })
}

/// Removes the job's files on a worker thread, writing the failure and any
/// file that cannot be removed to the log (S003-R23, R24).
fn spawn_removal(job: &mut Job, shared: &Shared) {
    job.removing = true;
    let id = job.id;
    let files = Arc::clone(&job.files);
    let sender = shared.sender.clone();
    let log = shared.log.clone();
    let secrets = job.plan.secrets.clone();
    let failure = match &mut job.ending {
        Some(ending) if !ending.failure_logged => {
            ending.failure_logged = true;
            job.failure.clone().map(|failure| {
                let mut paths: Vec<PathBuf> = job
                    .values
                    .values()
                    .flat_map(|value| value.paths().iter().cloned())
                    .collect();
                if let Some(file) = &failure.file
                    && !paths.contains(file)
                {
                    paths.push(file.clone());
                }
                (failure, paths)
            })
        }
        _ => None,
    };
    let removal = Removal {
        id,
        files,
        sender,
        log,
        secrets,
        failure,
    };
    let fallback = removal.clone();
    if thread::Builder::new()
        .name("mediapp-remove".into())
        .spawn(move || removal.run())
        .is_err()
    {
        // No thread to spare: removing here holds up the scheduler, but
        // leaves no file behind.
        fallback.run();
    }
}

/// The work of one removal.
#[derive(Clone)]
struct Removal {
    id: JobId,
    files: Arc<Mutex<Vec<PathBuf>>>,
    sender: Sender<Message>,
    log: Option<Arc<Log>>,
    secrets: Vec<String>,
    failure: Option<(Failure, Vec<PathBuf>)>,
}

impl Removal {
    fn run(self) {
        if let (Some(log), Some((failure, paths))) = (&self.log, &self.failure) {
            let _ = log.failure(failure, paths, &self.secrets);
        }
        let paths = std::mem::take(&mut *lock(&self.files));
        for path in paths {
            match fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => {
                    if let Some(log) = &self.log {
                        let _ = log.not_removed(&path, &error.to_string(), &self.secrets);
                    }
                }
            }
        }
        let _ = self.sender.send(Message::Removed { job: self.id });
    }
}

/// The text of a caught panic.
fn said(panic: &(dyn Any + Send)) -> String {
    if let Some(text) = panic.downcast_ref::<&str>() {
        format!("the step panicked: {text}")
    } else if let Some(text) = panic.downcast_ref::<String>() {
        format!("the step panicked: {text}")
    } else {
        "the step panicked".into()
    }
}

/// Whether two paths name the same file. Files that no longer exist are
/// compared by spelling.
fn same_file(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b
        || matches!(
            (std::fs::canonicalize(a), std::fs::canonicalize(b)),
            (Ok(a), Ok(b)) if a == b
        )
}
