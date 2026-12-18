//! What an engine gives the queue and what the queue gives an engine
//! (S003-R2, R10, R14, R18, R21, R28).

use std::collections::BTreeMap;
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use mediapp_workflow::{CapabilityDescription, Literal, Number, Unavailable};

use crate::output::Scope;

/// Something that runs the steps of one or more capabilities. A workflow
/// names capabilities, never engines (S003-R2).
pub trait Engine: Send + Sync {
    /// The capabilities it runs, each with the kind of work of its steps
    /// (S003-R10, R28).
    fn capabilities(&self) -> &[CapabilityDescription];

    /// Whether it can run this capability now, such as its program being
    /// present.
    fn available(&self, capability: &str) -> Result<(), Unavailable>;

    /// Runs one step. It reports progress, checks for a cancel at least
    /// every 100 ms and reserves each file before creating it, through the
    /// context (S003-R14, R18, R28).
    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError>;
}

/// The results of a step, by result name.
pub type Outputs = BTreeMap<String, Value>;

/// A value passed into or out of a step, or given for a workflow input.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    File(PathBuf),
    Files(Vec<PathBuf>),
    Text(String),
    Number(f64),
}

impl Value {
    /// The files the value holds, if any.
    pub fn paths(&self) -> &[PathBuf] {
        match self {
            Value::File(path) => std::slice::from_ref(path),
            Value::Files(paths) => paths,
            Value::Text(_) | Value::Number(_) => &[],
        }
    }

    /// The value as a setting's value, for a text or a number.
    pub(crate) fn literal(&self) -> Option<Literal> {
        match self {
            Value::Text(text) => Some(Literal::Text(text.clone())),
            Value::Number(number) => Number::from_f64(*number).map(Literal::Number),
            Value::File(_) | Value::Files(_) => None,
        }
    }

    /// A workflow input's default as a value.
    pub(crate) fn from_literal(literal: &Literal) -> Option<Value> {
        match literal {
            Literal::Text(text) => Some(Value::Text(text.clone())),
            Literal::Number(number) => number.as_f64().map(Value::Number),
            _ => None,
        }
    }
}

/// One step as its engine runs it: inputs resolved to values, every setting
/// given a value (its capability's default when the workflow left it out).
#[derive(Clone, Debug, PartialEq)]
pub struct StepRun {
    /// The step's id in its workflow.
    pub step: String,
    pub capability: String,
    pub inputs: BTreeMap<String, Value>,
    pub settings: BTreeMap<String, Literal>,
    /// The job's source file, which names its outputs (S004-R2): the first
    /// file of the input that made the batch, else of the first file input.
    pub source: Option<PathBuf>,
    /// The folder the submission asked for, used instead of the source's
    /// folder (S004-R6).
    pub destination: Option<PathBuf>,
    /// True when the step gives a final result of the workflow, so it writes
    /// a named output; false when its file only feeds another step, so it
    /// writes a scratch file (S004-R2).
    pub is_final: bool,
}

impl StepRun {
    /// A text setting's value.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.settings.get(name) {
            Some(Literal::Text(text)) => Some(text),
            _ => None,
        }
    }

    /// A number setting's value.
    pub fn number(&self, name: &str) -> Option<f64> {
        match self.settings.get(name) {
            Some(Literal::Number(number)) => number.as_f64(),
            _ => None,
        }
    }
}

/// How far a running step has got (S003-R14).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    /// From 0 to 100.
    Percent(f64),
    /// The step cannot tell its length.
    Working,
}

/// Why a step failed (S003-R21). The message shown is made from this in the
/// language in effect when it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    FileNotFound,
    CannotRead,
    NoSpace,
    CannotWrite,
    EngineStopped,
    Other,
}

impl Reason {
    /// The reason for a failed read of a file.
    pub fn of_read(error: &io::Error) -> Reason {
        match error.kind() {
            io::ErrorKind::NotFound => Reason::FileNotFound,
            _ => Reason::CannotRead,
        }
    }

    /// The reason for a failed write of a file.
    pub fn of_write(error: &io::Error) -> Reason {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Reason::NoSpace,
            _ => Reason::CannotWrite,
        }
    }
}

/// A step's failure: one reason, the file concerned if any, and the
/// engine's own text, which goes to the log (S003-R21, R23).
#[derive(Clone, Debug, PartialEq)]
pub struct StepError {
    pub reason: Reason,
    pub file: Option<PathBuf>,
    pub text: String,
}

impl StepError {
    pub fn new(reason: Reason, text: impl Into<String>) -> Self {
        StepError {
            reason,
            file: None,
            text: text.into(),
        }
    }

    /// The same failure, naming a file.
    pub fn with_file(mut self, file: impl Into<PathBuf>) -> Self {
        self.file = Some(file.into());
        self
    }

    /// The failure a step returns when it stops because it was cancelled.
    pub fn cancelled() -> Self {
        StepError::new(Reason::Other, "cancelled")
    }
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.file {
            Some(file) => write!(f, "{:?} ({}): {}", self.reason, file.display(), self.text),
            None => write!(f, "{:?}: {}", self.reason, self.text),
        }
    }
}

impl std::error::Error for StepError {}

/// Why a file could not be reserved (S003-R28).
#[derive(Debug)]
pub enum ReserveError {
    /// Something already exists at that path: a file, a folder, or the same
    /// file spelled differently. It is never touched.
    Exists(PathBuf),
    /// The file could not be created.
    Io { path: PathBuf, error: io::Error },
}

impl fmt::Display for ReserveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReserveError::Exists(path) => write!(f, "{} already exists", path.display()),
            ReserveError::Io { path, error } => {
                write!(f, "{} cannot be created: {error}", path.display())
            }
        }
    }
}

impl std::error::Error for ReserveError {}

impl From<ReserveError> for StepError {
    fn from(error: ReserveError) -> Self {
        let text = error.to_string();
        match error {
            ReserveError::Exists(path) => StepError::new(Reason::CannotWrite, text).with_file(path),
            ReserveError::Io { path, error } => {
                StepError::new(Reason::of_write(&error), text).with_file(path)
            }
        }
    }
}

/// The state of one running step that its engine and the scheduler share.
#[derive(Debug)]
pub(crate) struct StepShared {
    pub(crate) cancelled: AtomicBool,
    pub(crate) progress: Mutex<Progress>,
}

impl StepShared {
    pub(crate) fn new() -> Self {
        StepShared {
            cancelled: AtomicBool::new(false),
            progress: Mutex::new(Progress::Percent(0.0)),
        }
    }

    pub(crate) fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub(crate) fn progress(&self) -> Progress {
        *self
            .progress
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// What the queue gives a running step: progress, the cancel flag and file
/// reservation (S003-R14, R18, R28).
#[derive(Clone, Debug)]
pub struct StepContext {
    shared: Arc<StepShared>,
    pub(crate) files: Arc<Mutex<Vec<PathBuf>>>,
    /// What the job gives the step for naming its outputs (S004).
    pub(crate) scope: Scope,
    /// True for a step the app runs outside the queue: it may create no
    /// file (S003-R28 as amended for S010-R11).
    pub(crate) outside: bool,
}

/// Stops a step run outside the queue: its context reports a cancel, so
/// its program is ended as on a cancel (S003-R18).
#[derive(Clone, Debug)]
pub struct Stop(Arc<StepShared>);

impl Stop {
    pub fn stop(&self) {
        self.0.cancel();
    }

    /// True once [`Stop::stop`] was called.
    pub fn stopped(&self) -> bool {
        self.0.cancelled.load(Ordering::SeqCst)
    }
}

/// The failure of a step outside the queue that asked to create a file.
pub(crate) fn outside_refusal() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "a step run outside the queue may create no file",
    )
}

impl StepContext {
    pub(crate) fn new(shared: Arc<StepShared>, files: Arc<Mutex<Vec<PathBuf>>>) -> Self {
        StepContext {
            shared,
            files,
            scope: Scope::default(),
            outside: false,
        }
    }

    /// A context for running an engine outside the queue, for reading that
    /// writes nothing (S003-R28 as amended for S010-R11): every file the
    /// step would create is refused, and the [`Stop`] ends it as a cancel
    /// does, its programs within the time of S003-R18. A program it starts
    /// runs as in a step: below normal priority, with no window, tied to
    /// the app.
    pub fn outside_queue() -> (StepContext, Stop) {
        let shared = Arc::new(StepShared::new());
        let mut cx = StepContext::new(Arc::clone(&shared), Arc::new(Mutex::new(Vec::new())));
        cx.outside = true;
        (cx, Stop(shared))
    }

    /// The same context for a step of a job that names its outputs.
    pub(crate) fn with_scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }

    /// Reports how far the step has got. A percentage is kept between 0
    /// and 100.
    pub fn progress(&self, progress: Progress) {
        let progress = match progress {
            Progress::Percent(value) if value.is_nan() => Progress::Percent(0.0),
            Progress::Percent(value) => Progress::Percent(value.clamp(0.0, 100.0)),
            Progress::Working => Progress::Working,
        };
        *self
            .shared
            .progress
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = progress;
    }

    /// True once the step's job is cancelled or has failed; the step should
    /// stop and return.
    pub fn cancelled(&self) -> bool {
        self.shared.cancelled.load(Ordering::SeqCst)
    }

    /// Creates a new file for the step to write, and records it as created
    /// by the job, so the queue can remove it. Fails, touching nothing, if
    /// anything already exists at the path (S003-R24, R28).
    pub fn reserve(&self, path: impl AsRef<Path>) -> Result<File, ReserveError> {
        let given = path.as_ref();
        if self.outside {
            return Err(ReserveError::Io {
                path: given.to_path_buf(),
                error: outside_refusal(),
            });
        }
        // Kept as an absolute path, so removing it later never depends on the
        // current folder at that time. Errors name the path as given.
        let full = std::path::absolute(given).map_err(|error| ReserveError::Io {
            path: given.to_path_buf(),
            error,
        })?;
        // The exclusive create is what makes the path the job's own: a path
        // where anything already existed can never enter the delete set.
        match OpenOptions::new().write(true).create_new(true).open(&full) {
            Ok(file) => {
                self.files
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .push(full);
                Ok(file)
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                Err(ReserveError::Exists(given.to_path_buf()))
            }
            // A folder at the path is reported as "access denied" on Windows.
            Err(_) if full.exists() => Err(ReserveError::Exists(given.to_path_buf())),
            Err(error) => Err(ReserveError::Io {
                path: given.to_path_buf(),
                error,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s003_r24_relative_reservation_is_kept_absolute() {
        let files = Arc::new(Mutex::new(Vec::new()));
        let cx = StepContext::new(Arc::new(StepShared::new()), files.clone());
        let name = format!("mediapp-relative-{}.part", std::process::id());
        let file = cx.reserve(&name).expect("the file is reserved");
        drop(file);
        let kept = files.lock().unwrap()[0].clone();
        // Removal later uses this path, whatever the current folder is then.
        assert!(kept.is_absolute(), "{kept:?}");
        assert_eq!(kept, std::env::current_dir().unwrap().join(&name));
        std::fs::remove_file(kept).unwrap();
    }
}
