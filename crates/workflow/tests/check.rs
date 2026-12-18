//! Checking a workflow against the capabilities the app knows (spec 003: R1
//! and R5).

use std::collections::BTreeMap;

use mediapp_workflow::{
    CapabilityDescription, Catalog, Files, Kind, Literal, Number, Port, Setting,
    SettingDescription, SettingType, Unavailable, UnavailableCode, WorkflowError, read, write,
};

/// The capabilities of these tests, with some reported unavailable.
struct TestCatalog {
    descriptions: Vec<CapabilityDescription>,
    unavailable: Vec<&'static str>,
}

impl Catalog for TestCatalog {
    fn description(&self, capability: &str) -> Option<&CapabilityDescription> {
        self.descriptions
            .iter()
            .find(|description| description.id == capability)
    }

    fn available(&self, capability: &str) -> Result<(), Unavailable> {
        if self.unavailable.contains(&capability) {
            Err(Unavailable::new(
                UnavailableCode::Missing,
                "its program is missing",
            ))
        } else {
            Ok(())
        }
    }
}

fn number(value: f64) -> Literal {
    Literal::Number(Number::from_f64(value).expect("finite"))
}

fn catalog() -> TestCatalog {
    let mut make = CapabilityDescription::new("test.make");
    make.results = vec![Port::file("image", Kind::Image, Files::One)];
    make.settings = vec![
        SettingDescription {
            name: "size".into(),
            value: SettingType::Number {
                min: Some(1.0),
                max: Some(100.0),
            },
            default: number(10.0),
            secret: false,
        },
        SettingDescription {
            name: "mode".into(),
            value: SettingType::Text {
                one_of: Some(vec!["fast".into(), "good".into()]),
            },
            default: Literal::Text("fast".into()),
            secret: false,
        },
        SettingDescription {
            name: "label".into(),
            value: SettingType::Text { one_of: None },
            default: Literal::Text(String::new()),
            secret: true,
        },
    ];
    let mut join = CapabilityDescription::new("test.join");
    join.inputs = vec![
        Port::file("first", Kind::Image, Files::One),
        Port::file("second", Kind::Image, Files::One),
    ];
    join.results = vec![Port::file("image", Kind::Image, Files::One)];
    let mut video = CapabilityDescription::new("test.video");
    video.inputs = vec![Port::file("video", Kind::Video, Files::One)];
    video.results = vec![Port::file("video", Kind::Video, Files::One)];
    let mut many = CapabilityDescription::new("test.many");
    many.inputs = vec![Port::file("images", Kind::Image, Files::Several)];
    let off = CapabilityDescription::new("test.off");
    TestCatalog {
        descriptions: vec![make, join, video, many, off],
        unavailable: vec!["test.off"],
    }
}

/// A workflow file with these inputs, steps and results.
fn file(inputs: &str, steps: &str, results: &str) -> String {
    format!(
        r#"{{ "format": "mediapp-workflow", "version": 1, "readableBy": "0.1.0", "name": "W",
             "inputs": [{inputs}], "steps": [{steps}], "results": [{results}] }}"#
    )
}

const MAKE: &str = r#"{ "id": "m", "capability": "test.make" }"#;
const CLIP: &str = r#"{ "id": "clip", "name": "Clip", "kind": "video", "files": "one" }"#;

/// Reads and checks a workflow; the first refusal, if any.
fn refusal(text: &str) -> Option<WorkflowError> {
    match read(text) {
        Err(error) => Some(error),
        Ok(workflow) => workflow.check(&catalog()).err(),
    }
}

#[test]
fn s003_r5_bad_workflows_refused_whole() {
    // A good workflow, to show the table's refusals come from their one fault.
    let good = file(
        CLIP,
        &format!(
            r#"{MAKE}, {{ "id": "m2", "capability": "test.make", "settings": {{ "size": {{ "value": 100 }}, "mode": {{ "value": "good" }} }} }},
               {{ "id": "j", "capability": "test.join", "inputs": {{ "first": {{ "step": "m", "result": "image" }}, "second": {{ "step": "m2", "result": "image" }} }} }},
               {{ "id": "v", "capability": "test.video", "inputs": {{ "video": {{ "input": "clip" }} }} }}"#
        ),
        r#"{ "id": "r", "from": { "step": "j", "result": "image" } }"#,
    );
    assert_eq!(refusal(&good), None);

    // Each case: the workflow, then the words its one message must hold: the
    // problem and the step, field or capability concerned.
    let join_from = |first: &str| {
        format!(
            r#"{MAKE}, {{ "id": "j", "capability": "test.join", "inputs": {{ "first": {first}, "second": {{ "step": "m", "result": "image" }} }} }}"#
        )
    };
    let make_with = |settings: &str| {
        format!(r#"{{ "id": "m", "capability": "test.make", "settings": {settings} }}"#)
    };
    let cases: Vec<(&str, String, Vec<&str>)> = vec![
        ("not JSON", "{ \"format\": ".into(), vec!["cannot be read"]),
        (
            "not a workflow",
            r#"{ "name": "W", "steps": [] }"#.into(),
            vec!["not a workflow"],
        ),
        (
            "no version",
            r#"{ "format": "mediapp-workflow", "readableBy": "0.1.0", "name": "W" }"#.into(),
            vec!["no version"],
        ),
        (
            "a version that is not a number",
            r#"{ "format": "mediapp-workflow", "version": "1", "name": "W" }"#.into(),
            vec!["version"],
        ),
        (
            "an unknown field at the top",
            file("", MAKE, "").replace("\"name\"", "\"colour\": \"red\", \"name\""),
            vec!["the workflow", "\"colour\"", "not known"],
        ),
        (
            "an unknown field in a step",
            file(
                "",
                r#"{ "id": "m", "capability": "test.make", "engine": "x" }"#,
                "",
            ),
            vec!["step \"m\"", "\"engine\"", "not known"],
        ),
        (
            "an unknown field in a connection",
            file(
                CLIP,
                r#"{ "id": "v", "capability": "test.video", "inputs": { "video": { "input": "clip", "via": 1 } } }"#,
                "",
            ),
            vec!["step \"v\"", "inputs.video"],
        ),
        (
            "a loop",
            file(
                "",
                &format!(
                    r#"{MAKE}, {{ "id": "a", "capability": "test.join", "inputs": {{ "first": {{ "step": "m", "result": "image" }}, "second": {{ "step": "b", "result": "image" }} }} }},
                       {{ "id": "b", "capability": "test.join", "inputs": {{ "first": {{ "step": "a", "result": "image" }}, "second": {{ "step": "m", "result": "image" }} }} }}"#
                ),
                "",
            ),
            vec!["step \"a\"", "loop"],
        ),
        (
            "a step reading its own result",
            file("", &join_from(r#"{ "step": "j", "result": "image" }"#), ""),
            vec!["step \"j\"", "loop"],
        ),
        ("no step", file("", "", ""), vec!["no step"]),
        (
            "an unknown capability",
            file("", r#"{ "id": "x", "capability": "test.nothing" }"#, ""),
            vec!["step \"x\"", "test.nothing"],
        ),
        (
            "a number setting out of range",
            file("", &make_with(r#"{ "size": { "value": 101 } }"#), ""),
            vec!["step \"m\"", "\"size\"", "not accept"],
        ),
        (
            "a text setting not in its list",
            file("", &make_with(r#"{ "mode": { "value": "best" } }"#), ""),
            vec!["step \"m\"", "\"mode\"", "not accept"],
        ),
        (
            "a setting of the wrong type",
            file("", &make_with(r#"{ "size": { "value": "big" } }"#), ""),
            vec!["step \"m\"", "\"size\"", "not accept"],
        ),
        (
            "an object written as a setting's value",
            file("", &make_with(r#"{ "size": { "value": { "w": 4 } } }"#), ""),
            vec!["step \"m\"", "\"size\"", "not accept"],
        ),
        (
            "a bare value as a setting",
            file("", &make_with(r#"{ "size": 4 }"#), ""),
            vec!["step \"m\"", "settings.size"],
        ),
        (
            "a setting the capability does not have",
            file("", &make_with(r#"{ "colour": { "value": 4 } }"#), ""),
            vec!["step \"m\"", "\"colour\"", "test.make"],
        ),
        (
            "a setting bound to an input of another kind",
            file(
                r#"{ "id": "t", "name": "T", "kind": "text" }"#,
                &make_with(r#"{ "size": { "input": "t" } }"#),
                "",
            ),
            vec!["step \"m\"", "settings.size", "a text", "a number"],
        ),
        (
            "a setting bound to an input whose default it does not accept",
            file(
                r#"{ "id": "n", "name": "N", "kind": "number", "default": 0 }"#,
                &make_with(r#"{ "size": { "input": "n" } }"#),
                "",
            ),
            vec!["step \"m\"", "\"size\"", "not accept"],
        ),
        (
            "a connection to a step that does not exist",
            file(
                "",
                &join_from(r#"{ "step": "gone", "result": "image" }"#),
                "",
            ),
            vec!["step \"j\"", "inputs.first", "\"gone\""],
        ),
        (
            "a connection to a result the step does not have",
            file("", &join_from(r#"{ "step": "m", "result": "video" }"#), ""),
            vec!["step \"j\"", "inputs.first", "\"video\""],
        ),
        (
            "a connection to a workflow input that does not exist",
            file("", &join_from(r#"{ "input": "gone" }"#), ""),
            vec!["step \"j\"", "inputs.first", "\"gone\""],
        ),
        (
            "a final result from a step that does not exist",
            file(
                "",
                MAKE,
                r#"{ "id": "r", "from": { "step": "gone", "result": "image" } }"#,
            ),
            vec!["result \"r\"", "\"gone\""],
        ),
        (
            "a connection between different kinds",
            file(
                CLIP,
                &format!(
                    r#"{MAKE}, {{ "id": "v", "capability": "test.video", "inputs": {{ "video": {{ "step": "m", "result": "image" }} }} }}"#
                ),
                "",
            ),
            vec![
                "step \"v\"",
                "inputs.video",
                "one image file",
                "one video file",
            ],
        ),
        (
            "a connection of one file to an input of several",
            file(
                "",
                &format!(
                    r#"{MAKE}, {{ "id": "s", "capability": "test.many", "inputs": {{ "images": {{ "step": "m", "result": "image" }} }} }}"#
                ),
                "",
            ),
            vec![
                "step \"s\"",
                "inputs.images",
                "one image file",
                "several image files",
            ],
        ),
        (
            "several files from a workflow input to an input of one",
            file(
                r#"{ "id": "pics", "name": "P", "kind": "image", "files": "several" }"#,
                &join_from(r#"{ "input": "pics" }"#),
                "",
            ),
            vec![
                "step \"j\"",
                "inputs.first",
                "several image files",
                "one image file",
            ],
        ),
        (
            "a step input the capability does not have",
            file(
                CLIP,
                r#"{ "id": "m", "capability": "test.make", "inputs": { "video": { "input": "clip" } } }"#,
                "",
            ),
            vec!["step \"m\"", "\"video\"", "test.make"],
        ),
        (
            "a step input left unconnected",
            file(
                "",
                &format!(
                    r#"{MAKE}, {{ "id": "j", "capability": "test.join", "inputs": {{ "first": {{ "step": "m", "result": "image" }} }} }}"#
                ),
                "",
            ),
            vec!["step \"j\"", "\"second\"", "not connected"],
        ),
        (
            "a capability with no engine available",
            file("", r#"{ "id": "o", "capability": "test.off" }"#, ""),
            vec!["step \"o\"", "test.off", "its program is missing"],
        ),
        (
            "two inputs with one id",
            file(&format!("{CLIP}, {CLIP}"), MAKE, ""),
            vec!["input \"clip\"", "twice"],
        ),
        (
            "two steps with one id",
            file("", &format!("{MAKE}, {MAKE}"), ""),
            vec!["step \"m\"", "twice"],
        ),
        (
            "two results with one id",
            file(
                "",
                MAKE,
                r#"{ "id": "r", "from": { "step": "m", "result": "image" } },
                   { "id": "r", "from": { "step": "m", "result": "image" } }"#,
            ),
            vec!["result \"r\"", "twice"],
        ),
    ];
    for (case, text, words) in cases {
        let error = refusal(&text).unwrap_or_else(|| panic!("{case}: not refused"));
        let message = error.to_string();
        for word in words {
            assert!(message.contains(word), "{case}: {message:?} lacks {word:?}");
        }
    }

    // A missing required input: an input with no default and no value given.
    let workflow = read(&file(
        &format!(r#"{CLIP}, {{ "id": "n", "name": "N", "kind": "number", "default": 5 }}"#),
        r#"{ "id": "v", "capability": "test.video", "inputs": { "video": { "input": "clip" } } }"#,
        "",
    ))
    .expect("reads");
    assert_eq!(workflow.check(&catalog()), Ok(()));
    let error = workflow
        .missing_input(|id| id == "n")
        .expect_err("clip has no value");
    let message = error.to_string();
    assert!(
        message.contains("input \"clip\"") && message.contains("value"),
        "{message}"
    );
    // The input with a default may be left without a value.
    assert_eq!(workflow.missing_input(|id| id == "clip"), Ok(()));
}

#[test]
fn s003_r1_left_out_setting_takes_capability_default() {
    let text = file(
        "",
        r#"{ "id": "m", "capability": "test.make", "settings": { "size": { "value": 5 } } }"#,
        "",
    );
    let workflow = read(&text).expect("reads");
    let catalog = catalog();
    assert_eq!(workflow.check(&catalog), Ok(()));
    let description = catalog.description("test.make").expect("known");
    let settings = workflow.steps[0].settings_with_defaults(description);
    let expected = BTreeMap::from([
        (
            "label".to_owned(),
            Setting::Value(Literal::Text(String::new())),
        ),
        (
            "mode".to_owned(),
            Setting::Value(Literal::Text("fast".into())),
        ),
        ("size".to_owned(), Setting::Value(number(5.0))),
    ]);
    assert_eq!(settings, expected);
    // The defaults belong to the capability: the workflow file stays as it
    // was written, without them.
    let stored = write(&workflow);
    assert!(
        !stored.contains("mode") && !stored.contains("label"),
        "{stored}"
    );
    assert_eq!(workflow.steps[0].settings.len(), 1);
}
