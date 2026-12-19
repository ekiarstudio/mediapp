//! Serves a tool's sample to the page, to play or show it (S018-R8).
//!
//! The page asks `sample` for a file by the id the core gave it, never by a
//! path, and only a usable file waiting in some place is served. A player
//! asks for parts; each answer holds at most [`MOST`] bytes, so a long video
//! is never read whole.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use tauri::http::{Response, StatusCode, header};

/// The scheme's name. On Windows the page sees `http://sample.localhost`.
pub const SCHEME: &str = "sample";

/// The most bytes of one part.
const MOST: u64 = 1024 * 1024;

/// The largest file sent whole, which only a picture asks for.
const LARGEST: u64 = 256 * 1024 * 1024;

/// The file id an address asks for: `/12`.
pub fn id_of(path: &str) -> Option<u64> {
    path.strip_prefix('/')?.parse().ok()
}

/// The type a file is sent as. One not listed is left for the page to find
/// out, and if it cannot play it, it shows stills (S018-R10).
fn kind_of(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "png" | "apng" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "bmp" => "image/bmp",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" | "opus" => "audio/ogg",
        _ => "application/octet-stream",
    }
}

/// The first and last byte asked for of a file of this size; none when the
/// text is not one range inside it.
fn range_of(text: &str, size: u64) -> Option<(u64, u64)> {
    let (from, to) = text.trim().strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (from, to) = if from.is_empty() {
        // The last bytes of the file.
        (size.saturating_sub(to.parse().ok()?), last)
    } else {
        let from = from.parse().ok()?;
        let to = if to.is_empty() {
            last
        } else {
            to.parse::<u64>().ok()?.min(last)
        };
        (from, to)
    };
    (from <= to).then(|| (from, to.min(from + MOST - 1)))
}

fn empty(status: StatusCode) -> Response<Vec<u8>> {
    let mut response = Response::new(Vec::new());
    *response.status_mut() = status;
    response
}

/// The answer for a file and the `Range` asked for, if any.
pub fn answer(path: Option<&Path>, range: Option<&str>) -> Response<Vec<u8>> {
    let Some(path) = path else {
        return empty(StatusCode::NOT_FOUND);
    };
    let Ok((mut file, size)) =
        File::open(path).and_then(|file| file.metadata().map(|about| (file, about.len())))
    else {
        return empty(StatusCode::NOT_FOUND);
    };
    let (status, from, length) = match range {
        None if size > LARGEST => return empty(StatusCode::PAYLOAD_TOO_LARGE),
        None => (StatusCode::OK, 0, size),
        Some(range) => match range_of(range, size) {
            Some((from, to)) => (StatusCode::PARTIAL_CONTENT, from, to - from + 1),
            None => {
                let mut response = empty(StatusCode::RANGE_NOT_SATISFIABLE);
                if let Ok(all) = format!("bytes */{size}").parse() {
                    response.headers_mut().insert(header::CONTENT_RANGE, all);
                }
                return response;
            }
        },
    };
    let mut bytes = vec![0; length as usize];
    if file
        .seek(SeekFrom::Start(from))
        .and_then(|_| file.read_exact(&mut bytes))
        .is_err()
    {
        return empty(StatusCode::NOT_FOUND);
    }
    let mut response = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, kind_of(path))
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_LENGTH, length);
    if status == StatusCode::PARTIAL_CONTENT {
        let to = from + length - 1;
        response = response.header(header::CONTENT_RANGE, format!("bytes {from}-{to}/{size}"));
    }
    response
        .body(bytes)
        .unwrap_or_else(|_| empty(StatusCode::INTERNAL_SERVER_ERROR))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quick_drop::test_support::temp_dir;

    #[test]
    fn s018_r8_sample_served_by_id_with_ranges() {
        assert_eq!(id_of("/12"), Some(12));
        for wrong in ["", "/", "/../x", "/12/a", "/C:/x.mp4", "/-1"] {
            assert_eq!(id_of(wrong), None, "{wrong}");
        }
        let dir = temp_dir("s018-r8");
        let path = dir.join("clip.MP4");
        let all: Vec<u8> = (0..3_000_000u32).map(|at| at as u8).collect();
        std::fs::write(&path, &all).unwrap();

        let whole = answer(Some(&path), None);
        assert_eq!(whole.status(), 200);
        assert_eq!(whole.headers()["content-type"], "video/mp4");
        assert_eq!(whole.body(), &all);

        for (asked, from, to) in [
            ("bytes=0-", 0, MOST - 1),
            ("bytes=5-9", 5, 9),
            ("bytes=2999990-", 2_999_990, 2_999_999),
            ("bytes=2999990-9999999", 2_999_990, 2_999_999),
            ("bytes=-10", 2_999_990, 2_999_999),
        ] {
            let part = answer(Some(&path), Some(asked));
            assert_eq!(part.status(), 206, "{asked}");
            assert_eq!(
                part.headers()["content-range"],
                format!("bytes {from}-{to}/3000000").as_str()
            );
            assert_eq!(part.body(), &all[from as usize..=to as usize], "{asked}");
        }
        for wrong in ["bytes=3000000-", "bytes=9-5", "pages=1-2", "bytes=a-b"] {
            assert_eq!(answer(Some(&path), Some(wrong)).status(), 416, "{wrong}");
        }
        assert_eq!(answer(None, None).status(), 404);
        assert_eq!(answer(Some(&dir.join("gone")), None).status(), 404);
        let _ = std::fs::remove_dir_all(dir);
    }
}
