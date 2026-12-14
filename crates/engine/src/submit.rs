//! Checking a submission and turning it into jobs, on the caller's thread
//! (S003-R5, R8, R9).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use mediapp_workflow::{
    Catalog, Files, Input, Kind, Literal, Setting, Source, Work, Workflow, WorkflowError,
};

use crate::{Registry, Value};

/// Why a submission was refused whole: nothing is added to the queue, and
/// the one message names the problem and where it is (S003-R5, R9).
#[derive(Clone, Debug, PartialEq)]
pub enum SubmitError {
    /// The workflow itself, as read and checked against the registry.
    Workflow(WorkflowError),
    /// A value was given for an input the workflow does not have.
    UnknownInput { input: String },
    /// A value of the wrong kind, or files for an input that takes none.
    WrongValue { input: String, wanted: String },
    /// An empty list of files.
    NoFiles { input: String },
    /// A value that the setting the input feeds does not accept.
    NotAccepted {
        input: String,
        step: String,
        setting: String,
    },
    /// Several files given to two inputs that each take one file (S003-R9).
    TwoBatches { first: String, second: String },
}

impl From<WorkflowError> for SubmitError {
    fn from(error: WorkflowError) -> Self {
        SubmitError::Workflow(error)
    }
}

impl fmt::Display for SubmitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubmitError::Workflow(error) => error.fmt(f),
            SubmitError::UnknownInput { input } => {
                write!(f, "The workflow has no input \"{input}\".")
            }
            SubmitError::WrongValue { input, wanted } => {
                write!(f, "The value given for input \"{input}\" must be {wanted}.")
            }
            SubmitError::NoFiles { input } => write!(f, "No file was given for input \"{input}\"."),
            SubmitError::NotAccepted {
                input,
                step,
                setting,
            } => write!(
                f,
                "The value given for input \"{input}\" is not accepted by the setting \
                 \"{setting}\" of step \"{step}\"."
            ),
            SubmitError::TwoBatches { first, second } => write!(
                f,
                "Several files were given to both input \"{first}\" and input \"{second}\", \
                 which each take one file; only one of them may be given several."
            ),
        }
    }
}

impl std::error::Error for SubmitError {}

/// How a job runs its workflow: the steps in workflow order, each with the
/// steps it reads from and its settings resolved. Shared by every job of a
/// submission, whose settings are the same in each.
#[derive(Debug)]
pub(crate) struct Plan {
    pub(crate) steps: Vec<PlannedStep>,
    /// Every value of a secret setting, never written to the log (S003-R23).
    pub(crate) secrets: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct PlannedStep {
    pub(crate) id: String,
    pub(crate) capability: String,
    pub(crate) work: Work,
    /// The steps this one reads from, by index.
    pub(crate) after: Vec<usize>,
    pub(crate) inputs: BTreeMap<String, Source>,
    pub(crate) settings: BTreeMap<String, Literal>,
    /// True when the step gives a final result of the workflow (S004-R2).
    pub(crate) is_final: bool,
    /// Every step this one is downstream of, by id, the earliest first, for
    /// the suffix chain of its outputs' names (S004-R2).
    pub(crate) ancestors: Vec<String>,
}

/// One job's values, and the file that names its outputs (S004-R2).
pub(crate) struct PreparedJob {
    pub(crate) values: BTreeMap<String, Value>,
    pub(crate) source: Option<PathBuf>,
}

/// Checks the workflow and the values given, and returns the plan and the
/// values of each job: one per file of the input that makes a batch, or one
/// (S003-R9). The first problem found is the one refusal.
pub(crate) fn prepare(
    workflow: &Workflow,
    values: &BTreeMap<String, Value>,
    registry: &Registry,
) -> Result<(Plan, Vec<PreparedJob>), SubmitError> {
    workflow.check(registry)?;
    workflow.missing_input(|id| values.contains_key(id))?;

    let mut normal = BTreeMap::new();
    let mut batching: Option<(&str, Vec<std::path::PathBuf>)> = None;
    for (id, value) in values {
        let input = workflow
            .inputs
            .iter()
            .find(|input| &input.id == id)
            .ok_or_else(|| SubmitError::UnknownInput { input: id.clone() })?;
        let value = shaped(input, value)?;
        if let (Some(Files::One), Value::Files(paths)) = (input.files, &value) {
            if paths.len() > 1 {
                if let Some((first, _)) = batching {
                    return Err(SubmitError::TwoBatches {
                        first: first.to_owned(),
                        second: id.clone(),
                    });
                }
                batching = Some((id, paths.clone()));
                continue;
            }
            normal.insert(id.clone(), Value::File(paths[0].clone()));
            continue;
        }
        normal.insert(id.clone(), value);
    }

    let plan = plan(workflow, &normal, registry)?;
    let jobs = match batching {
        None => {
            let source = source_of(workflow, &normal, None);
            vec![PreparedJob {
                values: normal,
                source,
            }]
        }
        Some((id, paths)) => paths
            .into_iter()
            .map(|path| {
                let mut values = normal.clone();
                values.insert(id.to_owned(), Value::File(path));
                let source = source_of(workflow, &values, Some(id));
                PreparedJob { values, source }
            })
            .collect(),
    };
    Ok((plan, jobs))
}

/// The job's source file: the first file of the input that made the batch,
/// else of the first file input in the workflow's order (S004-R2).
fn source_of(
    workflow: &Workflow,
    values: &BTreeMap<String, Value>,
    batching: Option<&str>,
) -> Option<PathBuf> {
    let first = |id: &str| {
        values
            .get(id)
            .and_then(|value| value.paths().first().cloned())
    };
    batching.and_then(first).or_else(|| {
        workflow
            .inputs
            .iter()
            .filter(|input| input.kind.is_file())
            .find_map(|input| first(&input.id))
    })
}

/// Checks a value's kind and one/several against its input, and gives it the
/// shape the input takes.
fn shaped(input: &Input, value: &Value) -> Result<Value, SubmitError> {
    let wrong = |wanted: String| SubmitError::WrongValue {
        input: input.id.clone(),
        wanted,
    };
    match (input.kind, input.files, value) {
        (Kind::Text, _, Value::Text(_)) => Ok(value.clone()),
        (Kind::Text, _, _) => Err(wrong("a text".into())),
        (Kind::Number, _, Value::Number(number)) if number.is_finite() => Ok(value.clone()),
        (Kind::Number, _, _) => Err(wrong("a finite number".into())),
        (_, Some(Files::Several), Value::File(path)) => Ok(Value::Files(vec![path.clone()])),
        (_, _, Value::File(_)) => Ok(value.clone()),
        (_, _, Value::Files(paths)) if paths.is_empty() => Err(SubmitError::NoFiles {
            input: input.id.clone(),
        }),
        (_, _, Value::Files(_)) => Ok(value.clone()),
        (kind, Some(Files::Several), _) => Err(wrong(format!("one or more {} files", kind.name()))),
        (kind, _, _) => Err(wrong(format!("one {} file, or several", kind.name()))),
    }
}

fn plan(
    workflow: &Workflow,
    values: &BTreeMap<String, Value>,
    registry: &Registry,
) -> Result<Plan, SubmitError> {
    let index = |id: &str| workflow.steps.iter().position(|step| step.id == id);
    let mut steps = Vec::with_capacity(workflow.steps.len());
    let mut secrets = Vec::new();
    for step in &workflow.steps {
        // The workflow has been checked, so the capability is known.
        let description = registry
            .description(&step.capability)
            .expect("a checked workflow names known capabilities");
        let mut settings = BTreeMap::new();
        for (name, setting) in step.settings_with_defaults(description) {
            let accepted = description
                .settings
                .iter()
                .find(|candidate| candidate.name == name);
            let value = match setting {
                Setting::Value(value) => value,
                Setting::Input(id) => match values.get(&id).and_then(Value::literal) {
                    Some(value) => {
                        if accepted.is_some_and(|accepted| !accepted.accepts(&value)) {
                            return Err(SubmitError::NotAccepted {
                                input: id,
                                step: step.id.clone(),
                                setting: name,
                            });
                        }
                        value
                    }
                    None => default_of(workflow, &id),
                },
            };
            if accepted.is_some_and(|accepted| accepted.secret) {
                match &value {
                    Literal::Text(text) if !text.is_empty() => secrets.push(text.clone()),
                    Literal::Number(number) => secrets.push(number.to_string()),
                    _ => {}
                }
            }
            settings.insert(name, value);
        }
        let mut after: Vec<usize> = step
            .inputs
            .values()
            .filter_map(|source| match source {
                Source::Step(from) => index(&from.step),
                Source::Input(_) => None,
            })
            .collect();
        after.sort_unstable();
        after.dedup();
        steps.push(PlannedStep {
            id: step.id.clone(),
            capability: step.capability.clone(),
            work: description.work,
            after,
            inputs: step.inputs.clone(),
            settings,
            is_final: workflow
                .results
                .iter()
                .any(|result| result.from.step == step.id),
            ancestors: Vec::new(),
        });
    }
    let ancestors = ancestors_of(&steps);
    for (step, ancestors) in steps.iter_mut().zip(ancestors) {
        step.ancestors = ancestors
            .into_iter()
            .map(|index| workflow.steps[index].id.clone())
            .collect();
    }
    Ok(Plan { steps, secrets })
}

/// For each step, the steps it is downstream of, by index, the earliest
/// first: a step comes after every step it is downstream of, so ordering by
/// how many steps each has upstream puts them in the order they run.
fn ancestors_of(steps: &[PlannedStep]) -> Vec<Vec<usize>> {
    let upstream = |from: usize| {
        let mut seen = BTreeSet::new();
        let mut open = steps[from].after.clone();
        while let Some(step) = open.pop() {
            if step != from && seen.insert(step) {
                open.extend(steps[step].after.iter().copied());
            }
        }
        seen
    };
    let sets: Vec<BTreeSet<usize>> = (0..steps.len()).map(upstream).collect();
    sets.iter()
        .map(|set| {
            let mut ordered: Vec<usize> = set.iter().copied().collect();
            ordered.sort_by_key(|index| (sets[*index].len(), *index));
            ordered
        })
        .collect()
}

/// The default of a workflow input that was given no value.
fn default_of(workflow: &Workflow, id: &str) -> Literal {
    workflow
        .inputs
        .iter()
        .find(|input| input.id == id)
        .and_then(|input| input.default.clone())
        .unwrap_or(Literal::Null)
}
