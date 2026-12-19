//! Joining images into one animation or video (spec 017).
//!
//! Each image is drawn, upright and fitted, as raw pixels of one size into a
//! scratch file; then one run encodes them all. So images of any format and
//! size go together, however many there are: their paths never have to fit
//! in one command line.

use std::fs::File;
use std::io::copy;
use std::path::{Path, PathBuf};

use mediapp_engine::{OutputRequest, Reason, StepContext, StepError, StepRun};

use crate::convert::{ON_WHITE, PALETTE, encode, run_arguments, video_options, write};
use crate::gif::{WHOLE_FRAMES, clear_between_frames};
use crate::probe::probe;
use crate::steps::Quality;
use crate::{Programs, space};

/// The formats images are joined into (S017-R1).
pub const JOIN_FORMATS: [&str; 3] = ["gif", "webp", "mp4"];

/// The seconds each image is shown when nothing else is said (S017-R5).
const SECONDS: f64 = 0.5;

/// The share of the progress that drawing the images takes.
const DRAWING: f64 = 80.0;

fn strings(options: &[&str]) -> Vec<String> {
    options.iter().map(|option| (*option).to_owned()).collect()
}

/// Runs one `media.join` step.
pub fn run(
    programs: &Programs,
    threads: usize,
    step: &StepRun,
    cx: &StepContext,
    images: &[PathBuf],
) -> Result<PathBuf, StepError> {
    let format = step.text("format").unwrap_or("gif");
    let name = step.text("name").unwrap_or_default();
    let quality = step
        .text("quality")
        .and_then(Quality::named)
        .unwrap_or_default();
    // A GIF keeps times in hundredths, so every format does (S018-R20).
    let hundredths = (step.number("seconds").unwrap_or(SECONDS) * 100.0)
        .round()
        .max(1.0);
    if images.is_empty() || !JOIN_FORMATS.contains(&format) {
        return Err(StepError::new(Reason::Other, "nothing to join"));
    }
    // A name typed with its extension does not get it twice (S017-R7).
    let name = match name.rsplit_once('.') {
        Some((stem, typed)) if typed.eq_ignore_ascii_case(format) => stem,
        _ => name,
    };
    write(step, cx, &OutputRequest::new(format).named(name), |part| {
        // The first image, upright and within the limit, gives the size (R6).
        let side = if format == "mp4" { 1920 } else { 800 };
        let first = scratch(cx, "png")?;
        let fit = format!(
            "scale=w='min({side},iw)':h='min({side},ih)':force_original_aspect_ratio=decrease"
        );
        draw(
            programs,
            threads,
            cx,
            &images[0],
            &fit,
            &["-update", "1", "-c:v", "png", "-f", "image2"],
            &first,
            0.0,
        )?;
        let sized = probe(programs, &first, cx)?;
        let (mut width, mut height) = sized
            .streams
            .iter()
            .find_map(|stream| stream.width.zip(stream.height))
            .ok_or_else(|| cannot_read(&images[0], "it has no size"))?;
        if format == "mp4" {
            (width, height) = ((width / 2 * 2).max(2), (height / 2 * 2).max(2));
        }

        // Said before any work, not after filling the disk.
        let each = u64::from(width) * u64::from(height) * 4;
        let folder = part.parent().unwrap_or(part);
        if space::free(folder).is_some_and(|free| free / each <= images.len() as u64 + 1) {
            return Err(
                StepError::new(Reason::NoSpace, "not enough space for the images")
                    .with_file(folder),
            );
        }
        let one = scratch(cx, "one")?;
        let all = scratch(cx, "all")?;
        let write_failed = |error: std::io::Error| {
            StepError::new(Reason::of_write(&error), error.to_string())
                .with_file(all.parent().unwrap_or(&all))
        };
        let mut frames = File::options()
            .append(true)
            .open(&all)
            .map_err(write_failed)?;
        let fit = format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease,format=rgba,\
             pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black@0"
        );
        let raw = ["-pix_fmt", "rgba", "-c:v", "rawvideo", "-f", "rawvideo"];
        for (at, image) in images.iter().enumerate() {
            let done = DRAWING * at as f64 / images.len() as f64;
            draw(programs, threads, cx, image, &fit, &raw, &one, done)?;
            let written = File::open(&one)
                .and_then(|mut drawn| copy(&mut drawn, &mut frames))
                .map_err(write_failed)?;
            if written != each {
                return Err(cannot_read(image, "it gives no whole picture"));
            }
        }
        drop(frames);

        let reading = strings(&[
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            &format!("{width}x{height}"),
            "-framerate",
            &format!("100/{hundredths}"),
        ]);
        let options = match format {
            "gif" => {
                let mut options = strings(&["-vf", PALETTE, "-loop", "0"]);
                options.extend(strings(&WHOLE_FRAMES));
                options.extend(strings(&["-c:v", "gif", "-f", "gif"]));
                options
            }
            "webp" => strings(&[
                "-quality",
                match quality {
                    Quality::High => "90",
                    Quality::Normal => "75",
                    Quality::Small => "50",
                },
                "-loop",
                "0",
                "-c:v",
                "libwebp_anim",
                "-f",
                "webp",
            ]),
            // Near a usual frame rate, since some players handle two a second
            // badly, and one that gives each image a whole number of frames,
            // so that each is shown for exactly its time (S018-R20).
            _ => {
                let each = (0.3 * hundredths).round().max(1.0);
                let filter = format!("{ON_WHITE},fps={}/{hundredths}", 100.0 * each);
                let mut options = strings(&["-vf", &filter]);
                options.extend(video_options(format, quality, None));
                options
            }
        };
        let args = run_arguments(&all, false, &reading, &options, part, threads);
        let duration = Some(images.len() as f64 * hundredths / 100.0);
        encode(programs, args, duration, &images[0], part, cx, &|done| {
            DRAWING + done * (100.0 - DRAWING) / 100.0
        })?;
        if format == "gif" {
            clear_between_frames(part)?;
        }
        Ok(())
    })
}

/// An unfinished file of this job, removed when the job ends.
fn scratch(cx: &StepContext, extension: &str) -> Result<PathBuf, StepError> {
    Ok(cx.scratch(&OutputRequest::new(extension))?.path)
}

fn cannot_read(image: &Path, why: &str) -> StepError {
    StepError::new(Reason::CannotRead, format!("file cannot be read: {why}")).with_file(image)
}

/// Draws one image into `to`. A failure that is not about space, a cancel or
/// a program that stopped is the image's (S017-R8).
#[allow(clippy::too_many_arguments)]
fn draw(
    programs: &Programs,
    threads: usize,
    cx: &StepContext,
    image: &Path,
    filter: &str,
    writing: &[&str],
    to: &Path,
    done: f64,
) -> Result<(), StepError> {
    let info = probe(programs, image, cx)?;
    let mut options = strings(&["-map", "0:V:0", "-frames:v", "1", "-vf", filter]);
    options.extend(strings(writing));
    let args = run_arguments(
        image,
        info.read_as_image_sequence(),
        &[],
        &options,
        to,
        threads,
    );
    encode(programs, args, Some(1.0), image, to, cx, &|_| done).map_err(|error| {
        if error.reason == Reason::Other && !cx.cancelled() {
            cannot_read(image, &error.text)
        } else {
            error
        }
    })
}
