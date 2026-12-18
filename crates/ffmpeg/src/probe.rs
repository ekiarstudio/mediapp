//! Reading what a media file holds with ffprobe (S005-R4).
//!
//! Two runs: the first reads the container and its streams; the second,
//! only for a file with a picture stream that is not an attached cover,
//! decodes at most two frames of each picture stream, to tell one frame
//! from several (S005-R4 as amended for S010-R10). Counting in the first
//! run would count packets of every stream together.

use std::collections::BTreeMap;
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
    /// True for a picture stream, not an attached cover, that has more than
    /// one frame (S005-R4).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub several_frames: bool,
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
        } else if matches!(container, "gif" | "apng" | "webp" | "webp_anim") {
            // `webp_anim` is FFmpeg 9's reader of animated WebP (D-047).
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
    index: Option<u32>,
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
#[cfg(test)]
pub(crate) fn parse(json: &str) -> Result<MediaInfo, String> {
    parse_indexed(json).map(|(info, _)| info)
}

/// Like [`parse`], with each stream's index in the file, for the second run.
fn parse_indexed(json: &str) -> Result<(MediaInfo, Vec<Option<u32>>), String> {
    let probed: Probed =
        serde_json::from_str(json).map_err(|error| format!("ffprobe's answer: {error}"))?;
    let format = probed
        .format
        .ok_or_else(|| "ffprobe found no container".to_owned())?;
    let duration = format
        .duration
        .and_then(|duration| duration.parse::<f64>().ok())
        .filter(|duration| duration.is_finite() && *duration > 0.0);
    let indices = probed.streams.iter().map(|stream| stream.index).collect();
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
                several_frames: false,
            }
        })
        .collect();
    let info = MediaInfo {
        duration,
        container: format.format_name.unwrap_or_default(),
        streams,
    };
    Ok((info, indices))
}

/// The second run's answer, the parts used.
#[derive(Deserialize)]
struct Counted {
    #[serde(default)]
    streams: Vec<CountedStream>,
}

#[derive(Deserialize)]
struct CountedStream {
    index: Option<u32>,
    nb_read_frames: Option<String>,
}

/// The frames decoded of each picture stream, by its index; a stream that
/// decoded none is left out, as ffprobe leaves out its count.
pub(crate) fn frame_counts(json: &str) -> Result<BTreeMap<u32, u64>, String> {
    let counted: Counted =
        serde_json::from_str(json).map_err(|error| format!("ffprobe's count: {error}"))?;
    Ok(counted
        .streams
        .into_iter()
        .filter_map(|stream| {
            let count = stream.nb_read_frames?.trim().parse::<u64>().ok()?;
            Some((stream.index?, count))
        })
        .filter(|(_, count)| *count > 0)
        .collect())
}

/// The arguments of the second run: the picture streams only (`V` leaves
/// out attached covers), at most two frames decoded from the start of
/// each, with the same local-file options as the first run (S005-R4, R11).
pub fn frame_arguments(input: &Path) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = ["-v", "error", "-hide_banner"]
        .into_iter()
        .map(Into::into)
        .collect();
    protect_input(&mut args, true);
    for arg in [
        "-select_streams",
        "V",
        "-count_frames",
        "-read_intervals",
        "%+#2",
        "-show_entries",
        "stream=index,nb_read_frames",
        "-print_format",
        "json",
    ] {
        args.push(arg.into());
    }
    args.push(file_url(input));
    args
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
    let cannot_read = |why: String| {
        StepError::new(Reason::CannotRead, format!("file cannot be read: {why}")).with_file(input)
    };
    let json = run_ffprobe(programs, arguments(input), cx).map_err(|why| match why {
        Run::Failed(why) => cannot_read(why),
        Run::Step(error) => error,
    })?;
    let (mut info, indices) = parse_indexed(&json).map_err(cannot_read)?;
    if info.streams.is_empty() {
        return Err(cannot_read("it holds no stream".to_owned()));
    }
    let pictures = info
        .streams
        .iter()
        .any(|stream| stream.kind == "video" && !stream.attached_picture);
    if !pictures {
        return Ok(info);
    }
    let counted = run_ffprobe(programs, frame_arguments(input), cx).map_err(|why| match why {
        Run::Failed(why) => cannot_read(why),
        Run::Step(error) => error,
    })?;
    let counts = frame_counts(&counted).map_err(cannot_read)?;
    mark_frames(&mut info, &indices, &counts).map_err(cannot_read)?;
    Ok(info)
}

/// Marks each picture stream, attached covers left out, that has more than
/// one frame, from the frames the second run decoded (S005-R4). That run
/// reads only the first packets, so a count of zero means unknown, not
/// unreadable, in a video container: a recording cut mid-GOP decodes no
/// frame there, yet converts. Such a stream is taken as moving, which makes
/// the file a video (S010-R10). A still picture or an animation reader gives
/// one whole frame per packet, so there no frame means the picture does not
/// decode, and the file cannot be read.
pub(crate) fn mark_frames(
    info: &mut MediaInfo,
    indices: &[Option<u32>],
    counts: &BTreeMap<u32, u64>,
) -> Result<(), String> {
    let video_container = info.kind() == Some(InputKind::Video);
    for at in 0..info.streams.len() {
        let stream = &info.streams[at];
        if stream.kind != "video" || stream.attached_picture {
            continue;
        }
        let count = indices
            .get(at)
            .copied()
            .flatten()
            .and_then(|index| counts.get(&index).copied())
            .unwrap_or(0);
        if count == 0 && !video_container {
            return Err("its picture decodes no frame".to_owned());
        }
        info.streams[at].several_frames = count != 1;
    }
    Ok(())
}

/// Why a run of ffprobe gave no answer.
enum Run {
    /// It ended with a failure status.
    Failed(String),
    /// The step was cancelled, or the program could not run.
    Step(StepError),
}

/// Runs ffprobe through the step's context and gives its standard output.
fn run_ffprobe(
    programs: &Programs,
    args: Vec<std::ffi::OsString>,
    cx: &StepContext,
) -> Result<String, Run> {
    let mut command = Command::new(&programs.ffprobe);
    command.args(args);
    let mut json = String::new();
    let ended = cx
        .child(command)
        .and_then(|child| {
            child.run_raw(|line| {
                json.push_str(line);
                json.push('\n');
            })
        })
        .map_err(Run::Step)?;
    if !ended.status.success() {
        return Err(Run::Failed(format!(
            "ffprobe stopped ({}): {}",
            ended.status, ended.errors
        )));
    }
    Ok(json)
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
                    several_frames: false,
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
        // FFmpeg 9 reads an animated WebP with its own reader (D-047); a
        // still WebP stays an image.
        assert_eq!(
            info("webp_anim", vec![("video", false)]).kind(),
            Some(InputKind::Animation)
        );
        assert_eq!(
            info("webp_pipe", vec![("video", false)]).kind(),
            Some(InputKind::Image)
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
    fn s005_r4_frame_count_selects_pictures_only() {
        let input = std::env::temp_dir().join("-clip%d.mp4");
        let args: Vec<String> = frame_arguments(&input)
            .into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        let after = |name: &str| {
            let at = args
                .iter()
                .position(|arg| arg == name)
                .unwrap_or_else(|| panic!("no {name} in {args:?}"));
            args.get(at + 1).cloned().unwrap_or_default()
        };
        // Picture streams only, attached covers left out; at most two
        // frames decoded from the start; the count of each stream asked for.
        assert_eq!(after("-select_streams"), "V");
        assert!(args.iter().any(|arg| arg == "-count_frames"), "{args:?}");
        assert_eq!(after("-read_intervals"), "%+#2");
        assert_eq!(after("-show_entries"), "stream=index,nb_read_frames");
        // The same local-file options as the first run (S005-R11).
        assert_eq!(after("-protocol_whitelist"), "file");
        assert_eq!(after("-pattern_type"), "none");
        let last = args.last().unwrap();
        assert!(last.starts_with("file:"), "{last}");
        assert!(Path::new(&last["file:".len()..]).is_absolute(), "{last}");

        // The answer gives each picture stream's count by its index.
        let counts =
            frame_counts(r#"{"streams": [{"index": 0, "nb_read_frames": "2"}, {"index": 2}]}"#)
                .unwrap();
        assert_eq!(counts.get(&0), Some(&2));
        assert_eq!(counts.get(&2), None);
    }

    /// One picture stream at index 0, in the container given.
    fn one_picture(container: &str) -> MediaInfo {
        MediaInfo {
            duration: None,
            container: container.into(),
            streams: vec![StreamInfo {
                kind: "video".into(),
                codec: "h264".into(),
                width: None,
                height: None,
                frame_rate: None,
                attached_picture: false,
                several_frames: false,
            }],
        }
    }

    #[test]
    fn s005_r4_no_frame_from_the_start_of_a_video_is_unknown() {
        // A recording cut mid-GOP decodes no frame from its first packets,
        // yet FFmpeg converts it: in a video container a count of zero is
        // unknown, and the stream is taken as moving, so the file is a
        // video (S010-R10).
        let none = BTreeMap::new();
        for container in ["mpegts", "mov,mp4,m4a,3gp,3g2,mj2", "matroska,webm"] {
            let mut info = one_picture(container);
            mark_frames(&mut info, &[Some(0)], &none).unwrap();
            assert!(info.streams[0].several_frames, "{container}");
            assert_eq!(info.kind(), Some(InputKind::Video), "{container}");
        }
        // A still picture or an animation reader gives one whole frame per
        // packet: none decoded means the picture does not decode.
        for container in ["png_pipe", "image2", "gif", "apng", "webp_anim"] {
            let mut info = one_picture(container);
            assert!(
                mark_frames(&mut info, &[Some(0)], &none).is_err(),
                "{container}"
            );
        }
        // Counted frames are used as they are.
        let mut info = one_picture("mpegts");
        mark_frames(&mut info, &[Some(0)], &BTreeMap::from([(0, 1)])).unwrap();
        assert!(!info.streams[0].several_frames);
        mark_frames(&mut info, &[Some(0)], &BTreeMap::from([(0, 2)])).unwrap();
        assert!(info.streams[0].several_frames);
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
