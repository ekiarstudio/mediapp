//! Capability descriptions, and checking a workflow against the
//! capabilities the app knows (S003-R1, R5, R10).

use std::collections::{BTreeMap, HashMap};
use std::fmt;

use crate::{Files, Input, Kind, Literal, Place, Setting, Source, Step, Workflow, WorkflowError};

/// What a capability takes and gives. Its settings' defaults belong to the
/// capability, so they are the same whichever engine runs it (S003-R1).
#[derive(Clone, Debug, PartialEq)]
pub struct CapabilityDescription {
    /// Such as `video.speed`.
    pub id: String,
    /// Every input must be connected in a step.
    pub inputs: Vec<Port>,
    pub results: Vec<Port>,
    pub settings: Vec<SettingDescription>,
    /// The kind of work of a step of this capability (S003-R10).
    pub work: Work,
}

impl CapabilityDescription {
    /// A capability with no inputs, results or settings, whose kind of work
    /// is not declared and so is processor work (S003-R10).
    pub fn new(id: impl Into<String>) -> Self {
        CapabilityDescription {
            id: id.into(),
            inputs: Vec::new(),
            results: Vec::new(),
            settings: Vec::new(),
            work: Work::default(),
        }
    }
}

/// The kind of work a step does, which decides the limit it counts against
/// (S003-R10).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Work {
    #[default]
    Processor,
    Graphics,
    Network,
}

/// An input or result of a capability.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub name: String,
    pub kind: Kind,
    /// Present for a file kind, absent for text and number.
    pub files: Option<Files>,
}

impl Port {
    /// A port that carries files.
    pub fn file(name: impl Into<String>, kind: Kind, files: Files) -> Self {
        Port {
            name: name.into(),
            kind,
            files: Some(files),
        }
    }

    /// A port that carries a text or a number.
    pub fn value(name: impl Into<String>, kind: Kind) -> Self {
        Port {
            name: name.into(),
            kind,
            files: None,
        }
    }
}

/// A setting of a capability.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingDescription {
    pub name: String,
    /// Its type and the values it accepts.
    pub value: SettingType,
    /// Taken when a workflow leaves the setting out.
    pub default: Literal,
    /// A secret value is never written to the log (S003-R23).
    pub secret: bool,
}

/// The type of a setting and the values it accepts.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingType {
    /// A number, within the limits given (both included).
    Number { min: Option<f64>, max: Option<f64> },
    /// A text, one of the list when there is one.
    Text { one_of: Option<Vec<String>> },
}

impl SettingDescription {
    /// True when the setting accepts this value.
    pub fn accepts(&self, value: &Literal) -> bool {
        match (&self.value, value) {
            (SettingType::Number { min, max }, Literal::Number(number)) => {
                number.as_f64().is_some_and(|number| {
                    min.is_none_or(|min| number >= min) && max.is_none_or(|max| number <= max)
                })
            }
            (SettingType::Text { one_of }, Literal::Text(text)) => {
                one_of.as_ref().is_none_or(|list| list.contains(text))
            }
            _ => false,
        }
    }

    /// The kind of workflow input that can give this setting its value.
    fn kind(&self) -> Kind {
        match self.value {
            SettingType::Number { .. } => Kind::Number,
            SettingType::Text { .. } => Kind::Text,
        }
    }
}

/// Why a capability cannot run now, such as its program being missing: a
/// code, which the interface shows in the user's language, and the English
/// text, which goes to the log and standard error (S005-R3). A run-time
/// type, not part of the workflow file format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unavailable {
    pub code: UnavailableCode,
    pub reason: String,
}

impl Unavailable {
    pub fn new(code: UnavailableCode, reason: impl Into<String>) -> Self {
        Unavailable {
            code,
            reason: reason.into(),
        }
    }
}

/// The reason a capability is unavailable, as a code (S005-R3 as amended
/// for S010-R14, R20).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UnavailableCode {
    /// Its engine is still checking its programs.
    Checking,
    /// A program or a file it needs is missing.
    Missing,
    /// A program is there but does not run.
    CannotRun,
    /// A program is not the version expected.
    OtherVersion,
    /// A file differs from the one expected.
    Changed,
    /// Any other reason.
    Other,
    /// No engine runs the capability.
    NoEngine,
}

impl UnavailableCode {
    /// The code as the interface reads it.
    pub fn name(self) -> &'static str {
        match self {
            UnavailableCode::Checking => "checking",
            UnavailableCode::Missing => "missing",
            UnavailableCode::CannotRun => "cannot-run",
            UnavailableCode::OtherVersion => "other-version",
            UnavailableCode::Changed => "changed",
            UnavailableCode::Other => "other",
            UnavailableCode::NoEngine => "no-engine",
        }
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

/// The capabilities the app knows, and whether an engine can run each now.
pub trait Catalog {
    fn description(&self, capability: &str) -> Option<&CapabilityDescription>;
    fn available(&self, capability: &str) -> Result<(), Unavailable>;
}

/// The kind of a value and whether it is one file or several, as named in
/// messages.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Shape {
    kind: Kind,
    files: Option<Files>,
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.files {
            None => write!(f, "a {}", self.kind.name()),
            Some(Files::One) => write!(f, "one {} file", self.kind.name()),
            Some(Files::Several) => write!(f, "several {} files", self.kind.name()),
        }
    }
}

impl From<&Port> for Shape {
    fn from(port: &Port) -> Self {
        Shape {
            kind: port.kind,
            files: port.files,
        }
    }
}

impl From<&Input> for Shape {
    fn from(input: &Input) -> Self {
        Shape {
            kind: input.kind,
            files: input.files,
        }
    }
}

fn quoted(id: &str) -> String {
    format!("\"{id}\"")
}

impl Workflow {
    /// Checks the workflow against the capabilities the app knows. The
    /// first problem found is the one refusal; nothing about the workflow is
    /// changed (S003-R5).
    pub fn check(&self, catalog: &dyn Catalog) -> Result<(), WorkflowError> {
        if self.steps.is_empty() {
            return Err(WorkflowError::NoStep);
        }
        unique(self.inputs.iter().map(|input| &input.id), Place::Input)?;
        unique(self.steps.iter().map(|step| &step.id), Place::Step)?;
        unique(self.results.iter().map(|result| &result.id), Place::Result)?;

        let inputs: HashMap<&str, &Input> = self
            .inputs
            .iter()
            .map(|input| (input.id.as_str(), input))
            .collect();
        let mut described: HashMap<&str, &CapabilityDescription> = HashMap::new();
        for step in &self.steps {
            let place = Place::Step(quoted(&step.id));
            let description = catalog.description(&step.capability).ok_or_else(|| {
                WorkflowError::UnknownCapability {
                    place: place.clone(),
                    capability: step.capability.clone(),
                }
            })?;
            catalog.available(&step.capability).map_err(|unavailable| {
                WorkflowError::Unavailable {
                    place,
                    capability: step.capability.clone(),
                    reason: unavailable.reason,
                }
            })?;
            described.insert(&step.id, description);
        }

        for step in &self.steps {
            check_step(step, described[step.id.as_str()], &inputs, &described)?;
        }
        for result in &self.results {
            let place = Place::Result(quoted(&result.id));
            result_shape(&place, "from", &result.from, &described)?;
        }
        no_loop(self)
    }

    /// Refuses the first input that has no default and was given no value
    /// (S003-R5). `given` tells whether a value was given for an input id.
    pub fn missing_input(&self, given: impl Fn(&str) -> bool) -> Result<(), WorkflowError> {
        match self
            .inputs
            .iter()
            .find(|input| input.default.is_none() && !given(&input.id))
        {
            Some(input) => Err(WorkflowError::MissingInput {
                place: Place::Input(quoted(&input.id)),
            }),
            None => Ok(()),
        }
    }
}

impl Step {
    /// The step's settings with every setting it leaves out given its
    /// capability's default (S003-R1).
    pub fn settings_with_defaults(
        &self,
        description: &CapabilityDescription,
    ) -> BTreeMap<String, Setting> {
        let mut settings = self.settings.clone();
        for setting in &description.settings {
            settings
                .entry(setting.name.clone())
                .or_insert_with(|| Setting::Value(setting.default.clone()));
        }
        settings
    }
}

/// Refuses an id used twice in one list.
fn unique<'a>(
    ids: impl Iterator<Item = &'a String>,
    place: fn(String) -> Place,
) -> Result<(), WorkflowError> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(WorkflowError::DuplicateId {
                place: place(quoted(id)),
            });
        }
    }
    Ok(())
}

fn check_step(
    step: &Step,
    description: &CapabilityDescription,
    inputs: &HashMap<&str, &Input>,
    described: &HashMap<&str, &CapabilityDescription>,
) -> Result<(), WorkflowError> {
    let place = Place::Step(quoted(&step.id));
    for (name, setting) in &step.settings {
        let Some(accepted) = description
            .settings
            .iter()
            .find(|candidate| &candidate.name == name)
        else {
            return Err(WorkflowError::UnknownSetting {
                place,
                setting: name.clone(),
                capability: description.id.clone(),
            });
        };
        let not_accepted = || WorkflowError::SettingNotAccepted {
            place: place.clone(),
            setting: name.clone(),
        };
        match setting {
            Setting::Value(value) => {
                if !accepted.accepts(value) {
                    return Err(not_accepted());
                }
            }
            Setting::Input(id) => {
                let field = format!("settings.{name}");
                let input = workflow_input(&place, &field, id, inputs)?;
                let wanted = Shape {
                    kind: accepted.kind(),
                    files: None,
                };
                if Shape::from(input) != wanted {
                    return Err(mismatch(&place, field, input.into(), wanted));
                }
                if input
                    .default
                    .as_ref()
                    .is_some_and(|default| !accepted.accepts(default))
                {
                    return Err(not_accepted());
                }
            }
        }
    }

    for (name, source) in &step.inputs {
        let Some(port) = description.inputs.iter().find(|port| &port.name == name) else {
            return Err(WorkflowError::UnknownStepInput {
                place,
                input: name.clone(),
                capability: description.id.clone(),
            });
        };
        let field = format!("inputs.{name}");
        let given = match source {
            Source::Input(id) => Shape::from(workflow_input(&place, &field, id, inputs)?),
            Source::Step(from) => result_shape(&place, &field, from, described)?,
        };
        let wanted = Shape::from(port);
        if given != wanted {
            return Err(mismatch(&place, field, given, wanted));
        }
    }
    if let Some(port) = description
        .inputs
        .iter()
        .find(|port| !step.inputs.contains_key(&port.name))
    {
        return Err(WorkflowError::NotConnected {
            place,
            input: port.name.clone(),
        });
    }
    Ok(())
}

fn workflow_input<'a>(
    place: &Place,
    field: &str,
    id: &str,
    inputs: &HashMap<&str, &'a Input>,
) -> Result<&'a Input, WorkflowError> {
    inputs
        .get(id)
        .copied()
        .ok_or_else(|| WorkflowError::NoSuchInput {
            place: place.clone(),
            field: field.to_owned(),
            input: id.to_owned(),
        })
}

/// The shape of a step's result that a connection names.
fn result_shape(
    place: &Place,
    field: &str,
    from: &crate::StepResult,
    described: &HashMap<&str, &CapabilityDescription>,
) -> Result<Shape, WorkflowError> {
    let description =
        described
            .get(from.step.as_str())
            .ok_or_else(|| WorkflowError::NoSuchStep {
                place: place.clone(),
                field: field.to_owned(),
                step: from.step.clone(),
            })?;
    let port = description
        .results
        .iter()
        .find(|port| port.name == from.result)
        .ok_or_else(|| WorkflowError::NoSuchResult {
            place: place.clone(),
            field: field.to_owned(),
            step: from.step.clone(),
            result: from.result.clone(),
        })?;
    Ok(port.into())
}

fn mismatch(place: &Place, field: String, given: Shape, wanted: Shape) -> WorkflowError {
    WorkflowError::KindMismatch {
        place: place.clone(),
        field,
        given: given.to_string(),
        wanted: wanted.to_string(),
    }
}

/// Refuses a workflow whose steps read from each other in a circle. Steps
/// are taken off while nothing they read from is left; any left at the end
/// are in a loop, or read from one.
fn no_loop(workflow: &Workflow) -> Result<(), WorkflowError> {
    let reads = |step: &Step| -> Vec<String> {
        step.inputs
            .values()
            .filter_map(|source| match source {
                Source::Step(from) => Some(from.step.clone()),
                Source::Input(_) => None,
            })
            .collect()
    };
    let mut left: Vec<(&Step, Vec<String>)> = workflow
        .steps
        .iter()
        .map(|step| (step, reads(step)))
        .collect();
    loop {
        let before = left.len();
        let waiting: Vec<String> = left.iter().map(|(step, _)| step.id.clone()).collect();
        left.retain(|(_, from)| from.iter().any(|id| waiting.contains(id)));
        if left.is_empty() {
            return Ok(());
        }
        if left.len() == before {
            // Every step left reads from another one left, so following
            // those reads from any of them comes back to a step of a loop.
            let mut seen = Vec::new();
            let mut at = 0;
            while !seen.contains(&at) {
                seen.push(at);
                let (_, from) = &left[at];
                at = left
                    .iter()
                    .position(|(step, _)| from.contains(&step.id))
                    .unwrap_or(at);
            }
            return Err(WorkflowError::Loop {
                place: Place::Step(quoted(&left[at].0.id)),
            });
        }
    }
}
