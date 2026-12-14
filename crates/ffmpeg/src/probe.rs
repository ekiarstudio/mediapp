//! Reading what a media file holds with ffprobe (S005-R4).

use std::path::Path;
use std::process::Command;

use mediapp_engine::{Reason, StepContext, StepError};
use serde::{Deserialize, Serialize};

use crate::{Programs, file_url, protect_input};

/// What a media file holds, as `media.probe` gives it in JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    /// In seconds; none when the file does not say, as for one image.
    pub duration: Option<f64>,
    /// FFmpeg's name of the container, such as `mov,mp4,m4a,3gp,3g2,mj2`.
    pub container: String,
    pub streams: Vec<StreamInfo>,
}

/// One stream of a media file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StreamInfo {
    /// `video`, `audio` or `other`.
    pub kind: String,
    pub codec: String,
    /// For video only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Frames per second, for video only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_rate: Option<f64>,
    /// True for a picture attached to the file, such as an album cover:
    /// not a video to convert.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub attached_picture: bool,
}

/// What a file is, for the conversion table of S005-R5.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Video,
    /// A GIF or another animated picture.
    Animation,
    /// One still picture.
    Image,
    /// Sound with no picture.
    Audio,
}

impl InputKind {
    pub fn name(self) -> &'static str {
        match self {
            InputKind::Video => "a video",
            InputKind::Animation => "an animation",
            InputKind::Image => "an image",
            InputKind::Audio => "an audio file",
        }
    }
}

impl MediaInfo {
    /// What the file is; none when it has neither picture nor sound.
    pub fn kind(&self) -> Option<InputKind> {
        let picture = self
            .streams
            .iter()
            .any(|stream| stream.kind == "video" && !stream.attached_picture);
        let sound = self.streams.iter().any(|stream| stream.kind == "audio");
        if !picture {
            return sound.then_some(InputKind::Audio);
        }
        let container = self.container.as_str();
        if container == "image2" || container.ends_with("_pipe") {
            Some(InputKind::Image)
        } else if matches!(container, "gif" | "apng" | "webp") {
            Some(InputKind::Animation)
        } else {
            Some(InputKind::Video)
        }
    }

    /// True when FFmpeg reads the file with its image sequence reader,
    /// which needs `-pattern_type none` to read the name as it is.
    pub fn read_as_image_sequence(&self) -> bool {
        self.container == "image2"
    }
}

/// ffprobe's JSON, the parts used.
#[derive(Deserialize)]
struct Probed {
    #[serde(default)]
    streams: Vec<ProbedStream>,
    format: Option<ProbedFormat>,
}

#[derive(Deserialize)]
struct ProbedStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    avg_frame_rate: Option<String>,
    r_frame_rate: Option<String>,
    disposition: Option<Disposition>,
}

#[derive(Deserialize)]
struct Disposition {
    #[serde(default)]
    attached_pic: u8,
}

#[derive(Deserialize)]
struct ProbedFormat {
    format_name: Option<String>,
    duration: Option<String>,
}

/// A rate such as `30000/1001`; none for `0/0` or text that is not one.
fn rate(text: Option<&str>) -> Option<f64> {
    let (top, bottom) = text?.split_once('/')?;
    let (top, bottom): (f64, f64) = (top.parse().ok()?, bottom.parse().ok()?);
    (top > 0.0 && bottom > 0.0).then(|| top / bottom)
}

/// Turns ffprobe's JSON into what `media.probe` gives.
pub fn parse(json: &str) -> Result<MediaInfo, String> {
    let probed: Probed =
        serde_json::from_str(json).map_err(|error| format!("ffprobe's answer: {error}"))?;
    let format = probed
        .format
        .ok_or_else(|| "ffprobe found no container".to_owned())?;
    let duration = format
        .duration
        .and_then(|duration| duration.parse::<f64>().ok())
        .filter(|duration| duration.is_finite() && *duration > 0.0);
    let streams = probed
        .streams
        .into_iter()
        .map(|stream| {
            let kind = match stream.codec_type.as_deref() {
                Some("video") => "video",
                Some("audio") => "audio",
                _ => "other",
            };
            let video = kind == "video";
            StreamInfo {
                kind: kind.to_owned(),
                codec: stream.codec_name.unwrap_or_default(),
                width: stream.width.filter(|_| video),
                height: stream.height.filter(|_| video),
                frame_rate: if video {
                    rate(stream.avg_frame_rate.as_deref())
                        .or_else(|| rate(stream.r_frame_rate.as_deref()))
                } else {
                    None
                },
                attached_picture: stream
                    .disposition
                    .is_some_and(|disposition| disposition.attached_pic == 1),
            }
        })
        .collect();
    Ok(MediaInfo {
        duration,
        container: format.format_name.unwrap_or_default(),
        streams,
    })
}

/// The arguments ffprobe is run with: local files only, the name read as
/// it is (S005-R11).
pub fn arguments(input: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = ["-v", "error", "-hide_banner"]
        .into_iter()
        .map(Into::into)
        .collect();
    protect_input(&mut args, true);
    for arg in ["-print_format", "json", "-show_format", "-show_streams"] {
        args.push(arg.into());
    }
    args.push(file_url(input));
    args
}

/// Reads a file, which must exist and be readable (checked before). A file
/// FFmpeg cannot read, or that holds no stream, fails with "file cannot be
/// read" (S005-R8).
pub fn probe(programs: &Programs, input: &Path, cx: &StepContext) -> Result<MediaInfo, StepError> {
    let mut command = Command::new(&programs.ffprobe);
    command.args(arguments(input));
    let mut json = String::new();
    let ended = cx.child(command)?.run_raw(|line| {
        json.push_str(line);
        json.push('\n');
    })?;
    let cannot_read = |why: String| {
        StepError::new(Reason::CannotRead, format!("file cannot be read: {why}")).with_file(input)
    };
    if !ended.status.success() {
        return Err(cannot_read(format!(
            "ffprobe stopped ({}): {}",
            ended.status, ended.errors
        )));
    }
    let info = parse(&json).map_err(cannot_read)?;
    if info.streams.is_empty() {
        return Err(cannot_read("it holds no stream".to_owned()));
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s005_r4_probe_answer_read() {
        let json = r#"{
            "streams": [
                {"codec_type": "video", "codec_name": "h264", "width": 64, "height": 48,
                 "avg_frame_rate": "30000/1001", "r_frame_rate": "30/1",
                 "disposition": {"attached_pic": 0}},
                {"codec_type": "audio", "codec_name": "aac", "avg_frame_rate": "0/0"},
                {"codec_type": "subtitle", "codec_name": "subrip"},
                {"codec_type": "video", "codec_name": "mjpeg", "width": 10, "height": 10,
                 "avg_frame_rate": "0/0", "r_frame_rate": "90000/1",
                 "disposition": {"attached_pic": 1}}
            ],
            "format": {"format_name": "mov,mp4,m4a,3gp,3g2,mj2", "duration": "2.500000"}
        }"#;
        let info = parse(json).unwrap();
        assert_eq!(info.duration, Some(2.5));
        assert_eq!(info.container, "mov,mp4,m4a,3gp,3g2,mj2");
        assert_eq!(info.streams.len(), 4);
        let video = &info.streams[0];
        assert_eq!(
            (video.kind.as_str(), video.codec.as_str()),
            ("video", "h264")
        );
        assert_eq!((video.width, video.height), (Some(64), Some(48)));
        assert!((video.frame_rate.unwrap() - 29.97).abs() < 0.01);
        assert_eq!(info.streams[1].kind, "audio");
        assert_eq!(info.streams[1].frame_rate, None);
        assert_eq!(info.streams[2].kind, "other");
        assert!(info.streams[3].attached_picture);
        assert_eq!(info.kind(), Some(InputKind::Video));
    }

    #[test]
    fn s005_r4_input_kinds() {
        let info = |container: &str, streams: Vec<(&str, bool)>| MediaInfo {
            duration: None,
            container: container.into(),
            streams: streams
                .into_iter()
                .map(|(kind, attached_picture)| StreamInfo {
                    kind: kind.into(),
                    codec: String::new(),
                    width: None,
                    height: None,
                    frame_rate: None,
                    attached_picture,
                })
                .collect(),
        };
        assert_eq!(
            info("png_pipe", vec![("video", false)]).kind(),
            Some(InputKind::Image)
        );
        assert_eq!(
            info("image2", vec![("video", false)]).kind(),
            Some(InputKind::Image)
        );
        assert_eq!(
            info("gif", vec![("video", false)]).kind(),
            Some(InputKind::Animation)
        );
        assert_eq!(
            info("mp3", vec![("audio", false), ("video", true)]).kind(),
            Some(InputKind::Audio)
        );
        assert_eq!(
            info("matroska,webm", vec![("video", false)]).kind(),
            Some(InputKind::Video)
        );
        assert_eq!(info("matroska,webm", vec![("other", false)]).kind(), None);
    }

    #[test]
    fn s005_r11_probe_reads_local_file_only() {
        let input = std::env::temp_dir().join("-clip%d.mp4");
        let args: Vec<String> = arguments(&input)
            .into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let at = args
            .iter()
            .position(|arg| arg == "-protocol_whitelist")
            .unwrap();
        assert_eq!(args[at + 1], "file");
        let at = args.iter().position(|arg| arg == "-pattern_type").unwrap();
        assert_eq!(args[at + 1], "none");
        // The file is the last argument, as an absolute file: URL.
        let last = args.last().unwrap();
        assert!(last.starts_with("file:"), "{last}");
        assert!(Path::new(&last["file:".len()..]).is_absolute(), "{last}");
    }
}
