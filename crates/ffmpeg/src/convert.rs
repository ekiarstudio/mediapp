//! Converting one file to another container with FFmpeg's default settings
//! for it (S005-R5 to R8).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use mediapp_engine::{OutputRequest, Progress, Reason, StepContext, StepError, StepRun};

use crate::gif::{WHOLE_FRAMES, clear_between_frames};
use crate::probe::{InputKind, MediaInfo};
use crate::steps::Quality;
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

/// Width and height made even, which H.264, H.265 and VP9 need.
pub(crate) const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";

/// Transparent parts shown as white, for a format without transparency
/// (S011-R2).
pub(crate) const ON_WHITE: &str = "format=rgba,split[under][over];\
    [under]drawbox=color=white@1:t=fill:replace=1[white];[white][over]overlay=format=auto";

/// The options that choose colours from the picture itself, one palette for
/// each frame, so that the memory used does not grow with the length
/// (S013-R3).
pub(crate) const PALETTE: &str = "split[seen][drawn];[seen]palettegen=stats_mode=single[colours];[drawn][colours]paletteuse=new=1";

/// Gives Opus a speaker layout it can hold, the nearest one: it refuses
/// others, such as the 5.1 with side speakers of many films (S012-R6).
pub(crate) const OPUS_LAYOUTS: &str =
    "aformat=channel_layouts=mono|stereo|3.0|quad|5.0|5.1|6.1|7.1";

/// The bits a second of one sound stream in AAC or Opus at a quality, in
/// thousands; none leaves the encoder's own. Normal is what spec 012 has;
/// the others follow the channels, never below or above it (S018-R37).
fn sound_rate(codec: &str, quality: Quality, channels: u32) -> Option<u32> {
    let channels = channels.max(1);
    match (codec, quality) {
        ("aac", Quality::High) => Some((128 * channels).max(192)),
        ("aac", Quality::Small) => Some((48 * channels).min(192)),
        (_, Quality::High) => Some(96 * channels),
        (_, Quality::Normal) => None,
        (_, Quality::Small) => Some(32 * channels),
    }
}

/// The encoders, quality and muxer of a video format, for a file whose name
/// ends in `.part`, so the muxer is named. Each format names its encoders
/// (D-045), so an encoder no spec needs is never used. The colours are the
/// ones every player reads, and the index comes first in MP4 and MOV
/// (S012-R1 to R3). `info` gives the channels of each sound stream.
pub(crate) fn video_options(
    format: &str,
    quality: Quality,
    info: Option<&MediaInfo>,
) -> Vec<String> {
    let pick = |high: &str, normal: &str, small: &str| match quality {
        Quality::High => high.to_owned(),
        Quality::Normal => normal.to_owned(),
        Quality::Small => small.to_owned(),
    };
    let mut options: Vec<String> = ["-pix_fmt", "yuv420p", "-crf"].map(String::from).into();
    let mut add = |more: &[&str]| options.extend(more.iter().map(|option| (*option).to_owned()));
    let sound = match format {
        "webm" => {
            add(&[&pick("24", "31", "40"), "-b:v", "0", "-row-mt", "1"]);
            add(&["-cpu-used", "4", "-c:v", "libvpx-vp9", "-c:a", "libopus"]);
            add(&["-f", "webm"]);
            Some("opus")
        }
        "mkv" => {
            add(&[&pick("16", "20", "26"), "-q:a", &pick("7", "5", "2")]);
            add(&["-c:v", "libx264", "-c:a", "libvorbis", "-f", "matroska"]);
            None
        }
        "mp4" | "mov" => {
            add(&[&pick("16", "20", "26"), "-movflags", "+faststart"]);
            if quality == Quality::Normal {
                add(&["-b:a", "192k"]);
            }
            add(&["-c:v", "libx264", "-c:a", "aac", "-f", format]);
            Some("aac")
        }
        _ => unreachable!("the format is checked first"),
    };
    if let (Some(codec), Some(info)) = (sound, info) {
        let streams = info.streams.iter().filter(|stream| stream.kind == "audio");
        for (at, stream) in streams.enumerate() {
            if let Some(rate) = sound_rate(codec, quality, stream.channels.unwrap_or(2)) {
                add(&[&format!("-b:a:{at}"), &format!("{rate}k")]);
            }
        }
    }
    options
}

/// How a run looks at the file before writing the format: the filters of the
/// steps of spec 018, and what "Convert to" was told. The default is a plain
/// conversion (specs 011 to 013).
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    /// Filters of the picture and of the sound, before the format's own.
    pub(crate) picture: Vec<String>,
    pub(crate) sound: Vec<String>,
    pub(crate) mute: bool,
    /// Only the first picture stream is written.
    pub(crate) first_picture: bool,
    pub(crate) quality: Quality,
    /// Frames a second and long side of a video made an animation.
    pub(crate) rate: Option<f64>,
    pub(crate) side: Option<u32>,
    /// The filters above already set the rate.
    pub(crate) rate_set: bool,
}

impl Look {
    /// The most frames a second of a video made an animation (S013-R1, R2,
    /// S018-R17).
    pub(crate) fn animation_rate(&self, format: &str) -> f64 {
        self.rate
            .unwrap_or(if format == "gif" { 15.0 } else { 20.0 })
    }

    /// The filters that limit a video turned into an animation: its rate and
    /// its long side, never more than it has.
    fn limits(&self, info: &MediaInfo, format: &str) -> Vec<String> {
        let side = self.side.unwrap_or(if format == "gif" { 640 } else { 800 });
        let rate = self.animation_rate(format);
        let slow = info
            .pictures()
            .find_map(|stream| stream.frame_rate)
            .is_some_and(|found| found <= rate);
        let mut filters = Vec::new();
        if !slow && !self.rate_set {
            filters.push(format!("fps={rate}"));
        }
        filters.push(format!(
            "scale=w='min({side},iw)':h='min({side},ih)':force_original_aspect_ratio=decrease"
        ));
        filters
    }
}

/// The options that write a format into a file whose name ends in `.part`.
pub(crate) fn format_options(
    info: &MediaInfo,
    kind: InputKind,
    format: &str,
    look: &Look,
) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    let mut add = |more: &[&str]| options.extend(more.iter().map(|option| (*option).to_owned()));
    let mut picture = look.picture.clone();
    // A picture that may hold transparency.
    let clear = matches!(kind, InputKind::Image | InputKind::Animation);
    if matches!(format, "mp4" | "webm" | "mov" | "mkv") {
        // Every picture stream that is not an attached cover, and every
        // sound stream; subtitles, data and attachments are left out.
        let pictures = if look.first_picture { "0:V:0" } else { "0:V?" };
        add(&["-map", pictures]);
        if !look.mute {
            add(&["-map", "0:a?"]);
        }
        if clear {
            picture.push(ON_WHITE.to_owned());
        }
        if kind != InputKind::Audio {
            picture.push(EVEN.to_owned());
            add(&["-vf", &picture.join(",")]);
        }
        if look.mute {
            add(&["-an"]);
        } else {
            let mut sound = look.sound.clone();
            if format == "webm" {
                sound.push(OPUS_LAYOUTS.to_owned());
            }
            if info.has_sound() && !sound.is_empty() {
                add(&["-af", &sound.join(",")]);
            }
        }
        options.extend(video_options(
            format,
            look.quality,
            (!look.mute).then_some(info),
        ));
        return options;
    }
    // One picture stream; no sound in a picture format.
    add(&["-map", "0:V:0", "-an"]);
    let pick = |high: &'static str, normal: &'static str, small: &'static str| match look.quality {
        Quality::High => high,
        Quality::Normal => normal,
        Quality::Small => small,
    };
    match format {
        "gif" => {
            if kind == InputKind::Video {
                picture.extend(look.limits(info, format));
            }
            picture.push(PALETTE.to_owned());
            add(&["-vf", &picture.join(","), "-loop", "0"]);
            if kind != InputKind::Video {
                add(&WHOLE_FRAMES);
            }
            add(&["-c:v", "gif", "-f", "gif"]);
        }
        "webp" => {
            if kind == InputKind::Video {
                picture.extend(look.limits(info, format));
            }
            if !picture.is_empty() {
                add(&["-vf", &picture.join(",")]);
            }
            let quality = if kind == InputKind::Image {
                pick("95", "90", "70")
            } else {
                pick("90", "75", "50")
            };
            add(&["-quality", quality, "-loop", "0"]);
            add(&["-c:v", "libwebp_anim", "-f", "webp"]);
        }
        // The first frame, written to the one file named.
        "png" => {
            if !picture.is_empty() {
                add(&["-vf", &picture.join(",")]);
            }
            add(&["-frames:v", "1", "-update", "1"]);
            add(&["-c:v", "png", "-f", "image2"]);
        }
        "jpg" => {
            add(&["-frames:v", "1", "-update", "1"]);
            if look.quality == Quality::High {
                // The encoder goes no finer than 2 unless it is told.
                add(&["-qmin", "1"]);
            }
            add(&["-q:v", pick("1", "2", "6")]);
            if clear {
                picture.push(ON_WHITE.to_owned());
            }
            if !picture.is_empty() {
                add(&["-vf", &picture.join(",")]);
            }
            add(&["-c:v", "mjpeg", "-f", "image2"]);
        }
        _ => unreachable!("the format is checked first"),
    }
    options
}

/// What a finished GIF still needs when it was not made of a video: its
/// frames marked to be cleared, since they may hold transparency.
pub(crate) fn finish_gif(kind: InputKind, format: &str, part: &Path) -> Result<(), StepError> {
    if format == "gif" && kind != InputKind::Video {
        clear_between_frames(part)?;
    }
    Ok(())
}

/// The arguments FFmpeg is run with to convert `input` into `part`.
pub fn arguments(
    input: &Path,
    info: &MediaInfo,
    kind: InputKind,
    format: &str,
    part: &Path,
    threads: usize,
) -> Vec<OsString> {
    run_arguments(
        input,
        info.read_as_image_sequence(),
        &[],
        &format_options(info, kind, format, &Look::default()),
        part,
        threads,
    )
}

/// The arguments of one run from `input` into `part`: local files only,
/// names read as they are (S005-R11), progress on its output (R6), at most
/// `threads` threads. `reading` says how to read an input that does not say
/// what it is.
pub(crate) fn run_arguments(
    input: &Path,
    image_sequence: bool,
    reading: &[String],
    options: &[String],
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
    protect_input(&mut args, image_sequence);
    args.extend(reading.iter().map(Into::into));
    args.push("-i".into());
    args.push(file_url(input));
    args.extend(options.iter().map(Into::into));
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

    write(step, cx, &OutputRequest::new(format), |part| {
        let args = arguments(input, &info, kind, format, part, threads);
        encode(programs, args, info.duration, input, part, cx, &|done| done)?;
        finish_gif(kind, format, part)
    })
}

/// Makes the step's file with `make`, which is given the unfinished file's
/// path, and gives it its place by spec 004's rules.
pub(crate) fn write(
    step: &StepRun,
    cx: &StepContext,
    request: &OutputRequest,
    make: impl FnOnce(&Path) -> Result<(), StepError>,
) -> Result<PathBuf, StepError> {
    // The file only feeds another step: a scratch file, never named.
    if !step.is_final {
        let part = cx.scratch(request)?.path;
        make(&part)?;
        return Ok(part);
    }
    let mut output = cx.output(request)?;
    // FFmpeg writes the file by its path.
    output.close();
    make(output.part())?;
    cx.progress(Progress::Percent(100.0));
    cx.finish(output)
}

/// One run of FFmpeg that writes `part`; `share` places its 0 to 100 in the
/// step's own progress.
pub(crate) fn encode(
    programs: &Programs,
    args: Vec<OsString>,
    duration: Option<f64>,
    input: &Path,
    part: &Path,
    cx: &StepContext,
    share: &dyn Fn(f64) -> f64,
) -> Result<(), StepError> {
    let mut command = Command::new(&programs.ffmpeg);
    command.args(args);
    let report = |progress| {
        cx.progress(match progress {
            Progress::Percent(done) => Progress::Percent(share(done)),
            Progress::Working => Progress::Working,
        });
    };
    report(match duration {
        Some(_) => Progress::Percent(0.0),
        None => Progress::Working,
    });
    let ended = cx.child(command)?.run_raw(|line| {
        if let Some(progress) = progress_of(line, duration) {
            report(progress);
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
    Ok(())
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
                "-map 0:V? -map 0:a? -vf scale=trunc(iw/2)*2:trunc(ih/2)*2 -pix_fmt yuv420p -crf 20 -q:a 5 -c:v libx264 -c:a libvorbis -f matroska"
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
            audio.contains("-map 0:V? -map 0:a? -pix_fmt yuv420p -crf 20 -movflags +faststart -b:a 192k -c:v libx264 -c:a aac -f mp4"),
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
        assert!(
            gif.contains("-map 0:V:0 -an -vf split") && gif.contains("-c:v gif -f gif"),
            "{gif}"
        );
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
