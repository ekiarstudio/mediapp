//! The steps of spec 018 on one file, in one run of FFmpeg, so that its
//! picture and its sound are encoded at most once; and the one-step actions
//! of Quick Drop's cards (specs 014 to 016), which take the same path.

use std::path::{Path, PathBuf};

use mediapp_engine::{OutputRequest, Reason, StepContext, StepError, StepRun};

use crate::convert::{Look, encode, format_options, run_arguments, write};
use crate::steps::{Crop, Steps, length, moves, own_format, picture_rate};
use crate::{CROP, EDIT, MUTE, MediaInfo, Misfit, Programs, SPEED};

/// The shapes a card crops a video to (S016-R1).
pub const RATIOS: [&str; 3] = ["1:1", "9:16", "16:9"];

fn refused(text: impl Into<String>) -> StepError {
    StepError::new(Reason::Other, text)
}

/// The steps a step run asks for: those of `media.edit`, or the one of a
/// card's action.
fn steps_of(step: &StepRun) -> Result<Steps, StepError> {
    let none = Steps::default();
    Ok(match step.capability.as_str() {
        EDIT => Steps::from_settings(&step.settings).map_err(refused)?,
        SPEED => Steps {
            speed: Some(step.number("speed").unwrap_or(2.0)),
            ..none
        },
        MUTE => Steps { mute: true, ..none },
        CROP => Steps {
            crop: Some(Crop::largest(
                step.text("ratio").ok_or_else(|| refused("no such shape"))?,
            )),
            ..none
        },
        other => return Err(refused(format!("not an edit: {other}"))),
    })
}

/// FFmpeg's sound filters for a speed, the pitch kept: one `atempo` goes no
/// lower than half, so slower speeds take several (S014-R3, S018-R15).
fn tempo(speed: f64) -> Vec<String> {
    let mut left = speed;
    let mut filters = Vec::new();
    while left < 0.5 {
        filters.push("atempo=0.5".to_owned());
        left /= 0.5;
    }
    if left != 1.0 || filters.is_empty() {
        filters.push(format!("atempo={left}"));
    }
    filters
}

/// How the run looks at the file: what to read of it, and the filters of the
/// Trim, the Crop and the Speed, before those of the format.
fn look(
    steps: &Steps,
    info: &MediaInfo,
    format: &str,
    moving: bool,
) -> Result<(Vec<String>, Look), StepError> {
    let mut reading = Vec::new();
    let mut look = Look {
        mute: steps.mute,
        ..Look::default()
    };
    if let Some(convert) = &steps.convert {
        look.quality = convert.quality;
        look.rate = convert.rate;
        look.side = convert.side;
    }
    if let Some(crop) = &steps.crop {
        let (width, height) = info
            .shown_size()
            .ok_or_else(|| refused("the picture has no size"))?;
        let area = crop
            .area(width, height)
            .ok_or_else(|| refused("the picture is too small to crop"))?;
        // The area is of the picture as shown, with square pixels; FFmpeg
        // turns a marked picture upright before the first filter (S016-R4).
        if info.pictures().any(|stream| stream.pixel_shape.is_some()) {
            look.picture.push(format!("scale={width}:{height}"));
            look.picture.push("setsar=1".into());
        }
        look.picture.push(format!(
            "crop={}:{}:{}:{}",
            area.width, area.height, area.x, area.y
        ));
        // One area is for one picture: another may be smaller than it.
        look.first_picture = true;
    }
    if !moving {
        return Ok((reading, look));
    }

    let speed = steps.speed.unwrap_or(1.0);
    let mut rate = picture_rate(info);
    if matches!(format, "gif" | "webp") && (steps.trim.is_some() || steps.speed.is_some()) {
        // The animation's own limit, so that the pictures are chosen once.
        rate = rate.map(|rate| rate.min(look.animation_rate(format)));
    }
    // The pictures written, when the length of the result is known.
    let mut pictures = None;
    if let Some(trim) = &steps.trim {
        let from = trim.start + info.start.unwrap_or(0.0);
        reading.extend(["-ss".to_owned(), format!("{from:.6}")]);
        let kept = steps.kept(info);
        // To the end of a file of unknown length, everything is read.
        if let Some(kept) = kept {
            reading.extend(["-t".to_owned(), format!("{kept:.6}")]);
        }
        pictures = kept
            .zip(rate)
            .map(|(kept, rate)| (kept / speed * rate).round().max(1.0));
        // The first picture stands from the very start: a cut between two
        // pictures would otherwise leave a gap, ten times longer at 0.1x.
        look.picture
            .push(format!("setpts='if(eq(N,0),0,PTS/{speed})'"));
    } else if steps.speed.is_some() {
        look.picture.push(format!("setpts=PTS/{speed}"));
    }
    if (steps.trim.is_some() || steps.speed.is_some())
        && let Some(rate) = rate
    {
        // Faster, the same pictures would come at a higher rate
        // (S014-R6); slower, the last one would be cut short.
        look.picture.push(format!("fps={rate}"));
        look.rate_set = true;
    }
    if steps.trim.is_some() {
        // Sound that begins after the picture keeps its place.
        look.sound.push("aresample=async=1:first_pts=0".into());
    }
    if steps.speed.is_some() {
        look.sound.extend(tempo(speed));
    }
    if let Some((count, rate)) = pictures.zip(rate) {
        // Both end at the same time, the last picture or silence filling
        // what one of them lacks (S018-R12).
        look.picture.push("tpad=stop_mode=clone:stop=-1".to_owned());
        look.picture.push(format!("trim=end_frame={count}"));
        look.sound.push("apad".into());
        look.sound.push(format!("atrim=end={:.6}", count / rate));
    }
    Ok((reading, look))
}

fn misfit(why: Misfit) -> StepError {
    refused(format!("the steps do not fit the file: {why:?}"))
}

/// Runs one `media.edit`, `media.speed`, `media.mute` or `media.crop` step.
pub fn run(
    programs: &Programs,
    threads: usize,
    step: &StepRun,
    cx: &StepContext,
    input: &Path,
) -> Result<PathBuf, StepError> {
    let info = crate::probe::probe(programs, input, cx)?;
    let steps = steps_of(step)?;
    if step.capability == EDIT {
        // The app has asked the same before; the file may have changed.
        if steps.join.is_some() {
            return Err(refused("a join is not an edit"));
        }
        steps.fit(&info, input).map_err(misfit)?;
    } else if info.pictures().next().is_none() {
        return Err(refused("the file holds no video"));
    }
    let kind = info
        .kind()
        .ok_or_else(|| refused("the file holds no picture or sound"))?;
    let own = own_format(&info, input);
    let format = steps.format(&info, input);
    let suffix = steps.suffix();
    let request = OutputRequest::new(&format).suffix(&suffix);

    // When the sound is all that goes, the picture is copied (S015-R3).
    let only_mute = steps.mute
        && own == Some(format.as_str())
        && steps.edits_picture(&info) == Some(false)
        && steps
            .convert
            .as_ref()
            .is_none_or(|convert| convert.quality == crate::Quality::Normal);
    let (reading, options) = if only_mute {
        let muxer = if format == "mkv" { "matroska" } else { &format };
        let mut options: Vec<String> = ["-map", "0:V", "-c", "copy", "-an", "-f", muxer]
            .map(String::from)
            .into();
        if matches!(format.as_str(), "mp4" | "mov") {
            options.extend(["-movflags", "+faststart"].map(String::from));
        }
        (Vec::new(), options)
    } else {
        let moving = step.capability != EDIT || moves(&info);
        let (reading, look) = look(&steps, &info, &format, moving)?;
        (reading, format_options(&info, kind, &format, &look))
    };
    let duration = steps
        .kept(&info)
        .or_else(|| length(&info))
        .map(|kept| kept / steps.speed.unwrap_or(1.0));
    write(step, cx, &request, |part| {
        let args = run_arguments(
            input,
            info.read_as_image_sequence(),
            &reading,
            &options,
            part,
            threads,
        );
        encode(programs, args, duration, input, part, cx, &|done| done)?;
        crate::convert::finish_gif(kind, &format, part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s018_r15_slow_speeds_take_several_filters() {
        assert_eq!(tempo(2.0), ["atempo=2"]);
        assert_eq!(tempo(0.5), ["atempo=0.5"]);
        assert_eq!(tempo(0.25), ["atempo=0.5", "atempo=0.5"]);
        assert_eq!(
            tempo(0.1),
            ["atempo=0.5", "atempo=0.5", "atempo=0.5", "atempo=0.8"]
        );
        assert_eq!(tempo(1.0), ["atempo=1"]);
    }
}
