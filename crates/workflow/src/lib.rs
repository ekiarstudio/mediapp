//! The workflow format (spec 003): the types of a workflow, reading and
//! writing its file, the descriptions of the capabilities its steps name, and
//! checking a workflow against them. No threads and no files: callers pass
//! text and get text back.
//!
//! The format is described in `docs/formats/workflow.md`.

mod capability;
mod read;
mod write;

use std::collections::BTreeMap;
use std::fmt;

pub use capability::{
    CapabilityDescription, Catalog, Port, SettingDescription, SettingType, Unavailable,
    UnavailableCode, Work,
};
pub use read::read;
pub use serde_json::Number;
pub use write::write;

/// The value of `format` in every workflow file.
pub const FORMAT: &str = "mediapp-workflow";
/// The format version this app reads and writes.
pub const VERSION: u64 = 1;
/// The lowest app version that reads files of [`VERSION`].
pub const READABLE_BY: &str = "0.1.0";

/// A workflow: a graph of steps, each naming a capability (S003-R1).
#[derive(Clone, Debug, PartialEq)]
pub struct Workflow {
    pub name: String,
    pub inputs: Vec<Input>,
    pub steps: Vec<Step>,
    pub results: Vec<Output>,
}

/// An input of the workflow, which a form can show: a name and a kind, and
/// for a file kind, one file or several (S003-R1).
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    /// Present for a file kind, absent for text and number.
    pub files: Option<Files>,
    /// Only fills a form; only text and number inputs have one.
    pub default: Option<Literal>,
}

/// The kinds of workflow inputs and of capability inputs and results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Image,
    Video,
    Animation,
    Audio,
    Text,
    Number,
}

impl Kind {
    pub(crate) const ALL: [Kind; 6] = [
        Kind::Image,
        Kind::Video,
        Kind::Animation,
        Kind::Audio,
        Kind::Text,
        Kind::Number,
    ];

    /// The name used in the file.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Image => "image",
            Kind::Video => "video",
            Kind::Animation => "animation",
            Kind::Audio => "audio",
            Kind::Text => "text",
            Kind::Number => "number",
        }
    }

    /// True for the kinds that carry files.
    pub fn is_file(self) -> bool {
        !matches!(self, Kind::Text | Kind::Number)
    }
}

/// Whether a file input or result takes one file or several.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    One,
    Several,
}

impl Files {
    /// The name used in the file.
    pub fn name(self) -> &'static str {
        match self {
            Files::One => "one",
            Files::Several => "several",
        }
    }
}

/// One step: a capability, where its inputs come from and its settings.
/// Both maps are written with their keys sorted.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub id: String,
    pub capability: String,
    pub inputs: BTreeMap<String, Source>,
    pub settings: BTreeMap<String, Setting>,
}

/// Where a step input comes from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// `{"input": id}`: an input of the workflow.
    Input(String),
    /// `{"step": id, "result": name}`: a result of another step.
    Step(StepResult),
}

/// A result of one step, by step id and result name.
#[derive(Clone, Debug, PartialEq)]
pub struct StepResult {
    pub step: String,
    pub result: String,
}

/// A step's setting: a value written in the workflow, or an input of the
/// workflow. A setting left out takes its capability's default.
#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    /// `{"value": v}`.
    Value(Literal),
    /// `{"input": id}`.
    Input(String),
}

/// A final result of the workflow.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub id: String,
    pub from: StepResult,
}

/// A JSON value as written in a workflow. Objects keep their keys sorted, so
/// writing never depends on the order they were read in.
#[derive(Clone, Debug)]
pub enum Literal {
    Null,
    Bool(bool),
    /// Never NaN or infinity: JSON has no way to write them.
    Number(Number),
    Text(String),
    List(Vec<Literal>),
    Map(BTreeMap<String, Literal>),
}

/// Literals are equal when they are written alike: `2.0` and `2` are the
/// same number.
impl PartialEq for Literal {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Literal::Null, Literal::Null) => true,
            (Literal::Bool(a), Literal::Bool(b)) => a == b,
            (Literal::Number(a), Literal::Number(b)) => write::normal(a) == write::normal(b),
            (Literal::Text(a), Literal::Text(b)) => a == b,
            (Literal::List(a), Literal::List(b)) => a == b,
            (Literal::Map(a), Literal::Map(b)) => a == b,
            _ => false,
        }
    }
}

/// Where in a workflow a problem was found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Workflow,
    /// An input of the workflow, by id, or by position when it has none.
    Input(String),
    Step(String),
    Result(String),
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Place::Workflow => write!(f, "the workflow"),
            Place::Input(label) => write!(f, "input {label}"),
            Place::Step(label) => write!(f, "step {label}"),
            Place::Result(label) => write!(f, "result {label}"),
        }
    }
}

/// Why a workflow was refused. Each names the problem and where it is
/// (S003-R5, R6).
#[derive(Clone, Debug, PartialEq)]
pub enum WorkflowError {
    /// The text is not JSON.
    NotJson {
        detail: String,
    },
    /// JSON, but not a workflow file.
    NotAWorkflow,
    NoVersion,
    /// The version is not a whole number from 1 up.
    BadVersion,
    /// Stored by a newer version of the format (S003-R6).
    Newer {
        version: u64,
        readable_by: Option<String>,
    },
    UnknownField {
        place: Place,
        field: String,
    },
    MissingField {
        place: Place,
        field: String,
    },
    /// A field holds something it cannot hold.
    BadField {
        place: Place,
        field: String,
        expected: &'static str,
    },
    /// An id used twice in one list.
    DuplicateId {
        place: Place,
    },
    NoStep,
    /// The steps read from each other in a circle through this step.
    Loop {
        place: Place,
    },
    UnknownCapability {
        place: Place,
        capability: String,
    },
    /// The capability is known but no engine can run it now.
    Unavailable {
        place: Place,
        capability: String,
        reason: String,
    },
    UnknownSetting {
        place: Place,
        setting: String,
        capability: String,
    },
    SettingNotAccepted {
        place: Place,
        setting: String,
    },
    UnknownStepInput {
        place: Place,
        input: String,
        capability: String,
    },
    /// An input of the step's capability that nothing is connected to.
    NotConnected {
        place: Place,
        input: String,
    },
    /// A connection to a workflow input that does not exist.
    NoSuchInput {
        place: Place,
        field: String,
        input: String,
    },
    /// A connection to a step that does not exist.
    NoSuchStep {
        place: Place,
        field: String,
        step: String,
    },
    /// A connection to a result its step does not have.
    NoSuchResult {
        place: Place,
        field: String,
        step: String,
        result: String,
    },
    /// A connection between a result and an input of different kinds, or of
    /// one file and several.
    KindMismatch {
        place: Place,
        field: String,
        given: String,
        wanted: String,
    },
    /// An input with no default and no value given.
    MissingInput {
        place: Place,
    },
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkflowError::NotJson { detail } => {
                write!(f, "The file cannot be read as a workflow: {detail}.")
            }
            WorkflowError::NotAWorkflow => write!(f, "The file is not a workflow."),
            WorkflowError::NoVersion => write!(f, "The workflow has no version."),
            WorkflowError::BadVersion => {
                write!(f, "The workflow's version is not a whole number from 1 up.")
            }
            WorkflowError::Newer {
                version,
                readable_by: Some(app),
            } => write!(
                f,
                "The workflow uses version {version} of the format, which needs app version \
                 {app} or later."
            ),
            WorkflowError::Newer {
                version,
                readable_by: None,
            } => write!(
                f,
                "The workflow uses version {version} of the format, which needs a newer app."
            ),
            WorkflowError::UnknownField { place, field } => {
                write!(f, "In {place}, the field \"{field}\" is not known.")
            }
            WorkflowError::MissingField { place, field } => {
                write!(f, "In {place}, the field \"{field}\" is missing.")
            }
            WorkflowError::BadField {
                place,
                field,
                expected,
            } => write!(f, "In {place}, the field \"{field}\" must be {expected}."),
            WorkflowError::DuplicateId { place } => write!(f, "The id of {place} is used twice."),
            WorkflowError::NoStep => write!(f, "The workflow has no step."),
            WorkflowError::Loop { place } => {
                write!(f, "The steps form a loop through {place}.")
            }
            WorkflowError::UnknownCapability { place, capability } => {
                write!(
                    f,
                    "In {place}, the capability \"{capability}\" is not known."
                )
            }
            WorkflowError::Unavailable {
                place,
                capability,
                reason,
            } => write!(
                f,
                "In {place}, no engine is available for the capability \"{capability}\": {reason}."
            ),
            WorkflowError::UnknownSetting {
                place,
                setting,
                capability,
            } => write!(
                f,
                "In {place}, the capability \"{capability}\" has no setting \"{setting}\"."
            ),
            WorkflowError::SettingNotAccepted { place, setting } => write!(
                f,
                "In {place}, the setting \"{setting}\" does not accept the value given."
            ),
            WorkflowError::UnknownStepInput {
                place,
                input,
                capability,
            } => write!(
                f,
                "In {place}, the capability \"{capability}\" has no input \"{input}\"."
            ),
            WorkflowError::NotConnected { place, input } => {
                write!(f, "In {place}, the input \"{input}\" is not connected.")
            }
            WorkflowError::NoSuchInput {
                place,
                field,
                input,
            } => write!(
                f,
                "In {place}, \"{field}\" comes from input \"{input}\", which does not exist."
            ),
            WorkflowError::NoSuchStep { place, field, step } => write!(
                f,
                "In {place}, \"{field}\" comes from step \"{step}\", which does not exist."
            ),
            WorkflowError::NoSuchResult {
                place,
                field,
                step,
                result,
            } => write!(
                f,
                "In {place}, \"{field}\" comes from the result \"{result}\" of step \"{step}\", \
                 which that step does not have."
            ),
            WorkflowError::KindMismatch {
                place,
                field,
                given,
                wanted,
            } => write!(
                f,
                "In {place}, \"{field}\" gets {given} but takes {wanted}."
            ),
            WorkflowError::MissingInput { place } => {
                write!(f, "No value was given for {place}, which has no default.")
            }
        }
    }
}

impl std::error::Error for WorkflowError {}
