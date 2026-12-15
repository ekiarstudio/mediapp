//! A GIF whose frames may have transparent parts.
//!
//! FFmpeg's encoder leaves an opaque frame in place when the next one has
//! transparent parts, so the old frame shows through them. Here every frame
//! is written whole and marked to be cleared before the next.

use std::fs::{self, File};
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use mediapp_engine::{Reason, StepError};

/// The encoder options that write every frame whole.
pub(crate) const WHOLE_FRAMES: [&str; 2] = ["-gifflags", "-offsetting-transdiff"];

/// Marks every frame of a finished GIF to be cleared before the next one.
pub(crate) fn clear_between_frames(path: &Path) -> Result<(), StepError> {
    let failed = |error: std::io::Error| {
        StepError::new(Reason::of_write(&error), error.to_string())
            .with_file(path.parent().unwrap_or(path))
    };
    let bytes = fs::read(path).map_err(failed)?;
    let marks = frame_marks(&bytes)
        .ok_or_else(|| StepError::new(Reason::Other, "the GIF written cannot be followed"))?;
    let mut file = File::options().write(true).open(path).map_err(failed)?;
    for at in marks {
        // Bits 2 to 4 say what happens to the frame: 2 clears it.
        let mut flags = bytes[at] & !0b1_1100 | 0b1000;
        let mut clear = bytes[at + 3];
        if flags & 1 == 0 {
            // A frame with no clear colour named would be cleared to the
            // background's colour by some readers. The palette keeps that
            // entry for transparency and no pixel uses it, so name it.
            flags |= 1;
            clear = bytes[11];
        }
        file.seek(SeekFrom::Start(at as u64)).map_err(failed)?;
        file.write_all(&[flags, bytes[at + 1], bytes[at + 2], clear])
            .map_err(failed)?;
    }
    Ok(())
}

/// Where the flags of each frame are; none when the bytes are not a whole
/// GIF.
fn frame_marks(bytes: &[u8]) -> Option<Vec<usize>> {
    let table = |flags: u8| {
        if flags & 0x80 == 0 {
            0
        } else {
            3 << ((flags & 7) + 1)
        }
    };
    let skip_blocks = |mut at: usize| loop {
        match *bytes.get(at)? {
            0 => return Some(at + 1),
            length => at += 1 + length as usize,
        }
    };
    let mut marks = Vec::new();
    let mut at = 13 + table(*bytes.get(10)?);
    loop {
        match *bytes.get(at)? {
            0x21 => {
                if *bytes.get(at + 1)? == 0xf9 {
                    marks.push(at + 3);
                }
                at = skip_blocks(at + 2)?;
            }
            0x2c => at = skip_blocks(at + 11 + table(*bytes.get(at + 9)?))?,
            0x3b => return Some(marks),
            _ => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s013_r5_frame_marks_found_by_the_blocks() {
        // A two-colour GIF of one pixel: a comment that looks like a frame
        // mark, then one frame with its own mark.
        let mut gif = b"GIF89a\x01\0\x01\0\x80\0\0".to_vec();
        gif.extend([0; 6]);
        gif.extend([0x21, 0xfe, 3, 0x21, 0xf9, 4, 0]);
        let mark = gif.len() + 3;
        gif.extend([0x21, 0xf9, 4, 4, 50, 0, 0, 0]);
        gif.extend([0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x44, 1, 0]);
        assert_eq!(frame_marks(&gif), None, "cut short");
        gif.push(0x3b);
        assert_eq!(frame_marks(&gif), Some(vec![mark]));
    }
}
