//! The actions of Quick Drop's cards: "Convert to" (spec 010) and those of
//! specs 014 to 017, each a one-step workflow of the FFmpeg engine.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mediapp_engine::workflow::{
    Files, Input, Kind, Literal, Number, Output, Setting, Source, Step, StepResult, Workflow,
};
use mediapp_ffmpeg::{CONVERT, CROP, JOIN, MUTE, SPEED};

/// Every action, in the order of the cards.
pub const ACTIONS: [&str; 17] = [
    "mp4",
    "webm",
    "mov",
    "mkv",
    "gif",
    "webp",
    "png",
    "jpg",
    "speed-2x",
    "speed-0.5x",
    "mute",
    "crop-1x1",
    "crop-9x16",
    "crop-16x9",
    "join-gif",
    "join-webp",
    "join-mp4",
];

/// The actions of a video: speed and crop; and, with sound, mute.
pub const SPEEDS_AND_CROPS: [&str; 5] = [
    "speed-2x",
    "speed-0.5x",
    "crop-1x1",
    "crop-9x16",
    "crop-16x9",
];
pub const JOINS: [&str; 3] = ["join-gif", "join-webp", "join-mp4"];

/// True for an action that makes one result of all its files (spec 017).
pub fn joins(action: &str) -> bool {
    JOINS.contains(&action)
}

/// The capability that runs an action.
pub fn capability(action: &str) -> &'static str {
    match action.split('-').next() {
        Some("speed") => SPEED,
        Some("mute") => MUTE,
        Some("crop") => CROP,
        Some("join") => JOIN,
        _ => CONVERT,
    }
}

/// The one-step workflow of an action, with one input `source` of kind
/// video, which is how spec 005 describes any media file. `name` is the
/// name the user accepted for a join (S017-R7).
pub fn workflow(action: &str, name: &str) -> Workflow {
    let text = |value: &str| Literal::Text(value.to_owned());
    let (prefix, value) = action.split_once('-').unwrap_or(("", action));
    let settings = match prefix {
        "speed" => {
            let speed = value.trim_end_matches('x').parse().unwrap_or(2.0);
            let speed = Number::from_f64(speed).expect("a plain number");
            vec![("speed", Literal::Number(speed))]
        }
        "crop" => vec![("ratio", text(&value.replace('x', ":")))],
        "join" => vec![("format", text(value)), ("name", text(name))],
        _ if action == "mute" => vec![],
        _ => vec![("format", text(action))],
    };
    let several = joins(action);
    Workflow {
        name: format!("Quick Drop: {action}"),
        inputs: vec![Input {
            id: "source".into(),
            name: "Source".into(),
            kind: Kind::Video,
            files: Some(if several { Files::Several } else { Files::One }),
            default: None,
        }],
        steps: vec![Step {
            id: "action".into(),
            capability: capability(action).into(),
            inputs: BTreeMap::from([(
                if several { "files" } else { "file" }.to_owned(),
                Source::Input("source".into()),
            )]),
            settings: settings
                .into_iter()
                .map(|(name, value)| (name.to_owned(), Setting::Value(value)))
                .collect(),
        }],
        results: vec![Output {
            id: "file".into(),
            from: StepResult {
                step: "action".into(),
                result: "file".into(),
            },
        }],
    }
}

/// Puts images in the order they are joined: by name, without regard to
/// case, numbers inside it compared as numbers; equal names by their whole
/// path (S017-R4).
pub fn sort_to_join(images: &mut [PathBuf]) {
    images.sort_by(|one, other| by_name(one, other));
}

/// The order of two files by name, as in [`sort_to_join`].
pub fn by_name(one: &Path, other: &Path) -> Ordering {
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default()
    };
    natural(&name(one), &name(other)).then_with(|| one.cmp(other))
}

/// Compares texts, taking each run of digits as one number of any length.
fn natural(one: &str, other: &str) -> Ordering {
    let digits =
        |text: &str| text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (mut one, mut other) = (one, other);
    loop {
        let (a, b) = (digits(one), digits(other));
        if a > 0 && b > 0 {
            let (x, y) = (
                one[..a].trim_start_matches('0'),
                other[..b].trim_start_matches('0'),
            );
            let order = x.len().cmp(&y.len()).then_with(|| x.cmp(y));
            if order.is_ne() {
                return order;
            }
            (one, other) = (&one[a..], &other[b..]);
            continue;
        }
        let (mut left, mut right) = (one.chars(), other.chars());
        match (left.next(), right.next()) {
            (None, None) => return Ordering::Equal,
            (x, y) if x != y => return x.cmp(&y),
            _ => (one, other) = (left.as_str(), right.as_str()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s017_r4_images_in_the_order_of_their_names() {
        let mut images: Vec<PathBuf> = [
            "b/frame10.png",
            "a/Frame2.png",
            "a/frame10.png",
            "a/frame1.png",
            "a/frame002b.png",
            "a/cover.png",
        ]
        .map(PathBuf::from)
        .to_vec();
        sort_to_join(&mut images);
        assert_eq!(
            images,
            [
                "a/cover.png",
                "a/frame1.png",
                "a/Frame2.png",
                "a/frame002b.png",
                "a/frame10.png",
                "b/frame10.png",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn s014_r1_settings_of_each_action() {
        let setting = |action: &str, name: &str| {
            let workflow = workflow(action, "show");
            match workflow.steps[0].settings.get(name) {
                Some(Setting::Value(Literal::Text(text))) => text.clone(),
                Some(Setting::Value(Literal::Number(number))) => {
                    number.as_f64().unwrap().to_string()
                }
                other => panic!("{action} {name}: {other:?}"),
            }
        };
        assert_eq!(setting("speed-2x", "speed"), "2");
        assert_eq!(setting("speed-0.5x", "speed"), "0.5");
        assert_eq!(setting("crop-9x16", "ratio"), "9:16");
        assert_eq!(setting("join-webp", "format"), "webp");
        assert_eq!(setting("join-webp", "name"), "show");
        assert_eq!(setting("jpg", "format"), "jpg");
        for action in ACTIONS {
            assert_eq!(workflow(action, "").steps[0].capability, capability(action));
        }
    }
}
