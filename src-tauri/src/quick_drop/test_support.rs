//! Test engines and helpers for Quick Drop's tests.
//!
//! - [`FakeProbe`] runs `media.probe` as told by each file's name: `hang…`
//!   runs until stopped, `slow…` answers after `slow_ms`, `text…` is
//!   refused as FFmpeg refuses a text file; any other name answers by its
//!   extension (`.mp4` a video with sound, `.png` and `.jpg` a still
//!   picture, `.gif` an animation, `.wav` sound). Its availability is set
//!   by the test, `checking` included; `broken` makes every read fail as a
//!   program that stopped or did not start.
//! - [`FakeConvert`] runs `media.convert`, writing a small file where the
//!   engine's output rules put it; by what the source's name holds: `gated` waits
//!   until the test opens the gate, `long` runs until cancelled, `fail`
//!   fails with "other" while `failing` is set, `locked` cannot write
//!   unless given a destination, `nowhere` cannot write anywhere.
//! - Pickers and an opener that record what they were asked.
//! - [`gated_list`] lists as the app does, but holds an item whose name
//!   starts with `blocked` until the test opens its gate.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mediapp_engine::workflow::{
    CapabilityDescription, Files, Kind, Literal, Port, SettingDescription, SettingType,
    Unavailable, UnavailableCode,
};
use mediapp_engine::{
    Config as QueueConfig, Engine, Limits, OutputRequest, Outputs, Queue, Reason, Registry,
    StepContext, StepError, StepRun, Value,
};
use mediapp_ffmpeg::{
    CONVERT, CROP, EDIT, FORMATS, JOIN, MUTE, MediaInfo, PROBE, SPEED, Steps, StreamInfo,
};

use super::taking;
use super::{Config, ListFiles, Notice, Opener, Parts, Pickers, QuickDrop, Waiting};

/// A spec time bound, widened on CI runners, as the engine's tests do.
pub fn bound(ms: u64) -> Duration {
    let factor = if std::env::var_os("CI").is_some() {
        3
    } else {
        1
    };
    Duration::from_millis(ms * factor)
}

pub fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("mediapp-quick-drop-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is created");
    dir
}

/// Makes files with these names in the folder, holding their names.
pub fn files(dir: &Path, names: &[&str]) -> Vec<PathBuf> {
    names
        .iter()
        .map(|name| {
            let path = dir.join(name);
            std::fs::write(&path, name).unwrap();
            path
        })
        .collect()
}

/// Waits until `found` gives something.
pub fn wait_for<T>(within: Duration, what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = found() {
            return value;
        }
        assert!(
            start.elapsed() < within,
            "{what} did not happen within {within:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn stream(kind: &str, codec: &str, several_frames: bool) -> StreamInfo {
    StreamInfo {
        kind: kind.into(),
        codec: codec.into(),
        several_frames,
        ..StreamInfo::default()
    }
}

/// What the fake probe answers for a name.
pub fn info_for(path: &Path) -> MediaInfo {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let (container, streams) = match extension.as_str() {
        "png" => ("png_pipe", vec![stream("video", "png", false)]),
        "jpg" => ("jpeg_pipe", vec![stream("video", "mjpeg", false)]),
        "gif" => ("gif", vec![stream("video", "gif", true)]),
        "wav" => ("wav", vec![stream("audio", "pcm_s16le", false)]),
        _ => (
            "mov,mp4,m4a,3gp,3g2,mj2",
            vec![stream("video", "h264", true), stream("audio", "aac", false)],
        ),
    };
    MediaInfo {
        duration: None,
        container: container.into(),
        streams,
        start: None,
    }
}

fn name_of(step: &StepRun) -> String {
    match step.inputs.get("file") {
        Some(Value::File(path)) => path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// Waits `ms`, or until the step is cancelled; true when cancelled.
fn wait_or_cancel(cx: &StepContext, ms: u64) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        if cx.cancelled() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    cx.cancelled()
}

/// Runs `media.probe` as each file's name tells.
pub struct FakeProbe {
    capabilities: Vec<CapabilityDescription>,
    available: Mutex<Result<(), Unavailable>>,
    pub slow_ms: AtomicUsize,
    /// Reads running now, and the most at once.
    running: AtomicUsize,
    pub most: AtomicUsize,
    pub runs: AtomicUsize,
    /// Reads of `hang…` files that ended because they were stopped.
    pub stopped: AtomicUsize,
    /// When set, every read fails with this reason, as when the program
    /// stopped (`EngineStopped`) or did not start (`Other`).
    pub broken: Mutex<Option<Reason>>,
}

impl FakeProbe {
    pub fn new() -> Self {
        let mut probe = CapabilityDescription::new(PROBE);
        probe.inputs = vec![Port::file("file", Kind::Video, Files::One)];
        probe.results = vec![Port::value("info", Kind::Text)];
        FakeProbe {
            capabilities: vec![probe],
            available: Mutex::new(Ok(())),
            slow_ms: AtomicUsize::new(300),
            running: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
            runs: AtomicUsize::new(0),
            stopped: AtomicUsize::new(0),
            broken: Mutex::new(None),
        }
    }

    pub fn set_available(&self, code: Option<UnavailableCode>) {
        *self.available.lock().unwrap() = match code {
            None => Ok(()),
            Some(code) => Err(Unavailable::new(code, format!("{code:?}"))),
        };
    }
}

impl Engine for FakeProbe {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _capability: &str) -> Result<(), Unavailable> {
        self.available.lock().unwrap().clone()
    }

    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let now = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        let answer = self.answer(step, cx);
        self.running.fetch_sub(1, Ordering::SeqCst);
        answer
    }
}

impl FakeProbe {
    fn answer(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        if let Some(reason) = *self.broken.lock().unwrap() {
            return Err(StepError::new(
                reason,
                "the engine program ffprobe did not start",
            ));
        }
        let name = name_of(step);
        if name.starts_with("hang") {
            while !cx.cancelled() {
                std::thread::sleep(Duration::from_millis(5));
            }
            self.stopped.fetch_add(1, Ordering::SeqCst);
            return Err(StepError::cancelled());
        }
        if name.starts_with("slow")
            && wait_or_cancel(cx, self.slow_ms.load(Ordering::SeqCst) as u64)
        {
            return Err(StepError::cancelled());
        }
        if name.starts_with("text") {
            return Err(StepError::new(Reason::CannotRead, "file cannot be read"));
        }
        let Some(Value::File(path)) = step.inputs.get("file") else {
            return Err(StepError::new(Reason::Other, "no file"));
        };
        let json = serde_json::to_string(&info_for(path)).unwrap();
        Ok(Outputs::from([("info".to_owned(), Value::Text(json))]))
    }
}

/// The settings of a capability as the FFmpeg engine describes them.
fn real_settings(capability: &str) -> Vec<SettingDescription> {
    mediapp_ffmpeg::descriptions()
        .into_iter()
        .find(|description| description.id == capability)
        .expect("the engine has it")
        .settings
}

/// Runs `media.convert` as each source's name tells.
pub struct FakeConvert {
    capabilities: Vec<CapabilityDescription>,
    available: Mutex<Result<(), Unavailable>>,
    pub failing: AtomicBool,
    pub gate: AtomicBool,
}

impl FakeConvert {
    pub fn new() -> Self {
        FakeConvert::with_formats(&FORMATS)
    }

    /// An engine whose `format` setting accepts only these formats.
    pub fn with_formats(formats: &[&str]) -> Self {
        let mut convert = CapabilityDescription::new(CONVERT);
        convert.inputs = vec![Port::file("file", Kind::Video, Files::One)];
        convert.results = vec![Port::file("file", Kind::Video, Files::One)];
        convert.settings = vec![SettingDescription {
            name: "format".into(),
            value: SettingType::Text {
                one_of: Some(formats.iter().map(|format| (*format).to_owned()).collect()),
            },
            default: Literal::Text(formats[0].into()),
            secret: false,
        }];
        // The other actions, as far as Quick Drop needs them.
        let mut capabilities = vec![convert];
        for capability in [SPEED, MUTE, CROP, EDIT] {
            let mut edit = CapabilityDescription::new(capability);
            edit.inputs = vec![Port::file("file", Kind::Video, Files::One)];
            edit.results = vec![Port::file("file", Kind::Video, Files::One)];
            if capability == EDIT {
                edit.settings = real_settings(EDIT);
            }
            capabilities.push(edit);
        }
        let mut join = CapabilityDescription::new(JOIN);
        join.inputs = vec![Port::file("files", Kind::Video, Files::Several)];
        join.results = vec![Port::file("file", Kind::Video, Files::One)];
        join.settings = real_settings(JOIN);
        capabilities.push(join);
        FakeConvert {
            capabilities,
            available: Mutex::new(Ok(())),
            failing: AtomicBool::new(true),
            gate: AtomicBool::new(false),
        }
    }

    pub fn set_available(&self, code: Option<UnavailableCode>) {
        *self.available.lock().unwrap() = match code {
            None => Ok(()),
            Some(code) => Err(Unavailable::new(code, format!("{code:?}"))),
        };
    }
}

impl Engine for FakeConvert {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _capability: &str) -> Result<(), Unavailable> {
        self.available.lock().unwrap().clone()
    }

    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        let name = name_of(step);
        let source = match (step.inputs.get("file"), step.inputs.get("files")) {
            (Some(Value::File(source)), _) => source,
            (_, Some(Value::Files(sources))) => &sources[0],
            _ => return Err(StepError::new(Reason::Other, "no file")),
        };
        let folder = match &step.destination {
            Some(folder) => folder.clone(),
            None => source.parent().unwrap_or(Path::new(".")).to_path_buf(),
        };
        let cannot_write =
            || StepError::new(Reason::CannotWrite, "cannot write to the folder").with_file(&folder);
        if name.contains("gated") {
            while !self.gate.load(Ordering::SeqCst) {
                if cx.cancelled() {
                    return Err(StepError::cancelled());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        if name.contains("long") && wait_or_cancel(cx, 60_000) {
            return Err(StepError::cancelled());
        }
        if name.contains("fail") && self.failing.load(Ordering::SeqCst) {
            return Err(StepError::new(Reason::Other, "it failed").with_file(source));
        }
        if name.contains("nowhere") || (name.contains("locked") && step.destination.is_none()) {
            return Err(cannot_write());
        }
        // The output's path and name come from the engine's rules (S004).
        let steps = Steps::from_settings(&step.settings).unwrap_or_default();
        let suffix = steps.suffix();
        let mut format = step.text("format").unwrap_or("mp4");
        if step.capability == EDIT && steps.convert.is_none() {
            format = "mp4";
        }
        let mut request = OutputRequest::new(format).suffix(&suffix);
        if let Some(name) = step.text("name") {
            request = request.named(name);
        }
        let mut output = cx.output(&request)?;
        output
            .file()
            .and_then(|file| {
                use std::io::Write;
                file.write_all(b"converted")
            })
            .map_err(|error| StepError::new(Reason::of_write(&error), error.to_string()))?;
        output.close();
        let made = cx.finish(output)?;
        Ok(Outputs::from([("file".to_owned(), Value::File(made))]))
    }
}

/// Lists as the app does; an item whose name starts with `blocked` is
/// listed only once `gate` is set, as a folder on a dead network share.
pub fn gated_list(gate: Arc<AtomicBool>) -> ListFiles {
    Arc::new(move |items, batch| {
        let mut found = 0;
        for item in items {
            let blocked = item
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("blocked"));
            while blocked && !gate.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            found += taking::list(std::slice::from_ref(item), &mut *batch);
        }
        found
    })
}

/// Pickers that answer as the test told them, and count their calls.
#[derive(Default)]
pub struct FakePickers {
    pub files: Mutex<VecDeque<Option<Vec<PathBuf>>>>,
    pub folders: Mutex<VecDeque<Option<PathBuf>>>,
    pub asked: AtomicUsize,
}

impl Pickers for FakePickers {
    fn files(&self, done: Box<dyn FnOnce(Option<Vec<PathBuf>>) + Send>) {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let answer = self.files.lock().unwrap().pop_front().flatten();
        done(answer);
    }

    fn folder(&self, done: Box<dyn FnOnce(Option<PathBuf>) + Send>) {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let answer = self.folders.lock().unwrap().pop_front().flatten();
        done(answer);
    }
}

/// An opener that records what it was given; `reveal` fails when told.
#[derive(Default)]
pub struct FakeOpener {
    pub calls: Mutex<Vec<(String, PathBuf)>>,
    pub reveal_fails: AtomicBool,
}

impl Opener for FakeOpener {
    fn open(&self, path: &Path) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(("open".into(), path.to_path_buf()));
        Ok(())
    }

    fn reveal(&self, path: &Path) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push(("reveal".into(), path.to_path_buf()));
        if self.reveal_fails.load(Ordering::SeqCst) {
            Err("the file manager cannot select a file".into())
        } else {
            Ok(())
        }
    }
}

/// Quick Drop with fake engines, pickers and opener, its notices kept.
pub struct Harness {
    pub quick_drop: Arc<QuickDrop>,
    pub queue: Arc<Queue>,
    pub probe: Arc<FakeProbe>,
    pub convert: Arc<FakeConvert>,
    pub pickers: Arc<FakePickers>,
    pub opener: Arc<FakeOpener>,
    pub close_open: Arc<AtomicBool>,
    pub notices: Arc<Mutex<Vec<Notice>>>,
}

/// The configuration of the tests: the app's values, with a pool of four.
pub fn config() -> Config {
    Config {
        pool: 4,
        ..Config::default()
    }
}

pub fn harness(config: Config) -> Harness {
    let probe = Arc::new(FakeProbe::new());
    let convert = Arc::new(FakeConvert::new());
    let mut registry = Registry::new();
    registry.register(probe.clone());
    registry.register(convert.clone());
    harness_with(registry, config, probe, convert)
}

pub fn harness_with(
    registry: Registry,
    config: Config,
    probe: Arc<FakeProbe>,
    convert: Arc<FakeConvert>,
) -> Harness {
    let queue = Arc::new(Queue::start(
        registry,
        QueueConfig {
            limits: Limits {
                processor: 8,
                graphics: 1,
                network: 4,
            },
            progress_every: Duration::from_millis(20),
            ..QueueConfig::default()
        },
    ));
    let pickers = Arc::new(FakePickers::default());
    let opener = Arc::new(FakeOpener::default());
    let close_open = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&close_open);
    let quick_drop = QuickDrop::start(
        Arc::clone(&queue),
        config,
        Parts {
            close_open: Box::new(move || asked.load(Ordering::SeqCst)),
            pickers: pickers.clone(),
            opener: opener.clone(),
        },
    );
    let notices = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&notices);
    quick_drop.watch(move |notice| kept.lock().unwrap().push(notice));
    Harness {
        quick_drop,
        queue,
        probe,
        convert,
        pickers,
        opener,
        close_open,
        notices,
    }
}

impl Harness {
    /// Every `waiting` notice so far.
    pub fn waitings(&self) -> Vec<Waiting> {
        self.notices
            .lock()
            .unwrap()
            .iter()
            .filter_map(|notice| match notice {
                Notice::Waiting(waiting) => Some(waiting.clone()),
                _ => None,
            })
            .collect()
    }

    /// Waits until every waiting file is read, and gives the state then.
    pub fn read_all(&self, total: usize) -> Waiting {
        wait_for(bound(10_000), "reading every file", || {
            let waiting = self.quick_drop.snapshot().waiting;
            (waiting.total == total && !waiting.reading).then_some(waiting)
        })
    }

    /// The notices of a kind, in order.
    pub fn all<T>(&self, pick: impl Fn(&Notice) -> Option<T>) -> Vec<T> {
        self.notices
            .lock()
            .unwrap()
            .iter()
            .filter_map(pick)
            .collect()
    }

    /// The jobs of a batch as the snapshot gives them, by slot.
    pub fn slots(&self, batch: u64) -> Vec<super::SlotView> {
        self.quick_drop
            .snapshot()
            .batches
            .into_iter()
            .find(|view| view.id == batch)
            .map(|view| view.slots)
            .unwrap_or_default()
    }

    /// Waits until every job of a batch has ended.
    pub fn batch_ended(&self, batch: u64) -> super::batches::BatchView {
        wait_for(bound(10_000), "the batch ending", || {
            self.quick_drop
                .snapshot()
                .batches
                .into_iter()
                .find(|view| view.id == batch && view.summary.is_some())
        })
    }

    /// Takes files and waits until all are read; gives the revision.
    pub fn take_and_read(&self, paths: &[PathBuf]) -> Waiting {
        self.quick_drop.take(paths.to_vec());
        self.read_all(paths.len())
    }
}
