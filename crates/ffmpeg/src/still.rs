//! One picture of a file at a moment, for a preview of what the system
//! cannot play (S018-R10). It is inspection: run outside the queue, as
//! S003-R28 allows, and nothing is written to disk.

use std::path::Path;
use std::process::Command;

use mediapp_engine::{Reason, StepContext, StepError, StepRun};

use crate::convert::ON_WHITE;
use crate::{InputKind, MediaInfo, Programs, file_url, protect_input};

/// The longest side of the picture given.
const SIDE: u32 = 1280;

/// The arguments for the picture shown `at` seconds after the file's start.
fn arguments(input: &Path, info: &MediaInfo, at: Option<f64>) -> Vec<std::ffi::OsString> {
    let mut args: Vec<std::ffi::OsString> = ["-nostdin", "-hide_banner", "-loglevel", "error"]
        .map(Into::into)
        .into();
    if let Some(at) = at {
        args.extend(["-ss".into(), format!("{at:.6}").into()]);
    }
    protect_input(&mut args, info.read_as_image_sequence());
    args.extend(["-i".into(), file_url(input)]);
    // As shown: FFmpeg turns it upright, and the scale makes its pixels
    // square.
    let mut filters = vec![format!(
        "scale='trunc(iw*sar/2)*2':ih,setsar=1,scale=w='min({SIDE},iw)':h='min({SIDE},ih)':force_original_aspect_ratio=decrease"
    )];
    if matches!(info.kind(), Some(InputKind::Image | InputKind::Animation)) {
        filters.insert(0, ON_WHITE.to_owned());
    }
    for arg in [
        "-map",
        "0:V:0",
        "-an",
        "-frames:v",
        "1",
        "-vf",
        &filters.join(","),
        "-c:v",
        "mjpeg",
        "-q:v",
        "4",
        "-f",
        "image2pipe",
        "pipe:1",
    ] {
        args.push(arg.into());
    }
    args
}

/// The picture of the file at the step's moment, as a JPEG in base64.
pub fn run(
    programs: &Programs,
    step: &StepRun,
    cx: &StepContext,
    input: &Path,
) -> Result<String, StepError> {
    let info = crate::probe::probe(programs, input, cx)?;
    let moving = info.pictures().any(|stream| stream.several_frames);
    let at = moving.then(|| step.number("at").unwrap_or(0.0).max(0.0) + info.start.unwrap_or(0.0));
    // At the very end there may be no picture left: the one a little before.
    let tries = match at {
        Some(at) if at > 0.0 => vec![Some(at), Some((at - 0.5).max(0.0)), Some(0.0)],
        other => vec![other],
    };
    let mut errors = String::new();
    for at in tries {
        let mut command = Command::new(&programs.ffmpeg);
        command.args(arguments(input, &info, at));
        let (ended, picture) = cx.child_bytes(command)?;
        // A whole JPEG, from its first mark to its last.
        if ended.status.success()
            && picture.starts_with(&[0xff, 0xd8])
            && picture.ends_with(&[0xff, 0xd9])
        {
            return Ok(base64(&picture));
        }
        errors = ended.errors;
    }
    Err(StepError::new(
        Reason::CannotRead,
        format!("file cannot be read: it gives no picture: {errors}"),
    )
    .with_file(input))
}

/// Bytes as base64 text (RFC 4648), for a `data:` address.
fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = three
            .iter()
            .chain([0, 0].iter())
            .take(3)
            .fold(0u32, |all, byte| (all << 8) | u32::from(*byte));
        for at in 0..4 {
            if at <= three.len() {
                text.push(char::from(LETTERS[(all >> (18 - 6 * at)) as usize & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s018_r10_base64_of_the_standard() {
        for (bytes, text) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
        assert_eq!(base64(&[0xff, 0xfe, 0xfd]), "//79");
    }
}
