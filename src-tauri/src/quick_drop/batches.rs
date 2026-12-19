//! Quick Drop's batches (S010-R19 to R35).
//!
//! A batch here is not a batch of the queue: a single file makes no queue
//! batch (S003-R9), and a retry is a job outside its old batch (S003-R20)
//! that R32 counts in place of the job it retried. So each batch is a list
//! of slots, one per source file; a slot points at its current job and
//! keeps its earlier ones. Counts and summaries are made from the slots'
//! current jobs.
//!
//! A pick and a retry register their new jobs under Quick Drop's lock and
//! then read each job's record from the queue, so no event of a Quick Drop
//! job is lost, even one that ended before the call returned. A slot's
//! state only moves forward, so an older event handled later changes
//! nothing.
//!
//! The destination question (R22 to R25): per batch, the folder the user
//! gave and whether the question was asked are kept apart, so that R23's
//! silent retry goes on after one retry fails again, while R24 only stops
//! the asking.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

use mediapp_engine::workflow::{Catalog, Workflow, WorkflowError};
use mediapp_engine::{
    BatchId, JobId, JobRecord, JobState, Progress, ProgressReport, Queue, Reason, Registry,
    SubmitError, SubmitOptions, Value,
};
use mediapp_ffmpeg::{JOIN, Steps};
use serde::Serialize;

use super::actions::{self, ACTIONS};
use super::cards::Outcome;
use super::{CancelTarget, Notice, QuickDrop, Refusal, State, lossy_path, lossy_path_option};

/// The code of a refusal of the queue (S003-R5, S010-R21): the engine's
/// reason code when no engine can run the conversion, else `refused` with
/// the queue's text.
fn refusal_of(error: &SubmitError, registry: &Registry, capability: &str) -> Refusal {
    if let SubmitError::Workflow(WorkflowError::Unavailable { .. }) = error {
        let code = registry
            .available(capability)
            .err()
            .map_or("other", |unavailable| unavailable.code.name());
        return Refusal {
            code: code.to_owned(),
            text: Some(error.to_string()),
        };
    }
    Refusal {
        code: "refused".into(),
        text: Some(error.to_string()),
    }
}

/// A failure reason as the interface reads it (S003-R21).
pub fn reason_code(reason: Reason) -> &'static str {
    match reason {
        Reason::FileNotFound => "file-not-found",
        Reason::CannotRead => "cannot-read",
        Reason::NoSpace => "no-space",
        Reason::CannotWrite => "cannot-write",
        Reason::EngineStopped => "engine-stopped",
        Reason::Other => "other",
    }
}

fn state_code(state: JobState) -> &'static str {
    match state {
        JobState::Waiting => "waiting",
        JobState::Running => "running",
        JobState::Done => "done",
        JobState::Failed => "failed",
        JobState::Cancelled => "cancelled",
    }
}

/// A state's place in the order a job goes through: waiting, running,
/// ended.
fn rank(state: JobState) -> u8 {
    match state {
        JobState::Waiting => 0,
        JobState::Running => 1,
        JobState::Done | JobState::Failed | JobState::Cancelled => 2,
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |name| name.to_string_lossy())
        .into_owned()
}

/// Whether a batch's destination question was asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    None,
    Queued,
    Open,
    Answered,
}

struct Slot {
    source: PathBuf,
    job: JobId,
    earlier: Vec<JobId>,
    state: JobState,
    progress: Option<Progress>,
    result: Option<PathBuf>,
    failure: Option<Reason>,
    /// The folder the current job wrote to instead of its source's.
    ran_with: Option<PathBuf>,
}

impl Slot {
    fn ended(&self) -> bool {
        !self.state.is_active()
    }
}

/// A file a recipe did not run on, with the reason's code (S018-R33).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotRun {
    pub name: String,
    #[serde(serialize_with = "lossy_path")]
    pub path: PathBuf,
    pub reason: &'static str,
}

/// What a batch is called and what is said about it besides its jobs.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Label {
    /// A card's action; `steps` for a tool and `recipe` for a recipe.
    pub action: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub steps: Option<Steps>,
    /// The recipe's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_run: Vec<NotRun>,
    /// True when the user picked a tile: the batch gets the focus
    /// (S010-R37). Not for files dropped on one.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub picked: bool,
    /// The files that end before the end of the Trim (S018-R24).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ends_early: Vec<String>,
    /// Why nothing ran at all, such as the engine's reason.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<String>,
}

struct Batch {
    id: u64,
    label: Label,
    queue_batch: Option<BatchId>,
    /// The folder the user gave (R23).
    destination: Option<PathBuf>,
    asking: Asking,
    slots: Vec<Slot>,
    /// True once the summary of the slots' current jobs was sent.
    ended_sent: bool,
}

impl Batch {
    fn ended(&self) -> bool {
        self.slots.iter().all(Slot::ended)
    }

    /// Every job has ended and no destination question of the batch is
    /// asked or waiting its turn: its answer may still retry jobs, so the
    /// summary waits for it and is said once (R32, R36).
    fn finished(&self) -> bool {
        self.ended() && !matches!(self.asking, Asking::Queued | Asking::Open)
    }

    fn summary(&self) -> Summary {
        let count = |state| self.slots.iter().filter(|slot| slot.state == state).count();
        Summary {
            batch: self.id,
            done: count(JobState::Done),
            failed: count(JobState::Failed),
            cancelled: count(JobState::Cancelled),
        }
    }
}

/// One job of a batch, as the interface draws it (R26 to R31).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SlotView {
    pub batch: u64,
    pub slot: usize,
    /// The slot's current job.
    pub job: u64,
    #[serde(serialize_with = "lossy_path")]
    pub source: PathBuf,
    pub name: String,
    #[serde(serialize_with = "lossy_path")]
    pub folder: PathBuf,
    pub state: &'static str,
    /// From 0 to 100; none while the length is unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    pub working: bool,
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "lossy_path_option"
    )]
    pub result: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub failure: Option<&'static str>,
}

/// A batch, as the interface draws it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchView {
    pub id: u64,
    #[serde(flatten)]
    pub label: Label,
    /// How many slots' current jobs have ended, of how many (R27).
    pub ended: usize,
    pub total: usize,
    pub slots: Vec<SlotView>,
    /// Present once every job has ended and no destination question of
    /// the batch is asked or waiting (R32).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<Summary>,
}

/// How many of a batch's jobs were done, failed and cancelled, counting a
/// retried job in place of the job it retried (R32).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub batch: u64,
    pub done: usize,
    pub failed: usize,
    pub cancelled: usize,
}

/// The open destination question: the folder that could not be written
/// (R22).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub batch: u64,
    #[serde(serialize_with = "lossy_path")]
    pub folder: PathBuf,
}

/// Every batch of the session (R33) and the line of questions (R25).
#[derive(Default)]
pub struct Batches {
    next_id: u64,
    list: Vec<Batch>,
    by_job: HashMap<JobId, (u64, usize)>,
    line: VecDeque<u64>,
    open: Option<u64>,
    /// Slots changed since the last `jobs` notice.
    dirty: BTreeSet<(u64, usize)>,
    /// Summaries to send after the next `jobs` notice.
    ended: Vec<Summary>,
}

impl Batches {
    fn index(&self, batch: u64) -> Option<usize> {
        self.list.iter().position(|candidate| candidate.id == batch)
    }

    fn slot_view(batch: &Batch, at: usize) -> SlotView {
        let slot = &batch.slots[at];
        let (progress, working) = match slot.progress {
            Some(Progress::Percent(percent)) => (Some(percent), false),
            Some(Progress::Working) => (None, true),
            None => (None, false),
        };
        SlotView {
            batch: batch.id,
            slot: at,
            job: slot.job.0,
            source: slot.source.clone(),
            name: name_of(&slot.source),
            folder: slot
                .source
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default(),
            state: state_code(slot.state),
            progress,
            working,
            result: slot.result.clone(),
            result_name: slot.result.as_deref().map(name_of),
            failure: slot.failure.map(reason_code),
        }
    }

    fn batch_view(batch: &Batch) -> BatchView {
        BatchView {
            id: batch.id,
            label: batch.label.clone(),
            ended: batch.slots.iter().filter(|slot| slot.ended()).count(),
            total: batch.slots.len(),
            slots: (0..batch.slots.len())
                .map(|at| Batches::slot_view(batch, at))
                .collect(),
            summary: batch.finished().then(|| batch.summary()),
        }
    }

    /// A batch just added.
    fn view(&self, batch: u64) -> BatchView {
        Batches::batch_view(&self.list[self.index(batch).expect("a batch of the list")])
    }

    /// Every batch, oldest first.
    pub fn views(&self) -> Vec<BatchView> {
        self.list.iter().map(Batches::batch_view).collect()
    }

    pub fn open_question(&self) -> Option<Question> {
        let batch = &self.list[self.index(self.open?)?];
        Some(Question {
            batch: batch.id,
            folder: question_folder(batch),
        })
    }

    pub(crate) fn is_open(&self, batch: u64) -> bool {
        self.open == Some(batch)
    }

    /// The result of a job that is a slot's current job and is done.
    pub(crate) fn result_of(&self, job: JobId) -> Option<PathBuf> {
        let &(batch, at) = self.by_job.get(&job)?;
        let slot = &self.list[self.index(batch)?].slots[at];
        (slot.job == job && slot.state == JobState::Done)
            .then(|| slot.result.clone())
            .flatten()
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.dirty.is_empty() || !self.ended.is_empty()
    }

    /// The coalesced notices: the changed slots, then the summaries.
    pub(crate) fn take_pending(&mut self) -> Vec<Notice> {
        let slots: Vec<SlotView> = std::mem::take(&mut self.dirty)
            .into_iter()
            .filter_map(|(batch, at)| {
                let batch = &self.list[self.index(batch)?];
                (at < batch.slots.len()).then(|| Batches::slot_view(batch, at))
            })
            .collect();
        let mut notices = Vec::new();
        if !slots.is_empty() {
            notices.push(Notice::Jobs(slots));
        }
        notices.extend(
            std::mem::take(&mut self.ended)
                .into_iter()
                .map(Notice::BatchEnded),
        );
        notices
    }

    /// Adds a batch with one slot per job, in the order of its sources.
    fn add(
        &mut self,
        label: Label,
        queue_batch: Option<BatchId>,
        jobs: Vec<(PathBuf, JobId)>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        let slots = jobs
            .into_iter()
            .enumerate()
            .map(|(at, (source, job))| {
                self.by_job.insert(job, (id, at));
                Slot {
                    source,
                    job,
                    earlier: Vec::new(),
                    state: JobState::Waiting,
                    progress: None,
                    result: None,
                    failure: None,
                    ran_with: None,
                }
            })
            .collect();
        self.list.push(Batch {
            id,
            label,
            queue_batch,
            destination: None,
            asking: Asking::None,
            slots,
            ended_sent: false,
        });
        id
    }

    /// Reads a job's record and applies its state, for a job just added.
    fn reconcile(&mut self, queue: &Queue, job: JobId, out: &mut Vec<Notice>) {
        if let Some(record) = queue.job(job) {
            self.apply(queue, job, record.state, Some(record), out);
        }
    }

    /// A state event of the queue.
    pub(crate) fn on_state(
        &mut self,
        queue: &Queue,
        job: JobId,
        state: JobState,
        out: &mut Vec<Notice>,
    ) {
        self.apply(queue, job, state, None, out);
    }

    pub(crate) fn on_progress(&mut self, report: &ProgressReport) {
        let Some(&(batch, at)) = self.by_job.get(&report.job) else {
            return;
        };
        let Some(index) = self.index(batch) else {
            return;
        };
        let slot = &mut self.list[index].slots[at];
        if slot.job == report.job && !slot.ended() {
            slot.progress = Some(report.progress);
            self.dirty.insert((batch, at));
        }
    }

    fn apply(
        &mut self,
        queue: &Queue,
        job: JobId,
        state: JobState,
        record: Option<JobRecord>,
        out: &mut Vec<Notice>,
    ) {
        let Some(&(batch_id, at)) = self.by_job.get(&job) else {
            return;
        };
        let Some(index) = self.index(batch_id) else {
            return;
        };
        let slot = &mut self.list[index].slots[at];
        if slot.job != job || slot.ended() || rank(state) <= rank(slot.state) {
            return;
        }
        slot.state = state;
        self.dirty.insert((batch_id, at));
        if state.is_active() {
            return;
        }
        slot.progress = None;
        if let Some(record) = record.or_else(|| queue.job(job)) {
            slot.result = match record.results.get("file") {
                Some(Value::File(path)) => Some(path.clone()),
                _ => None,
            };
            slot.failure = record.failure.as_ref().map(|failure| failure.reason);
            slot.ran_with = record.destination.clone();
        }
        if state == JobState::Failed && slot.failure == Some(Reason::CannotWrite) {
            self.cannot_write(queue, index, at, out);
        }
        self.check_ended(index);
    }

    /// A slot's current job could not write to its folder (R22 to R24).
    fn cannot_write(&mut self, queue: &Queue, index: usize, at: usize, out: &mut Vec<Notice>) {
        let batch = &mut self.list[index];
        match batch.destination.clone() {
            Some(destination) => {
                // Retried with the destination, without asking, unless it
                // already ran with it (R23, R24).
                if batch.slots[at].ran_with.as_ref() != Some(&destination) {
                    self.retry_slot(queue, index, at, Some(destination), out);
                }
            }
            None if batch.asking == Asking::None => {
                batch.asking = Asking::Queued;
                self.line.push_back(batch.id);
                self.open_next(out);
            }
            None => {}
        }
    }

    fn check_ended(&mut self, index: usize) {
        let batch = &mut self.list[index];
        if batch.finished() && !batch.ended_sent {
            batch.ended_sent = true;
            self.ended.push(batch.summary());
        }
    }

    /// Retries a slot's current job as a new job, which becomes the slot's
    /// current job. False when the queue refused.
    fn retry_slot(
        &mut self,
        queue: &Queue,
        index: usize,
        at: usize,
        destination: Option<PathBuf>,
        out: &mut Vec<Notice>,
    ) -> bool {
        let batch = &mut self.list[index];
        let id = batch.id;
        let slot = &mut batch.slots[at];
        let old = slot.job;
        let Ok(new) = queue.retry_with(old, destination) else {
            return false;
        };
        slot.earlier.push(old);
        slot.job = new;
        slot.state = JobState::Waiting;
        slot.progress = None;
        slot.result = None;
        slot.failure = None;
        slot.ran_with = None;
        batch.ended_sent = false;
        self.by_job.insert(new, (id, at));
        self.dirty.insert((id, at));
        self.reconcile(queue, new, out);
        true
    }

    /// Opens the next question of the line, when none is open (R25).
    fn open_next(&mut self, out: &mut Vec<Notice>) {
        while self.open.is_none() {
            let Some(id) = self.line.pop_front() else {
                return;
            };
            if let Some(index) = self.index(id) {
                let batch = &mut self.list[index];
                batch.asking = Asking::Open;
                self.open = Some(id);
                out.push(Notice::Question(Question {
                    batch: id,
                    folder: question_folder(batch),
                }));
            }
        }
    }

    fn close_question(&mut self, batch: u64, out: &mut Vec<Notice>) {
        self.open = None;
        out.push(Notice::QuestionClosed { batch });
        self.open_next(out);
    }

    /// The user gave a destination for the open question's batch: every
    /// slot whose current job failed for "cannot write" is retried with it
    /// (R23). Any other batch is ignored (R25).
    pub(crate) fn destination_given(
        &mut self,
        queue: &Queue,
        batch: u64,
        folder: PathBuf,
        out: &mut Vec<Notice>,
    ) {
        if self.open != Some(batch) {
            return;
        }
        let Some(index) = self.index(batch) else {
            return;
        };
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        self.list[index].destination = Some(folder.clone());
        self.list[index].asking = Asking::Answered;
        for at in 0..self.list[index].slots.len() {
            let slot = &self.list[index].slots[at];
            if slot.state == JobState::Failed && slot.failure == Some(Reason::CannotWrite) {
                self.retry_slot(queue, index, at, Some(folder.clone()), out);
            }
        }
        // Every retry refused: the batch has ended now.
        self.check_ended(index);
        self.close_question(batch, out);
    }

    /// The user declined the open question's batch: its jobs stay failed
    /// and it is never asked again (R24). Any other batch is ignored.
    pub(crate) fn decline(&mut self, batch: u64, out: &mut Vec<Notice>) {
        if self.open != Some(batch) {
            return;
        }
        if let Some(index) = self.index(batch) {
            self.list[index].asking = Asking::Answered;
            self.check_ended(index);
        }
        self.close_question(batch, out);
    }

    /// Cancels one job, a batch, or every Quick Drop job (R28).
    pub(crate) fn cancel(&self, queue: &Queue, target: CancelTarget) {
        match target {
            CancelTarget::Job(job) => {
                let job = JobId(job);
                if let Some(&(batch, at)) = self.by_job.get(&job)
                    && let Some(index) = self.index(batch)
                    && self.list[index].slots[at].job == job
                {
                    queue.cancel(job);
                }
            }
            CancelTarget::Batch(batch) => {
                if let Some(index) = self.index(batch) {
                    cancel_batch(queue, &self.list[index]);
                }
            }
            // Not the queue's "cancel all": only Quick Drop's own jobs.
            CancelTarget::All => {
                for batch in &self.list {
                    cancel_batch(queue, batch);
                }
            }
        }
    }

    /// Retries a slot's current job when it failed or was cancelled; any
    /// other job is ignored. Answers the slot as it is then (R31).
    pub(crate) fn retry(
        &mut self,
        queue: &Queue,
        job: JobId,
        out: &mut Vec<Notice>,
    ) -> Option<SlotView> {
        let &(batch, at) = self.by_job.get(&job)?;
        let index = self.index(batch)?;
        let slot = &self.list[index].slots[at];
        if slot.job == job && matches!(slot.state, JobState::Failed | JobState::Cancelled) {
            let destination = if slot.failure == Some(Reason::CannotWrite) {
                self.list[index].destination.clone()
            } else {
                None
            };
            self.retry_slot(queue, index, at, destination, out);
        }
        Some(Batches::slot_view(&self.list[index], at))
    }

    /// Forgets every batch whose jobs have all ended and whose destination
    /// question is not asked or waiting; no file is touched (R34). Gives the
    /// ids forgotten.
    pub(crate) fn clear_ended(&mut self, out: &mut Vec<Notice>) -> Vec<u64> {
        let ended: Vec<u64> = self
            .list
            .iter()
            .filter(|batch| batch.finished())
            .map(|batch| batch.id)
            .collect();
        self.list.retain(|batch| !ended.contains(&batch.id));
        self.by_job.retain(|_, (batch, _)| !ended.contains(batch));
        self.line.retain(|batch| !ended.contains(batch));
        self.dirty.retain(|(batch, _)| !ended.contains(batch));
        self.ended.retain(|summary| !ended.contains(&summary.batch));
        if let Some(open) = self.open
            && ended.contains(&open)
        {
            self.close_question(open, out);
        }
        ended
    }
}

/// The folder the question names: the source folder of the first slot
/// whose current job could not write there (S004-R1).
fn question_folder(batch: &Batch) -> PathBuf {
    batch
        .slots
        .iter()
        .find(|slot| slot.failure == Some(Reason::CannotWrite))
        .or_else(|| batch.slots.first())
        .and_then(|slot| slot.source.parent())
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// Cancels a batch: its queue batch in one message where there is one,
/// then every slot's current job outside it that has not ended (a retry,
/// or the job of a single file).
fn cancel_batch(queue: &Queue, batch: &Batch) {
    if let Some(queue_batch) = batch.queue_batch {
        queue.cancel_batch(queue_batch);
    }
    for slot in &batch.slots {
        let outside = batch.queue_batch.is_none() || !slot.earlier.is_empty();
        if outside && !slot.ended() {
            queue.cancel(slot.job);
        }
    }
}

impl QuickDrop {
    /// Starts a card's action on every waiting file it applies to, as one
    /// batch, then empties the waiting files (R19). Refused, keeping the
    /// waiting files and the cards, with `reading` while a file is not
    /// read or a take is still being listed, `changed` for cards older than the waiting files, the engine's
    /// code when it is unavailable now (R20), or the queue's refusal (R21).
    /// A join makes one job of all its images, in the order of their names,
    /// and gives its result the name the user accepted (S017-R2 to R9).
    pub fn pick(&self, action: &str, revision: u64, name: Option<&str>) -> Result<u64, Refusal> {
        let mut guard = self.state();
        let state = &mut *guard;
        let place = state.quick();
        if place.reading() {
            return Err(Refusal::code("reading"));
        }
        if revision != place.revision {
            return Err(Refusal::code("changed"));
        }
        let Some(action) = ACTIONS.iter().copied().find(|known| *known == action) else {
            return Err(Refusal::code("changed"));
        };
        let registry = self.queue.registry();
        let capability = actions::capability(action);
        if let Err(unavailable) = registry.available(capability) {
            return Err(Refusal::code(unavailable.code.name()));
        }
        let sources: Vec<PathBuf> = place
            .files
            .iter()
            .filter(|file| {
                matches!(file.outcome(), Some(Outcome::Usable { actions, .. }) if actions.contains(&action))
            })
            .map(|file| file.path.clone())
            .collect();
        let join = actions::joins(action);
        if sources.len() < if join { 2 } else { 1 } {
            return Err(Refusal::code("changed"));
        }
        let id = self.start_batch(
            state,
            &actions::workflow(action, name.unwrap_or_default()),
            sources,
            Label {
                action,
                ..Label::default()
            },
        )?;
        state.quick().empty();
        self.flush_outbox(state);
        drop(guard);
        self.wake();
        Ok(id)
    }

    /// Submits a one-step workflow for these files and adds its batch. A
    /// join makes one job of all of them, in the order of their names.
    pub(crate) fn start_batch(
        &self,
        state: &mut State,
        workflow: &Workflow,
        mut sources: Vec<PathBuf>,
        label: Label,
    ) -> Result<u64, Refusal> {
        let capability = workflow.steps[0].capability.as_str();
        let join = capability == JOIN;
        if join {
            actions::sort_to_join(&mut sources);
        }
        let input = workflow.inputs[0].id.clone();
        let submitted = self
            .queue
            .submit_workflow_with(
                workflow,
                BTreeMap::from([(input, Value::Files(sources.clone()))]),
                SubmitOptions::default(),
            )
            .map_err(|error| refusal_of(&error, &self.queue.registry(), capability))?;
        let jobs: Vec<JobId> = submitted.jobs.clone();
        if join {
            // One job, shown as its first image.
            sources.truncate(1);
        }
        let id = state.batches.add(
            label,
            submitted.batch,
            sources.into_iter().zip(jobs.clone()).collect(),
        );
        state
            .outbox
            .push(Notice::BatchAdded(Box::new(state.batches.view(id))));
        for job in jobs {
            state.batches.reconcile(&self.queue, job, &mut state.outbox);
        }
        Ok(id)
    }

    /// Adds a batch in which nothing ran, to say why (S018-R33).
    pub(crate) fn nothing_ran(&self, state: &mut State, label: Label) -> u64 {
        let id = state.batches.add(label, None, Vec::new());
        let index = state.batches.index(id).expect("just added");
        state.batches.list[index].ended_sent = true;
        state
            .outbox
            .push(Notice::BatchAdded(Box::new(state.batches.view(id))));
        id
    }

    /// A queue event, applied to the batches.
    pub(crate) fn on_event(&self, event: mediapp_engine::Event) {
        let mut guard = self.state();
        let state = &mut *guard;
        match event {
            mediapp_engine::Event::State {
                job, state: now, ..
            } => state
                .batches
                .on_state(&self.queue, job, now, &mut state.outbox),
            mediapp_engine::Event::Progress(report) => state.batches.on_progress(&report),
            mediapp_engine::Event::BatchEnded(_) => {}
        }
        self.flush_outbox(state);
        let pending = state.batches.has_pending();
        drop(guard);
        if pending {
            self.wake();
        }
    }

    /// Cancels one job, a batch, or every Quick Drop job (R28).
    pub fn cancel(&self, target: CancelTarget) {
        self.state().batches.cancel(&self.queue, target);
    }

    /// Retries a slot's current failed or cancelled job (R31).
    pub fn retry(&self, job: u64) -> Option<SlotView> {
        let mut guard = self.state();
        let state = &mut *guard;
        let view = state
            .batches
            .retry(&self.queue, JobId(job), &mut state.outbox);
        self.flush_outbox(state);
        drop(guard);
        self.wake();
        view
    }

    /// Forgets the batches that have ended (R34).
    pub fn clear_ended(&self) -> Vec<u64> {
        let mut guard = self.state();
        let state = &mut *guard;
        let cleared = state.batches.clear_ended(&mut state.outbox);
        self.flush_outbox(state);
        cleared
    }

    /// Opens the system's folder picker for the open question's batch; a
    /// folder given retries its jobs there; a closed picker leaves the
    /// question open (R22, R23). Any other batch is ignored (R25).
    pub fn destination_choose(self: &std::sync::Arc<Self>, batch: u64) {
        if !self.state().batches.is_open(batch) {
            return;
        }
        let weak = std::sync::Arc::downgrade(self);
        self.parts.pickers.folder(Box::new(move |folder| {
            if let (Some(quick_drop), Some(folder)) = (weak.upgrade(), folder) {
                quick_drop.destination_given(batch, folder);
            }
        }));
    }

    /// A destination given for a batch's question (R23).
    pub fn destination_given(&self, batch: u64, folder: PathBuf) {
        let mut guard = self.state();
        let state = &mut *guard;
        state
            .batches
            .destination_given(&self.queue, batch, folder, &mut state.outbox);
        self.flush_outbox(state);
        drop(guard);
        self.wake();
    }

    /// The question declined, or closed with Escape (R24).
    pub fn destination_decline(&self, batch: u64) {
        let mut guard = self.state();
        let state = &mut *guard;
        state.batches.decline(batch, &mut state.outbox);
        self.flush_outbox(state);
        let pending = state.batches.has_pending();
        drop(guard);
        // Its summary, held while the question was open, goes out now.
        if pending {
            self.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use mediapp_engine::workflow::UnavailableCode;

    use super::super::test_support::*;
    use super::super::{CancelTarget, Notice};
    use super::*;

    /// Takes files, waits until they are read, and picks a card.
    fn pick(h: &Harness, paths: &[PathBuf], format: &str) -> u64 {
        let waiting = h.take_and_read(paths);
        h.quick_drop
            .pick(format, waiting.revision, Some("show"))
            .unwrap_or_else(|refusal| panic!("the pick was refused: {refusal:?}"))
    }

    fn slot_state(h: &Harness, batch: u64, at: usize) -> &'static str {
        h.slots(batch)[at].state
    }

    fn wait_state(h: &Harness, batch: u64, at: usize, state: &str) -> SlotView {
        wait_for(
            bound(10_000),
            &format!("slot {at} of batch {batch} {state}"),
            || {
                h.slots(batch)
                    .get(at)
                    .filter(|slot| slot.state == state)
                    .cloned()
            },
        )
    }

    /// Waits until every job of a batch has ended, its summary sent or held.
    fn jobs_ended(h: &Harness, batch: u64) -> BatchView {
        wait_for(bound(10_000), "every job of the batch ending", || {
            h.quick_drop
                .snapshot()
                .batches
                .into_iter()
                .find(|view| view.id == batch && view.ended == view.total)
        })
    }

    fn summaries(h: &Harness, batch: u64) -> Vec<Summary> {
        h.all(|notice| match notice {
            Notice::BatchEnded(summary) if summary.batch == batch => Some(*summary),
            _ => None,
        })
    }

    fn questions(h: &Harness) -> Vec<Question> {
        h.all(|notice| match notice {
            Notice::Question(question) => Some(question.clone()),
            _ => None,
        })
    }

    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn s010_r19_pick_starts_one_batch_and_empties_waiting() {
        let h = harness(config());
        let dir = temp_dir("r19-pick");
        let paths = files(&dir, &["a.mp4", "b.mp4", "c.png"]);
        let waiting = h.take_and_read(&paths);
        let card = waiting
            .cards
            .iter()
            .find(|card| card.action == "webp")
            .expect("a WebP card");
        assert_eq!(card.applies, 3);
        let batch = h.quick_drop.pick("webp", waiting.revision, None).unwrap();
        // The waiting files are empty at once.
        let after = h.quick_drop.snapshot().waiting;
        assert_eq!((after.total, after.cards.len()), (0, 0));
        assert!(after.revision > waiting.revision);
        // One batch, one job per file, in the order of the files.
        let snapshot = h.quick_drop.snapshot();
        assert_eq!(snapshot.batches.len(), 1);
        let sources: Vec<PathBuf> = snapshot.batches[0]
            .slots
            .iter()
            .map(|slot| slot.source.clone())
            .collect();
        assert_eq!(sources, paths);
        assert!(
            h.all(|notice| match notice {
                Notice::BatchAdded(view) => Some(view.id),
                _ => None,
            }) == vec![batch]
        );
        assert_eq!(h.queue.jobs().len(), 3);
        let ended = h.batch_ended(batch);
        assert_eq!(
            ended.summary,
            Some(Summary {
                batch,
                done: 3,
                failed: 0,
                cancelled: 0
            })
        );
        // The default settings: the results beside their sources.
        for name in ["a.webp", "b.webp", "c.webp"] {
            assert!(dir.join(name).is_file(), "{name}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r19_pick_refused_while_reading_or_changed() {
        let h = harness(config());
        h.probe.slow_ms.store(500, Ordering::SeqCst);
        let dir = temp_dir("r19-refused");
        let paths = files(&dir, &["a.mp4", "slow.png"]);
        h.quick_drop.take(paths.clone());
        let revision = wait_for(bound(3000), "both files taken", || {
            let waiting = h.quick_drop.snapshot().waiting;
            (waiting.total == 2).then_some(waiting.revision)
        });
        assert_eq!(
            h.quick_drop.pick("webp", revision, None),
            Err(Refusal::code("reading"))
        );
        let waiting = h.read_all(2);
        assert_eq!(
            h.quick_drop.pick("webp", waiting.revision - 1, None),
            Err(Refusal::code("changed"))
        );
        assert_eq!(
            h.quick_drop.pick("bmp", waiting.revision, None),
            Err(Refusal::code("changed"))
        );
        // Nothing started; the files and the cards stay.
        assert!(h.queue.jobs().is_empty());
        let kept = h.quick_drop.snapshot().waiting;
        assert_eq!(kept.total, 2);
        assert_eq!(kept.cards, waiting.cards);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r20_pick_checks_the_engine_again() {
        let h = harness(config());
        let dir = temp_dir("r20-pick");
        let paths = files(&dir, &["a.mp4"]);
        let waiting = h.take_and_read(&paths);
        assert!(waiting.cards.iter().all(|card| card.unavailable.is_none()));
        h.convert.set_available(Some(UnavailableCode::Changed));
        assert_eq!(
            h.quick_drop.pick("webp", waiting.revision, None),
            Err(Refusal::code("changed"))
        );
        // The cards now say why.
        let kept = h.quick_drop.snapshot().waiting;
        assert_eq!(kept.total, 1);
        assert!(
            kept.cards
                .iter()
                .all(|card| card.unavailable == Some("changed"))
        );
        h.convert.set_available(Some(UnavailableCode::Missing));
        assert_eq!(
            h.quick_drop.pick("webp", waiting.revision, None),
            Err(Refusal::code("missing"))
        );
        assert!(h.queue.jobs().is_empty());
        h.convert.set_available(None);
        assert!(h.quick_drop.pick("webp", waiting.revision, None).is_ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r21_refused_submission_keeps_waiting_and_cards() {
        // An engine that refuses the WebP setting: the queue refuses the
        // submission when it checks the workflow (S003-R5).
        let probe = Arc::new(FakeProbe::new());
        let convert = Arc::new(FakeConvert::with_formats(&["mp4", "png"]));
        let mut registry = Registry::new();
        registry.register(probe.clone());
        registry.register(convert.clone());
        let h = harness_with(registry, config(), probe, convert);
        let dir = temp_dir("r21-refused");
        let paths = files(&dir, &["a.mp4", "b.png"]);
        let waiting = h.take_and_read(&paths);
        let refusal = h
            .quick_drop
            .pick("webp", waiting.revision, None)
            .unwrap_err();
        assert_eq!(refusal.code, "refused");
        assert!(refusal.text.is_some_and(|text| !text.is_empty()));
        let kept = h.quick_drop.snapshot().waiting;
        assert_eq!((kept.total, kept.revision), (2, waiting.revision));
        assert_eq!(kept.cards, waiting.cards);
        assert!(h.queue.jobs().is_empty());
        assert!(h.quick_drop.snapshot().batches.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r27_ended_of_total() {
        let h = harness(config());
        let dir = temp_dir("r27-counts");
        let paths = files(&dir, &["a.mp4", "b.mp4", "long.mp4"]);
        let batch = pick(&h, &paths, "webp");
        let view = wait_for(bound(10_000), "two of three ended", || {
            h.quick_drop
                .snapshot()
                .batches
                .into_iter()
                .find(|view| view.id == batch && view.ended == 2)
        });
        assert_eq!(view.total, 3);
        assert_eq!(view.summary, None);
        let long = h.slots(batch)[2].job;
        h.quick_drop.cancel(CancelTarget::Job(long));
        let view = h.batch_ended(batch);
        assert_eq!((view.ended, view.total), (3, 3));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r28_cancel_job_batch_and_everything() {
        let h = harness(config());
        let dir = temp_dir("r28-cancel");
        // A queue batch of three.
        let first = files(&dir, &["long-1.mp4", "long-2.mp4", "long-3.mp4"]);
        let batch = pick(&h, &first, "webp");
        wait_state(&h, batch, 0, "running");
        // One job.
        let job = h.slots(batch)[0].job;
        h.quick_drop.cancel(CancelTarget::Job(job));
        wait_state(&h, batch, 0, "cancelled");
        assert_ne!(slot_state(&h, batch, 1), "cancelled");
        // Retried, the slot's job is outside the queue batch.
        let retried = h.quick_drop.retry(job).unwrap();
        assert_ne!(retried.job, job);
        wait_state(&h, batch, 0, "running");
        // The whole batch, the retried slot included.
        h.quick_drop.cancel(CancelTarget::Batch(batch));
        let view = h.batch_ended(batch);
        assert!(view.slots.iter().all(|slot| slot.state == "cancelled"));
        // Two single-file batches, which make no queue batch, and an older
        // batch of another front door that stays.
        let other = h
            .queue
            .submit_workflow_with(
                &actions::workflow("webp", ""),
                BTreeMap::from([(
                    "source".to_owned(),
                    Value::Files(files(&dir, &["long-0.mp4"])),
                )]),
                SubmitOptions::default(),
            )
            .unwrap()
            .jobs[0];
        let single = pick(&h, &files(&dir, &["long-4.mp4"]), "webp");
        let again = pick(&h, &files(&dir, &["long-5.mp4"]), "webp");
        wait_state(&h, single, 0, "running");
        wait_state(&h, again, 0, "running");
        h.quick_drop.cancel(CancelTarget::All);
        h.batch_ended(single);
        h.batch_ended(again);
        // Only Quick Drop's jobs were cancelled.
        assert!(h.queue.job(other).unwrap().state.is_active());
        h.queue.cancel(other);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r31_retry_replaces_the_slot() {
        let h = harness(config());
        let dir = temp_dir("r31-retry");
        let paths = files(&dir, &["fail.mp4"]);
        let batch = pick(&h, &paths, "webp");
        let failed = wait_state(&h, batch, 0, "failed");
        assert_eq!(failed.failure, Some("other"));
        h.convert.failing.store(false, Ordering::SeqCst);
        let retried = h.quick_drop.retry(failed.job).unwrap();
        assert_ne!(retried.job, failed.job);
        assert_eq!(retried.failure, None);
        let done = wait_state(&h, batch, 0, "done");
        assert_eq!(done.job, retried.job);
        assert_eq!(done.result, Some(dir.join("fail.webp")));
        assert_eq!(done.result_name.as_deref(), Some("fail.webp"));
        // The old job stays failed in the queue's list.
        assert_eq!(
            h.queue.job(JobId(failed.job)).unwrap().state,
            JobState::Failed
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r31_retry_only_the_current_failed_job() {
        let h = harness(config());
        let dir = temp_dir("r31-only");
        let paths = files(&dir, &["fail.mp4", "long.mp4"]);
        let batch = pick(&h, &paths, "webp");
        let failed = wait_state(&h, batch, 0, "failed");
        let first = h.quick_drop.retry(failed.job).unwrap();
        // A second click, on the job already retried, does nothing.
        let second = h.quick_drop.retry(failed.job).unwrap();
        assert_eq!(second.job, first.job);
        wait_state(&h, batch, 0, "failed");
        let jobs = h.queue.jobs().len();
        // A running job is not retried.
        let running = wait_state(&h, batch, 1, "running");
        assert_eq!(h.quick_drop.retry(running.job).unwrap().job, running.job);
        // Nor a job Quick Drop does not know.
        assert_eq!(h.quick_drop.retry(9999), None);
        assert_eq!(h.queue.jobs().len(), jobs);
        h.quick_drop.cancel(CancelTarget::All);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r32_summary_counts_retry_in_place() {
        let h = harness(config());
        let dir = temp_dir("r32-summary");
        let paths = files(&dir, &["a.mp4", "fail.mp4"]);
        let batch = pick(&h, &paths, "webp");
        let view = h.batch_ended(batch);
        let first = Summary {
            batch,
            done: 1,
            failed: 1,
            cancelled: 0,
        };
        assert_eq!(view.summary, Some(first));
        wait_for(bound(2000), "the summary notice", || {
            (summaries(&h, batch) == vec![first]).then_some(())
        });
        h.convert.failing.store(false, Ordering::SeqCst);
        h.quick_drop.retry(view.slots[1].job).unwrap();
        let second = Summary {
            batch,
            done: 2,
            failed: 0,
            cancelled: 0,
        };
        wait_for(bound(5000), "the second summary", || {
            (summaries(&h, batch) == vec![first, second]).then_some(())
        });
        assert_eq!(h.batch_ended(batch).summary, Some(second));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r32_summary_waits_for_the_destination_question() {
        // A batch whose jobs have ended while its destination question is
        // asked, or waits its turn, says nothing yet: one summary, once the
        // question is answered and its retries have ended (R32, R36).
        let h = harness(config());
        let dir = temp_dir("r32-question");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let given = pick(&h, &files(&dir, &["locked-1.mp4", "a.mp4"]), "webp");
        open_question(&h, given);
        let declined = pick(&h, &files(&dir, &["locked-2.mp4", "b.mp4"]), "webp");
        let open = jobs_ended(&h, given);
        let queued = jobs_ended(&h, declined);
        std::thread::sleep(Duration::from_millis(300));
        // Open, and waiting its turn: no summary.
        assert_eq!((open.summary, queued.summary), (None, None));
        assert!(summaries(&h, given).is_empty());
        assert!(summaries(&h, declined).is_empty());
        h.quick_drop.destination_given(given, destination);
        let view = h.batch_ended(given);
        let done = Summary {
            batch: given,
            done: 2,
            failed: 0,
            cancelled: 0,
        };
        assert_eq!(view.summary, Some(done));
        open_question(&h, declined);
        assert!(summaries(&h, declined).is_empty());
        h.quick_drop.destination_decline(declined);
        let failed = Summary {
            batch: declined,
            done: 1,
            failed: 1,
            cancelled: 0,
        };
        assert_eq!(h.batch_ended(declined).summary, Some(failed));
        wait_for(bound(2000), "the summaries", || {
            (summaries(&h, given) == vec![done] && summaries(&h, declined) == vec![failed])
                .then_some(())
        });
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(summaries(&h, given), vec![done]);
        assert_eq!(summaries(&h, declined), vec![failed]);
        // A batch whose question is open is not cleared as ended.
        let third = pick(&h, &files(&dir, &["locked-3.mp4"]), "webp");
        open_question(&h, third);
        jobs_ended(&h, third);
        assert_eq!(h.quick_drop.clear_ended(), vec![given, declined]);
        assert_eq!(h.quick_drop.snapshot().question.unwrap().batch, third);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r33_batches_kept_for_the_session() {
        let h = harness(config());
        let dir = temp_dir("r33-session");
        let first = pick(&h, &files(&dir, &["a.mp4"]), "webp");
        let second = pick(&h, &files(&dir, &["b.png"]), "jpg");
        h.batch_ended(first);
        h.batch_ended(second);
        // More files waiting do not change the list.
        h.take_and_read(&files(&dir, &["c.gif"]));
        // A page that starts again gets every batch, oldest first.
        let snapshot = h.quick_drop.watch(|_| {});
        let ids: Vec<u64> = snapshot.batches.iter().map(|view| view.id).collect();
        assert_eq!(ids, [first, second]);
        assert!(snapshot.batches.iter().all(|view| view.summary.is_some()));
        assert_eq!(snapshot.waiting.total, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r34_clear_ended_touches_no_file() {
        let h = harness(config());
        let dir = temp_dir("r34-clear");
        let ended = pick(&h, &files(&dir, &["a.mp4"]), "webp");
        h.batch_ended(ended);
        let running = pick(&h, &files(&dir, &["long.mp4"]), "webp");
        wait_state(&h, running, 0, "running");
        let before = listing(&dir);
        let jobs = h.queue.jobs().len();
        assert_eq!(h.quick_drop.clear_ended(), vec![ended]);
        let ids: Vec<u64> = h
            .quick_drop
            .snapshot()
            .batches
            .iter()
            .map(|view| view.id)
            .collect();
        assert_eq!(ids, [running]);
        assert_eq!(listing(&dir), before);
        assert!(before.contains(&"a.webp".to_owned()));
        // The queue's own list is unchanged.
        assert_eq!(h.queue.jobs().len(), jobs);
        h.quick_drop.cancel(CancelTarget::All);
        h.batch_ended(running);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r35_more_batches_while_others_run() {
        let h = harness(config());
        let dir = temp_dir("r35-more");
        let first = pick(&h, &files(&dir, &["long.mp4"]), "webp");
        wait_state(&h, first, 0, "running");
        let second = pick(&h, &files(&dir, &["b.mp4", "c.png"]), "webp");
        assert_ne!(first, second);
        let view = h.batch_ended(second);
        assert_eq!(view.summary.unwrap().done, 2);
        assert_eq!(slot_state(&h, first, 0), "running");
        let ids: Vec<u64> = h
            .quick_drop
            .snapshot()
            .batches
            .iter()
            .map(|view| view.id)
            .collect();
        assert_eq!(ids, [first, second]);
        h.quick_drop.cancel(CancelTarget::All);
        h.batch_ended(first);
        let _ = std::fs::remove_dir_all(dir);
    }

    // The destination question (T8).

    fn open_question(h: &Harness, batch: u64) -> Question {
        wait_for(bound(10_000), "the question opening", || {
            h.quick_drop
                .snapshot()
                .question
                .filter(|question| question.batch == batch)
        })
    }

    #[test]
    fn s010_r22_cannot_write_asks_once_per_batch() {
        let h = harness(config());
        let dir = temp_dir("r22-once");
        let paths = files(&dir, &["locked-1.mp4", "locked-2.mp4", "a.mp4"]);
        let batch = pick(&h, &paths, "webp");
        let view = jobs_ended(&h, batch);
        let question = open_question(&h, batch);
        assert_eq!(question.folder, dir);
        assert_eq!(view.slots[0].failure, Some("cannot-write"));
        assert_eq!(view.slots[1].failure, Some("cannot-write"));
        assert_eq!(view.slots[2].state, "done");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(questions(&h), vec![question]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r22_failure_before_pick_returns_is_seen() {
        // A job that fails at once may end before the pick has answered;
        // its failure still asks.
        let h = harness(config());
        let dir = temp_dir("r22-fast");
        for round in 0..10 {
            let name = format!("locked-{round}.mp4");
            let batch = pick(&h, &files(&dir, &[name.as_str()]), "webp");
            open_question(&h, batch);
            assert_eq!(h.slots(batch)[0].failure, Some("cannot-write"));
            h.quick_drop.destination_decline(batch);
        }
        assert_eq!(questions(&h).len(), 10);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r23_destination_retries_failed_jobs() {
        let h = harness(config());
        let dir = temp_dir("r23-retry");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let paths = files(&dir, &["locked-1.mp4", "locked-2.mp4", "a.mp4"]);
        let batch = pick(&h, &paths, "webp");
        jobs_ended(&h, batch);
        open_question(&h, batch);
        // The picker closed: the question stays open.
        h.pickers.folders.lock().unwrap().push_back(None);
        h.quick_drop.destination_choose(batch);
        assert!(h.quick_drop.snapshot().question.is_some());
        h.pickers
            .folders
            .lock()
            .unwrap()
            .push_back(Some(destination.clone()));
        h.quick_drop.destination_choose(batch);
        assert_eq!(h.quick_drop.snapshot().question, None);
        assert!(
            h.all(|notice| match notice {
                Notice::QuestionClosed { batch } => Some(*batch),
                _ => None,
            }) == vec![batch]
        );
        let view = h.batch_ended(batch);
        assert!(view.slots.iter().all(|slot| slot.state == "done"));
        assert_eq!(
            view.slots[0].result,
            Some(destination.join("locked-1.webp"))
        );
        assert_eq!(
            view.slots[1].result,
            Some(destination.join("locked-2.webp"))
        );
        assert_eq!(view.slots[2].result, Some(dir.join("a.webp")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r23_later_failures_retried_without_asking() {
        let h = harness(config());
        let dir = temp_dir("r23-later");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let paths = files(&dir, &["locked-1.mp4", "gated-locked-2.mp4"]);
        let batch = pick(&h, &paths, "webp");
        open_question(&h, batch);
        h.quick_drop.destination_given(batch, destination.clone());
        wait_state(&h, batch, 0, "done");
        h.convert.gate.store(true, Ordering::SeqCst);
        let view = h.batch_ended(batch);
        assert_eq!(
            view.slots[1].result,
            Some(destination.join("gated-locked-2.webp"))
        );
        assert_eq!(questions(&h).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r23_destination_kept_after_a_retry_fails_again() {
        let h = harness(config());
        let dir = temp_dir("r23-kept");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let paths = files(&dir, &["nowhere.mp4", "gated-locked.mp4"]);
        let batch = pick(&h, &paths, "webp");
        open_question(&h, batch);
        h.quick_drop.destination_given(batch, destination.clone());
        // The retry with the destination fails again: it stays failed.
        let failed = wait_for(bound(5000), "the retry failing", || {
            let slot = h.slots(batch)[0].clone();
            (slot.state == "failed" && slot.job != h.queue.jobs()[0].id.0).then_some(slot)
        });
        assert_eq!(failed.failure, Some("cannot-write"));
        // A later failure of another job still gets the destination.
        h.convert.gate.store(true, Ordering::SeqCst);
        let view = h.batch_ended(batch);
        assert_eq!(view.slots[0].job, failed.job);
        assert_eq!(
            view.slots[1].result,
            Some(destination.join("gated-locked.webp"))
        );
        assert_eq!(questions(&h).len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Stops writes into a folder; false where this system cannot.
    fn lock_folder(dir: &Path) -> bool {
        let locked = if cfg!(windows) {
            std::process::Command::new("icacls")
                .arg(dir)
                .args(["/deny", "*S-1-1-0:(WD,AD)"])
                .output()
                .is_ok_and(|output| output.status.success())
        } else {
            std::process::Command::new("chmod")
                .arg("555")
                .arg(dir)
                .output()
                .is_ok_and(|output| output.status.success())
        };
        // A user who may write anyway (root) cannot test this.
        let probe = dir.join("probe.tmp");
        if std::fs::write(&probe, "").is_ok() {
            let _ = std::fs::remove_file(probe);
            unlock_folder(dir);
            return false;
        }
        locked
    }

    fn unlock_folder(dir: &Path) {
        if cfg!(windows) {
            let _ = std::process::Command::new("icacls")
                .arg(dir)
                .args(["/remove:d", "*S-1-1-0"])
                .output();
        } else {
            let _ = std::process::Command::new("chmod")
                .arg("755")
                .arg(dir)
                .output();
        }
    }

    #[test]
    fn s010_r23_writable_jobs_stay_beside_source() {
        let h = harness(config());
        let dir = temp_dir("r23-beside");
        let locked = dir.join("locked folder");
        let open = dir.join("open folder");
        let destination = dir.join("elsewhere");
        for folder in [&locked, &open, &destination] {
            std::fs::create_dir(folder).unwrap();
        }
        let mut paths = files(&locked, &["x.mp4"]);
        paths.extend(files(&open, &["y.mp4"]));
        if !lock_folder(&locked) {
            eprintln!("skipped: this system cannot make a folder that refuses writes");
            let _ = std::fs::remove_dir_all(dir);
            return;
        }
        let batch = pick(&h, &paths, "webp");
        let question = open_question(&h, batch);
        assert_eq!(question.folder, locked);
        h.quick_drop.destination_given(batch, destination.clone());
        let view = h.batch_ended(batch);
        unlock_folder(&locked);
        assert_eq!(view.slots[0].result, Some(destination.join("x.webp")));
        assert_eq!(view.slots[1].result, Some(open.join("y.webp")));
        assert_eq!(listing(&locked), ["x.mp4"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r24_declined_never_asks_again() {
        let h = harness(config());
        let dir = temp_dir("r24-declined");
        let paths = files(&dir, &["locked-1.mp4", "gated-locked-2.mp4"]);
        let batch = pick(&h, &paths, "webp");
        open_question(&h, batch);
        h.quick_drop.destination_decline(batch);
        assert_eq!(h.quick_drop.snapshot().question, None);
        let jobs = h.queue.jobs().len();
        h.convert.gate.store(true, Ordering::SeqCst);
        let view = h.batch_ended(batch);
        assert!(view.slots.iter().all(|slot| slot.state == "failed"));
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(questions(&h).len(), 1);
        assert_eq!(h.queue.jobs().len(), jobs);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r24_failing_again_with_destination_stays_failed() {
        let h = harness(config());
        let dir = temp_dir("r24-again");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let batch = pick(&h, &files(&dir, &["nowhere.mp4"]), "webp");
        open_question(&h, batch);
        h.quick_drop.destination_given(batch, destination);
        let summary = wait_for(bound(5000), "the retry ending", || {
            let jobs = h.queue.jobs();
            (jobs.len() == 2 && jobs.iter().all(|job| !job.state.is_active()))
                .then(|| h.batch_ended(batch).summary)
                .flatten()
        });
        assert_eq!(summary.failed, 1);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(h.queue.jobs().len(), 2);
        assert_eq!(questions(&h).len(), 1);
        assert_eq!(h.quick_drop.snapshot().question, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r25_one_question_at_a_time() {
        let h = harness(config());
        let dir = temp_dir("r25-line");
        let first = pick(&h, &files(&dir, &["locked-1.mp4"]), "webp");
        open_question(&h, first);
        let second = pick(&h, &files(&dir, &["locked-2.mp4"]), "webp");
        jobs_ended(&h, second);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(h.quick_drop.snapshot().question.unwrap().batch, first);
        assert_eq!(questions(&h).len(), 1);
        h.quick_drop.destination_decline(first);
        assert_eq!(open_question(&h, second).batch, second);
        let asked: Vec<u64> = questions(&h)
            .iter()
            .map(|question| question.batch)
            .collect();
        assert_eq!(asked, [first, second]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r25_answer_for_another_batch_ignored() {
        let h = harness(config());
        let dir = temp_dir("r25-other");
        let destination = dir.join("elsewhere");
        std::fs::create_dir(&destination).unwrap();
        let first = pick(&h, &files(&dir, &["locked-1.mp4"]), "webp");
        open_question(&h, first);
        let second = pick(&h, &files(&dir, &["locked-2.mp4"]), "webp");
        jobs_ended(&h, second);
        let jobs = h.queue.jobs().len();
        h.quick_drop.destination_given(second, destination.clone());
        h.quick_drop.destination_decline(second);
        h.quick_drop.destination_choose(second);
        assert_eq!(h.pickers.asked.load(Ordering::SeqCst), 0);
        assert_eq!(h.queue.jobs().len(), jobs);
        assert_eq!(h.quick_drop.snapshot().question.unwrap().batch, first);
        assert_eq!(slot_state(&h, second, 0), "failed");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s017_r7_r9_join_is_one_job_named_by_the_user() {
        let h = harness(config());
        let dir = temp_dir("s017-join");
        let paths = files(&dir, &["shot10.png", "clip.mp4", "shot2.png"]);
        let waiting = h.take_and_read(&paths);
        let card = waiting
            .cards
            .iter()
            .find(|card| card.action == "join-gif")
            .expect("a join card");
        assert_eq!((card.applies, card.usable), (2, 3));
        assert_eq!(card.suggested_name.as_deref(), Some("shot2"));
        let batch = h
            .quick_drop
            .pick("join-gif", waiting.revision, Some("my show"))
            .unwrap();
        let ended = jobs_ended(&h, batch);
        assert_eq!(ended.total, 1);
        assert_eq!(ended.slots[0].source, dir.join("shot2.png"));
        assert_eq!(ended.slots[0].result, Some(dir.join("my show.gif")));
        let joined = h.queue.jobs()[0].files();
        assert_eq!(joined, [dir.join("shot2.png"), dir.join("shot10.png")]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
