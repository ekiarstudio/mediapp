//! The FFmpeg engine (spec 005): the capabilities `media.probe` and
//! `media.convert`, run by the FFmpeg build bundled with the app.
//!
//! - Finding the program: [`locate`] (S005-R1, N2). Windows uses the copy
//!   in the `ffmpeg` folder beside the app's executable and never one found
//!   on `PATH`; debug builds and tests also use the repository's copy, or
//!   the folder `MEDIAPP_FFMPEG_DIR` names.
//! - Checking it: at start, on a thread of its own, so that no submission
//!   waits; until the check ends, and if it fails, both capabilities are
//!   unavailable with the reason (S005-R3).
//! - Running it: through the engine's child helper in raw mode, below
//!   normal priority, with no window, tied to the app, and stopped by force
//!   on a cancel (S005-R7, R9). FFmpeg is started with `-nostdin`, so a
//!   cancel always ends it by force, 300 ms after it is asked to stop.
//! - Local files only: every input is an absolute `file:` path read with
//!   `-protocol_whitelist file`, and the image sequence reader is told
//!   `-pattern_type none` (S005-R11).
//! - Threads: each run gets an equal share of the processors among the
//!   processor steps the queue runs at once.

mod convert;
mod edit;
mod gif;
mod join;
mod locate;
mod probe;
mod space;
mod steps;
mod still;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_engine::workflow::{
    CapabilityDescription, Files, Kind, Literal, Number, Port, SettingDescription, SettingType,
    Unavailable, UnavailableCode,
};
use mediapp_engine::{Engine, Limits, Outputs, Reason, StepContext, StepError, StepRun, Value};

pub use convert::{FORMATS, allowed, classify, progress_of};
pub use edit::RATIOS;
pub use join::JOIN_FORMATS;
pub use locate::{
    BUNDLED_FOLDER, Expect, OVERRIDE_VAR, Pinned, Programs, Search, check, has_encoder, locate,
    pinned, reported_version, version_matches,
};
pub use probe::{InputKind, MediaInfo, StreamInfo};
pub use steps::{
    Area, Convert, Crop, Fit, Misfit, QUALITIES, Quality, SHAPES, Steps, TAKES, Trim, already_in,
    formats, kind, length, moves, own_format, picture_rate,
};

/// The capability that reads what a media file holds (S005-R4).
pub const PROBE: &str = "media.probe";

/// The capability that converts a file to another container (S005-R5).
pub const CONVERT: &str = "media.convert";

/// Changes a video's speed (spec 014).
pub const SPEED: &str = "media.speed";

/// Takes the sound out of a video (spec 015).
pub const MUTE: &str = "media.mute";

/// Crops a video to a shape (spec 016).
pub const CROP: &str = "media.crop";

/// Every step of a tool or a recipe on one file, in one run (spec 018).
pub const EDIT: &str = "media.edit";

/// One picture of a file at a moment, in text (S018-R10).
pub const STILL: &str = "media.still";

/// Joins images into an animation or a video (spec 017).
pub const JOIN: &str = "media.join";

/// The reason given while the programs are still being checked.
pub const CHECKING: &str = "FFmpeg is still being checked; try again in a moment";

/// The threads one FFmpeg run gets: the processors shared equally among
/// the processor steps the queue runs at once, at least one.
pub fn threads_for(logical_processors: usize, limits: &Limits) -> usize {
    (logical_processors / limits.processor.max(1)).max(1)
}

/// Where the programs check stands.
#[derive(Clone, Debug)]
enum State {
    Checking,
    Ready(Programs),
    Unavailable(Unavailable),
}

#[derive(Debug)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The FFmpeg engine.
pub struct FfmpegEngine {
    capabilities: Vec<CapabilityDescription>,
    shared: Arc<Shared>,
    threads: usize,
}

impl FfmpegEngine {
    /// The engine as the app runs it: it looks where this app looks, expects
    /// what this system needs, and shares this computer's processors.
    pub fn start() -> FfmpegEngine {
        let logical = thread::available_parallelism().map_or(1, |count| count.get());
        FfmpegEngine::with(
            Search::this_app(),
            Expect::this_system(),
            threads_for(logical, &Limits::for_this_computer()),
        )
    }

    /// An engine that looks and checks as told. The check starts at once on
    /// a thread of its own.
    pub fn with(search: Search, expect: Expect, threads: usize) -> FfmpegEngine {
        FfmpegEngine::checked_by(threads, move || {
            let programs = locate::locate_coded(&search)?;
            locate::check_coded(&programs, &expect)?;
            Ok(programs)
        })
    }

    fn checked_by(
        threads: usize,
        check: impl FnOnce() -> Result<Programs, Unavailable> + Send + 'static,
    ) -> FfmpegEngine {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::Checking),
            changed: Condvar::new(),
        });
        let checker = Arc::clone(&shared);
        let started = thread::Builder::new()
            .name("mediapp-ffmpeg-check".into())
            .spawn(move || {
                let state = match check() {
                    Ok(programs) => State::Ready(programs),
                    Err(why) => State::Unavailable(why),
                };
                *checker.state() = state;
                checker.changed.notify_all();
            });
        if let Err(error) = started {
            *shared.state() = State::Unavailable(Unavailable::new(
                UnavailableCode::Other,
                format!("FFmpeg could not be checked: {error}"),
            ));
        }
        FfmpegEngine {
            capabilities: descriptions(),
            shared,
            threads: threads.max(1),
        }
    }

    /// The threads each run gets.
    pub fn threads(&self) -> usize {
        self.threads
    }

    /// The programs, once the check has found them right.
    pub fn programs(&self) -> Result<Programs, Unavailable> {
        match &*self.shared.state() {
            State::Ready(programs) => Ok(programs.clone()),
            State::Checking => Err(Unavailable::new(UnavailableCode::Checking, CHECKING)),
            State::Unavailable(why) => Err(why.clone()),
        }
    }

    /// Waits until the check has ended, at most `within`, and gives what
    /// [`FfmpegEngine::programs`] gives then.
    pub fn wait_checked(&self, within: Duration) -> Result<Programs, Unavailable> {
        let deadline = Instant::now() + within;
        let mut state = self.shared.state();
        while matches!(*state, State::Checking) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = self
                .shared
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
        drop(state);
        self.programs()
    }
}

/// Every capability of this engine, as it describes them.
pub fn descriptions() -> Vec<CapabilityDescription> {
    // The workflow format gives a port one kind; "video" stands for any
    // media file here: a video, an animation, an image or sound.
    let media = |name: &str| Port::file(name, Kind::Video, Files::One);

    let mut probe = CapabilityDescription::new(PROBE);
    probe.inputs = vec![media("file")];
    probe.results = vec![Port::value("info", Kind::Text)];

    let mut convert = CapabilityDescription::new(CONVERT);
    convert.inputs = vec![media("file")];
    convert.results = vec![media("file")];
    convert.settings = vec![choice("format", &FORMATS)];

    let edit = |name: &str, settings: Vec<SettingDescription>| {
        let mut edit = CapabilityDescription::new(name);
        edit.inputs = vec![media("file")];
        edit.results = vec![media("file")];
        edit.settings = settings;
        edit
    };
    let speed = SettingDescription {
        name: "speed".into(),
        // What FFmpeg's sound filter takes in one go, and no faster than
        // anyone can follow.
        value: SettingType::Number {
            min: Some(0.5),
            max: Some(100.0),
        },
        default: Literal::Number(2.into()),
        secret: false,
    };
    let name = SettingDescription {
        name: "name".into(),
        value: SettingType::Text { one_of: None },
        default: Literal::Text(String::new()),
        secret: false,
    };
    let number = |name: &str, min: f64, max: f64, default: f64| SettingDescription {
        name: name.into(),
        value: SettingType::Number {
            min: Some(min),
            max: Some(max),
        },
        default: Literal::Number(Number::from_f64(default).expect("a plain number")),
        secret: false,
    };
    let mut still = CapabilityDescription::new(STILL);
    still.inputs = vec![media("file")];
    still.results = vec![Port::value("picture", Kind::Text)];
    still.settings = vec![number("at", 0.0, 1e9, 0.0)];
    let mut there = name.clone();
    there.name = "steps".into();
    // A 0 is "the end of the file" or "spec 013's", which the limits of a
    // setting cannot say apart from the values refused: `Steps::check` does.
    let steps = vec![
        there,
        choice("takes", &TAKES),
        number("start", 0.0, 1e9, 0.0),
        number("end", 0.0, 1e9, 0.0),
        choice("shape", &SHAPES),
        number("x", 0.0, 1.0, 0.5),
        number("y", 0.0, 1.0, 0.5),
        number("width", 0.0, 1.0, 1.0),
        number("height", 0.0, 1.0, 1.0),
        number("speed", 0.1, 10.0, 2.0),
        choice("format", &FORMATS),
        choice("quality", &QUALITIES),
        number("rate", 0.0, 50.0, 0.0),
        number("side", 0.0, 16384.0, 0.0),
    ];
    let seconds = number("seconds", 0.02, 60.0, 0.5);
    let quality = choice("quality", &QUALITIES);
    let mut join = edit(
        JOIN,
        vec![choice("format", &JOIN_FORMATS), name, seconds, quality],
    );
    join.inputs = vec![Port::file("files", Kind::Video, Files::Several)];
    vec![
        probe,
        convert,
        edit(SPEED, vec![speed]),
        edit(MUTE, Vec::new()),
        edit(CROP, vec![choice("ratio", &RATIOS)]),
        edit(EDIT, steps),
        still,
        join,
    ]
}

/// A text setting that takes one of these values, the first by default.
fn choice(name: &str, values: &[&str]) -> SettingDescription {
    SettingDescription {
        name: name.into(),
        value: SettingType::Text {
            one_of: Some(values.iter().map(|value| (*value).to_owned()).collect()),
        },
        default: Literal::Text(values[0].into()),
        secret: false,
    }
}

impl Engine for FfmpegEngine {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _capability: &str) -> Result<(), Unavailable> {
        self.programs().map(|_| ())
    }

    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        let programs = self
            .programs()
            .map_err(|unavailable| StepError::new(Reason::Other, unavailable.reason))?;
        if step.capability == JOIN {
            let images = match step.inputs.get("files") {
                Some(Value::Files(given)) => given
                    .iter()
                    .map(|path| readable(path))
                    .collect::<Result<Vec<_>, _>>()?,
                _ => return Err(StepError::new(Reason::Other, "the step was given no files")),
            };
            let path = join::run(&programs, self.threads, step, cx, &images)?;
            return Ok(BTreeMap::from([("file".to_owned(), Value::File(path))]));
        }
        let input = input_file(step)?;
        match step.capability.as_str() {
            PROBE => {
                let info = probe::probe(&programs, &input, cx)?;
                let json = serde_json::to_string(&info).map_err(|error| {
                    StepError::new(
                        Reason::Other,
                        format!("the answer cannot be written: {error}"),
                    )
                })?;
                Ok(BTreeMap::from([("info".to_owned(), Value::Text(json))]))
            }
            CONVERT => {
                let path = convert::run(&programs, self.threads, step, cx, &input)?;
                Ok(BTreeMap::from([("file".to_owned(), Value::File(path))]))
            }
            STILL => {
                let picture = still::run(&programs, step, cx, &input)?;
                Ok(BTreeMap::from([(
                    "picture".to_owned(),
                    Value::Text(picture),
                )]))
            }
            EDIT | SPEED | MUTE | CROP => {
                let path = edit::run(&programs, self.threads, step, cx, &input)?;
                Ok(BTreeMap::from([("file".to_owned(), Value::File(path))]))
            }
            other => Err(StepError::new(
                Reason::Other,
                format!("the FFmpeg engine does not run {other}"),
            )),
        }
    }
}

/// The step's input file, as an absolute path, checked before any program
/// runs: a missing file is "file not found", one that cannot be opened or
/// is not a file is "file cannot be read" (S005-R8).
fn input_file(step: &StepRun) -> Result<PathBuf, StepError> {
    let Some(Value::File(given)) = step.inputs.get("file") else {
        return Err(StepError::new(Reason::Other, "the step was given no file"));
    };
    readable(given)
}

/// The absolute path of a file that exists and can be opened (S005-R8).
fn readable(given: &Path) -> Result<PathBuf, StepError> {
    let path = std::path::absolute(given).map_err(|error| {
        StepError::new(Reason::of_read(&error), format!("{error}")).with_file(given)
    })?;
    let opened = File::open(&path).and_then(|file| file.metadata());
    match opened {
        Ok(metadata) if metadata.is_file() => Ok(path),
        Ok(_) => Err(
            StepError::new(Reason::CannotRead, "file cannot be read: it is not a file")
                .with_file(path),
        ),
        Err(error) => {
            let reason = Reason::of_read(&error);
            let what = match reason {
                Reason::FileNotFound => "file not found",
                _ => "file cannot be read",
            };
            Err(StepError::new(reason, format!("{what}: {error}")).with_file(path))
        }
    }
}

/// A path as FFmpeg's `file:` URL, made absolute, so that a name that
/// starts with `-` or holds `:` is never read as an option or a protocol
/// (S005-R11).
fn file_url(path: &Path) -> OsString {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut url = OsString::from("file:");
    url.push(path.as_os_str());
    url
}

/// The input options that keep a run to local files, and for the image
/// sequence reader, to the name as it is (S005-R11).
fn protect_input(args: &mut Vec<OsString>, image_sequence: bool) {
    args.push("-protocol_whitelist".into());
    args.push("file".into());
    if image_sequence {
        args.push("-pattern_type".into());
        args.push("none".into());
    }
}

/// Starts a program the way engine programs are started: below normal
/// priority and with no window (S005-R9), for the brief runs of the check.
fn quiet(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn programs() -> Programs {
        Programs {
            ffmpeg: PathBuf::from("ffmpeg"),
            ffprobe: PathBuf::from("ffprobe"),
        }
    }

    #[test]
    fn s005_r3_check_runs_in_background() {
        let (release, gate) = mpsc::channel::<()>();
        let engine = FfmpegEngine::checked_by(1, move || {
            let _ = gate.recv();
            Ok(programs())
        });
        // The check has not ended, and asking does not wait for it.
        let asked = Instant::now();
        let answer = engine.available(CONVERT);
        assert!(asked.elapsed() < Duration::from_millis(50));
        assert_eq!(
            answer,
            Err(Unavailable::new(UnavailableCode::Checking, CHECKING))
        );
        release.send(()).unwrap();
        assert_eq!(engine.wait_checked(Duration::from_secs(5)), Ok(programs()));
        assert_eq!(engine.available(PROBE), Ok(()));
    }

    #[test]
    fn s005_r3_failed_check_gives_its_reason() {
        let engine = FfmpegEngine::checked_by(1, || {
            Err(Unavailable::new(
                UnavailableCode::Missing,
                "FFmpeg was not found",
            ))
        });
        let unavailable = engine.wait_checked(Duration::from_secs(5)).unwrap_err();
        assert_eq!(unavailable.reason, "FFmpeg was not found");
        assert_eq!(engine.available(CONVERT), Err(unavailable));
    }

    #[test]
    fn s010_r14_unavailable_reason_has_a_code() {
        use mediapp_engine::workflow::Catalog;

        // While the check runs.
        let (release, gate) = mpsc::channel::<()>();
        let engine = FfmpegEngine::checked_by(1, move || {
            let _ = gate.recv();
            Ok(programs())
        });
        let checking = engine.available(PROBE).unwrap_err();
        assert_eq!(checking.code, UnavailableCode::Checking);
        assert_eq!(checking.reason, CHECKING);
        release.send(()).unwrap();

        let dir = std::env::temp_dir().join(format!("mediapp-codes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let windows = cfg!(windows);
        let name = |program: &str| {
            if windows {
                format!("{program}.exe")
            } else {
                program.to_owned()
            }
        };

        // Missing: nothing in the folder, through the engine as it starts.
        let empty = Search {
            override_dir: Some(dir.join("empty")),
            debug: true,
            windows,
            ..Search::default()
        };
        let missing = FfmpegEngine::with(empty, Expect::default(), 1)
            .wait_checked(Duration::from_secs(30))
            .unwrap_err();
        assert_eq!(missing.code, UnavailableCode::Missing, "{}", missing.reason);

        // Files in the programs' place that are not programs.
        let fake = dir.join("fake");
        std::fs::create_dir_all(&fake).unwrap();
        for program in ["ffmpeg", "ffprobe"] {
            std::fs::write(fake.join(name(program)), "not a program").unwrap();
        }
        let fake_programs = Programs {
            ffmpeg: fake.join(name("ffmpeg")),
            ffprobe: fake.join(name("ffprobe")),
        };
        let cannot_run = locate::check_coded(&fake_programs, &Expect::default()).unwrap_err();
        assert_eq!(
            cannot_run.code,
            UnavailableCode::CannotRun,
            "{}",
            cannot_run.reason
        );
        // Changed: not the pinned build's hash.
        let changed = Expect {
            hashes: vec![(name("ffmpeg"), "00".repeat(32))],
            ..Expect::default()
        };
        let changed = locate::check_coded(&fake_programs, &changed).unwrap_err();
        assert_eq!(changed.code, UnavailableCode::Changed, "{}", changed.reason);
        // A pinned library that is gone is missing.
        let gone = Expect {
            hashes: vec![("avcodec-63.dll".to_owned(), "00".repeat(32))],
            ..Expect::default()
        };
        let gone = locate::check_coded(&fake_programs, &gone).unwrap_err();
        assert_eq!(gone.code, UnavailableCode::Missing, "{}", gone.reason);

        // Another version, and anything else (here an encoder it lacks):
        // these need the real programs.
        match locate(&Search::this_app()) {
            Ok(real) => {
                let other_version = Expect {
                    version: Some("0.0.1".into()),
                    ..Expect::default()
                };
                let other_version = locate::check_coded(&real, &other_version).unwrap_err();
                assert_eq!(other_version.code, UnavailableCode::OtherVersion);
                let no_encoder = Expect {
                    encoders: vec!["no-such-encoder".into()],
                    ..Expect::default()
                };
                let other = locate::check_coded(&real, &no_encoder).unwrap_err();
                assert_eq!(other.code, UnavailableCode::Other, "{}", other.reason);
            }
            Err(why) => eprintln!("skipped the other-version and other codes: {why}"),
        }

        // No engine runs the capability.
        let registry = mediapp_engine::Registry::new();
        let none = registry.available(PROBE).unwrap_err();
        assert_eq!(none.code, UnavailableCode::NoEngine);

        // The codes as the interface reads them.
        let names: Vec<&str> = [
            UnavailableCode::Checking,
            UnavailableCode::Missing,
            UnavailableCode::CannotRun,
            UnavailableCode::OtherVersion,
            UnavailableCode::Changed,
            UnavailableCode::Other,
            UnavailableCode::NoEngine,
        ]
        .into_iter()
        .map(UnavailableCode::name)
        .collect();
        assert_eq!(
            names,
            [
                "checking",
                "missing",
                "cannot-run",
                "other-version",
                "changed",
                "other",
                "no-engine"
            ]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s005_r9_threads_capped_by_processor_limit() {
        let limits = mediapp_engine::limits_for(16);
        assert_eq!(threads_for(16, &limits), 2);
        assert_eq!(threads_for(1, &mediapp_engine::limits_for(1)), 1);
        let one = Limits {
            processor: 1,
            graphics: 1,
            network: 1,
        };
        assert_eq!(threads_for(8, &one), 8);
    }

    #[test]
    fn s005_r11_file_url_is_absolute() {
        let url = file_url(Path::new("-clip.mp4"));
        let text = url.to_string_lossy();
        let path = text.strip_prefix("file:").unwrap();
        assert!(Path::new(path).is_absolute(), "{text}");
        assert!(path.ends_with("-clip.mp4"));
    }
}
