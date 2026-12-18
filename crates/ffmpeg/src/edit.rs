//! Changing a video and keeping its format: speed, mute and crop (specs 014
//! to 016).

use std::path::{Path, PathBuf};

use mediapp_engine::{OutputRequest, Reason, StepContext, StepError, StepRun};

use crate::convert::{EVEN, OPUS_LAYOUTS, encode, run_arguments, video_options, write};
use crate::{CROP, MUTE, MediaInfo, Programs, SPEED};

/// The shapes a video is cropped to (S016-R1).
pub const RATIOS: [&str; 3] = ["1:1", "9:16", "16:9"];

/// The video format the file is already in, by its extension and its
/// container together, when the app can write it.
pub fn own_format(info: &MediaInfo, path: &Path) -> Option<&'static str> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    let container = info.container.as_str();
    match extension.as_str() {
        "mp4" if container == "mov,mp4,m4a,3gp,3g2,mj2" => Some("mp4"),
        "mov" if container == "mov,mp4,m4a,3gp,3g2,mj2" => Some("mov"),
        "mkv" if container == "matroska,webm" => Some("mkv"),
        "webm" if container == "matroska,webm" => Some("webm"),
        _ => None,
    }
}

/// The filter that keeps the largest centred area of a shape, with even
/// sides (S016-R2). FFmpeg turns a marked picture upright before it (R4).
fn crop_filter(ratio: &str) -> Option<String> {
    let (across, down) = ratio.split_once(':')?;
    let (across, down): (u32, u32) = (across.parse().ok()?, down.parse().ok()?);
    Some(format!(
        "crop='trunc(min(iw,ih*{across}/{down})/2)*2':'trunc(min(ih,iw*{down}/{across})/2)*2'"
    ))
}

/// Runs one `media.speed`, `media.mute` or `media.crop` step.
pub fn run(
    programs: &Programs,
    threads: usize,
    step: &StepRun,
    cx: &StepContext,
    input: &Path,
) -> Result<PathBuf, StepError> {
    let refused = |text: &str| StepError::new(Reason::Other, text.to_owned());
    let info = crate::probe::probe(programs, input, cx)?;
    let pictures: Vec<_> = info
        .streams
        .iter()
        .filter(|stream| stream.kind == "video" && !stream.attached_picture)
        .collect();
    if pictures.is_empty() {
        return Err(refused("the file holds no video"));
    }
    let sound = info.streams.iter().any(|stream| stream.kind == "audio");
    let own = own_format(&info, input);
    let format = own.unwrap_or("mp4");
    let mut duration = info.duration;
    let mut options: Vec<String> = vec!["-map".into(), "0:V".into()];
    let suffix;
    match step.capability.as_str() {
        SPEED => {
            let speed = step.number("speed").unwrap_or(2.0);
            suffix = format!("speed_{speed}x");
            duration = duration.map(|seconds| seconds / speed);
            let mut filter = format!("setpts=PTS/{speed}");
            // Faster, the same pictures would come at a higher rate (S014-R6).
            let rate = pictures.iter().find_map(|stream| stream.frame_rate);
            if let (true, Some(rate)) = (speed > 1.0, rate) {
                filter.push_str(&format!(",fps={rate}"));
            }
            options.extend(["-vf".into(), format!("{filter},{EVEN}")]);
            if sound {
                // Keeps the pitch (S014-R3).
                options.extend(["-map", "0:a", "-af"].map(String::from));
                options.push(if format == "webm" {
                    format!("atempo={speed},{OPUS_LAYOUTS}")
                } else {
                    format!("atempo={speed}")
                });
            }
            options.extend(video_options(format).iter().map(|option| (*option).into()));
        }
        MUTE => {
            suffix = "muted".to_owned();
            if own.is_some() {
                let muxer = if format == "mkv" { "matroska" } else { format };
                options.extend(["-c", "copy", "-an", "-f", muxer].map(String::from));
                if matches!(format, "mp4" | "mov") {
                    options.extend(["-movflags", "+faststart"].map(String::from));
                }
            } else {
                options.extend(["-an", "-vf", EVEN].map(String::from));
                options.extend(video_options(format).iter().map(|option| (*option).into()));
            }
        }
        CROP => {
            suffix = "crop".to_owned();
            let filter = step
                .text("ratio")
                .and_then(crop_filter)
                .ok_or_else(|| refused("no such shape"))?;
            options.extend(["-map", "0:a?", "-vf"].map(String::from));
            options.push(filter);
            if sound && format == "webm" {
                options.extend(["-af", OPUS_LAYOUTS].map(String::from));
            }
            options.extend(video_options(format).iter().map(|option| (*option).into()));
        }
        other => return Err(refused(&format!("not an edit: {other}"))),
    }
    write(
        step,
        cx,
        &OutputRequest::new(format).suffix(&suffix),
        |part| {
            let args = run_arguments(
                input,
                info.read_as_image_sequence(),
                &[],
                &options,
                part,
                threads,
            );
            encode(programs, args, duration, input, part, cx, &|done| done)
        },
    )
}
