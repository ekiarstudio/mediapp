//! The actions of specs 011 to 017 through the queue, with real FFmpeg and
//! media it makes itself (S005-N3).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use mediapp_engine::{JobState, Queue, Reason, SubmitOptions, Value};
use mediapp_ffmpeg::{CONVERT, CROP, JOIN, MUTE, Programs, SPEED};
use serde_json::{Value as Json, json};

/// Runs one step on a file and gives its result.
fn run(queue: &Queue, capability: &str, settings: Json, file: &Path) -> PathBuf {
    let job = submit(queue, &one_step(capability, settings, "file"), file);
    made(&ended(queue, job, bound(60_000)))
}

fn convert(queue: &Queue, format: &str, file: &Path) -> PathBuf {
    run(
        queue,
        CONVERT,
        json!({ "format": { "value": format } }),
        file,
    )
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// The first stream of a kind, as ffprobe gives it.
fn stream(programs: &Programs, path: &Path, kind: &str) -> Json {
    probed(programs, path).expect("readable")["streams"]
        .as_array()
        .unwrap()
        .iter()
        .find(|stream| stream["codec_type"] == kind)
        .unwrap_or_else(|| panic!("no {kind} in {}", path.display()))
        .clone()
}

fn size(programs: &Programs, path: &Path) -> (u64, u64) {
    let video = stream(programs, path, "video");
    (
        video["width"].as_u64().unwrap(),
        video["height"].as_u64().unwrap(),
    )
}

fn duration(programs: &Programs, path: &Path) -> f64 {
    probed(programs, path).unwrap()["format"]["duration"]
        .as_str()
        .expect("a duration")
        .parse()
        .unwrap()
}

/// Every frame decoded, as RGBA bytes of `width` by `height` pixels.
fn pixels(programs: &Programs, path: &Path) -> Vec<u8> {
    let output = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-fps_mode",
            "passthrough",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn frames(programs: &Programs, path: &Path) -> usize {
    let (width, height) = size(programs, path);
    pixels(programs, path).len() / (width * height * 4) as usize
}

fn at(pixels: &[u8], width: u64, x: u64, y: u64) -> [u8; 4] {
    let start = ((y * width + x) * 4) as usize;
    pixels[start..start + 4].try_into().unwrap()
}

fn near(one: [u8; 4], other: [u8; 4]) -> bool {
    one.iter().zip(other).all(|(a, b)| a.abs_diff(b) <= 24)
}

/// A picture of one colour, such as `red` or `red@0` (transparent).
fn plain(programs: &Programs, path: &Path, colour: &str, size: &str) -> PathBuf {
    let source = format!("color=c={colour}:s={size}:r=1:d=1,format=rgba");
    make(
        programs,
        path,
        &[
            "-f",
            "lavfi",
            "-i",
            &source,
            "-frames:v",
            "1",
            "-update",
            "1",
        ],
    )
}

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];

/// A JPG, 64 by 32, red on its left half and blue on its right, marked by
/// EXIF as turned a quarter to the right: shown 32 by 64 with red on top.
fn turned_photo(programs: &Programs, path: &Path) -> PathBuf {
    make(
        programs,
        path,
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red:s=64x32:r=1:d=1,format=rgb24,drawbox=x=32:w=32:h=32:color=blue:t=fill",
            "-frames:v",
            "1",
            "-update",
            "1",
            "-q:v",
            "2",
        ],
    );
    let jpg = fs::read(path).unwrap();
    // One EXIF entry: orientation 6.
    let mut exif =
        b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0".to_vec();
    let length = (exif.len() + 2) as u16;
    let mut marked = jpg[..2].to_vec();
    marked.extend([0xff, 0xe1]);
    marked.extend(length.to_be_bytes());
    marked.append(&mut exif);
    marked.extend(&jpg[2..]);
    fs::write(path, marked).unwrap();
    path.to_path_buf()
}

#[test]
fn s011_r1_r5_image_quality_and_size() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s011-r1");
    let programs = programs(&engine);
    let queue = queue(engine);
    let still = picture(&programs, &dir.join("still.png"), "321x241");
    let before = pixels(&programs, &still);
    for format in ["jpg", "webp"] {
        let path = convert(&queue, format, &still);
        assert_eq!(size(&programs, &path), (321, 241), "{format}");
        // Close to the source, on a test card whose sharp edges of colour are
        // the worst case: the mean difference is small.
        let after = pixels(&programs, &path);
        let total: u64 = before
            .iter()
            .zip(&after)
            .map(|(a, b)| a.abs_diff(*b) as u64)
            .sum();
        let mean = total as f64 / before.len() as f64;
        assert!(mean < 4.0, "{format}: {mean}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s011_r2_transparent_parts_become_white() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s011-r2");
    let programs = programs(&engine);
    let queue = queue(engine);
    let clear = plain(&programs, &dir.join("clear.png"), "red@0", "32x32");
    let jpg = convert(&queue, "jpg", &clear);
    assert!(near(at(&pixels(&programs, &jpg), 32, 16, 16), WHITE));
    let gif = make(
        &programs,
        &dir.join("clear.gif"),
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=red@0:s=32x32:r=5:d=1,format=rgba,split[a][b];[a]palettegen[p];[b][p]paletteuse",
        ],
    );
    for format in ["mp4", "webm"] {
        let path = convert(&queue, format, &gif);
        assert!(
            near(at(&pixels(&programs, &path), 32, 16, 16), WHITE),
            "{format}"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s011_r3_webp_keeps_transparency() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s011-r3");
    let programs = programs(&engine);
    let queue = queue(engine);
    let clear = plain(&programs, &dir.join("clear.png"), "red@0", "32x32");
    let webp = convert(&queue, "webp", &clear);
    assert_eq!(at(&pixels(&programs, &webp), 32, 16, 16)[3], 0);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s011_r4_marked_photo_written_upright() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s011-r4");
    let programs = programs(&engine);
    let queue = queue(engine);
    let photo = turned_photo(&programs, &dir.join("photo.jpg"));
    for format in ["png", "webp"] {
        let path = convert(&queue, format, &photo);
        assert_eq!(size(&programs, &path), (32, 64), "{format}");
        // Upright as stored, and not marked again: a viewer that follows a
        // mark would turn it twice.
        let shown = pixels(&programs, &path);
        assert_eq!(shown.len(), 32 * 64 * 4, "{format}");
        assert!(near(at(&shown, 32, 16, 8), RED), "{format}");
        assert!(near(at(&shown, 32, 16, 56), BLUE), "{format}");
        let bytes = fs::read(&path).unwrap();
        let mark = b"\x01\x12\0\x03\0\0\0\x01\0\x06";
        assert!(!bytes.windows(mark.len()).any(|at| at == mark), "{format}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s012_r1_r2_r3_r4_videos_play_everywhere() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s012-r1");
    let programs = programs(&engine);
    let queue = queue(engine);
    // Ten bits and 4:4:4, which phones and browsers do not play.
    let source = make(
        &programs,
        &dir.join("clip.avi"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=161x121:rate=25:duration=2",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=2",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "yuv444p10le",
            "-c:a",
            "pcm_s16le",
        ],
    );
    for (format, video, audio) in [
        ("mp4", "h264", "aac"),
        ("mov", "h264", "aac"),
        ("webm", "vp9", "opus"),
        ("mkv", "h264", "vorbis"),
    ] {
        let path = convert(&queue, format, &source);
        let picture = stream(&programs, &path, "video");
        assert_eq!(picture["codec_name"], video, "{format}");
        assert_eq!(picture["pix_fmt"], "yuv420p", "{format}");
        assert_eq!(stream(&programs, &path, "audio")["codec_name"], audio);
        assert_eq!(size(&programs, &path), (160, 120), "{format}");
        assert!((duration(&programs, &path) - 2.0).abs() < 0.15, "{format}");
        if matches!(format, "mp4" | "mov") {
            let bytes = fs::read(&path).unwrap();
            let find = |name: &[u8]| bytes.windows(4).position(|at| at == name).unwrap();
            assert!(
                find(b"moov") < find(b"mdat"),
                "{format}: the index comes first"
            );
        }
    }
    let _ = fs::remove_dir_all(dir);
}

/// An MP4 stored 160 by 90 and marked as filmed on its side.
fn sideways(programs: &Programs, dir: &Path) -> PathBuf {
    let stored = clip(programs, &dir.join("stored.mp4"), "160x90", 1);
    let path = dir.join("side.mp4");
    let output = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-display_rotation", "90", "-i"])
        .arg(&stored)
        .args(["-c", "copy"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    path
}

#[test]
fn s012_r5_rotated_video_written_upright() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s012-r5");
    let programs = programs(&engine);
    let queue = queue(engine);
    let side = sideways(&programs, &dir);
    let path = convert(&queue, "mkv", &side);
    assert_eq!(size(&programs, &path), (90, 160));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s012_r6_surround_sound_to_webm() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s012-r6");
    let programs = programs(&engine);
    let queue = queue(engine);
    let film = make(
        &programs,
        &dir.join("film.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x48:rate=10:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1,aformat=channel_layouts=5.1(side)",
            "-c:v",
            "mpeg4",
            "-c:a",
            "ac3",
        ],
    );
    for format in ["webm", "mp4", "mkv"] {
        let path = convert(&queue, format, &film);
        assert_eq!(stream(&programs, &path, "audio")["channels"], 6, "{format}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s013_r1_r2_r4_video_to_animation_limits() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s013-r1");
    let programs = programs(&engine);
    let queue = queue(engine);
    let large = clip(&programs, &dir.join("large.mp4"), "1280x720", 1);
    let gif = convert(&queue, "gif", &large);
    assert_eq!(size(&programs, &gif), (640, 360));
    assert!((14..=16).contains(&frames(&programs, &gif)));
    let webp = convert(&queue, "webp", &large);
    let reads_webp = reads_moving_webp(&programs);
    if reads_webp {
        assert_eq!(size(&programs, &webp), (800, 450));
        assert!((19..=21).contains(&frames(&programs, &webp)));
    }
    // Both repeat without end: a count of 0.
    let bytes = fs::read(&gif).unwrap();
    let at = bytes
        .windows(11)
        .position(|at| at == b"NETSCAPE2.0")
        .expect("repeats");
    assert_eq!(bytes[at + 11..at + 15], [3, 1, 0, 0]);
    let bytes = fs::read(&webp).unwrap();
    let at = bytes
        .windows(4)
        .position(|at| at == b"ANIM")
        .expect("animated");
    assert_eq!(bytes[at + 12..at + 14], [0, 0]);

    // A small, slow video is not enlarged and gets no more frames.
    let small = make(
        &programs,
        &dir.join("small.mp4"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=96x160:rate=5:duration=2",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    for format in ["gif", "webp"] {
        let path = convert(&queue, format, &small);
        if format == "webp" && !reads_webp {
            continue;
        }
        assert_eq!(size(&programs, &path), (96, 160), "{format}");
        assert_eq!(frames(&programs, &path), 10, "{format}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s013_r3_gif_colours_come_from_the_picture() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s013-r3");
    let programs = programs(&engine);
    let queue = queue(engine);
    // A colour no fixed palette of 256 holds.
    let one = make(
        &programs,
        &dir.join("one.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=0x7B4A93:s=64x64:r=5:d=1,format=gbrp",
            "-c:v",
            "ffv1",
        ],
    );
    let gif = convert(&queue, "gif", &one);
    let shown = at(&pixels(&programs, &gif), 64, 30, 30);
    for (found, wanted) in shown.iter().zip([0x7B, 0x4A, 0x93, 0xff]) {
        assert!(found.abs_diff(wanted) <= 4, "{shown:?}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s013_r5_animation_keeps_size_frames_and_transparency() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s013-r5");
    let programs = programs(&engine);
    let queue = queue(engine);
    let gif = make(
        &programs,
        &dir.join("wide.gif"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=900x100:rate=25:duration=1,format=rgba,drawbox=w=100:h=100:color=red@0:t=fill:replace=1,split[a][b];[a]palettegen[p];[b][p]paletteuse",
        ],
    );
    let webp = convert(&queue, "webp", &gif);
    if !reads_moving_webp(&programs) {
        let _ = fs::remove_dir_all(dir);
        return;
    }
    assert_eq!(size(&programs, &webp), (900, 100));
    assert_eq!(frames(&programs, &webp), frames(&programs, &gif));
    assert_eq!(at(&pixels(&programs, &webp), 900, 50, 50)[3], 0);
    // And back.
    let again = convert(&queue, "gif", &webp);
    assert_eq!(size(&programs, &again), (900, 100));
    assert_eq!(frames(&programs, &again), frames(&programs, &gif));
    assert_eq!(at(&pixels(&programs, &again), 900, 50, 50)[3], 0);
    let _ = fs::remove_dir_all(dir);
}

/// The main frequency of a file's sound, from how often it crosses zero.
fn pitch(programs: &Programs, path: &Path) -> f64 {
    let output = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "48000", "-f", "s16le", "-"])
        .output()
        .unwrap();
    let samples: Vec<i16> = output
        .stdout
        .as_chunks::<2>()
        .0
        .iter()
        .map(|two| i16::from_le_bytes([two[0], two[1]]))
        .collect();
    let middle = &samples[samples.len() / 4..samples.len() * 3 / 4];
    let crossings = middle
        .windows(2)
        .filter(|two| two[0] < 0 && two[1] >= 0)
        .count();
    crossings as f64 / (middle.len() as f64 / 48000.0)
}

#[test]
fn s014_r2_r3_r5_r6_speed_changes_picture_and_sound() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s014-r2");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = clip(&programs, &dir.join("clip.mp4"), "160x120", 4);
    for (speed, wanted, named) in [
        (2.0, 2.0, "clip_speed_2x.mp4"),
        (0.5, 8.0, "clip_speed_0.5x.mp4"),
    ] {
        let path = run(
            &queue,
            SPEED,
            json!({ "speed": { "value": speed } }),
            &source,
        );
        assert_eq!(name(&path), named);
        for kind in ["video", "audio"] {
            let found: f64 = stream(&programs, &path, kind)["duration"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap();
            assert!((found - wanted).abs() < 0.25, "{speed} {kind}: {found}");
        }
        let heard = pitch(&programs, &path);
        assert!((heard - 440.0).abs() < 15.0, "{speed}: {heard} Hz");
        let count = frames(&programs, &path) as f64;
        assert!(count / wanted <= 25.6, "{speed}: {count} frames");
    }
    // Without sound only the picture changes.
    let silent = make(
        &programs,
        &dir.join("silent.mp4"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=160x120:rate=25:duration=2",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let path = run(&queue, SPEED, json!({ "speed": { "value": 2.0 } }), &silent);
    assert!((duration(&programs, &path) - 1.0).abs() < 0.15);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s014_r4_own_format_kept_else_mp4() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s014-r4");
    let programs = programs(&engine);
    let queue = queue(engine);
    for (from, to) in [
        ("mov", "mov"),
        ("mkv", "mkv"),
        ("webm", "webm"),
        ("avi", "mp4"),
    ] {
        let source = clip(&programs, &dir.join(format!("{from}.{from}")), "64x48", 1);
        let path = run(&queue, SPEED, json!({ "speed": { "value": 2.0 } }), &source);
        assert_eq!(name(&path), format!("{from}_speed_2x.{to}"));
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s016_r5_own_format_kept_else_mp4() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s016-r5");
    let programs = programs(&engine);
    let queue = queue(engine);
    for (from, to) in [
        ("mov", "mov"),
        ("mkv", "mkv"),
        ("webm", "webm"),
        ("avi", "mp4"),
    ] {
        let source = clip(&programs, &dir.join(format!("{from}.{from}")), "64x48", 1);
        let path = run(
            &queue,
            CROP,
            json!({ "ratio": { "value": "1:1" } }),
            &source,
        );
        assert_eq!(name(&path), format!("{from}_crop.{to}"));
        assert_eq!(size(&programs, &path), (48, 48));
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s015_r2_r3_r5_mute_copies_the_picture() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s015-r2");
    let programs = programs(&engine);
    let queue = queue(engine);
    for format in ["mp4", "mov", "mkv", "webm"] {
        let source = clip(
            &programs,
            &dir.join(format!("{format}.{format}")),
            "160x120",
            1,
        );
        let path = run(&queue, MUTE, json!({}), &source);
        assert_eq!(name(&path), format!("{format}_muted.{format}"));
        assert_eq!(stream_kinds(&probed(&programs, &path).unwrap()), ["video"]);
        assert_eq!(
            pixels(&programs, &path),
            pixels(&programs, &source),
            "{format}"
        );
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s015_r4_mute_other_formats_to_mp4() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s015-r4");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = clip(&programs, &dir.join("old.avi"), "160x120", 1);
    let path = run(&queue, MUTE, json!({}), &source);
    assert_eq!(name(&path), "old_muted.mp4");
    let json = probed(&programs, &path).unwrap();
    assert_eq!(stream_kinds(&json), ["video"]);
    assert_eq!(json["streams"][0]["codec_name"], "h264");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s016_r2_r3_r6_largest_centred_area() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s016-r2");
    let programs = programs(&engine);
    let queue = queue(engine);
    // Blue, with a red square of 60 in the centre.
    let source = make(
        &programs,
        &dir.join("clip.mp4"),
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=320x180:r=25:d=1,drawbox=x=130:y=60:w=60:h=60:color=red:t=fill",
            "-f",
            "lavfi",
            "-i",
            "sine=duration=1",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    for (ratio, wanted, named) in [
        ("1:1", (180, 180), "clip_crop.mp4"),
        ("9:16", (100, 180), "clip_crop (2).mp4"),
        ("16:9", (320, 180), "clip_crop (3).mp4"),
    ] {
        let path = run(
            &queue,
            CROP,
            json!({ "ratio": { "value": ratio } }),
            &source,
        );
        assert_eq!(name(&path), named);
        assert_eq!(size(&programs, &path), wanted, "{ratio}");
        assert!((duration(&programs, &path) - 1.0).abs() < 0.15);
        assert_eq!(stream(&programs, &path, "audio")["codec_name"], "aac");
        let shown = pixels(&programs, &path);
        let (width, height) = wanted;
        assert!(
            near(at(&shown, width, width / 2, height / 2), RED),
            "{ratio}"
        );
        let edge = at(&shown, width, width / 2 - 34, height / 2);
        assert!(near(edge, BLUE), "{ratio}: {edge:?}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s016_r4_crops_the_picture_as_shown() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s016-r4");
    let programs = programs(&engine);
    let queue = queue(engine);
    // Shown 90 by 160: a 16:9 area of it is 90 wide.
    let side = sideways(&programs, &dir);
    let path = run(&queue, CROP, json!({ "ratio": { "value": "16:9" } }), &side);
    assert_eq!(size(&programs, &path), (90, 50));
    let _ = fs::remove_dir_all(dir);
}

fn join(queue: &Queue, files: &[PathBuf], format: &str, named: &str) -> mediapp_engine::JobRecord {
    let workflow = json!({
        "format": "mediapp-workflow", "version": 1, "readableBy": "0.1.0", "name": "Join",
        "inputs": [{ "id": "media", "name": "media", "kind": "video", "files": "several" }],
        "steps": [{
            "id": "s", "capability": JOIN,
            "inputs": { "files": { "input": "media" } },
            "settings": { "format": { "value": format }, "name": { "value": named } },
        }],
        "results": [{ "id": "out", "from": { "step": "s", "result": "file" } }],
    });
    let submitted = queue
        .submit_with(
            &workflow.to_string(),
            [("media".to_owned(), Value::Files(files.to_vec()))].into(),
            SubmitOptions::default(),
        )
        .unwrap();
    assert_eq!(submitted.jobs.len(), 1);
    ended(queue, submitted.jobs[0], bound(60_000))
}

#[test]
fn s017_r5_r6_r7_images_joined_into_one() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s017-r5");
    let programs = programs(&engine);
    let queue = queue(engine);
    let images = [
        plain(&programs, &dir.join("a.png"), "red", "200x100"),
        // A square picture inside a wide one leaves both sides empty.
        plain(&programs, &dir.join("b.jpg"), "blue", "100x100"),
        plain(&programs, &dir.join("c.webp"), "red", "400x200"),
    ];
    for format in ["gif", "webp", "mp4"] {
        let path = made(&join(&queue, &images, format, "my: show"));
        assert_eq!(path, dir.join(format!("my_ show.{format}")));
        if format == "webp" && !reads_moving_webp(&programs) {
            continue;
        }
        assert_eq!(size(&programs, &path), (200, 100), "{format}");
        let shown = pixels(&programs, &path);
        let frame = 200 * 100 * 4;
        let count = shown.len() / frame;
        if format == "mp4" {
            assert!((duration(&programs, &path) - 1.5).abs() < 0.1);
        } else {
            assert_eq!(count, 3, "{format}");
        }
        let second = &shown[frame * (count / 2)..];
        assert!(near(at(second, 200, 100, 50), BLUE), "{format}");
        let side = at(second, 200, 10, 50);
        if format == "mp4" {
            assert!(near(side, WHITE), "{side:?}");
        } else {
            assert_eq!(side[3], 0, "{format}: {side:?}");
        }
    }
    // Half a second each: the delay in a GIF is in hundredths.
    let gif = fs::read(dir.join("my_ show.gif")).unwrap();
    let delays: Vec<u8> = gif
        .windows(5)
        .filter(|at| at[..3] == [0x21, 0xf9, 4])
        .map(|at| at[4])
        .collect();
    assert_eq!(delays, [50, 50, 50]);
    let mut left = names(&dir);
    left.sort();
    assert_eq!(
        left,
        [
            "a.png",
            "b.jpg",
            "c.webp",
            "my_ show.gif",
            "my_ show.mp4",
            "my_ show.webp"
        ]
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s017_r6_large_and_turned_first_image() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s017-r6");
    let programs = programs(&engine);
    let queue = queue(engine);
    let large = plain(&programs, &dir.join("large.png"), "red", "3000x1500");
    let other = plain(&programs, &dir.join("other.png"), "blue", "30x15");
    let both = [large, other];
    let gif = made(&join(&queue, &both, "gif", "out"));
    assert_eq!(size(&programs, &gif), (800, 400));
    let mp4 = made(&join(&queue, &both, "mp4", "out.MP4"));
    assert_eq!(size(&programs, &mp4), (1920, 960));
    assert_eq!(name(&mp4), "out.mp4");
    let turned = turned_photo(&programs, &dir.join("photo.jpg"));
    let gif = made(&join(&queue, &[turned, both[1].clone()], "gif", "turned"));
    assert_eq!(size(&programs, &gif), (32, 64));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s017_r8_unreadable_image_fails_the_run() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s017-r8");
    let programs = programs(&engine);
    let queue = queue(engine);
    let good = plain(&programs, &dir.join("a.png"), "red", "20x20");
    let bad = dir.join("b.png");
    fs::write(&bad, "not a picture").unwrap();
    let record = join(&queue, &[good.clone(), bad.clone()], "gif", "out");
    assert_eq!(record.state, JobState::Failed);
    let failure = record.failure.expect("a failure");
    assert_eq!(failure.reason, Reason::CannotRead);
    assert_eq!(failure.file.as_deref(), Some(bad.as_path()));
    holds_only(&dir, &["a.png", "b.png"], bound(2000));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s017_r9_join_shows_progress_and_cancels() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s017-r9");
    let programs = programs(&engine);
    let queue = queue(engine);
    let one = plain(&programs, &dir.join("a.png"), "red", "64x64");
    let watch = queue.watch();
    let many = vec![one; 60];
    let workflow = json!({
        "format": "mediapp-workflow", "version": 1, "readableBy": "0.1.0", "name": "Join",
        "inputs": [{ "id": "media", "name": "media", "kind": "video", "files": "several" }],
        "steps": [{ "id": "s", "capability": JOIN,
            "inputs": { "files": { "input": "media" } }, "settings": { "format": { "value": "gif" } } }],
        "results": [{ "id": "out", "from": { "step": "s", "result": "file" } }],
    });
    let job = queue
        .submit_with(
            &workflow.to_string(),
            [("media".to_owned(), Value::Files(many))].into(),
            SubmitOptions::default(),
        )
        .unwrap()
        .jobs[0];
    let moving = watch.iter().any(|event| {
        matches!(event, mediapp_engine::Event::Progress(report)
            if report.job == job && report.steps.iter().any(|step|
                matches!(step.progress, mediapp_engine::Progress::Percent(p) if p > 0.0)))
    });
    assert!(moving);
    assert!(queue.cancel(job));
    assert_eq!(ended(&queue, job, bound(2000)).state, JobState::Cancelled);
    holds_only(&dir, &["a.png"], bound(2000));
    let _ = fs::remove_dir_all(dir);
}
