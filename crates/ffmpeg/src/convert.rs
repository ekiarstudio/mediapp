//! Converting one file to another container with FFmpeg's default settings
//! for it (S005-R5 to R8).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use mediapp_engine::{OutputRequest, Progress, Reason, StepContext, StepError, StepRun};

use crate::probe::{InputKind, MediaInfo};
use crate::{Programs, file_url, protect_input, space};

/// The containers `media.convert` writes, by extension (S005-R5).
pub const FORMATS: [&str; 8] = ["mp4", "webm", "mov", "mkv", "gif", "webp", "png", "jpg"];

/// What a folder must still hold, below which a failed write is taken for
/// a full disk (S005-R8).
const LOW_SPACE: u64 = 16 * 1024 * 1024;

/// True when the conversion table allows the pair: a video or animation to
/// any format, an image to PNG, JPG or WebP, sound only to MP4, WebM, MOV
/// or MKV (S005-R5).
pub fn allowed(kind: InputKind, format: &str) -> bool {
    match kind {
        InputKind::Video | InputKind::Animation => FORMATS.contains(&format),
        InputKind::Image => matches!(format, "png" | "jpg" | "webp"),
        InputKind::Audio => matches!(format, "mp4" | "webm" | "mov" | "mkv"),
    }
}

/// The refusal of a pair the table does not allow.
pub fn unsupported(kind: InputKind, format: &str) -> StepError {
    StepError::new(
        Reason::Other,
        format!(
            "unsupported conversion ({} to {})",
            kind.name(),
            format.to_uppercase()
        ),
    )
}

/// The options that write a format into a file whose name ends in `.part`,
/// so the muxer, and for a still picture the encoder, are named.
fn format_options(kind: InputKind, format: &str) -> Vec<&'static str> {
    // Width and height made even, which H.264, H.265 and VP9 need.
    const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    // One picture stream; no sound in a picture format.
    const PICTURE: [&str; 3] = ["-map", "0:V:0", "-an"];
    // The first frame, written to the one file named.
    const STILL: [&str; 4] = ["-frames:v", "1", "-update", "1"];
    // Each format names its encoders (D-045): the ones FFmpeg would pick
    // by default, so an encoder no spec needs is never used.
    let container = |muxer: &'static str, video: &'static str, audio: &'static str| {
        // Every picture stream that is not an attached cover, and every
        // sound stream; subtitles, data and attachments are left out.
        let mut options = vec!["-map", "0:V?", "-map", "0:a?"];
        if kind != InputKind::Audio {
            options.extend(["-vf", EVEN]);
        }
        options.extend(["-c:v", video, "-c:a", audio, "-f", muxer]);
        options
    };
    match format {
        "mp4" => container("mp4", "libx264", "aac"),
        "webm" => container("webm", "libvpx-vp9", "libopus"),
        "mov" => container("mov", "libx264", "aac"),
        "mkv" => container("matroska", "libx264", "libvorbis"),
        "gif" => [&PICTURE[..], &["-c:v", "gif", "-f", "gif"]].concat(),
        "webp" => [&PICTURE[..], &["-c:v", "libwebp_anim", "-f", "webp"]].concat(),
        "png" => [&PICTURE[..], &STILL, &["-c:v", "png", "-f", "image2"]].concat(),
        "jpg" => [&PICTURE[..], &STILL, &["-c:v", "mjpeg", "-f", "image2"]].concat(),
        _ => unreachable!("the format is checked first"),
    }
}

/// The arguments FFmpeg is run with to convert `input` into `part`: local
/// files only, names read as they are (S005-R11), progress on its output
/// (R6), at most `threads` threads.
pub fn arguments(
    input: &Path,
    info: &MediaInfo,
    kind: InputKind,
    format: &str,
    part: &Path,
    threads: usize,
) -> Vec<OsString> {
    let threads = threads.max(1).to_string();
    let mut args: Vec<OsString> = [
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostats",
        "-progress",
        "pipe:1",
        // Progress ten times a second rather than FFmpeg's two.
        "-stats_period",
        "0.1",
        "-filter_threads",
        &threads,
        "-threads",
        &threads,
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    protect_input(&mut args, info.read_as_image_sequence());
    args.push("-i".into());
    args.push(file_url(input));
    args.extend(format_options(kind, format).into_iter().map(Into::into));
    args.push("-threads".into());
    args.push(threads.into());
    // The file is the job's own empty reservation (S004), so it may be
    // written over.
    args.push("-y".into());
    args.push(file_url(part));
    args
}

/// The progress one line of `-progress` gives, if any: the share of the
/// duration written, "working" without a duration (S005-R6).
pub fn progress_of(line: &str, duration: Option<f64>) -> Option<Progress> {
    let (key, value) = line.split_once('=')?;
    match key.trim() {
        "progress" if value.trim() == "end" => Some(Progress::Percent(100.0)),
        "out_time_us" => {
            let Some(duration) = duration else {
                return Some(Progress::Working);
            };
            let written: f64 = value.trim().parse().ok()?;
            Some(Progress::Percent(
                (written / 1e6 / duration * 100.0).clamp(0.0, 100.0),
            ))
        }
        _ => None,
    }
}

/// The failure of an FFmpeg run that ended with a failure status, from its
/// last messages, which go to the log with it (S005-R8). The input was
/// checked before and the output folder was writable, so: a full disk when
/// FFmpeg says so, or when a write failed and the folder has almost no
/// space left; a file FFmpeg found it could not read; else "other".
pub fn failure(
    status: &ExitStatus,
    errors: &str,
    input: &Path,
    folder: &Path,
    free_space: impl Fn(&Path) -> Option<u64>,
) -> StepError {
    let text = format!("FFmpeg stopped ({status}): {errors}");
    let reason = classify(errors, || {
        free_space(folder).is_some_and(|free| free < LOW_SPACE)
    });
    match reason {
        Reason::NoSpace => StepError::new(Reason::NoSpace, text).with_file(folder),
        Reason::CannotRead => StepError::new(Reason::CannotRead, text).with_file(input),
        reason => StepError::new(reason, text),
    }
}

/// The reason FFmpeg's messages point to. These are known messages of the
/// pinned version, matched as a heuristic; anything else is "other".
pub fn classify(errors: &str, low_space: impl FnOnce() -> bool) -> Reason {
    const FULL: [&str; 3] = [
        "No space left on device",
        "There is not enough space on the disk",
        "Disk quota exceeded",
    ];
    const WRITE_FAILED: [&str; 4] = [
        "Error writing",
        "Error submitting a packet to the muxer",
        "Error closing file",
        "I/O error",
    ];
    const UNREADABLE: [&str; 2] = [
        "Invalid data found when processing input",
        "Error while decoding stream",
    ];
    let full = FULL.iter().any(|text| errors.contains(text));
    if full || (WRITE_FAILED.iter().any(|text| errors.contains(text)) && low_space()) {
        Reason::NoSpace
    } else if UNREADABLE.iter().any(|text| errors.contains(text)) {
        Reason::CannotRead
    } else {
        Reason::Other
    }
}

/// Runs one `media.convert` step: reads the input, refuses a pair the
/// table does not allow before any file is made, then writes the output by
/// spec 004's rules.
pub fn run(
    programs: &Programs,
    threads: usize,
    step: &StepRun,
    cx: &StepContext,
    input: &Path,
) -> Result<PathBuf, StepError> {
    let format = step.text("format").unwrap_or("mp4");
    if !FORMATS.contains(&format) {
        return Err(StepError::new(
            Reason::Other,
            format!("unsupported conversion (no format {format})"),
        ));
    }
    let info = crate::probe::probe(programs, input, cx)?;
    let kind = info.kind().ok_or_else(|| {
        StepError::new(
            Reason::CannotRead,
            "file cannot be read: it holds no picture or sound",
        )
        .with_file(input)
    })?;
    if !allowed(kind, format) {
        return Err(unsupported(kind, format));
    }

    let request = OutputRequest::new(format);
    // The file only feeds another step: a scratch file, never named.
    let (part, output) = if step.is_final {
        let mut output = cx.output(&request)?;
        // FFmpeg writes the file by its path.
        output.close();
        (output.part().to_path_buf(), Some(output))
    } else {
        let scratch = cx.scratch(&request)?;
        (scratch.path, None)
    };

    let mut command = Command::new(&programs.ffmpeg);
    command.args(arguments(input, &info, kind, format, &part, threads));
    let duration = info.duration;
    cx.progress(match duration {
        Some(_) => Progress::Percent(0.0),
        None => Progress::Working,
    });
    let ended = cx.child(command)?.run_raw(|line| {
        if let Some(progress) = progress_of(line, duration) {
            cx.progress(progress);
        }
    })?;
    if !ended.status.success() {
        let folder = part.parent().unwrap_or(Path::new("."));
        return Err(failure(
            &ended.status,
            &ended.errors,
            input,
            folder,
            space::free,
        ));
    }
    cx.progress(Progress::Percent(100.0));
    match output {
        Some(output) => cx.finish(output),
        None => Ok(part),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_info(container: &str) -> MediaInfo {
        crate::probe::parse(&format!(
            r#"{{"streams": [{{"codec_type": "video", "codec_name": "h264"}}],
                "format": {{"format_name": "{container}", "duration": "1.0"}}}}"#
        ))
        .unwrap()
    }

    fn strings(args: Vec<OsString>) -> Vec<String> {
        args.into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn s005_r5_conversion_table() {
        for format in FORMATS {
            assert!(allowed(InputKind::Video, format), "{format}");
            assert!(allowed(InputKind::Animation, format), "{format}");
        }
        let image: Vec<_> = FORMATS
            .into_iter()
            .filter(|format| allowed(InputKind::Image, format))
            .collect();
        assert_eq!(image, ["webp", "png", "jpg"]);
        let audio: Vec<_> = FORMATS
            .into_iter()
            .filter(|format| allowed(InputKind::Audio, format))
            .collect();
        assert_eq!(audio, ["mp4", "webm", "mov", "mkv"]);
        let refused = unsupported(InputKind::Image, "mp4");
        assert_eq!(refused.reason, Reason::Other);
        assert!(refused.text.starts_with("unsupported conversion"));
    }

    /// D-045: every output format names its encoders, so an encoder no
    /// spec needs (kvazaar, vvenc, OpenH264...) is never picked.
    #[test]
    fn s005_r5_every_format_names_its_encoders() {
        let input = std::env::temp_dir().join("clip.mov");
        let part = std::env::temp_dir().join("clip.out.part");
        let expected = [
            ("mp4", "-c:v libx264 -c:a aac -f mp4"),
            ("mov", "-c:v libx264 -c:a aac -f mov"),
            ("mkv", "-c:v libx264 -c:a libvorbis -f matroska"),
            ("webm", "-c:v libvpx-vp9 -c:a libopus -f webm"),
            ("gif", "-c:v gif -f gif"),
            ("webp", "-c:v libwebp_anim -f webp"),
            ("png", "-c:v png -f image2"),
            ("jpg", "-c:v mjpeg -f image2"),
        ];
        for (format, options) in expected {
            let info = video_info("mov,mp4,m4a,3gp,3g2,mj2");
            let joined =
                strings(arguments(&input, &info, InputKind::Video, format, &part, 2)).join(" ");
            assert!(joined.contains(options), "{format}: {joined}");
        }
    }

    #[test]
    fn s005_r5_options_per_format() {
        let input = std::env::temp_dir().join("clip.mov");
        let part = std::env::temp_dir().join("clip.png.part");
        let args = strings(arguments(
            &input,
            &video_info("mov,mp4,m4a,3gp,3g2,mj2"),
            InputKind::Video,
            "png",
            &part,
            2,
        ));
        let joined = args.join(" ");
        // A still format takes the first frame, with its encoder named.
        assert!(
            joined.contains("-map 0:V:0 -an -frames:v 1 -update 1 -c:v png -f image2"),
            "{joined}"
        );
        assert_eq!(args[args.len() - 2], "-y");
        assert_eq!(args.last().unwrap(), &format!("file:{}", part.display()));

        let mp4 = strings(arguments(
            &input,
            &video_info("matroska,webm"),
            InputKind::Video,
            "mkv",
            &part,
            2,
        ))
        .join(" ");
        assert!(
            mp4.contains(
                "-map 0:V? -map 0:a? -vf scale=trunc(iw/2)*2:trunc(ih/2)*2 -c:v libx264 -c:a libvorbis -f matroska"
            ),
            "{mp4}"
        );
        // Sound only: no picture filter.
        let audio = strings(arguments(
            &input,
            &video_info("wav"),
            InputKind::Audio,
            "mp4",
            &part,
            2,
        ))
        .join(" ");
        assert!(
            audio.contains("-map 0:V? -map 0:a? -c:v libx264 -c:a aac -f mp4"),
            "{audio}"
        );
        let gif = strings(arguments(
            &input,
            &video_info("gif"),
            InputKind::Animation,
            "gif",
            &part,
            2,
        ))
        .join(" ");
        assert!(gif.contains("-map 0:V:0 -an -c:v gif -f gif"), "{gif}");
    }

    #[test]
    fn s005_r11_convert_reads_local_files_only() {
        let input = std::env::temp_dir().join("-a%d.png");
        let part = std::env::temp_dir().join("x.webp.part");
        let image2 = strings(arguments(
            &input,
            &video_info("image2"),
            InputKind::Image,
            "webp",
            &part,
            1,
        ));
        let joined = image2.join(" ");
        assert!(
            joined.contains(&format!(
                "-protocol_whitelist file -pattern_type none -i file:{}",
                input.display()
            )),
            "{joined}"
        );
        // FFmpeg refuses -pattern_type for any other reader, so it is given
        // only for the image sequence reader.
        let png = strings(arguments(
            &input,
            &video_info("png_pipe"),
            InputKind::Image,
            "webp",
            &part,
            1,
        ))
        .join(" ");
        assert!(!png.contains("-pattern_type"), "{png}");
        assert!(png.contains("-protocol_whitelist file -i file:"), "{png}");
    }

    #[test]
    fn s005_r9_threads_given_to_ffmpeg() {
        let input = std::env::temp_dir().join("clip.mov");
        let part = std::env::temp_dir().join("clip.mp4.part");
        let args = strings(arguments(
            &input,
            &video_info("mov"),
            InputKind::Video,
            "mp4",
            &part,
            3,
        ))
        .join(" ");
        assert!(args.contains("-filter_threads 3 -threads 3"), "{args}");
        assert!(args.contains("-f mp4 -threads 3 -y"), "{args}");
    }

    #[test]
    fn s005_r6_progress_from_ffmpeg_lines() {
        assert_eq!(
            progress_of("out_time_us=500000", Some(2.0)),
            Some(Progress::Percent(25.0))
        );
        assert_eq!(
            progress_of("out_time_us=9000000", Some(2.0)),
            Some(Progress::Percent(100.0))
        );
        assert_eq!(progress_of("out_time_us=N/A", Some(2.0)), None);
        assert_eq!(progress_of("frame=12", Some(2.0)), None);
        assert_eq!(
            progress_of("progress=end", None),
            Some(Progress::Percent(100.0))
        );
        assert_eq!(progress_of("progress=continue", Some(2.0)), None);
    }

    #[test]
    fn s005_r6_working_without_duration() {
        assert_eq!(
            progress_of("out_time_us=500000", None),
            Some(Progress::Working)
        );
    }

    #[test]
    fn s005_r8_messages_classified() {
        let never = || -> bool { panic!("free space is read only after a failed write") };
        assert_eq!(
            classify(
                "av_interleaved_write_frame(): No space left on device",
                never
            ),
            Reason::NoSpace
        );
        assert_eq!(
            classify("There is not enough space on the disk.", never),
            Reason::NoSpace
        );
        assert_eq!(
            classify("Error writing trailer: Invalid argument", || true),
            Reason::NoSpace
        );
        assert_eq!(
            classify("Error writing trailer: Invalid argument", || false),
            Reason::Other
        );
        assert_eq!(
            classify("x: Invalid data found when processing input", never),
            Reason::CannotRead
        );
        assert_eq!(
            classify("width not divisible by 2 (1x2)", never),
            Reason::Other
        );
    }

    #[test]
    fn s005_r8_failure_names_file_and_keeps_messages() {
        let status = failed_status();
        let input = Path::new("/media/clip.mov");
        let folder = Path::new("/media");
        let full = failure(&status, "Error closing file", input, folder, |_| Some(0));
        assert_eq!(full.reason, Reason::NoSpace);
        assert_eq!(full.file.as_deref(), Some(folder));
        assert!(full.text.contains("Error closing file"), "{}", full.text);
        let other = failure(&status, "Error closing file", input, folder, |_| {
            Some(LOW_SPACE * 10)
        });
        assert_eq!(other.reason, Reason::Other);
        let unreadable = failure(
            &status,
            "Invalid data found when processing input",
            input,
            folder,
            |_| None,
        );
        assert_eq!(unreadable.reason, Reason::CannotRead);
        assert_eq!(unreadable.file.as_deref(), Some(input));
    }

    /// An exit status that is a failure.
    fn failed_status() -> ExitStatus {
        let mut command = if cfg!(windows) {
            let mut command = Command::new("cmd");
            command.args(["/C", "exit 1"]);
            command
        } else {
            Command::new("false")
        };
        command.status().expect("the shell runs")
    }
}
