//! The workflow file format (spec 003: R1, R3, R6, R7 and N4).

use std::collections::BTreeMap;

use mediapp_workflow::{
    Files, Input, Kind, Literal, Output, Setting, Source, Step, StepResult, Workflow,
    WorkflowError, read, write,
};
use serde_json::Number;

const VERSION_1: &str = include_str!("fixtures/version-1.json");

/// A small workflow file with the given inputs, in the app's own layout.
fn with_inputs(inputs: &str) -> String {
    format!(
        r#"{{
  "format": "mediapp-workflow",
  "version": 1,
  "readableBy": "0.1.0",
  "name": "Inputs",
  "inputs": [{inputs}],
  "steps": [{{ "id": "a", "capability": "test.wait" }}],
  "results": []
}}"#
    )
}

#[test]
fn s003_r1_workflow_inputs_have_name_and_kind() {
    let kinds = [
        ("image", Kind::Image, Some(Files::One)),
        ("video", Kind::Video, Some(Files::Several)),
        ("animation", Kind::Animation, Some(Files::One)),
        ("audio", Kind::Audio, Some(Files::Several)),
        ("text", Kind::Text, None),
        ("number", Kind::Number, None),
    ];
    for (name, kind, files) in kinds {
        let files_field = match files {
            Some(Files::One) => r#", "files": "one""#,
            Some(Files::Several) => r#", "files": "several""#,
            None => "",
        };
        let text = with_inputs(&format!(
            r#"{{ "id": "x", "name": "Some {name}", "kind": "{name}"{files_field} }}"#
        ));
        let workflow = read(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(
            workflow.inputs,
            vec![Input {
                id: "x".into(),
                name: format!("Some {name}"),
                kind,
                files,
                default: None,
            }]
        );
    }

    // An input without a name or a kind, a file kind without one/several, a
    // text or number with it, and a kind the app does not know are refused,
    // naming the input and the field.
    let refused = [
        (r#"{ "id": "x", "kind": "text" }"#, "name"),
        (r#"{ "id": "x", "name": "X" }"#, "kind"),
        (r#"{ "id": "x", "name": "X", "kind": "video" }"#, "files"),
        (
            r#"{ "id": "x", "name": "X", "kind": "text", "files": "one" }"#,
            "files",
        ),
        (
            r#"{ "id": "x", "name": "X", "kind": "image", "files": "many" }"#,
            "files",
        ),
        (r#"{ "id": "x", "name": "X", "kind": "pdf" }"#, "kind"),
    ];
    for (input, field) in refused {
        let error = read(&with_inputs(input)).expect_err(input);
        let message = error.to_string();
        assert!(message.contains("input \"x\""), "{input}: {message}");
        assert!(message.contains(field), "{input}: {message}");
    }
}

#[test]
fn s003_r3_app_written_file_round_trips_bytes() {
    // Many numbers of every size: generated bit patterns, plus the edges.
    let mut numbers = vec![
        0.1,
        -1.5,
        1e-300,
        5e-324,
        f64::MAX,
        f64::MIN,
        f64::MIN_POSITIVE,
        9_007_199_254_740_992.0,
        9_007_199_254_740_994.0,
        1e21,
        1e22,
        123_456.789,
        2.0,
        -0.0,
        0.3,
        1.0 / 3.0,
    ];
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    while numbers.len() < 2_000 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let number = f64::from_bits(state);
        if number.is_finite() {
            numbers.push(number);
        }
        // Everyday values too: a few digits after the point.
        numbers.push((state % 100_000) as f64 / 1000.0);
    }

    let mut settings = BTreeMap::new();
    for (index, number) in numbers.iter().enumerate() {
        let value = Literal::Number(Number::from_f64(*number).expect("finite"));
        settings.insert(format!("n{index:05}"), Setting::Value(value));
    }
    settings.insert(
        "big".into(),
        Setting::Value(Literal::Number(Number::from(u64::MAX))),
    );
    settings.insert(
        "small".into(),
        Setting::Value(Literal::Number(Number::from(i64::MIN))),
    );
    let mut nested = BTreeMap::new();
    nested.insert("z".into(), Literal::Text("ñandú \"quoted\"\n".into()));
    nested.insert(
        "a".into(),
        Literal::List(vec![Literal::Bool(true), Literal::Null]),
    );
    settings.insert("box".into(), Setting::Value(Literal::Map(nested)));
    settings.insert("bound".into(), Setting::Input("level".into()));

    let mut inputs = BTreeMap::new();
    inputs.insert("video".into(), Source::Input("clip".into()));
    let workflow = Workflow {
        name: "Números".into(),
        inputs: vec![
            Input {
                id: "clip".into(),
                name: "Video".into(),
                kind: Kind::Video,
                files: Some(Files::One),
                default: None,
            },
            Input {
                id: "level".into(),
                name: "Level".into(),
                kind: Kind::Number,
                files: None,
                default: Some(Literal::Number(Number::from_f64(0.7).expect("finite"))),
            },
        ],
        steps: vec![Step {
            id: "a".into(),
            capability: "test.wait".into(),
            inputs,
            settings,
        }],
        results: vec![Output {
            id: "out".into(),
            from: StepResult {
                step: "a".into(),
                result: "video".into(),
            },
        }],
    };

    let first = write(&workflow);
    let again = read(&first).expect("the app reads what it writes");
    let second = write(&again);
    assert_eq!(first, second, "storing again gives the same bytes");
    assert!(first.ends_with("}\n") && !first.contains('\r'));

    // Every number reads back as the same number.
    for (index, number) in numbers.iter().enumerate() {
        let Setting::Value(Literal::Number(read_back)) =
            &again.steps[0].settings[&format!("n{index:05}")]
        else {
            panic!("n{index:05} is not a number");
        };
        let read_back = read_back.as_f64().expect("a number");
        assert!(
            read_back == *number,
            "{number:e} read back as {read_back:e}"
        );
        if number.fract() != 0.0 {
            assert_eq!(read_back.to_bits(), number.to_bits());
        }
    }
    // Whole numbers are written without a fraction.
    assert!(
        first.contains("\"n00012\": {\n          \"value\": 2\n"),
        "{}",
        &first[..400]
    );
}

#[test]
fn s003_r3_hand_written_file_same_meaning() {
    // Keys in another order, other spacing, Windows line ends, escapes, and
    // numbers spelled in other ways.
    let hand = "{\"steps\":[{\"settings\":{\"z\":{\"value\":2.0},\"a\":{\"value\":1E1}},\r\n\
        \"capability\":\"test.wait\",\"id\":\"s\",\"inputs\":{\"in\":{\"input\":\"src\"}}}],\r\n\
        \"results\":[{\"from\":{\"result\":\"out\",\"step\":\"s\"},\"id\":\"r\"}],\r\n\
        \"name\":\"Caf\\u00e9\",   \"readableBy\":\"0.1.0\",\"version\":1,\r\n\
        \"inputs\":[{\"files\":\"one\",\"kind\":\"image\",\"name\":\"Picture\",\"id\":\"src\"}],\r\n\
        \"format\":\"mediapp-workflow\"}";
    let meaning = read(hand).expect("a hand-written file reads");
    let stored = write(&meaning);
    let expected = r#"{
  "format": "mediapp-workflow",
  "version": 1,
  "readableBy": "0.1.0",
  "name": "Café",
  "inputs": [
    {
      "id": "src",
      "name": "Picture",
      "kind": "image",
      "files": "one"
    }
  ],
  "steps": [
    {
      "id": "s",
      "capability": "test.wait",
      "inputs": {
        "in": {
          "input": "src"
        }
      },
      "settings": {
        "a": {
          "value": 10
        },
        "z": {
          "value": 2
        }
      }
    }
  ],
  "results": [
    {
      "id": "r",
      "from": {
        "step": "s",
        "result": "out"
      }
    }
  ]
}
"#;
    assert_eq!(stored, expected);
    assert_eq!(read(&stored).expect("reads"), meaning, "same meaning");
}

#[test]
fn s003_r3_format_document_example_reads() {
    let document = include_str!("../../../docs/formats/workflow.md");
    let start = document
        .find("```json\n")
        .expect("the document has a JSON example")
        + "```json\n".len();
    let length = document[start..]
        .find("```")
        .expect("the example is closed");
    let example = &document[start..start + length];
    let workflow = read(example).unwrap_or_else(|error| panic!("the example reads: {error}"));
    assert!(!workflow.steps.is_empty());
    // The example is written in the app's own layout.
    assert_eq!(write(&workflow), example);
}

#[test]
fn s003_r6_newer_version_names_app_version() {
    // A newer file may hold anything else; only the frozen fields are read.
    let newer = r#"{
  "format": "mediapp-workflow",
  "version": 2,
  "readableBy": "0.7.0",
  "name": "From the future",
  "positions": { "a": [1, 2] },
  "steps": "anything"
}"#;
    let error = read(newer).expect_err("a newer file is refused");
    assert_eq!(
        error,
        WorkflowError::Newer {
            version: 2,
            readable_by: Some("0.7.0".into()),
        }
    );
    assert!(error.to_string().contains("0.7.0"), "{error}");

    // The current version is not refused as newer.
    assert!(read(VERSION_1).is_ok());
}

#[test]
fn s003_r7_reads_version_1() {
    // The first version's file, kept unchanged as a fixture for every later
    // version of the app.
    let workflow = read(VERSION_1).expect("version 1 reads");
    assert_eq!(workflow.name, "Two sizes of one video");
    let ids: Vec<&str> = workflow
        .inputs
        .iter()
        .map(|input| input.id.as_str())
        .collect();
    assert_eq!(ids, ["clip", "frames", "title", "width"]);
    assert_eq!(workflow.inputs[1].files, Some(Files::Several));
    assert_eq!(
        workflow.inputs[2].default,
        Some(Literal::Text("Holidays".into()))
    );
    assert_eq!(
        workflow.inputs[3].default,
        Some(Literal::Number(Number::from(1280)))
    );
    let steps: Vec<(&str, &str)> = workflow
        .steps
        .iter()
        .map(|step| (step.id.as_str(), step.capability.as_str()))
        .collect();
    assert_eq!(
        steps,
        [
            ("small", "video.resize"),
            ("large", "video.resize"),
            ("joined", "video.join")
        ]
    );
    assert_eq!(
        workflow.steps[2].inputs["second"],
        Source::Step(StepResult {
            step: "large".into(),
            result: "video".into(),
        })
    );
    assert_eq!(
        workflow.steps[0].settings["width"],
        Setting::Input("width".into())
    );
    assert_eq!(
        workflow.steps[1].settings["width"],
        Setting::Value(Literal::Number(Number::from_f64(1920.5).expect("finite")))
    );
    assert_eq!(workflow.results.len(), 2);
    // A version 1 file written by the app gives the same bytes again.
    assert_eq!(write(&workflow), VERSION_1);
}
