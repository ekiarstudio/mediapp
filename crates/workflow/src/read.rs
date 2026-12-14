//! Reading a workflow file. The frozen fields (`format`, `version`,
//! `readableBy`) are read first, so a newer file is refused from them alone
//! (S003-R6); then every field of version 1 is read, and any other field is
//! refused (S003-R3, R5).

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::{
    FORMAT, Files, Input, Kind, Literal, Output, Place, Setting, Source, Step, StepResult, VERSION,
    Workflow, WorkflowError,
};

/// Reads a workflow file of this app's version or an older one.
pub fn read(file: &str) -> Result<Workflow, WorkflowError> {
    let value: Value = serde_json::from_str(file).map_err(|error| WorkflowError::NotJson {
        detail: error.to_string(),
    })?;
    let Value::Object(top) = &value else {
        return Err(WorkflowError::NotAWorkflow);
    };
    if top.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return Err(WorkflowError::NotAWorkflow);
    }
    let version = top
        .get("version")
        .ok_or(WorkflowError::NoVersion)?
        .as_u64()
        .filter(|version| *version >= 1)
        .ok_or(WorkflowError::BadVersion)?;
    if version > VERSION {
        return Err(WorkflowError::Newer {
            version,
            readable_by: top
                .get("readableBy")
                .and_then(Value::as_str)
                .map(str::to_owned),
        });
    }

    let place = Place::Workflow;
    known(
        top,
        &place,
        &[
            "format",
            "version",
            "readableBy",
            "name",
            "inputs",
            "steps",
            "results",
        ],
    )?;
    text(top, &place, "readableBy")?;
    Ok(Workflow {
        name: text(top, &place, "name")?,
        inputs: items(top, "inputs", read_input)?,
        steps: items(top, "steps", read_step)?,
        results: items(top, "results", read_output)?,
    })
}

/// Reads an optional list of objects, naming each item by its id, or by its
/// position when it has none.
fn items<T>(
    top: &Map<String, Value>,
    field: &str,
    read_item: fn(&Map<String, Value>, String) -> Result<T, WorkflowError>,
) -> Result<Vec<T>, WorkflowError> {
    let Some(value) = top.get(field) else {
        return Ok(Vec::new());
    };
    let not_list = || WorkflowError::BadField {
        place: Place::Workflow,
        field: field.to_owned(),
        expected: "a list of objects",
    };
    let list = value.as_array().ok_or_else(not_list)?;
    list.iter()
        .enumerate()
        .map(|(index, item)| {
            let object = item.as_object().ok_or_else(not_list)?;
            let label = match object.get("id").and_then(Value::as_str) {
                Some(id) => format!("\"{id}\""),
                None => format!("number {}", index + 1),
            };
            read_item(object, label)
        })
        .collect()
}

fn read_input(object: &Map<String, Value>, label: String) -> Result<Input, WorkflowError> {
    let place = Place::Input(label);
    known(object, &place, &["id", "name", "kind", "files", "default"])?;
    let id = text(object, &place, "id")?;
    let name = text(object, &place, "name")?;
    let kind_name = text(object, &place, "kind")?;
    let kind = Kind::ALL
        .into_iter()
        .find(|kind| kind.name() == kind_name)
        .ok_or_else(|| {
            bad(
                &place,
                "kind",
                "one of image, video, animation, audio, text, number",
            )
        })?;
    let files = match (kind.is_file(), object.get("files")) {
        (true, None) => return Err(missing(&place, "files")),
        (true, Some(value)) => Some(match value.as_str() {
            Some("one") => Files::One,
            Some("several") => Files::Several,
            _ => return Err(bad(&place, "files", "\"one\" or \"several\"")),
        }),
        (false, None) => None,
        (false, Some(_)) => {
            return Err(bad(&place, "files", "left out for a text or number input"));
        }
    };
    let default = match (kind, object.get("default")) {
        (_, None) => None,
        (Kind::Number, Some(value @ Value::Number(_)))
        | (Kind::Text, Some(value @ Value::String(_))) => Some(literal(value)),
        (Kind::Number, Some(_)) => return Err(bad(&place, "default", "a number")),
        (Kind::Text, Some(_)) => return Err(bad(&place, "default", "a text")),
        (_, Some(_)) => return Err(bad(&place, "default", "left out for a file input")),
    };
    Ok(Input {
        id,
        name,
        kind,
        files,
        default,
    })
}

fn read_step(object: &Map<String, Value>, label: String) -> Result<Step, WorkflowError> {
    let place = Place::Step(label);
    known(object, &place, &["id", "capability", "inputs", "settings"])?;
    let id = text(object, &place, "id")?;
    let capability = text(object, &place, "capability")?;
    let inputs = entries(object, "inputs", |value| {
        match sorted_fields(value)?.as_slice() {
            [("input", Value::String(input))] => Some(Source::Input(input.clone())),
            [
                ("result", Value::String(result)),
                ("step", Value::String(step)),
            ] => Some(Source::Step(StepResult {
                step: step.clone(),
                result: result.clone(),
            })),
            _ => None,
        }
    })
    .map_err(|field| {
        bad(
            &place,
            &field,
            "{\"input\": id} or {\"step\": id, \"result\": name}",
        )
    })?;
    let settings = entries(object, "settings", |value| {
        match sorted_fields(value)?.as_slice() {
            [("value", value)] => Some(Setting::Value(literal(value))),
            [("input", Value::String(input))] => Some(Setting::Input(input.clone())),
            _ => None,
        }
    })
    .map_err(|field| bad(&place, &field, "{\"value\": v} or {\"input\": id}"))?;
    Ok(Step {
        id,
        capability,
        inputs,
        settings,
    })
}

fn read_output(object: &Map<String, Value>, label: String) -> Result<Output, WorkflowError> {
    let place = Place::Result(label);
    known(object, &place, &["id", "from"])?;
    let id = text(object, &place, "id")?;
    let from = match object.get("from").and_then(sorted_fields).as_deref() {
        Some(
            [
                ("result", Value::String(result)),
                ("step", Value::String(step)),
            ],
        ) => StepResult {
            step: step.clone(),
            result: result.clone(),
        },
        _ if object.get("from").is_none() => return Err(missing(&place, "from")),
        _ => return Err(bad(&place, "from", "{\"step\": id, \"result\": name}")),
    };
    Ok(Output { id, from })
}

/// The entries of an object, sorted by key, for matching against a fixed
/// shape. None when the value is not an object.
fn sorted_fields(value: &Value) -> Option<Vec<(&str, &Value)>> {
    let object = value.as_object()?;
    let mut pairs: Vec<(&str, &Value)> = object
        .iter()
        .map(|(key, value)| (key.as_str(), value))
        .collect();
    pairs.sort_by_key(|(key, _)| *key);
    Some(pairs)
}

/// Reads an optional object of free keys. On a bad entry, the error is the
/// entry's field path.
fn entries<T>(
    object: &Map<String, Value>,
    field: &str,
    read_entry: impl Fn(&Value) -> Option<T>,
) -> Result<BTreeMap<String, T>, String> {
    let Some(value) = object.get(field) else {
        return Ok(BTreeMap::new());
    };
    let map = value.as_object().ok_or_else(|| field.to_owned())?;
    map.iter()
        .map(|(key, value)| {
            read_entry(value)
                .map(|entry| (key.clone(), entry))
                .ok_or_else(|| format!("{field}.{key}"))
        })
        .collect()
}

/// Refuses any field not in `fields`.
fn known(object: &Map<String, Value>, place: &Place, fields: &[&str]) -> Result<(), WorkflowError> {
    match object.keys().find(|key| !fields.contains(&key.as_str())) {
        Some(field) => Err(WorkflowError::UnknownField {
            place: place.clone(),
            field: field.clone(),
        }),
        None => Ok(()),
    }
}

/// A required text field.
fn text(object: &Map<String, Value>, place: &Place, field: &str) -> Result<String, WorkflowError> {
    match object.get(field) {
        None => Err(missing(place, field)),
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) => Err(bad(place, field, "a text")),
    }
}

fn missing(place: &Place, field: &str) -> WorkflowError {
    WorkflowError::MissingField {
        place: place.clone(),
        field: field.to_owned(),
    }
}

fn bad(place: &Place, field: &str, expected: &'static str) -> WorkflowError {
    WorkflowError::BadField {
        place: place.clone(),
        field: field.to_owned(),
        expected,
    }
}

/// A JSON value as a literal, with whole numbers kept as whole numbers.
fn literal(value: &Value) -> Literal {
    match value {
        Value::Null => Literal::Null,
        Value::Bool(value) => Literal::Bool(*value),
        Value::Number(number) => Literal::Number(crate::write::normal(number)),
        Value::String(text) => Literal::Text(text.clone()),
        Value::Array(list) => Literal::List(list.iter().map(literal).collect()),
        Value::Object(map) => Literal::Map(
            map.iter()
                .map(|(key, value)| (key.clone(), literal(value)))
                .collect(),
        ),
    }
}
