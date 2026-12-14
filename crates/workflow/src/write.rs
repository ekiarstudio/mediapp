//! Writing a workflow file in the app's own layout: the top keys in a fixed
//! order, every object of free keys sorted, two-space indent, LF line ends
//! and a final newline. Whole numbers are written without a fraction and
//! other numbers in the shortest form that reads back exactly (S003-R3).

use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use serde_json::Number;

use crate::{
    FORMAT, Input, Literal, Output, READABLE_BY, Setting, Source, Step, StepResult, VERSION,
    Workflow,
};

/// Writes a workflow in the current format version.
pub fn write(workflow: &Workflow) -> String {
    let file = File {
        format: FORMAT,
        version: VERSION,
        readable_by: READABLE_BY,
        name: &workflow.name,
        inputs: &workflow.inputs,
        steps: &workflow.steps,
        results: &workflow.results,
    };
    // Writing typed values with string keys into a string cannot fail.
    let mut text = serde_json::to_string_pretty(&file).expect("a workflow always serialises");
    text.push('\n');
    text
}

/// The largest whole number an `f64` holds exactly with all smaller ones.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// A number as written: a whole `f64` that is exact is turned into an
/// integer, so `2.0` and `2` are stored alike.
pub(crate) fn normal(number: &Number) -> Number {
    match number.as_f64() {
        Some(value) if number.is_f64() && value.fract() == 0.0 && value.abs() <= EXACT => {
            Number::from(value as i64)
        }
        _ => number.clone(),
    }
}

fn empty<T>(list: &&[T]) -> bool {
    list.is_empty()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct File<'a> {
    format: &'static str,
    version: u64,
    readable_by: &'static str,
    name: &'a str,
    #[serde(skip_serializing_if = "empty")]
    inputs: &'a [Input],
    #[serde(skip_serializing_if = "empty")]
    steps: &'a [Step],
    #[serde(skip_serializing_if = "empty")]
    results: &'a [Output],
}

impl Serialize for Input {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("name", &self.name)?;
        map.serialize_entry("kind", self.kind.name())?;
        if let Some(files) = self.files {
            map.serialize_entry("files", files.name())?;
        }
        if let Some(default) = &self.default {
            map.serialize_entry("default", default)?;
        }
        map.end()
    }
}

impl Serialize for Step {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("capability", &self.capability)?;
        if !self.inputs.is_empty() {
            map.serialize_entry("inputs", &self.inputs)?;
        }
        if !self.settings.is_empty() {
            map.serialize_entry("settings", &self.settings)?;
        }
        map.end()
    }
}

impl Serialize for Source {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Source::Input(input) => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("input", input)?;
                map.end()
            }
            Source::Step(from) => from.serialize(serializer),
        }
    }
}

impl Serialize for StepResult {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("step", &self.step)?;
        map.serialize_entry("result", &self.result)?;
        map.end()
    }
}

impl Serialize for Setting {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Setting::Value(value) => map.serialize_entry("value", value)?,
            Setting::Input(input) => map.serialize_entry("input", input)?,
        }
        map.end()
    }
}

impl Serialize for Output {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("id", &self.id)?;
        map.serialize_entry("from", &self.from)?;
        map.end()
    }
}

impl Serialize for Literal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Literal::Null => serializer.serialize_unit(),
            Literal::Bool(value) => serializer.serialize_bool(*value),
            Literal::Number(number) => normal(number).serialize(serializer),
            Literal::Text(text) => serializer.serialize_str(text),
            Literal::List(list) => list.serialize(serializer),
            Literal::Map(map) => map.serialize(serializer),
        }
    }
}
