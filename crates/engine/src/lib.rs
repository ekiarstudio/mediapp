//! The engine (spec 003): the contract every engine meets, the registry that
//! holds which engine runs each capability, and the one job queue that runs
//! workflows as jobs, with limits, progress, cancelling, retry, file
//! reservation, the log, and the engine programs that run as separate
//! processes.
//!
//! No async runtime: one scheduler thread owns the queue, and steps and file
//! removal run on worker threads.

mod child;
mod contract;
mod log;
mod output;
mod queue;
mod registry;
mod scheduler;
mod submit;
#[cfg(feature = "test-steps")]
pub mod test_steps;

pub use child::{ChildProgram, KILL_AFTER, RawEnd, end_all_programs};
pub use contract::{
    Engine, Outputs, Progress, Reason, ReserveError, StepContext, StepError, StepRun, Stop, Value,
};
pub use log::{CUT, LOG_FILE, LOG_LIMIT, Log, OLD_LOG_FILE, SECRET, TEXT_LIMIT};
pub use mediapp_workflow as workflow;
pub use output::{
    MAX_NUMBER, Output, OutputRequest, PART, SCRATCH, Scratch, clean_name, proposed_name,
};
pub use queue::{
    BatchId, BatchRecord, BatchSummary, Config, Event, Failure, JobId, JobRecord, JobState, Limits,
    ProgressReport, Queue, RetryError, StepProgress, StepRecord, SubmitOptions, Submitted,
    limits_for,
};
pub use registry::Registry;
pub use submit::SubmitError;
