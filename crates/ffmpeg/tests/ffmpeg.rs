//! The FFmpeg engine through the queue (spec 005: R1, R3 to R8, R11, N1 to
//! N3). The test media are made by FFmpeg itself in temporary folders; the
//! tests that need FFmpeg skip themselves, saying why, when none is found.

mod common;

use std::fs;
use std::io::ErrorKind;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use mediapp_engine::workflow::WorkflowError;
use mediapp_engine::{Event, JobState, Log, Progress, Reason, SubmitError};
use mediapp_ffmpeg::{
    CHECKING, CONVERT, Expect, FORMATS, FfmpegEngine, OVERRIDE_VAR, Search, check, locate, pinned,
};
use serde_json::json;

fn exe(name: &str, windows: bool) -> String {
    if windows {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// A folder holding stand-ins for both programs.
fn fake_programs(dir: &Path, windows: bool) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    for name in ["ffmpeg", "ffprobe"] {
        fs::write(dir.join(exe(name, windows)), "not a program").unwrap();
    }
    dir.to_path_buf()
}

// R1: the bundled copy only.

#[test]
fn s005_r1_uses_bundled_copy_not_path() {
    let dir = temp_dir("r1-bundled");
    let app = dir.join("app");
    fs::create_dir_all(&app).unwrap();
    let elsewhere = fake_programs(&dir.join("elsewhere"), true);
    // A copy in the current folder is never used either: only absolute
    // folders are looked in.
    let search = Search {
        exe_dir: Some(app.clone()),
        path: Some(std::env::join_paths([elsewhere.as_path(), Path::new(".")]).unwrap()),
        windows: true,
        ..Search::default()
    };
    let missing = locate(&search).unwrap_err();
    assert!(missing.contains("not found"), "{missing}");

    let bundled = fake_programs(&app.join("ffmpeg"), true);
    let found = locate(&search).unwrap();
    assert_eq!(found.ffmpeg, bundled.join("ffmpeg.exe"));
    assert_eq!(found.ffprobe, bundled.join("ffprobe.exe"));
    assert!(found.ffmpeg.is_absolute());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r1_env_override_ignored_in_release() {
    let dir = temp_dir("r1-release");
    let other = fake_programs(&dir.join("other"), true);
    let repo = fake_programs(&dir.join("repo"), true);
    let release = Search {
        exe_dir: Some(dir.join("app")),
        override_dir: Some(other.clone()),
        repo_dir: Some(repo.clone()),
        debug: false,
        windows: true,
        ..Search::default()
    };
    // A release build looks beside its executable only.
    assert!(locate(&release).is_err());

    // A debug build or a test takes the override alone, else the
    // repository's copy.
    let debug = Search {
        debug: true,
        ..release.clone()
    };
    assert_eq!(locate(&debug).unwrap().ffmpeg, other.join("ffmpeg.exe"));
    let repo_only = Search {
        override_dir: None,
        ..debug
    };
    assert_eq!(locate(&repo_only).unwrap().ffmpeg, repo.join("ffmpeg.exe"));
    let _ = fs::remove_dir_all(dir);
}

/// What the test below runs in a copy of this test program, set in the
/// environment of the copy only.
const LAYOUT_CHILD: &str = "MEDIAPP_TEST_RELEASE_LAYOUT";

#[test]
fn s005_r1_this_app_finds_ffmpeg_beside_the_executable() {
    if std::env::var_os(LAYOUT_CHILD).is_some() {
        // In the copy: a release build looks beside its executable only, so
        // take everything else away from what this app would search.
        let mut search = Search::this_app();
        assert!(search.exe_dir.is_some());
        search.debug = false;
        search.override_dir = None;
        search.repo_dir = None;
        search.path = None;
        let found = locate(&search).expect("FFmpeg beside the executable");
        let beside = std::env::current_exe().unwrap().with_file_name("ffmpeg");
        assert_eq!(found.ffmpeg, beside.join(exe("ffmpeg", cfg!(windows))));
        assert_eq!(found.ffprobe, beside.join(exe("ffprobe", cfg!(windows))));
        // And the same with the debug search a test makes.
        let mut debug = Search::this_app();
        debug.override_dir = None;
        assert_eq!(locate(&debug).unwrap(), found);
        return;
    }
    // The release layout: the executable with an `ffmpeg` folder beside it,
    // made in a folder of its own. The test program is its own executable.
    let dir = temp_dir("r1-layout");
    let app = dir.join("app");
    fs::create_dir_all(&app).unwrap();
    let copy = app.join(exe("app", cfg!(windows)));
    fs::copy(std::env::current_exe().unwrap(), &copy).unwrap();
    fake_programs(&app.join("ffmpeg"), cfg!(windows));
    let output = std::process::Command::new(&copy)
        .args([
            "--exact",
            "s005_r1_this_app_finds_ffmpeg_beside_the_executable",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(LAYOUT_CHILD, "1")
        .env_remove(OVERRIDE_VAR)
        .output()
        .expect("the copy runs");
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r1_bundled_build_is_pinned() {
    if !cfg!(windows) {
        eprintln!("skipped: the pinned build is shipped on Windows only (S005-N2)");
        return;
    }
    let Some(engine) = engine() else { return };
    let programs = programs(&engine);
    check(&programs, &Expect::this_system()).expect("the pinned build");
    if std::env::var_os(OVERRIDE_VAR).is_none() {
        // A test uses the repository's copy that scripts/ffmpeg.mjs fetched.
        let folder = programs.ffmpeg.parent().unwrap();
        assert!(
            folder.ends_with(Path::new("third_party/ffmpeg/bin")),
            "{}",
            folder.display()
        );
    }
    assert!(!pinned().version.is_empty());
}

/// What `ffmpeg` prints for these arguments.
fn ffmpeg_says(args: &[&str]) -> Option<String> {
    if !cfg!(windows) {
        eprintln!("skipped: the pinned build is shipped on Windows only (S005-N2)");
        return None;
    }
    let engine = engine()?;
    let output = std::process::Command::new(programs(&engine).ffmpeg)
        .args(args)
        .output()
        .expect("FFmpeg runs");
    assert!(output.status.success());
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[test]
fn s005_r1_encoders_include_libx264_libx265_libwebp() {
    let Some(listed) = ffmpeg_says(&["-hide_banner", "-encoders"]) else {
        return;
    };
    for encoder in ["libx264", "libx265", "libwebp"] {
        assert!(
            mediapp_ffmpeg::has_encoder(&listed, encoder),
            "no {encoder}"
        );
    }
}

#[test]
fn s005_r1_not_nonfree() {
    let Some(version) = ffmpeg_says(&["-hide_banner", "-version"]) else {
        return;
    };
    let configuration = version
        .lines()
        .find(|line| line.starts_with("configuration:"))
        .expect("the build's configuration");
    assert!(configuration.contains("--enable-gpl"));
    assert!(configuration.contains("--enable-libx264"));
    assert!(configuration.contains("--enable-libx265"));
    assert!(!configuration.contains("--enable-nonfree"));
}

// R3: unavailable when missing, changed or another version.

/// A queue whose engine looks as told; and whether a conversion is
/// accepted by it.
fn refused_for(engine: FfmpegEngine) -> String {
    let unavailable = engine
        .wait_checked(Duration::from_secs(60))
        .expect_err("unavailable");
    assert_ne!(unavailable.reason, CHECKING);
    let queue = queue(Arc::new(engine));
    match queue.submit(&convert_to("mp4"), values(Path::new("clip.mov"))) {
        Err(SubmitError::Workflow(WorkflowError::Unavailable {
            capability, reason, ..
        })) => {
            assert_eq!(capability, CONVERT);
            assert_eq!(reason, unavailable.reason);
            reason
        }
        other => panic!("not refused as unavailable: {other:?}"),
    }
}

#[test]
fn s005_r3_missing_program_is_unavailable() {
    let dir = temp_dir("r3-missing");
    let engine = FfmpegEngine::with(
        Search {
            override_dir: Some(dir.clone()),
            debug: true,
            windows: cfg!(windows),
            ..Search::default()
        },
        Expect::this_system(),
        1,
    );
    let reason = refused_for(engine);
    assert!(reason.contains("not found"), "{reason}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r3_changed_program_is_unavailable() {
    // Another program in the programs' place: on Windows its hash differs
    // from the pinned build's, so it never runs; elsewhere it runs and
    // gives no FFmpeg version.
    let dir = temp_dir("r3-changed");
    let this = std::env::current_exe().unwrap();
    for name in ["ffmpeg", "ffprobe"] {
        fs::copy(&this, dir.join(exe(name, cfg!(windows)))).unwrap();
    }
    let engine = FfmpegEngine::with(
        Search {
            override_dir: Some(dir.clone()),
            debug: true,
            windows: cfg!(windows),
            ..Search::default()
        },
        Expect::this_system(),
        1,
    );
    let reason = refused_for(engine);
    if cfg!(windows) {
        assert!(reason.contains("differs from the pinned build"), "{reason}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r3_other_version_is_unavailable() {
    let Some(found) = engine() else { return };
    let dir = programs(&found).ffmpeg.parent().unwrap().to_path_buf();
    let engine = FfmpegEngine::with(
        Search {
            override_dir: Some(dir),
            debug: true,
            windows: cfg!(windows),
            ..Search::default()
        },
        Expect {
            version: Some("0.0.1".into()),
            ..Expect::default()
        },
        1,
    );
    let reason = refused_for(engine);
    assert!(reason.contains("not the pinned version 0.0.1"), "{reason}");
}

// N2: outside Windows, the FFmpeg found on the computer.

#[test]
fn s005_n2_path_used_outside_windows_only() {
    let dir = temp_dir("n2-path");
    let system = fake_programs(&dir.join("bin"), false);
    let search = Search {
        exe_dir: Some(dir.join("app")),
        path: Some(std::env::join_paths([&system]).unwrap()),
        windows: false,
        ..Search::default()
    };
    assert_eq!(locate(&search).unwrap().ffmpeg, system.join("ffmpeg"));
    let windows = Search {
        windows: true,
        ..search
    };
    assert!(locate(&windows).is_err());
    let _ = fs::remove_dir_all(dir);
}

// N3: no media file in the repository.

#[test]
fn s005_n3_no_media_files_in_repository() {
    const MEDIA: [&str; 12] = [
        "mp4", "webm", "mov", "mkv", "gif", "webp", "jpg", "jpeg", "wav", "mp3", "avi", "m4a",
    ];
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = Vec::new();
    let mut folders = vec![root.join("crates"), root.join("tests")];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| MEDIA.contains(&extension.to_lowercase().as_str()))
            {
                found.push(path);
            }
        }
    }
    assert!(found.is_empty(), "media files: {found:?}");
}

// R4: reading a media file.

#[test]
fn s005_r4_probe_video_and_audio() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r4-video");
    let clip = clip(&programs(&engine), &dir.join("clip.mp4"), "64x48", 1);
    let queue = queue(engine);
    let info = info(&run(&queue, &probe(), &clip));
    let duration = info["duration"].as_f64().unwrap();
    assert!((duration - 1.0).abs() < 0.1, "{info}");
    assert!(
        info["container"].as_str().unwrap().contains("mp4"),
        "{info}"
    );
    let streams = info["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 2, "{info}");
    let video = &streams[0];
    assert_eq!(video["kind"], "video");
    assert_eq!(video["codec"], "h264");
    assert_eq!(
        (video["width"].as_u64(), video["height"].as_u64()),
        (Some(64), Some(48))
    );
    assert_eq!(video["frame_rate"].as_f64(), Some(25.0));
    let audio = &streams[1];
    assert_eq!(audio["kind"], "audio");
    assert_eq!(audio["codec"], "aac");
    assert!(audio.get("width").is_none());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r4_probe_image() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r4-image");
    let image = picture(&programs(&engine), &dir.join("still.png"), "65x49");
    let queue = queue(engine);
    let info = info(&run(&queue, &probe(), &image));
    assert_eq!(info["duration"], json!(null), "{info}");
    assert_eq!(info["container"], "png_pipe");
    let streams = info["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 1);
    assert_eq!(streams[0]["kind"], "video");
    assert_eq!(streams[0]["codec"], "png");
    assert_eq!(streams[0]["width"], 65);
    assert_eq!(streams[0]["height"], 49);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r4_probe_video_only_and_audio_only() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r4-one-kind");
    let programs = programs(&engine);
    let silent = make(
        &programs,
        &dir.join("silent.mp4"),
        &["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"],
    );
    let sound = tone(&programs, &dir.join("tone.wav"));
    let queue = queue(engine);
    let silent = info(&run(&queue, &probe(), &silent));
    let kinds: Vec<_> = silent["streams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["kind"].clone())
        .collect();
    assert_eq!(kinds, [json!("video")]);
    let sound = info(&run(&queue, &probe(), &sound));
    assert_eq!(sound["container"], "wav");
    let streams = sound["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 1);
    assert_eq!(streams[0]["kind"], "audio");
    assert_eq!(streams[0]["codec"], "pcm_s16le");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r4_unicode_path_probe_and_convert() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r4 path with spaces ñ 映像");
    let made_here = clip(&programs(&engine), &dir.join("tmp.mp4"), "64x48", 1);
    let clip = dir.join("clip ü 動画.mp4");
    fs::rename(made_here, &clip).unwrap();
    let queue = queue(engine);
    let info = info(&run(&queue, &probe(), &clip));
    assert_eq!(info["streams"].as_array().unwrap().len(), 2);
    let converted = made(&run(&queue, &convert_to("mkv"), &clip));
    assert_eq!(converted, dir.join("clip ü 動画.mkv"));
    let _ = fs::remove_dir_all(dir);
}

/// Whether each picture stream of what `media.probe` gave has more than
/// one frame, attached covers left out (S005-R4 as amended for S010-R10).
fn several_frames(info: &serde_json::Value) -> Vec<bool> {
    info["streams"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|stream| stream["kind"] == "video" && stream["attached_picture"] != true)
        .map(|stream| stream["several_frames"] == true)
        .collect()
}

#[test]
fn s005_r4_reports_more_than_one_frame() {
    let Some(engine) = engine() else { return };
    let programs = programs(&engine);
    let dir = temp_dir("r4-frames");
    let moving = ["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"];
    let one = [&moving[..], &["-frames:v", "1", "-update", "1"]].concat();
    let sound = ["-f", "lavfi", "-i", "sine=frequency=440:duration=1"];
    let one_gif = make(&programs, &dir.join("one.gif"), &one);
    let many_gif = make(&programs, &dir.join("many.gif"), &moving);
    let one_mp4 = make(
        &programs,
        &dir.join("one.mp4"),
        &[&moving[..], &["-frames:v", "1", "-pix_fmt", "yuv420p"]].concat(),
    );
    let mp4 = clip(&programs, &dir.join("sound.mp4"), "64x48", 1);
    let mkv = clip(&programs, &dir.join("sound.mkv"), "64x48", 1);
    let png = picture(&programs, &dir.join("still.png"), "64x48");
    let jpg = picture(&programs, &dir.join("still.jpg"), "64x48");
    let webp = make(
        &programs,
        &dir.join("still.webp"),
        &[&one[..], &["-c:v", "libwebp"]].concat(),
    );
    let apng = make(
        &programs,
        &dir.join("moving.png"),
        &[&moving[..], &["-f", "apng"]].concat(),
    );
    let tone = make(
        &programs,
        &dir.join("tone.mp3"),
        &[&sound[..], &["-c:a", "libmp3lame"]].concat(),
    );
    let cover = make(
        &programs,
        &dir.join("cover.mp3"),
        &[
            "-i",
            &tone.to_string_lossy(),
            "-i",
            &png.to_string_lossy(),
            "-map",
            "0",
            "-map",
            "1",
            "-c:a",
            "copy",
            "-c:v",
            "png",
            "-disposition:v",
            "attached_pic",
        ],
    );
    let queue = queue(engine);
    for (file, wanted) in [
        (&one_gif, vec![false]),
        (&many_gif, vec![true]),
        (&one_mp4, vec![false]),
        (&mp4, vec![true]),
        (&mkv, vec![true]),
        (&png, vec![false]),
        (&jpg, vec![false]),
        (&webp, vec![false]),
        (&apng, vec![true]),
        // The cover is an attached picture: no picture stream to count.
        (&cover, vec![]),
    ] {
        let info = info(&run(&queue, &probe(), file));
        assert_eq!(several_frames(&info), wanted, "{}: {info}", file.display());
    }
    let cover = info(&run(&queue, &probe(), &cover));
    assert!(
        cover["streams"]
            .as_array()
            .unwrap()
            .iter()
            .any(|stream| stream["attached_picture"] == true),
        "{cover}"
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r4_video_cut_mid_gop_is_a_video() {
    let Some(engine) = engine() else { return };
    let programs = programs(&engine);
    let dir = temp_dir("r4-mid-gop");
    // A keyframe every two seconds; cut at a quarter, so the file starts
    // with frames that need a keyframe it no longer has, as a recording
    // cut from a stream does.
    let whole = make(
        &programs,
        &dir.join("whole.ts"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x48:rate=25:duration=4",
            "-c:v",
            "libx264",
            "-g",
            "50",
            "-pix_fmt",
            "yuv420p",
            "-f",
            "mpegts",
        ],
    );
    let bytes = fs::read(&whole).unwrap();
    let packet = 188;
    let start = bytes.len() / packet / 4 * packet;
    let cut = dir.join("cut.ts");
    fs::write(&cut, &bytes[start..]).unwrap();
    let queue = queue(engine);
    let record = run(&queue, &probe(), &cut);
    assert!(record.failure.is_none(), "{:?}", record.failure);
    let info = info(&record);
    // Its first packets decode no frame: unknown, taken as moving.
    assert_eq!(several_frames(&info), vec![true], "{info}");
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r4_undecodable_picture_cannot_be_read() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r4-undecodable");
    let whole = picture(&programs(&engine), &dir.join("whole.png"), "64x48");
    // The signature and the start of the header survive; the picture does
    // not. ffprobe still names a PNG stream, but decodes no frame of it.
    let cut = dir.join("cut.png");
    let bytes = fs::read(&whole).unwrap();
    fs::write(&cut, &bytes[..120.min(bytes.len())]).unwrap();
    let queue = queue(engine);
    let record = run(&queue, &probe(), &cut);
    let failure = record.failure.expect("the probe fails");
    assert_eq!(failure.reason, Reason::CannotRead, "{}", failure.text);
    assert_eq!(failure.file.as_deref(), Some(cut.as_path()));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_n1_probe_under_one_second() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("n1-probe");
    let clip = clip(&programs(&engine), &dir.join("clip.mp4"), "320x240", 2);
    let queue = queue(engine);
    // The first start of FFmpeg after the computer starts is not counted.
    info(&run(&queue, &probe(), &clip));
    // The other tests of this file keep the processor busy with FFmpeg at
    // the same time: the best of several readings is the one that says how
    // long reading takes.
    let took = (0..10)
        .map(|_| {
            let record = run(&queue, &probe(), &clip);
            info(&record);
            record.took().unwrap()
        })
        .min()
        .unwrap();
    assert!(took < bound(1000), "{took:?}");
    let _ = fs::remove_dir_all(dir);
}

// R11: local files only, names read as they are.

#[test]
fn s005_r11_network_protocol_refused() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r11-network");
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let playlist = dir.join("list.m3u8");
    fs::write(
        &playlist,
        format!(
            "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXTINF:1,\nhttp://{address}/a.ts\n#EXT-X-ENDLIST\n"
        ),
    )
    .unwrap();
    let concat = dir.join("list.ffconcat");
    fs::write(
        &concat,
        format!("ffconcat version 1.0\nfile 'http://{address}/a.ts'\n"),
    )
    .unwrap();
    let queue = queue(engine);
    for file in [&playlist, &concat] {
        for text in [probe(), convert_to("mp4")] {
            let record = run(&queue, &text, file);
            assert_eq!(record.state, JobState::Failed);
            let failure = record.failure.unwrap();
            assert_eq!(failure.reason, Reason::CannotRead, "{}", failure.text);
        }
    }
    match listener.accept() {
        Err(error) if error.kind() == ErrorKind::WouldBlock => {}
        other => panic!("FFmpeg used the network: {other:?}"),
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r11_names_read_literally() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r11-names");
    let programs = programs(&engine);
    // A name that starts with a dash, and one that looks like a pattern,
    // with a file that the pattern would name beside it.
    let dash = dir.join("-clip.mp4");
    fs::rename(clip(&programs, &dir.join("tmp.mp4"), "64x48", 1), &dash).unwrap();
    let pattern = dir.join("a%d.png");
    fs::rename(picture(&programs, &dir.join("tmp.png"), "32x16"), &pattern).unwrap();
    picture(&programs, &dir.join("a1.png"), "48x48");
    let queue = queue(engine);
    assert_eq!(
        info(&run(&queue, &probe(), &dash))["streams"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        made(&run(&queue, &convert_to("mkv"), &dash)),
        dir.join("-clip.mkv")
    );
    let read = info(&run(&queue, &probe(), &pattern));
    assert_eq!(read["streams"][0]["width"], 32, "{read}");
    let converted = made(&run(&queue, &convert_to("jpg"), &pattern));
    assert_eq!(converted, dir.join("a%d.jpg"));
    let written = probed(&programs, &converted).expect("a picture");
    assert_eq!(written["streams"][0]["width"], 32);
    let _ = fs::remove_dir_all(dir);
}

// R5: converting.

/// What the file a conversion made holds: its container and stream kinds.
fn check_made(programs: &mediapp_ffmpeg::Programs, path: &Path, format: &str, kinds: &[&str]) {
    if format == "webp" {
        // FFmpeg reads animated WebP back only from version 9 on (D-047),
        // and the FFmpeg found on macOS or Linux may be older; the file's
        // header says what it is.
        let bytes = fs::read(path).unwrap();
        assert_eq!(&bytes[..4], b"RIFF", "{}", path.display());
        assert_eq!(&bytes[8..12], b"WEBP", "{}", path.display());
        return;
    }
    let json = probed(programs, path).unwrap_or_else(|| panic!("{} unreadable", path.display()));
    let container = json["format"]["format_name"].as_str().unwrap().to_owned();
    // A still picture is read by its content or by its name.
    let (wanted, codec): (&[&str], Option<&str>) = match format {
        "mp4" | "mov" => (&["mov,mp4"], None),
        "webm" | "mkv" => (&["matroska,webm"], None),
        "gif" => (&["gif"], Some("gif")),
        "png" => (&["png_pipe", "image2"], Some("png")),
        "jpg" => (&["jpeg_pipe", "image2"], Some("mjpeg")),
        _ => unreachable!(),
    };
    assert!(
        wanted.iter().any(|wanted| container.starts_with(wanted)),
        "{format}: {container}"
    );
    if let Some(codec) = codec {
        assert_eq!(json["streams"][0]["codec_name"], codec, "{format}");
    }
    assert_eq!(stream_kinds(&json), kinds, "{format}");
}

#[test]
fn s005_r5_convert_to_each_format() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-each");
    let programs = programs(&engine);
    let clip = clip(&programs, &dir.join("clip.mov"), "64x48", 1);
    let queue = queue(engine);
    let jobs: Vec<_> = FORMATS
        .iter()
        .map(|format| (*format, submit(&queue, &convert_to(format), &clip)))
        .collect();
    for (format, job) in jobs {
        let path = made(&ended(&queue, job, bound(60_000)));
        // Named by spec 004: the source's name, the new extension; the
        // source's own name is taken, so a MOV gets a number.
        let wanted = if format == "mov" {
            "clip (2).mov".to_owned()
        } else {
            format!("clip.{format}")
        };
        assert_eq!(path, dir.join(wanted));
        let kinds: &[&str] = match format {
            "mp4" | "webm" | "mov" | "mkv" => &["video", "audio"],
            _ => &["video"],
        };
        check_made(&programs, &path, format, kinds);
        if format == "png" || format == "jpg" {
            let json = probed(&programs, &path).unwrap();
            assert_eq!(json["streams"][0]["width"], 64);
        }
    }
    let _ = fs::remove_dir_all(dir);
}

/// Runs conversions of one file that the table refuses: each fails with
/// "unsupported conversion", and no file is made.
fn refused(queue: &mediapp_engine::Queue, file: &Path, formats: &[&str]) {
    let dir = file.parent().unwrap();
    let before = names(dir);
    for format in formats {
        let record = run(queue, &convert_to(format), file);
        assert_eq!(record.state, JobState::Failed, "{format}");
        let failure = record.failure.unwrap();
        assert_eq!(failure.reason, Reason::Other, "{format}");
        assert!(
            failure.text.starts_with("unsupported conversion"),
            "{format}: {}",
            failure.text
        );
    }
    assert_eq!(names(dir), before);
}

#[test]
fn s005_r5_image_conversions() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-image");
    let programs = programs(&engine);
    let image = picture(&programs, &dir.join("still.png"), "65x49");
    let queue = queue(engine);
    for format in ["png", "jpg", "webp"] {
        let path = made(&run(&queue, &convert_to(format), &image));
        check_made(&programs, &path, format, &["video"]);
    }
    refused(&queue, &image, &["mp4", "webm", "mov", "mkv", "gif"]);
    // The number avoids the source's own name.
    assert_eq!(
        names(&dir),
        ["still (2).png", "still.jpg", "still.png", "still.webp"]
    );
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_audio_only_conversions() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-audio");
    let programs = programs(&engine);
    let sound = tone(&programs, &dir.join("tone.wav"));
    let queue = queue(engine);
    for format in ["mp4", "webm", "mov", "mkv"] {
        let path = made(&run(&queue, &convert_to(format), &sound));
        check_made(&programs, &path, format, &["audio"]);
    }
    refused(&queue, &sound, &["gif", "webp", "png", "jpg"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_video_without_audio_and_gif_input() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-silent");
    let programs = programs(&engine);
    let silent = make(
        &programs,
        &dir.join("silent.mkv"),
        &["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"],
    );
    let gif = make(
        &programs,
        &dir.join("moving.gif"),
        &["-f", "lavfi", "-i", "testsrc=size=64x48:rate=10:duration=1"],
    );
    let queue = queue(engine);
    let path = made(&run(&queue, &convert_to("webm"), &silent));
    check_made(&programs, &path, "webm", &["video"]);
    let path = made(&run(&queue, &convert_to("mp4"), &gif));
    check_made(&programs, &path, "mp4", &["video"]);
    let path = made(&run(&queue, &convert_to("webp"), &gif));
    check_made(&programs, &path, "webp", &[]);
    let _ = fs::remove_dir_all(dir);
}

/// How many frames ffprobe decodes from the first picture stream.
fn frames_decoded(programs: &mediapp_ffmpeg::Programs, path: &Path) -> u64 {
    let output = std::process::Command::new(&programs.ffprobe)
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-count_frames",
            "-show_entries",
            "stream=nb_read_frames",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .expect("ffprobe runs");
    let text = String::from_utf8_lossy(&output.stdout);
    text.trim()
        .parse()
        .unwrap_or_else(|_| panic!("{}: {text}", path.display()))
}

#[test]
fn s005_r5_animated_webp_is_an_animation() {
    let Some(engine) = engine() else { return };
    let programs = programs(&engine);
    // The pinned build decodes animated WebP from FFmpeg 9 on (D-047); an
    // FFmpeg found on macOS or Linux may be older (S005-N2).
    let decoders = std::process::Command::new(&programs.ffmpeg)
        .args(["-hide_banner", "-decoders"])
        .output()
        .expect("FFmpeg runs");
    let decoders = String::from_utf8_lossy(&decoders.stdout);
    if !mediapp_ffmpeg::has_encoder(&decoders, "webp_anim") {
        if cfg!(windows) {
            panic!("the pinned build has no animated WebP decoder");
        }
        eprintln!("skipped: this FFmpeg has no animated WebP decoder (webp_anim)");
        return;
    }
    let dir = temp_dir("r5-animated-webp");
    let animated = make(
        &programs,
        &dir.join("moving.webp"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=64x48:rate=10:duration=1",
            "-c:v",
            "libwebp_anim",
            "-loop",
            "0",
        ],
    );
    let queue = queue(engine);
    let info = info(&run(&queue, &probe(), &animated));
    assert_eq!(info["container"], "webp_anim", "{info}");
    let streams = info["streams"].as_array().unwrap();
    assert_eq!(streams.len(), 1, "{info}");
    assert_eq!(streams[0]["kind"], "video", "{info}");
    assert_eq!(
        (streams[0]["width"].as_u64(), streams[0]["height"].as_u64()),
        (Some(64), Some(48))
    );
    let read: mediapp_ffmpeg::MediaInfo = serde_json::from_value(info.clone()).unwrap();
    assert_eq!(read.kind(), Some(mediapp_ffmpeg::InputKind::Animation));
    assert_eq!(frames_decoded(&programs, &animated), 10);

    // An animation converts to every format; GIF and MP4 keep every frame.
    for format in ["gif", "mp4"] {
        let path = made(&run(&queue, &convert_to(format), &animated));
        assert_eq!(path, dir.join(format!("moving.{format}")));
        check_made(&programs, &path, format, &["video"]);
        assert_eq!(frames_decoded(&programs, &path), 10, "{format}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_odd_size_made_even() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-odd");
    let programs = programs(&engine);
    let odd = make(
        &programs,
        &dir.join("odd.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=65x49:rate=10:duration=1",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let queue = queue(engine);
    for format in ["mp4", "webm"] {
        let path = made(&run(&queue, &convert_to(format), &odd));
        let json = probed(&programs, &path).unwrap();
        assert_eq!(json["streams"][0]["width"], 64, "{format}");
        assert_eq!(json["streams"][0]["height"], 48, "{format}");
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_other_streams_left_out() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-subtitles");
    let programs = programs(&engine);
    let subtitles = dir.join("words.srt");
    fs::write(&subtitles, "1\n00:00:00,000 --> 00:00:00,900\nHello\n").unwrap();
    let words = subtitles.to_string_lossy().into_owned();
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
            "sine=duration=1",
            "-i",
            &words,
            "-map",
            "0",
            "-map",
            "1",
            "-map",
            "2",
            "-c:s",
            "srt",
        ],
    );
    assert_eq!(
        stream_kinds(&probed(&programs, &film).unwrap()),
        ["video", "audio", "subtitle"]
    );
    let queue = queue(engine);
    for format in ["mp4", "webm"] {
        let path = made(&run(&queue, &convert_to(format), &film));
        check_made(&programs, &path, format, &["video", "audio"]);
    }
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_output_named_by_s004() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-named");
    let out = temp_dir("r5-named-out");
    let programs = programs(&engine);
    let clip = clip(&programs, &dir.join("clip.mp4"), "64x48", 1);
    fs::write(dir.join("clip.mkv"), "taken").unwrap();
    let queue = queue(engine);
    // A name already taken is never written over.
    let path = made(&run(&queue, &convert_to("mkv"), &clip));
    assert_eq!(path, dir.join("clip (2).mkv"));
    assert_eq!(fs::read_to_string(dir.join("clip.mkv")).unwrap(), "taken");
    // A destination folder asked for is used instead of the source's.
    let job = submit_to(&queue, &convert_to("gif"), &clip, Some(out.clone()));
    assert_eq!(
        made(&ended(&queue, job, bound(60_000))),
        out.join("clip.gif")
    );
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(out);
}

#[test]
fn s005_r5_convert_feeds_next_step() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-feeds");
    let clip = clip(&programs(&engine), &dir.join("clip.mp4"), "64x48", 1);
    let queue = queue(engine);
    // The converted file only feeds the next step: a scratch file, read by
    // its content and removed when the job ends.
    let text = workflow(
        vec![
            json!({
                "id": "a", "capability": "media.convert",
                "inputs": { "file": { "input": "media" } },
                "settings": { "format": { "value": "png" } },
            }),
            json!({
                "id": "b", "capability": "media.probe",
                "inputs": { "file": { "step": "a", "result": "file" } },
                "settings": {},
            }),
        ],
        "info",
    );
    let info = info(&run(&queue, &text, &clip));
    assert_eq!(info["container"], "png_pipe", "{info}");
    holds_only(&dir, &["clip.mp4"], bound(2000));
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r5_one_step_workflow_through_queue() {
    // Done when: a one-step workflow converts a generated video through
    // the queue, with progress and cancel.
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r5-done-when");
    let other = temp_dir("r5-done-when-cancel");
    let programs = programs(&engine);
    let clip = long_clip(&programs, &dir.join("clip.mkv"), 20);
    let long = long_clip(&programs, &other.join("long.mkv"), 60);
    let queue = queue(engine);
    let watch = queue.watch();

    let job = submit(&queue, &convert_to("mp4"), &clip);
    let path = made(&ended(&queue, job, bound(60_000)));
    assert_eq!(path, dir.join("clip.mp4"));
    check_made(&programs, &path, "mp4", &["video", "audio"]);
    let reported: Vec<Progress> = watch
        .try_iter()
        .filter_map(|event| match event {
            Event::Progress(report) if report.job == job => Some(report.steps.first()?.progress),
            _ => None,
        })
        .collect();
    assert!(
        reported
            .iter()
            .any(|progress| matches!(progress, Progress::Percent(p) if *p > 0.0)),
        "{reported:?}"
    );

    let job = submit(&queue, &convert_to("webm"), &long);
    let start = Instant::now();
    while !names(&other).iter().any(|name| name.ends_with(".part")) {
        assert!(
            start.elapsed() < bound(10_000),
            "the conversion never started"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(200));
    assert!(queue.cancel(job));
    assert_eq!(ended(&queue, job, bound(2000)).state, JobState::Cancelled);
    holds_only(&other, &["long.mkv"], bound(2000));
    let _ = fs::remove_dir_all(dir);
    let _ = fs::remove_dir_all(other);
}

// R6: progress.

#[test]
fn s005_r6_progress_rises_to_done() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r6-progress");
    let clip = long_clip(&programs(&engine), &dir.join("clip.mkv"), 20);
    let queue = queue(engine);
    let watch = queue.watch();
    let job = submit(&queue, &convert_to("mp4"), &clip);
    made(&ended(&queue, job, bound(60_000)));
    let shares: Vec<f64> = watch
        .try_iter()
        .filter_map(|event| match event {
            Event::Progress(report) if report.job == job => match report.steps.first()?.progress {
                Progress::Percent(share) => Some(share),
                Progress::Working => panic!("the duration is known"),
            },
            _ => None,
        })
        .collect();
    assert!(
        shares.iter().any(|share| *share > 0.0 && *share < 100.0),
        "{shares:?}"
    );
    assert!(
        shares.windows(2).all(|pair| pair[0] <= pair[1]),
        "{shares:?}"
    );
    let _ = fs::remove_dir_all(dir);
}

// R7: cancel.

#[test]
fn s005_r7_cancel_stops_and_cleans_within_one_second() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r7-cancel");
    let long = long_clip(&programs(&engine), &dir.join("long.mkv"), 60);
    let queue = queue(engine);
    let mut watch = queue.watch();
    let job = submit(&queue, &convert_to("webm"), &long);
    // Wait until FFmpeg is writing.
    let part = dir.join("long.webm.part");
    let start = Instant::now();
    while fs::metadata(&part).map_or(0, |metadata| metadata.len()) == 0 {
        assert!(start.elapsed() < bound(20_000), "FFmpeg never wrote");
        std::thread::sleep(Duration::from_millis(10));
    }
    let asked = Instant::now();
    assert!(queue.cancel(job));
    let at = loop {
        match watch.recv_timeout(bound(2000)).expect("an event") {
            Event::State {
                job: id, state, at, ..
            } if id == job && !state.is_active() => {
                assert_eq!(state, JobState::Cancelled);
                break at;
            }
            _ => {}
        }
    };
    assert!(at - asked < bound(1000), "{:?}", at - asked);
    // FFmpeg was ended and reaped before its step returned.
    let returned = queue.job(job).unwrap().steps[0]
        .ended_at
        .expect("the step has returned");
    assert!(returned - asked < bound(1000), "{:?}", returned - asked);
    holds_only(&dir, &["long.mkv"], bound(1000));
    let _ = &mut watch;
    let _ = fs::remove_dir_all(dir);
}

// R8: errors.

#[test]
fn s005_r8_missing_input_is_file_not_found() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r8-missing");
    let gone = dir.join("gone.mp4");
    let queue = queue(engine);
    for text in [probe(), convert_to("mkv")] {
        let record = run(&queue, &text, &gone);
        let failure = record.failure.expect("failed");
        assert_eq!(failure.reason, Reason::FileNotFound, "{}", failure.text);
        assert_eq!(failure.file.as_deref(), Some(gone.as_path()));
    }
    assert!(names(&dir).is_empty());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r8_not_media_cannot_read() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r8-not-media");
    let text_file = dir.join("notes.mp4");
    fs::write(&text_file, "this is a text file, not a video\n").unwrap();
    let queue = queue(engine);
    for text in [probe(), convert_to("mkv")] {
        let record = run(&queue, &text, &text_file);
        let failure = record.failure.expect("failed");
        assert_eq!(failure.reason, Reason::CannotRead, "{}", failure.text);
        assert_eq!(failure.file.as_deref(), Some(text_file.as_path()));
    }
    assert_eq!(names(&dir), ["notes.mp4"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r8_unwritable_folder() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r8-unwritable");
    let clip = clip(&programs(&engine), &dir.join("clip.mp4"), "64x48", 1);
    let not_a_folder = dir.join("not-a-folder");
    fs::write(&not_a_folder, "a file").unwrap();
    let queue = queue(engine);
    let job = submit_to(
        &queue,
        &convert_to("mkv"),
        &clip,
        Some(not_a_folder.clone()),
    );
    let failure = ended(&queue, job, bound(60_000)).failure.expect("failed");
    assert_eq!(failure.reason, Reason::CannotWrite, "{}", failure.text);
    assert_eq!(failure.file, Some(not_a_folder));
    assert_eq!(names(&dir), ["clip.mp4", "not-a-folder"]);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn s005_r8_ffmpeg_failure_is_other_with_its_messages() {
    let Some(engine) = engine() else { return };
    let dir = temp_dir("r8-ffmpeg-fails");
    let logs = dir.join("logs");
    // A picture one pixel wide cannot be made even for H.264.
    let thin = make(
        &programs(&engine),
        &dir.join("thin.mkv"),
        &[
            "-f",
            "lavfi",
            "-i",
            "testsrc=size=1x2:rate=10:duration=1",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "yuv420p",
        ],
    );
    let log = Arc::new(Log::new(&logs));
    let queue = queue_with(engine, Some(Arc::clone(&log)));
    let record = run(&queue, &convert_to("mp4"), &thin);
    let failure = record.failure.expect("failed");
    assert_eq!(failure.reason, Reason::Other, "{}", failure.text);
    assert!(
        failure.text.starts_with("FFmpeg stopped"),
        "{}",
        failure.text
    );
    // FFmpeg's own last messages follow, and go to the log.
    let messages = failure
        .text
        .split_once("): ")
        .map(|(_, rest)| rest)
        .unwrap_or("");
    assert!(!messages.trim().is_empty(), "{}", failure.text);
    // The log holds one JSON object per line.
    let first = serde_json::to_string(messages.lines().next().unwrap()).unwrap();
    let first = &first[1..first.len() - 1];
    let start = Instant::now();
    loop {
        let written = fs::read_to_string(log.path()).unwrap_or_default();
        if written.contains("FFmpeg stopped") && written.contains(first) {
            break;
        }
        assert!(start.elapsed() < bound(2000), "not in the log: {written}");
        std::thread::sleep(Duration::from_millis(10));
    }
    holds_only(&dir, &["logs", "thin.mkv"], bound(1000));
    let _ = fs::remove_dir_all(dir);
}
