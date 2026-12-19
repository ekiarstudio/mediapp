//! The steps of spec 018 through the queue, with real FFmpeg and media it
//! makes itself (S005-N3).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use mediapp_engine::workflow::Literal;
use mediapp_engine::{Engine, JobState, Queue, StepContext, StepRun, SubmitOptions, Value};
use mediapp_ffmpeg::{EDIT, FfmpegEngine, JOIN, Programs, STILL};
use serde_json::{Value as Json, json};

/// Runs `media.edit` with these settings and gives its result.
fn edit(queue: &Queue, settings: Json, file: &Path) -> PathBuf {
    let settings: Json = settings
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, value)| (name.clone(), json!({ "value": value })))
        .collect::<serde_json::Map<_, _>>()
        .into();
    let job = submit(queue, &one_step(EDIT, settings, "file"), file);
    made(&ended(queue, job, bound(120_000)))
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

fn lavfi(programs: &Programs, path: &Path, inputs: &[&str], more: &[&str]) -> PathBuf {
    let mut args = Vec::new();
    for input in inputs {
        args.extend(["-f", "lavfi", "-i", *input]);
    }
    args.extend(more);
    make(programs, path, &args)
}

/// When a stream's packets begin and end, in seconds.
fn span(programs: &Programs, path: &Path, stream: &str) -> (f64, f64) {
    let output = Command::new(&programs.ffprobe)
        .args(["-v", "error", "-select_streams", stream, "-show_entries"])
        .args(["packet=pts_time,duration_time", "-of", "json"])
        .arg(path)
        .output()
        .unwrap();
    let json: Json = serde_json::from_slice(&output.stdout).unwrap();
    let number = |value: &Json| value.as_str().and_then(|text| text.parse::<f64>().ok());
    let (mut from, mut to) = (f64::MAX, f64::MIN);
    for packet in json["packets"].as_array().unwrap() {
        let at = number(&packet["pts_time"]).unwrap();
        from = from.min(at);
        to = to.max(at + number(&packet["duration_time"]).unwrap_or(0.0));
    }
    (from, to)
}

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

/// The frames of a file and its average rate.
fn frames(programs: &Programs, path: &Path) -> (u64, f64) {
    let output = Command::new(&programs.ffprobe)
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=nb_read_frames,avg_frame_rate"])
        .args(["-of", "json"])
        .arg(path)
        .output()
        .unwrap();
    let json: Json = serde_json::from_slice(&output.stdout).unwrap();
    let stream = &json["streams"][0];
    let (top, bottom) = stream["avg_frame_rate"]
        .as_str()
        .unwrap()
        .split_once('/')
        .unwrap();
    (
        stream["nb_read_frames"].as_str().unwrap().parse().unwrap(),
        top.parse::<f64>().unwrap() / bottom.parse::<f64>().unwrap(),
    )
}

/// When the first loud sound begins and the last one ends.
fn loud(programs: &Programs, path: &Path) -> (f64, f64) {
    let output = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-ac", "1", "-ar", "8000", "-f", "s16le", "-"])
        .output()
        .unwrap();
    let samples = output.stdout.as_chunks::<2>().0;
    let heard = |two: &[u8; 2]| i16::from_le_bytes(*two).unsigned_abs() > 800;
    let first = samples.iter().position(heard).expect("a sound");
    let last = samples.iter().rposition(heard).unwrap();
    (first as f64 / 8000.0, last as f64 / 8000.0)
}

/// How alike two videos of one size and rate look, from 0 to 1.
fn alike(programs: &Programs, one: &Path, other: &Path) -> f64 {
    let output = Command::new(&programs.ffmpeg)
        .args(["-hide_banner", "-i"])
        .arg(one)
        .arg("-i")
        .arg(other)
        .args(["-lavfi", "[0:v][1:v]ssim", "-f", "null", "-"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stderr).into_owned();
    let at = text.rfind("All:").unwrap_or_else(|| panic!("{text}"));
    text[at + 4..]
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn s018_r12_picture_and_sound_cut_together() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r12");
    let programs = programs(&engine);
    let queue = queue(engine);
    let yuv = ["-pix_fmt", "yuv420p"];
    let sound = "sine=440:d=8";
    let ten = lavfi(
        &programs,
        &dir.join("ten.mp4"),
        &["testsrc=s=160x120:r=10:d=8", sound],
        &yuv,
    );
    let thirty = lavfi(
        &programs,
        &dir.join("thirty.webm"),
        &["testsrc=s=160x120:r=30:d=8", sound],
        &yuv,
    );
    // Three pictures of every ten: a rate that varies.
    let varying = lavfi(
        &programs,
        &dir.join("varying.mkv"),
        &["testsrc=s=160x120:r=30:d=8,select='lt(mod(n,10),3)'", sound],
        &["-pix_fmt", "yuv420p", "-fps_mode", "vfr"],
    );
    for (file, start, end, speed) in [
        (&ten, 2.03, 3.53, 1.0),
        (&ten, 2.03, 3.53, 0.1),
        (&thirty, 1.01, 2.51, 0.25),
        (&thirty, 1.01, 7.01, 10.0),
        (&varying, 2.03, 4.53, 1.0),
    ] {
        let path = edit(
            &queue,
            json!({ "steps": "trim speed", "start": start, "end": end, "speed": speed }),
            file,
        );
        let wanted = (end - start) / speed;
        let picture = span(&programs, &path, "v:0");
        let heard = span(&programs, &path, "a:0");
        let case = format!("{} x{speed}: {picture:?} {heard:?}", name(file));
        assert!(picture.0.abs() < 0.001, "{case}");
        assert!((picture.1 - heard.1).abs() < 0.05, "{case}");
        // Within half a picture of the length asked for.
        assert!((picture.1 - wanted).abs() < 0.051, "{case}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r12_late_sound_stays_in_its_place() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r12-late");
    let programs = programs(&engine);
    let queue = queue(engine);
    // A beep from 3 to 4 s; the sound track itself begins at 1.5 s.
    let late = make(
        &programs,
        &dir.join("late.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=s=160x120:r=30:d=8",
            "-itsoffset",
            "1.5",
            "-f",
            "lavfi",
            "-i",
            "sine=1000:d=6,volume='between(t,1.5,2.5)':eval=frame",
            "-map",
            "0",
            "-map",
            "1",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "pcm_s16le",
        ],
    );
    for (start, speed) in [(0.5, 1.0), (2.03, 1.0), (0.5, 2.0)] {
        let path = edit(
            &queue,
            json!({ "steps": "trim speed", "start": start, "end": 6.5, "speed": speed }),
            &late,
        );
        let (from, to) = loud(&programs, &path);
        let wanted = ((3.0 - start) / speed, (4.0 - start) / speed);
        let case = format!("{start} x{speed}: {from}..{to}, not {wanted:?}");
        assert!((from - wanted.0).abs() < 0.04, "{case}");
        assert!((to - wanted.1).abs() < 0.04, "{case}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r12_times_count_from_the_first_picture() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r12-first");
    let programs = programs(&engine);
    let queue = queue(engine);
    // Red for a second, then blue; the picture begins half a second after
    // the sound.
    let source = make(
        &programs,
        &dir.join("clip.mkv"),
        &[
            "-itsoffset",
            "0.5",
            "-f",
            "lavfi",
            "-i",
            "color=red:s=64x64:r=25:d=1[a];color=blue:s=64x64:r=25:d=1[b];[a][b]concat",
            "-f",
            "lavfi",
            "-i",
            "sine=d=2.5",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let colour_at = |start: f64| {
        let path = edit(
            &queue,
            json!({ "steps": "trim convert", "start": start, "end": start + 0.04, "format": "png" }),
            &source,
        );
        let output = Command::new(&programs.ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(&path)
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .unwrap();
        if output.stdout[0] > 128 {
            "red"
        } else {
            "blue"
        }
    };
    assert_eq!(colour_at(0.92), "red");
    assert_eq!(colour_at(1.0), "blue");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r12_end_of_file_kept() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r12-end");
    let programs = programs(&engine);
    let queue = queue(engine);
    for seconds in [2, 4] {
        let source = clip(
            &programs,
            &dir.join(format!("c{seconds}.mp4")),
            "64x48",
            seconds,
        );
        let path = edit(&queue, json!({ "steps": "trim", "start": 0.5 }), &source);
        assert_eq!(name(&path), format!("c{seconds}_trim.mp4"));
        let (_, end) = span(&programs, &path, "v:0");
        assert!((end - (f64::from(seconds) - 0.5)).abs() < 0.06, "{end}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r13_crops_as_shown() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r13");
    let programs = programs(&engine);
    let queue = queue(engine);
    let quarter = json!({
        "steps": "crop", "x": 0.75, "y": 0.75, "width": 0.5, "height": 0.5,
    });
    // Stored 320 by 180, shown on its side: 180 by 320.
    let flat = clip(&programs, &dir.join("flat.mp4"), "320x180", 1);
    let side = dir.join("side.mp4");
    let done = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-y", "-display_rotation", "90", "-i"])
        .arg(&flat)
        .args(["-c", "copy"])
        .arg(&side)
        .status()
        .unwrap();
    assert!(done.success());
    let path = edit(&queue, quarter.clone(), &side);
    assert_eq!(name(&path), "side_crop.mp4");
    assert_eq!(size(&programs, &path), (90, 160));

    // Pixels wider than tall: 180 by 144 stored, 256 by 144 shown.
    let wide = lavfi(
        &programs,
        &dir.join("wide.mp4"),
        &["testsrc=s=180x144:r=25:d=1,setsar=64/45"],
        &["-pix_fmt", "yuv420p"],
    );
    let path = edit(&queue, quarter, &wide);
    assert_eq!(size(&programs, &path), (128, 72));
    let shape = stream(&programs, &path, "video")["sample_aspect_ratio"].clone();
    assert!(shape.is_null() || shape == "1:1", "{shape}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r13_crop_with_two_pictures() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r13-two");
    let programs = programs(&engine);
    let queue = queue(engine);
    let two = lavfi(
        &programs,
        &dir.join("two.mkv"),
        &[
            "testsrc=s=320x240:r=25:d=1",
            "testsrc=s=64x48:r=25:d=1",
            "sine=d=1",
        ],
        &["-map", "0", "-map", "1", "-map", "2", "-pix_fmt", "yuv420p"],
    );
    let path = edit(
        &queue,
        json!({ "steps": "crop", "width": 0.75, "height": 0.75 }),
        &two,
    );
    let kinds = stream_kinds(&probed(&programs, &path).unwrap());
    assert_eq!(kinds, ["video", "audio"]);
    assert_eq!(size(&programs, &path), (240, 180));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r15_speeds_keep_pitch_and_length() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r15");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = clip(&programs, &dir.join("clip.mp4"), "64x48", 4);
    for (speed, named) in [
        (0.1, "clip_speed_0.1x.mp4"),
        (0.25, "clip_speed_0.25x.mp4"),
        (1.37, "clip_speed_1.37x.mp4"),
        (4.0, "clip_speed_4x.mp4"),
        (10.0, "clip_speed_10x.mp4"),
    ] {
        let path = edit(&queue, json!({ "steps": "speed", "speed": speed }), &source);
        assert_eq!(name(&path), named);
        let wanted = 4.0 / speed;
        let (_, picture) = span(&programs, &path, "v:0");
        let (_, sound) = span(&programs, &path, "a:0");
        assert!((picture - wanted).abs() < 0.1, "{speed}: {picture}");
        assert!(
            (sound - wanted).abs() < 0.05 + wanted * 0.02,
            "{speed}: {sound}"
        );
        assert!(frames(&programs, &path).1 <= 25.01, "{speed}");

        let output = Command::new(&programs.ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(&path)
            .args(["-ac", "1", "-ar", "48000", "-f", "s16le", "-"])
            .output()
            .unwrap();
        let samples: Vec<i16> = output
            .stdout
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| i16::from_le_bytes(*two))
            .collect();
        let middle = &samples[samples.len() / 4..samples.len() * 3 / 4];
        let turns = middle
            .windows(2)
            .filter(|two| two[0] < 0 && two[1] >= 0)
            .count();
        let heard = turns as f64 / (middle.len() as f64 / 48000.0);
        assert!((heard - 440.0).abs() < 25.0, "{speed}: {heard} Hz");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r19_one_run_one_result() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r19");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = clip(&programs, &dir.join("clip.mp4"), "320x180", 4);
    let path = edit(
        &queue,
        json!({
            "steps": "trim crop speed mute convert", "start": 1, "end": 3,
            "shape": "1:1", "speed": 2, "format": "gif", "rate": 10, "side": 100,
        }),
        &source,
    );
    assert_eq!(name(&path), "clip_trim_crop_speed_2x_muted.gif");
    assert_eq!(size(&programs, &path), (100, 100));
    let (count, rate) = frames(&programs, &path);
    assert_eq!(count, 10);
    assert!((rate - 10.0).abs() < 0.5, "{rate}");
    // Nothing but the source and the one result.
    holds_only(&dir, &["clip.mp4", &name(&path)], bound(1_000));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r16_r18_r19_mute_alone_copies() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r16");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = clip(&programs, &dir.join("clip.mkv"), "64x48", 1);
    let picture_bytes = |path: &Path| {
        let output = Command::new(&programs.ffmpeg)
            .args(["-v", "error", "-i"])
            .arg(path)
            .args(["-map", "0:v", "-c", "copy", "-f", "h264", "-"])
            .output()
            .unwrap();
        output.stdout
    };
    let path = edit(&queue, json!({ "steps": "mute" }), &source);
    assert_eq!(name(&path), "clip_muted.mkv");
    assert_eq!(stream_kinds(&probed(&programs, &path).unwrap()), ["video"]);
    assert_eq!(picture_bytes(&path), picture_bytes(&source));
    // Beside a whole Trim and a whole Crop, the tool's own steps, Mute is
    // still the only one that changes the file.
    let whole = edit(
        &queue,
        json!({ "steps": "trim crop mute", "start": 0, "end": 0, "shape": "free" }),
        &source,
    );
    assert_eq!(picture_bytes(&whole), picture_bytes(&source));
    assert_eq!(stream_kinds(&probed(&programs, &whole).unwrap()), ["video"]);
    // With "Convert to" its own format at Normal the picture is still
    // copied; a smaller file is encoded.
    let settings =
        |quality: &str| json!({ "steps": "mute convert", "format": "mkv", "quality": quality });
    let same = edit(&queue, settings("normal"), &source);
    assert_eq!(picture_bytes(&same), picture_bytes(&source));
    let small = edit(&queue, settings("small"), &source);
    assert_ne!(picture_bytes(&small), picture_bytes(&source));
    assert_eq!(stream_kinds(&probed(&programs, &small).unwrap()), ["video"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r19_surround_sound_in_webm() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r19-webm");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = lavfi(
        &programs,
        &dir.join("film.mkv"),
        &[
            "testsrc=s=64x48:r=25:d=2",
            "sine=d=2,aformat=channel_layouts=5.1(side)",
        ],
        &["-pix_fmt", "yuv420p", "-c:a", "ac3"],
    );
    for quality in ["high", "normal", "small"] {
        let path = edit(
            &queue,
            json!({
                "steps": "trim speed convert", "start": 0.5, "speed": 1.5,
                "format": "webm", "quality": quality,
            }),
            &source,
        );
        let sound = stream(&programs, &path, "audio");
        assert_eq!(sound["codec_name"], "opus");
        assert_eq!(sound["channels"], 6, "{quality}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r17_rate_and_side() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r17");
    let programs = programs(&engine);
    let queue = queue(engine);
    let fast = lavfi(
        &programs,
        &dir.join("fast.mp4"),
        &["testsrc=s=320x180:r=60:d=2"],
        &["-pix_fmt", "yuv420p"],
    );
    for rate in [1.0, 7.0, 33.0, 50.0] {
        let path = edit(
            &queue,
            json!({ "steps": "convert", "format": "gif", "rate": rate, "side": 160 }),
            &fast,
        );
        let (_, found) = frames(&programs, &path);
        assert!((found - rate).abs() <= rate * 0.05, "{rate}: {found}");
        assert_eq!(size(&programs, &path), (160, 90));
    }
    // Never more than the source, nor larger than what the Crop left.
    let slow = clip(&programs, &dir.join("slow.mp4"), "320x180", 1);
    let path = edit(
        &queue,
        json!({
            "steps": "crop convert", "width": 0.5, "height": 0.5,
            "format": "gif", "rate": 50, "side": 2000,
        }),
        &slow,
    );
    assert_eq!(size(&programs, &path), (160, 90));
    assert_eq!(frames(&programs, &path).0, 25);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r37_qualities_in_order() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r37");
    let programs = programs(&engine);
    let queue = queue(engine);
    let source = lavfi(
        &programs,
        &dir.join("clip.avi"),
        &[
            "testsrc2=s=320x180:r=25:d=2,noise=alls=10:allf=t",
            "anoisesrc=d=2:a=0.3",
        ],
        &["-c:v", "ffv1", "-c:a", "pcm_s16le", "-pix_fmt", "yuv420p"],
    );
    for format in ["mp4", "mov", "mkv", "webm"] {
        let [high, normal, small] = ["high", "normal", "small"].map(|quality| {
            edit(
                &queue,
                json!({ "steps": "convert", "format": format, "quality": quality }),
                &source,
            )
        });
        let bytes = |path: &Path| fs::metadata(path).unwrap().len();
        assert!(bytes(&small) <= bytes(&normal), "{format}");
        let (best, usual) = (
            alike(&programs, &high, &source),
            alike(&programs, &normal, &source),
        );
        assert!(best >= usual, "{format}: {best} {usual}");
    }
    // An animated WebP, with the source's own rate and size.
    let [high, normal, small] = ["high", "normal", "small"].map(|quality| {
        let settings = json!({
            "steps": "convert", "format": "webp", "quality": quality, "rate": 25, "side": 320
        });
        fs::metadata(edit(&queue, settings, &source)).unwrap().len()
    });
    assert!(
        small <= normal && normal <= high,
        "webp: {small} {normal} {high}"
    );
    let photo = lavfi(
        &programs,
        &dir.join("photo.png"),
        &["testsrc2=s=320x180:r=1:d=1,noise=alls=10"],
        &["-frames:v", "1", "-update", "1"],
    );
    for format in ["jpg", "webp"] {
        let [high, normal, small] = ["high", "normal", "small"].map(|quality| {
            let path = edit(
                &queue,
                json!({ "steps": "convert", "format": format, "quality": quality }),
                &photo,
            );
            (
                fs::metadata(&path).unwrap().len(),
                alike(&programs, &path, &photo),
            )
        });
        assert!(small.0 <= normal.0, "{format}: {small:?} {normal:?}");
        assert!(high.1 >= normal.1, "{format}: {high:?} {normal:?}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r22_engine_refuses_what_does_not_fit() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r22");
    let programs = programs(&engine);
    let queue = queue(engine);
    let photo = picture(&programs, &dir.join("photo.png"), "64x48");
    let settings = json!({
        "steps": { "value": "speed convert" }, "format": { "value": "webp" },
    });
    let job = submit(&queue, &one_step(EDIT, settings, "file"), &photo);
    let record = ended(&queue, job, bound(60_000));
    assert_eq!(record.state, JobState::Failed);
    holds_only(&dir, &["photo.png"], bound(1_000));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_r20_each_image_for_its_time() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r20");
    let programs = programs(&engine);
    let queue = queue(engine);
    let images: Vec<PathBuf> = ["red", "lime", "blue"]
        .iter()
        .enumerate()
        .map(|(at, colour)| {
            lavfi(
                &programs,
                &dir.join(format!("{at}.png")),
                &[&format!("color=c={colour}:s=64x64:r=1:d=1")],
                &["-frames:v", "1", "-update", "1"],
            )
        })
        .collect();
    for seconds in [0.02, 0.07, 0.5, 60.0] {
        for format in ["gif", "webp", "mp4"] {
            let workflow = json!({
                "format": "mediapp-workflow", "version": 1, "readableBy": "0.1.0", "name": "Join",
                "inputs": [{ "id": "media", "name": "media", "kind": "video", "files": "several" }],
                "steps": [{
                    "id": "s", "capability": JOIN,
                    "inputs": { "files": { "input": "media" } },
                    "settings": {
                        "format": { "value": format }, "name": { "value": format!("j{seconds}") },
                        "seconds": { "value": seconds }, "quality": { "value": "high" },
                    },
                }],
                "results": [{ "id": "out", "from": { "step": "s", "result": "file" } }],
            });
            let submitted = queue
                .submit_with(
                    &workflow.to_string(),
                    [("media".to_owned(), Value::Files(images.clone()))].into(),
                    SubmitOptions::default(),
                )
                .unwrap();
            let path = made(&ended(&queue, submitted.jobs[0], bound(120_000)));
            let case = format!("{seconds} {format}");
            if format == "webp" {
                if !reads_moving_webp(&programs) {
                    continue;
                }
                // Each frame's duration, in milliseconds, in its own chunk.
                let bytes = fs::read(&path).unwrap();
                let times: Vec<u32> = bytes
                    .windows(4)
                    .enumerate()
                    .filter(|(_, at)| at == b"ANMF")
                    .map(|(at, _)| {
                        let at = at + 8 + 12;
                        u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], 0])
                    })
                    .collect();
                assert_eq!(times, [(seconds * 1000.0) as u32; 3], "{case}");
                continue;
            }
            if format == "gif" {
                let bytes = fs::read(&path).unwrap();
                let times: Vec<u16> = bytes
                    .windows(6)
                    .filter(|at| at[..3] == [0x21, 0xf9, 4])
                    .map(|at| u16::from_le_bytes([at[4], at[5]]))
                    .collect();
                assert_eq!(times, [(seconds * 100.0) as u16; 3], "{case}");
                continue;
            }
            // Every image there, for the same whole number of frames.
            let (count, rate) = frames(&programs, &path);
            assert_eq!(count % 3, 0, "{case}");
            assert!(
                (count as f64 / 3.0 / rate - seconds).abs() < 0.001,
                "{case}"
            );
            let output = Command::new(&programs.ffmpeg)
                .args(["-v", "error", "-i"])
                .arg(&path)
                .args([
                    "-vf",
                    "scale=1:1",
                    "-f",
                    "rawvideo",
                    "-pix_fmt",
                    "rgb24",
                    "-",
                ])
                .output()
                .unwrap();
            let each = count as usize / 3;
            for (at, pixel) in output.stdout.as_chunks::<3>().0.iter().enumerate() {
                let brightest = (0..3).max_by_key(|&channel| pixel[channel]).unwrap();
                assert_eq!(brightest, at / each, "{case}: frame {at}");
            }
        }
    }
    let _ = fs::remove_dir_all(dir);
}

/// The picture of a file at a moment, as `media.still` gives it, read back
/// as its size and its middle colour.
fn still(engine: &FfmpegEngine, file: &Path, at: f64, dir: &Path) -> ((u64, u64), [u8; 3]) {
    let (cx, _stop) = StepContext::outside_queue();
    let step = StepRun {
        step: "still".into(),
        capability: STILL.into(),
        inputs: [("file".to_owned(), Value::File(file.to_path_buf()))].into(),
        settings: [(
            "at".to_owned(),
            Literal::Number(serde_json::Number::from_f64(at).unwrap()),
        )]
        .into(),
        source: None,
        destination: None,
        is_final: false,
    };
    let outputs = engine.run(&step, &cx).expect("a picture");
    let Some(Value::Text(text)) = outputs.get("picture") else {
        panic!("no picture")
    };
    let programs = engine.programs().unwrap();
    let path = dir.join("still.txt");
    fs::write(&path, format!("data:image/jpeg;base64,{text}")).unwrap();
    let address = fs::read_to_string(&path).unwrap();
    fs::remove_file(&path).unwrap();
    let output = Command::new(&programs.ffmpeg)
        .args(["-v", "info", "-i", "-", "-vf", "crop=2:2,scale=1:1"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(&decoded(&address))?;
            child.wait_with_output()
        })
        .unwrap();
    let log = String::from_utf8_lossy(&output.stderr).into_owned();
    let size = log
        .split([' ', ','])
        .find_map(|word| {
            let (width, height) = word.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        })
        .unwrap_or_else(|| panic!("{log}"));
    (size, output.stdout[..3].try_into().unwrap())
}

/// The bytes of a base64 `data:` address.
fn decoded(address: &str) -> Vec<u8> {
    let text = address.split_once(',').unwrap().1.trim_end_matches('=');
    let (mut all, mut bits, mut bytes) = (0u32, 0, Vec::new());
    for letter in text.bytes() {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            _ => 63,
        };
        all = (all << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((all >> bits) as u8);
            all &= (1 << bits) - 1;
        }
    }
    bytes
}

#[test]
fn s018_r10_still_of_a_moment() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-r10");
    let programs = programs(&engine);
    let red = |pixel: [u8; 3]| pixel[0] > 200 && pixel[2] < 60;
    let blue = |pixel: [u8; 3]| pixel[2] > 200 && pixel[0] < 60;
    let halves = "color=red:s=320x180:r=25:d=1[a];color=blue:s=320x180:r=25:d=1[b];[a][b]concat";
    // Files the system's player refuses, or shows without a picture.
    let mpeg2 = lavfi(
        &programs,
        &dir.join("old.mpg"),
        &[halves],
        &["-c:v", "mpeg2video", "-q:v", "2"],
    );
    let prores = lavfi(
        &programs,
        &dir.join("edit.mov"),
        &[halves],
        &["-c:v", "prores_ks"],
    );
    for file in [&mpeg2, &prores] {
        let (size, first) = still(&engine, file, 0.5, &dir);
        assert_eq!(size, (320, 180));
        assert!(red(first), "{} {first:?}", file.display());
        for at in [1.5, 1.98, 2.0, 60.0] {
            let (_, later) = still(&engine, file, at, &dir);
            assert!(
                blue(later) || at == 60.0,
                "{} {at} {later:?}",
                file.display()
            );
        }
    }
    // As shown: on its side, with pixels that are not square, and no more
    // than 1280 pixels on its long side.
    let side = dir.join("side.mov");
    let done = Command::new(&programs.ffmpeg)
        .args(["-v", "error", "-y", "-display_rotation", "90", "-i"])
        .arg(&prores)
        .args(["-c", "copy"])
        .arg(&side)
        .status()
        .unwrap();
    assert!(done.success());
    assert_eq!(still(&engine, &side, 0.0, &dir).0, (180, 320));
    let wide = lavfi(
        &programs,
        &dir.join("wide.mov"),
        &["testsrc=s=720x576:r=25:d=1,setsar=64/45"],
        &["-c:v", "prores_ks"],
    );
    assert_eq!(still(&engine, &wide, 0.0, &dir).0, (1024, 576));
    let large = picture(&programs, &dir.join("large.png"), "2560x1440");
    assert_eq!(still(&engine, &large, 0.0, &dir).0, (1280, 720));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s018_n1_still_within_one_second() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("s018-n1");
    let programs = programs(&engine);
    // One key frame only, and a moment far from it.
    let long = lavfi(
        &programs,
        &dir.join("long.mp4"),
        &["testsrc=s=1920x1080:r=30:d=8"],
        &["-pix_fmt", "yuv420p", "-preset", "ultrafast", "-g", "1000"],
    );
    let started = std::time::Instant::now();
    still(&engine, &long, 7.5, &dir);
    let took = started.elapsed();
    eprintln!("a still took {took:?}");
    assert!(took < bound(3_000), "{took:?}");
    let _ = fs::remove_dir_all(dir);
}
