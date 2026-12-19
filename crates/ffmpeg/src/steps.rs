//! The steps of a tool or a recipe (spec 018), and every rule about them:
//! how they are kept as settings, which file they fit, the area a crop
//! keeps and the name they give. Pure functions, used by the app before a
//! run and by the engine during it, so both always agree.

use std::collections::BTreeMap;
use std::path::Path;

use mediapp_engine::workflow::{Literal, Number};
use serde::{Deserialize, Serialize};

use crate::convert::{FORMATS, allowed};
use crate::join::JOIN_FORMATS;
use crate::probe::{InputKind, MediaInfo};

/// The shapes a crop is held to (S018-R13).
pub const SHAPES: [&str; 6] = ["free", "1:1", "9:16", "16:9", "4:5", "4:3"];
/// The qualities of "Convert to" (S018-R37).
pub const QUALITIES: [&str; 3] = ["normal", "high", "small"];
/// What a recipe takes; `any` is whatever its steps fit.
pub const TAKES: [&str; 5] = ["any", "image", "animation", "video", "audio"];

/// The smallest side of a crop.
const LEAST: f64 = 16.0;

/// The steps, at most one of each kind, always run in this order
/// (S018-R4). The interface sends and shows them in this same form.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Steps {
    /// The kind of file taken; none takes every kind the steps fit.
    pub takes: Option<InputKind>,
    pub trim: Option<Trim>,
    pub crop: Option<Crop>,
    pub speed: Option<f64>,
    pub mute: bool,
    pub convert: Option<Convert>,
    /// Joins images into one file, each shown for these seconds (R20).
    pub join: Option<f64>,
}

/// Seconds from the first frame; no end is the end of the file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trim {
    pub start: f64,
    pub end: Option<f64>,
}

/// An area by its centre and its size, each as a share of the picture, so
/// that it fits a picture of any size (R14). For a shape, `width` is the
/// share of the largest area of that shape, and `height` is not used.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crop {
    pub shape: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Convert {
    pub format: String,
    #[serde(default)]
    pub quality: Quality,
    /// Frames a second and the long side of a video made an animation; none
    /// is spec 013's.
    #[serde(default)]
    pub rate: Option<f64>,
    #[serde(default)]
    pub side: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    High,
    #[default]
    Normal,
    Small,
}

impl Quality {
    pub fn name(self) -> &'static str {
        match self {
            Quality::High => "high",
            Quality::Normal => "normal",
            Quality::Small => "small",
        }
    }

    pub fn named(name: &str) -> Option<Quality> {
        [Quality::High, Quality::Normal, Quality::Small]
            .into_iter()
            .find(|quality| quality.name() == name)
    }
}

/// An area in pixels of the picture as shown, from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Why the steps do not run on a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// A kind of file a step or the recipe does not take.
    WrongKind,
    /// The file cannot be made the format chosen.
    Format,
    /// The file ends before the start of the Trim (R24).
    TrimAfterEnd,
    /// The Trim keeps no frame of this file.
    TrimTooShort,
    /// The picture cannot hold the smallest crop.
    CropTooSmall,
    /// Nothing would change (R25).
    NoChange,
}

impl Misfit {
    /// The code the interface shows in the user's language.
    pub fn name(self) -> &'static str {
        match self {
            Misfit::WrongKind => "wrong-kind",
            Misfit::Format => "format",
            Misfit::TrimAfterEnd => "trim-after-end",
            Misfit::TrimTooShort => "trim-too-short",
            Misfit::CropTooSmall => "crop-too-small",
            Misfit::NoChange => "no-change",
        }
    }
}

/// What the steps make of a file they fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// The extension of the result.
    pub format: String,
    /// The result's duration, when it is known (R15).
    pub duration: Option<f64>,
    /// The file ends before the end of the Trim (R24).
    pub ends_early: bool,
}

/// What a file is, from its content (S010-R10): an image when its one
/// picture has one frame and it has no sound; an animation when it is a GIF
/// or WebP whose one picture has several frames; a video for any other
/// picture, a one-frame picture with sound included; audio for sound with no
/// picture; otherwise none.
pub fn kind(info: &MediaInfo) -> Option<InputKind> {
    let pictures: Vec<_> = info.pictures().collect();
    let sound = info.has_sound();
    match pictures.as_slice() {
        [] if sound => Some(InputKind::Audio),
        [] => None,
        [one] if !one.several_frames && !sound => Some(InputKind::Image),
        [one]
            if one.several_frames
                && matches!(info.container.as_str(), "gif" | "webp_anim" | "webp_pipe") =>
        {
            Some(InputKind::Animation)
        }
        _ => Some(InputKind::Video),
    }
}

/// True for a video whose picture moves, which is what the steps other than
/// "Convert to" fit.
pub fn moves(info: &MediaInfo) -> bool {
    kind(info) == Some(InputKind::Video) && info.pictures().any(|stream| stream.several_frames)
}

/// The formats a file can be made into: those its kind allows by S005-R5's
/// table, and that the engine's own rule for it allows too, so that nothing
/// is offered that the engine would refuse (S010-R16).
pub fn formats(info: &MediaInfo) -> Vec<&'static str> {
    let Some((kind, engine_kind)) = kind(info).zip(info.kind()) else {
        return Vec::new();
    };
    FORMATS
        .iter()
        .copied()
        .filter(|format| allowed(kind, format) && allowed(engine_kind, format))
        .collect()
}

/// True when FFmpeg reads the file with an image reader.
fn image_reader(container: &str) -> bool {
    container == "image2" || container.ends_with("_pipe")
}

/// True when the file is already in the format: its extension is the
/// format's own and its content is of the format's family (S010-R17).
/// FFmpeg cannot tell MP4 from MOV or MKV from WebM by its container, and
/// `.m4a`, `.m4v`, `.3gp` or `.mka` are not MP4 or MKV files by name.
pub fn already_in(info: &MediaInfo, path: &Path, format: &str) -> bool {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let own_extension = match format {
        "jpg" => matches!(extension.as_str(), "jpg" | "jpeg"),
        _ => extension == format,
    };
    if !own_extension {
        return false;
    }
    let container = info.container.as_str();
    let codec = info
        .pictures()
        .next()
        .map(|stream| stream.codec.as_str())
        .unwrap_or("");
    let read_as_image = image_reader(container);
    match format {
        "mp4" | "mov" => container == "mov,mp4,m4a,3gp,3g2,mj2",
        "webm" | "mkv" => container == "matroska,webm",
        "gif" => container == "gif" || (read_as_image && codec == "gif"),
        "png" => container == "apng" || (read_as_image && matches!(codec, "png" | "apng")),
        "jpg" => read_as_image && codec == "mjpeg",
        "webp" => matches!(container, "webp" | "webp_anim") || (read_as_image && codec == "webp"),
        _ => false,
    }
}

/// The video format the file is already in, when the app can write it.
pub fn own_format(info: &MediaInfo, path: &Path) -> Option<&'static str> {
    ["mp4", "mov", "mkv", "webm"]
        .into_iter()
        .find(|format| already_in(info, path, format))
}

/// True for a format that offers qualities (R37).
pub fn has_quality(format: &str) -> bool {
    !matches!(format, "png" | "gif")
}

/// The largest even number not above, a hair of rounding forgiven.
fn even_below(value: f64) -> f64 {
    ((value + 1e-6) / 2.0).floor() * 2.0
}

impl Crop {
    /// The whole picture, or the largest centred area of a shape.
    pub fn largest(shape: &str) -> Crop {
        Crop {
            shape: shape.to_owned(),
            x: 0.5,
            y: 0.5,
            width: 1.0,
            height: 1.0,
        }
    }

    /// The area kept of a picture shown at this size, with even sides and
    /// place (R13, R14); none when the picture cannot hold the smallest one.
    /// `src/tools/area.ts` does the same, and both read the cases of
    /// `tests/fixtures/crop-areas.json`.
    pub fn area(&self, width: u32, height: u32) -> Option<Area> {
        let (across, down) = (f64::from(width), f64::from(height));
        let (most_wide, most_tall) = match self.shape.split_once(':') {
            Some((a, b)) => {
                let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
                (across.min(down * a / b), down.min(across * b / a))
            }
            None => (across, down),
        };
        let (room_wide, room_tall) = (even_below(most_wide), even_below(most_tall));
        if room_wide < LEAST || room_tall < LEAST {
            return None;
        }
        let (wide, tall) = if self.shape == "free" {
            let near = |share: f64, side: f64| (share * side / 2.0).round() * 2.0;
            (near(self.width, across), near(self.height, down))
        } else {
            // Both sides at least the smallest, the shape kept.
            let share = self.width.max(LEAST / most_wide).max(LEAST / most_tall);
            (even_below(most_wide * share), even_below(most_tall * share))
        };
        let wide = wide.clamp(LEAST, room_wide);
        let tall = tall.clamp(LEAST, room_tall);
        let place = |centre: f64, side: f64, kept: f64| {
            let corner = ((centre * side - kept / 2.0) / 2.0).round() * 2.0;
            corner.clamp(0.0, even_below(side - kept))
        };
        Some(Area {
            x: place(self.x, across, wide) as u32,
            y: place(self.y, down, tall) as u32,
            width: wide as u32,
            height: tall as u32,
        })
    }
}

fn number(value: f64) -> Literal {
    Literal::Number(Number::from_f64(value).unwrap_or_else(|| 0.into()))
}

impl Steps {
    /// Refuses values no step takes, whoever wrote them (R12, R13, R15, R17,
    /// R20).
    pub fn check(&self) -> Result<(), String> {
        let within = |what: &str, value: f64, least: f64, most: f64| {
            if value.is_finite() && value >= least && value <= most {
                Ok(())
            } else {
                Err(format!("{what} must be from {least} to {most}"))
            }
        };
        if let Some(trim) = &self.trim {
            within("the start", trim.start, 0.0, 1e9)?;
            if let Some(end) = trim.end {
                within("the end", end, 0.0, 1e9)?;
                if end <= trim.start {
                    return Err("the end must be after the start".into());
                }
            }
        }
        if let Some(crop) = &self.crop {
            if !SHAPES.contains(&crop.shape.as_str()) {
                return Err(format!("no shape {}", crop.shape));
            }
            for value in [crop.x, crop.y, crop.width, crop.height] {
                within("a crop", value, 0.0, 1.0)?;
            }
        }
        if let Some(speed) = self.speed {
            within("the speed", speed, 0.1, 10.0)?;
        }
        if let Some(convert) = &self.convert {
            if !FORMATS.contains(&convert.format.as_str()) {
                return Err(format!("no format {}", convert.format));
            }
            if let Some(rate) = convert.rate {
                within("the rate", rate, 1.0, 50.0)?;
            }
            if let Some(side) = convert.side {
                within("the long side", f64::from(side), 16.0, 16384.0)?;
            }
        }
        if let Some(seconds) = self.join {
            within("the time of each image", seconds, 0.02, 60.0)?;
            let joins = |convert: &Convert| JOIN_FORMATS.contains(&convert.format.as_str());
            if !self.convert.as_ref().is_some_and(joins) {
                return Err("a join needs one of its formats".into());
            }
            if self.count() > 1 {
                return Err("a join takes no other step".into());
            }
        }
        if self.count() == 0 {
            return Err("there is no step".into());
        }
        Ok(())
    }

    /// How many steps there are; a join is part of "Convert to".
    pub fn count(&self) -> usize {
        usize::from(self.trim.is_some())
            + usize::from(self.crop.is_some())
            + usize::from(self.speed.is_some())
            + usize::from(self.mute)
            + usize::from(self.convert.is_some())
    }

    /// The suffixes of a result's name, in step order (S018, output and
    /// naming), as one text without the first `_`.
    pub fn suffix(&self) -> String {
        let mut parts = Vec::new();
        if self.trim.is_some() {
            parts.push("trim".to_owned());
        }
        if self.crop.is_some() {
            parts.push("crop".to_owned());
        }
        if let Some(speed) = self.speed {
            parts.push(format!("speed_{speed}x"));
        }
        if self.mute {
            parts.push("muted".to_owned());
        }
        parts.join("_")
    }

    /// True when Trim, Crop or Speed leaves another picture than the file's:
    /// a whole Trim, a whole Crop and a speed of 1 do not. None when the file
    /// does not tell the size a Crop needs.
    pub fn edits_picture(&self, info: &MediaInfo) -> Option<bool> {
        let trims = self.trim.as_ref().is_some_and(|trim| {
            let whole = |end: f64| length(info).is_some_and(|length| end > length - 0.005);
            trim.start > 0.0 || trim.end.is_some_and(|end| !whole(end))
        });
        if trims || self.speed.is_some_and(|speed| speed != 1.0) {
            return Some(true);
        }
        let Some(crop) = &self.crop else {
            return Some(false);
        };
        let (width, height) = info.shown_size()?;
        let area = crop.area(width, height)?;
        Some(area.width < width / 2 * 2 || area.height < height / 2 * 2)
    }

    /// Whether every step fits a file, and what they make of it (R22, R24,
    /// R25). For a join, whether the file is an image.
    pub fn fit(&self, info: &MediaInfo, path: &Path) -> Result<Fit, Misfit> {
        let kind = kind(info).ok_or(Misfit::WrongKind)?;
        if self.takes.is_some_and(|takes| takes != kind) {
            return Err(Misfit::WrongKind);
        }
        let format = self.format(info, path);
        if self.join.is_some() {
            return match kind {
                InputKind::Image => Ok(Fit {
                    format,
                    duration: None,
                    ends_early: false,
                }),
                _ => Err(Misfit::WrongKind),
            };
        }
        let edits = self.trim.is_some() || self.crop.is_some() || self.speed.is_some() || self.mute;
        if edits && !moves(info) {
            return Err(Misfit::WrongKind);
        }
        let mut changes = false;
        if let Some(convert) = &self.convert {
            if !formats(info).contains(&format.as_str()) {
                return Err(Misfit::Format);
            }
            // In its own format, only another quality makes another file.
            changes |= !already_in(info, path, &format)
                || (has_quality(&format) && convert.quality != Quality::Normal);
        }
        let mut duration = self.kept(info);
        let mut ends_early = false;
        if let Some(trim) = &self.trim {
            let length = length(info);
            if length.is_some_and(|length| trim.start >= length) {
                return Err(Misfit::TrimAfterEnd);
            }
            ends_early = trim
                .end
                .zip(length)
                .is_some_and(|(end, length)| end > length + 0.005);
            // At least one frame, with a hair of rounding forgiven.
            let frame = picture_rate(info).map_or(0.0, |rate| 1.0 / rate);
            if duration.is_some_and(|kept| kept < frame * 0.99) {
                return Err(Misfit::TrimTooShort);
            }
        }
        if let Some(crop) = &self.crop {
            // A size the file does not tell is left to the engine's run.
            if let Some((width, height)) = info.shown_size() {
                crop.area(width, height).ok_or(Misfit::CropTooSmall)?;
            }
        }
        if let Some(speed) = self.speed {
            duration = duration.map(|kept| kept / speed);
        }
        changes |= self.edits_picture(info) == Some(true) || (self.mute && info.has_sound());
        if !changes {
            return Err(Misfit::NoChange);
        }
        if matches!(format.as_str(), "png" | "jpg") {
            duration = None;
        }
        Ok(Fit {
            format,
            duration,
            ends_early,
        })
    }

    /// The format of the result: the one chosen, else the file's own when
    /// the app can write it, else MP4 (R18).
    pub fn format(&self, info: &MediaInfo, path: &Path) -> String {
        match &self.convert {
            Some(convert) => convert.format.clone(),
            None => own_format(info, path).unwrap_or("mp4").to_owned(),
        }
    }

    /// The seconds of the file that stay after the Trim, before the Speed.
    pub fn kept(&self, info: &MediaInfo) -> Option<f64> {
        let length = length(info);
        let Some(trim) = &self.trim else {
            return length;
        };
        let end = match (trim.end, length) {
            (Some(end), Some(length)) => end.min(length),
            (Some(end), None) => end,
            (None, length) => length?,
        };
        Some((end - trim.start).max(0.0))
    }

    /// The steps as settings of `media.edit` (S018 plan). Only the settings
    /// of steps that are there are written.
    pub fn to_settings(&self) -> BTreeMap<String, Literal> {
        let text = |value: &str| Literal::Text(value.to_owned());
        let mut settings = BTreeMap::new();
        let mut put = |name: &str, value: Literal| {
            settings.insert(name.to_owned(), value);
        };
        if let Some(takes) = self.takes {
            put("takes", text(takes_name(takes)));
        }
        let mut there = Vec::new();
        if let Some(trim) = &self.trim {
            there.push("trim");
            put("start", number(trim.start));
            put("end", number(trim.end.unwrap_or(0.0)));
        }
        if let Some(crop) = &self.crop {
            there.push("crop");
            put("shape", text(&crop.shape));
            put("x", number(crop.x));
            put("y", number(crop.y));
            put("width", number(crop.width));
            put("height", number(crop.height));
        }
        if let Some(speed) = self.speed {
            there.push("speed");
            put("speed", number(speed));
        }
        if self.mute {
            there.push("mute");
        }
        if let Some(convert) = &self.convert {
            there.push("convert");
            put("format", text(&convert.format));
            put("quality", text(convert.quality.name()));
            if let Some(rate) = convert.rate {
                put("rate", number(rate));
            }
            if let Some(side) = convert.side {
                put("side", number(f64::from(side)));
            }
        }
        put("steps", text(&there.join(" ")));
        settings
    }

    /// The steps of the settings of `media.edit`, checked. A setting left
    /// out has its default.
    pub fn from_settings(settings: &BTreeMap<String, Literal>) -> Result<Steps, String> {
        let text = |name: &str, default: &str| match settings.get(name) {
            None => Ok(default.to_owned()),
            Some(Literal::Text(text)) => Ok(text.clone()),
            Some(_) => Err(format!("{name} is not a text")),
        };
        let number = |name: &str, default: f64| match settings.get(name) {
            None => Ok(default),
            Some(Literal::Number(number)) => number
                .as_f64()
                .ok_or_else(|| format!("{name} is not a number")),
            Some(_) => Err(format!("{name} is not a number")),
        };
        let takes = match text("takes", "any")?.as_str() {
            "any" => None,
            "image" => Some(InputKind::Image),
            "animation" => Some(InputKind::Animation),
            "video" => Some(InputKind::Video),
            "audio" => Some(InputKind::Audio),
            other => return Err(format!("no kind {other}")),
        };
        let mut steps = Steps {
            takes,
            ..Steps::default()
        };
        let there = text("steps", "")?;
        let order = ["trim", "crop", "speed", "mute", "convert"];
        let mut last = None;
        for name in there.split_whitespace() {
            let at = order.iter().position(|known| *known == name);
            if at.is_none() || at <= last {
                return Err(format!("steps out of order or unknown: {there}"));
            }
            last = at;
            match name {
                "trim" => {
                    let end = number("end", 0.0)?;
                    steps.trim = Some(Trim {
                        start: number("start", 0.0)?,
                        end: (end != 0.0).then_some(end),
                    });
                }
                "crop" => {
                    steps.crop = Some(Crop {
                        shape: text("shape", "free")?,
                        x: number("x", 0.5)?,
                        y: number("y", 0.5)?,
                        width: number("width", 1.0)?,
                        height: number("height", 1.0)?,
                    });
                }
                "speed" => steps.speed = Some(number("speed", 2.0)?),
                "mute" => steps.mute = true,
                _ => {
                    let quality = text("quality", "normal")?;
                    let (rate, side) = (number("rate", 0.0)?, number("side", 0.0)?);
                    if side.fract() != 0.0 || !(0.0..=1e6).contains(&side) {
                        return Err("the long side is a whole number".into());
                    }
                    steps.convert = Some(Convert {
                        format: text("format", "mp4")?,
                        quality: Quality::named(&quality)
                            .ok_or_else(|| format!("no quality {quality}"))?,
                        rate: (rate != 0.0).then_some(rate),
                        side: (side != 0.0).then_some(side as u32),
                    });
                }
            }
        }
        steps.check()?;
        Ok(steps)
    }
}

fn takes_name(kind: InputKind) -> &'static str {
    match kind {
        InputKind::Image => "image",
        InputKind::Animation => "animation",
        InputKind::Video => "video",
        InputKind::Audio => "audio",
    }
}

/// The seconds from the first picture to the end of the file.
pub fn length(info: &MediaInfo) -> Option<f64> {
    info.duration
        .map(|duration| (duration - info.start.unwrap_or(0.0)).max(0.0))
}

/// The rate pictures are written at: the file's own, and for one that varies
/// the highest it declares, at most 60, so that motion is kept.
pub fn picture_rate(info: &MediaInfo) -> Option<f64> {
    let picture = info.pictures().next()?;
    let mean = picture.frame_rate?;
    Some(match picture.top_rate {
        Some(top) => top.min(60.0).max(mean),
        None => mean,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::StreamInfo;

    fn video(size: (u32, u32), seconds: f64, sound: bool) -> MediaInfo {
        let mut streams = vec![StreamInfo {
            kind: "video".into(),
            codec: "h264".into(),
            width: Some(size.0),
            height: Some(size.1),
            frame_rate: Some(25.0),
            several_frames: true,
            ..StreamInfo::default()
        }];
        if sound {
            streams.push(StreamInfo {
                kind: "audio".into(),
                codec: "aac".into(),
                ..StreamInfo::default()
            });
        }
        MediaInfo {
            duration: Some(seconds),
            container: "mov,mp4,m4a,3gp,3g2,mj2".into(),
            streams,
            start: None,
        }
    }

    fn image() -> MediaInfo {
        MediaInfo {
            container: "png_pipe".into(),
            streams: vec![StreamInfo {
                kind: "video".into(),
                codec: "png".into(),
                width: Some(64),
                height: Some(48),
                ..StreamInfo::default()
            }],
            ..MediaInfo::default()
        }
    }

    fn convert(format: &str, quality: Quality) -> Steps {
        Steps {
            convert: Some(Convert {
                format: format.into(),
                quality,
                rate: None,
                side: None,
            }),
            ..Steps::default()
        }
    }

    fn trim(start: f64, end: Option<f64>) -> Steps {
        Steps {
            trim: Some(Trim { start, end }),
            ..Steps::default()
        }
    }

    const CLIP: &str = "clip.mp4";

    #[test]
    fn s018_r14_area_on_other_sizes() {
        #[derive(Deserialize)]
        struct Case {
            name: String,
            crop: Crop,
            size: [u32; 2],
            area: Option<[u32; 4]>,
        }
        let cases: Vec<Case> =
            serde_json::from_str(include_str!("../../../tests/fixtures/crop-areas.json")).unwrap();
        for case in cases {
            let found = case
                .crop
                .area(case.size[0], case.size[1])
                .map(|area| [area.x, area.y, area.width, area.height]);
            assert_eq!(found, case.area, "{}", case.name);
        }
    }

    #[test]
    fn s018_r13_area_even_and_at_least_16() {
        for shape in SHAPES {
            for (width, height) in [(1920, 1080), (1081, 1923), (640, 33), (99, 101)] {
                for share in [0.0, 0.013, 0.37, 0.5, 0.991, 1.0] {
                    for centre in [0.0, 0.21, 0.5, 1.0] {
                        let crop = Crop {
                            shape: shape.into(),
                            x: centre,
                            y: 1.0 - centre,
                            width: share,
                            height: 1.0 - share,
                        };
                        let Some(area) = crop.area(width, height) else {
                            continue;
                        };
                        let all = [area.x, area.y, area.width, area.height];
                        assert!(all.iter().all(|value| value % 2 == 0), "{crop:?} {all:?}");
                        assert!(area.width >= 16 && area.height >= 16, "{crop:?} {all:?}");
                        assert!(area.x + area.width <= width, "{crop:?} {all:?}");
                        assert!(area.y + area.height <= height, "{crop:?} {all:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn s018_r4_steps_always_in_order() {
        let all = Steps {
            takes: Some(InputKind::Video),
            trim: Some(Trim {
                start: 1.5,
                end: None,
            }),
            crop: Some(Crop::largest("4:5")),
            speed: Some(1.5),
            mute: true,
            convert: Some(Convert {
                format: "gif".into(),
                quality: Quality::Normal,
                rate: Some(12.0),
                side: Some(480),
            }),
            join: None,
        };
        let settings = all.to_settings();
        assert_eq!(
            settings.get("steps"),
            Some(&Literal::Text("trim crop speed mute convert".into()))
        );
        assert_eq!(Steps::from_settings(&settings), Ok(all.clone()));
        assert_eq!(all.suffix(), "trim_crop_speed_1.5x_muted");
        assert_eq!(all.count(), 5);

        // Another order, a step twice, or one this version does not know.
        for wrong in ["speed trim", "mute mute", "trim blur", ""] {
            let mut settings = settings.clone();
            settings.insert("steps".into(), Literal::Text(wrong.into()));
            assert!(Steps::from_settings(&settings).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn s018_r15_r17_r20_values_out_of_range_refused() {
        let mut gif = convert("gif", Quality::Normal);
        assert_eq!(gif.check(), Ok(()));
        for (rate, side) in [
            (Some(0.5), None),
            (Some(51.0), None),
            (None, Some(15)),
            (Some(f64::NAN), None),
        ] {
            let convert = gif.convert.as_mut().unwrap();
            (convert.rate, convert.side) = (rate, side);
            assert!(gif.check().is_err(), "{rate:?} {side:?}");
        }
        for speed in [0.09, 10.01, f64::INFINITY] {
            let steps = Steps {
                speed: Some(speed),
                ..Steps::default()
            };
            assert!(steps.check().is_err(), "{speed}");
        }
        assert!(trim(2.0, Some(2.0)).check().is_err());
        let mut join = convert("webm", Quality::Normal);
        join.join = Some(0.5);
        assert!(join.check().is_err(), "not a format of a join");
        join.convert.as_mut().unwrap().format = "gif".into();
        assert_eq!(join.check(), Ok(()));
        join.join = Some(0.01);
        assert!(join.check().is_err());
    }

    #[test]
    fn s018_r22_all_the_steps_or_none() {
        let clip = video((320, 180), 4.0, true);
        let mut steps = convert("webp", Quality::Normal);
        let path = Path::new("a.png");
        assert!(steps.fit(&image(), path).is_ok());
        // The same steps with a Speed do not fit an image: none runs.
        steps.speed = Some(2.0);
        assert_eq!(steps.fit(&image(), path), Err(Misfit::WrongKind));
        let fit = steps.fit(&clip, Path::new(CLIP)).unwrap();
        assert_eq!((fit.format.as_str(), fit.duration), ("webp", Some(2.0)));
        // A recipe for images leaves a video out, though WebP would fit it.
        let mut images = convert("webp", Quality::Normal);
        images.takes = Some(InputKind::Image);
        assert_eq!(images.fit(&clip, Path::new(CLIP)), Err(Misfit::WrongKind));
        assert_eq!(
            convert("mp4", Quality::Normal).fit(&image(), path),
            Err(Misfit::Format)
        );
    }

    #[test]
    fn s018_r24_ends_before_start_or_end() {
        let clip = video((320, 180), 4.0, true);
        let path = Path::new(CLIP);
        assert_eq!(trim(4.0, None).fit(&clip, path), Err(Misfit::TrimAfterEnd));
        let early = trim(3.0, Some(9.0)).fit(&clip, path).unwrap();
        assert!(early.ends_early);
        assert_eq!(early.duration, Some(1.0));
        let inside = trim(1.0, Some(2.5)).fit(&clip, path).unwrap();
        assert!(!inside.ends_early);
        assert_eq!(inside.duration, Some(1.5));
        assert_eq!(
            trim(1.0, Some(1.02)).fit(&clip, path),
            Err(Misfit::TrimTooShort)
        );
        // One frame is enough, and times count from the first frame.
        assert!(trim(1.0, Some(1.04)).fit(&clip, path).is_ok());
        let mut late = clip.clone();
        late.start = Some(1.0);
        assert_eq!(trim(3.0, None).fit(&late, path), Err(Misfit::TrimAfterEnd));
        // With no known duration there is nothing to compare with.
        let mut unknown = clip;
        unknown.duration = None;
        assert_eq!(trim(50.0, None).fit(&unknown, path).unwrap().duration, None);
    }

    #[test]
    fn s018_r25_nothing_to_change() {
        let sounding = video((320, 180), 4.0, true);
        let silent = video((320, 180), 4.0, false);
        let path = Path::new(CLIP);
        let mute = Steps {
            mute: true,
            ..Steps::default()
        };
        assert!(mute.fit(&sounding, path).is_ok());
        assert_eq!(mute.fit(&silent, path), Err(Misfit::NoChange));
        for nothing in [
            trim(0.0, None),
            trim(0.0, Some(4.0)),
            trim(0.0, Some(9.0)),
            Steps {
                crop: Some(Crop::largest("free")),
                ..Steps::default()
            },
            Steps {
                speed: Some(1.0),
                ..Steps::default()
            },
            convert("mp4", Quality::Normal),
        ] {
            assert_eq!(
                nothing.fit(&sounding, path),
                Err(Misfit::NoChange),
                "{nothing:?}"
            );
        }
        // As amended: its own format with another quality is a change.
        for quality in [Quality::High, Quality::Small] {
            assert!(convert("mp4", quality).fit(&sounding, path).is_ok());
            assert_eq!(
                convert("png", quality).fit(&image(), Path::new("a.png")),
                Err(Misfit::NoChange)
            );
        }
        // With a step that changes it, the others count as fitting.
        let mut both = convert("mp4", Quality::Normal);
        both.mute = true;
        both.speed = Some(2.0);
        assert!(both.fit(&silent, path).is_ok());
    }

    #[test]
    fn s018_r12_a_varying_rate_keeps_its_motion() {
        let mut clip = video((320, 180), 4.0, false);
        assert_eq!(picture_rate(&clip), Some(25.0));
        clip.streams[0].frame_rate = Some(9.3);
        clip.streams[0].top_rate = Some(30.0);
        assert_eq!(picture_rate(&clip), Some(30.0));
        clip.streams[0].top_rate = Some(90000.0);
        assert_eq!(picture_rate(&clip), Some(60.0));
    }
}
