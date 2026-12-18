//! Steps that exist only for automated checks (S003-R30). They are built
//! only with the `test-steps` feature, which only dev-dependencies turn on.
//!
//! Every capability takes `ms`, how long it works, in steps of 10 ms that
//! report progress and check for a cancel.
//!
//! - `test.wait`, `test.graphics`, `test.network`: wait, one per kind of
//!   work (`test.wait` declares none, so it is processor work); `mode` is
//!   `percent`, `working` or `backwards` (80 % for the first half, then
//!   20 %); the result `text` is the setting `text`.
//! - `test.join`: the result `text` is the inputs `first` and `second`
//!   joined.
//! - `test.count`: the result `text` is how many files the input `files`
//!   holds (several image files).
//! - `test.write`: reserves the file `path` and writes `content` to it;
//!   with `spell` set to `canonical` it reports the file canonicalised.
//! - `test.copy`: copies the input `file` into the folder `folder`, as
//!   `<name>.copy`.
//! - `test.output`: writes `content` to a file named by the context
//!   (S004), as the extension `ext` with the suffix `suffix` and, if
//!   `name` is set, that typed name. `mode` `final` reserves an output,
//!   works for `ms`, then finishes it; `scratch` writes a scratch file
//!   and reports it; `hold` reserves an output and waits for a cancel.
//!   Its input `file` is not read: the job's source names the output.
//! - `test.fail`: fails with `reason` (or panics for `panic`), naming
//!   `file` if given, after reserving and writing `path` if given. Its text
//!   holds the secret setting `secret`.
//! - `test.hang`: with `mode` `honour`, reserves `path` if given and runs
//!   until cancelled; with `ignore`, ignores the cancel for `ms`, then
//!   reserves and writes `path` if given and ends.
//!
//! [`ChildEngine`] runs `test.child` by starting the program
//! `mediapp-test-step` in the mode its setting `mode` names (see that
//! program), passing `ms`, `path`, `pids` and `text`.
//! It runs `test.child-raw` the same way through the raw mode (spec 005):
//! the result `text` is a JSON object with the `lines` the program wrote,
//! its exit `status` (a number, or null) and the end of its error output,
//! `errors`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_workflow::{
    CapabilityDescription, Files, Kind, Literal, Number, Port, SettingDescription, SettingType,
    Unavailable, UnavailableCode, Work,
};

use crate::{
    Engine, OutputRequest, Outputs, Progress, Reason, StepContext, StepError, StepRun, Value,
};

/// The test engine. Two of them can be registered in turn: they run the same
/// capabilities with the same results, and each counts its runs (S003-R2).
pub struct TestEngine {
    name: &'static str,
    capabilities: Vec<CapabilityDescription>,
    runs: AtomicUsize,
    unavailable: Mutex<Vec<String>>,
}

impl Default for TestEngine {
    fn default() -> Self {
        TestEngine::new()
    }
}

impl TestEngine {
    /// The first test engine.
    pub fn new() -> Self {
        TestEngine::named("first")
    }

    /// A second engine for the same capabilities.
    pub fn second() -> Self {
        TestEngine::named("second")
    }

    fn named(name: &'static str) -> Self {
        TestEngine {
            name,
            capabilities: descriptions(),
            runs: AtomicUsize::new(0),
            unavailable: Mutex::new(Vec::new()),
        }
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// How many steps it has run.
    pub fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }

    /// Reports a capability unavailable from now on, as if its program were
    /// missing.
    pub fn make_unavailable(&self, capability: &str) {
        self.unavailable
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push(capability.to_owned());
    }
}

fn number(value: f64) -> Literal {
    Literal::Number(Number::from_f64(value).expect("finite"))
}

fn text_setting(name: &str, default: &str) -> SettingDescription {
    SettingDescription {
        name: name.into(),
        value: SettingType::Text { one_of: None },
        default: Literal::Text(default.into()),
        secret: false,
    }
}

fn choice(name: &str, choices: &[&str]) -> SettingDescription {
    SettingDescription {
        name: name.into(),
        value: SettingType::Text {
            one_of: Some(choices.iter().map(|choice| (*choice).to_owned()).collect()),
        },
        default: Literal::Text(choices[0].into()),
        secret: false,
    }
}

fn ms() -> SettingDescription {
    SettingDescription {
        name: "ms".into(),
        value: SettingType::Number {
            min: Some(0.0),
            max: None,
        },
        default: number(0.0),
        secret: false,
    }
}

/// The reasons `test.fail` can be told to give, then `panic`.
pub const FAIL_REASONS: [(&str, Option<Reason>); 7] = [
    ("other", Some(Reason::Other)),
    ("file-not-found", Some(Reason::FileNotFound)),
    ("cannot-read", Some(Reason::CannotRead)),
    ("no-space", Some(Reason::NoSpace)),
    ("cannot-write", Some(Reason::CannotWrite)),
    ("engine-stopped", Some(Reason::EngineStopped)),
    ("panic", None),
];

fn descriptions() -> Vec<CapabilityDescription> {
    let text = || Port::value("text", Kind::Text);
    let image = |name: &str| Port::file(name, Kind::Image, Files::One);
    let waiting = |id: &str, work: Option<Work>| {
        let mut description = CapabilityDescription::new(id);
        description.results = vec![text()];
        description.settings = vec![
            ms(),
            choice("mode", &["percent", "working", "backwards"]),
            text_setting("text", ""),
        ];
        if let Some(work) = work {
            description.work = work;
        }
        description
    };

    let mut join = CapabilityDescription::new("test.join");
    join.inputs = vec![
        Port::value("first", Kind::Text),
        Port::value("second", Kind::Text),
    ];
    join.results = vec![text()];
    join.settings = vec![ms()];

    let mut count = CapabilityDescription::new("test.count");
    count.inputs = vec![Port::file("files", Kind::Image, Files::Several)];
    count.results = vec![text()];
    count.settings = vec![ms()];

    let mut write = CapabilityDescription::new("test.write");
    write.results = vec![image("file")];
    write.settings = vec![
        ms(),
        text_setting("path", ""),
        text_setting("content", "written"),
        text_setting("spell", ""),
    ];

    let mut copy = CapabilityDescription::new("test.copy");
    copy.inputs = vec![image("file")];
    copy.results = vec![image("file")];
    copy.settings = vec![ms(), text_setting("folder", "")];

    let mut output = CapabilityDescription::new("test.output");
    output.inputs = vec![image("file")];
    output.results = vec![image("file")];
    output.settings = vec![
        ms(),
        choice("mode", &["final", "scratch", "hold"]),
        text_setting("name", ""),
        text_setting("suffix", ""),
        text_setting("ext", "txt"),
        text_setting("content", "written"),
    ];

    let mut fail = CapabilityDescription::new("test.fail");
    let reasons: Vec<&str> = FAIL_REASONS.iter().map(|(name, _)| *name).collect();
    fail.settings = vec![
        ms(),
        choice("reason", &reasons),
        text_setting("path", ""),
        text_setting("file", ""),
        SettingDescription {
            secret: true,
            ..text_setting("secret", "")
        },
    ];

    let mut hang = CapabilityDescription::new("test.hang");
    hang.results = vec![text()];
    hang.settings = vec![
        ms(),
        choice("mode", &["honour", "ignore"]),
        text_setting("path", ""),
    ];

    vec![
        waiting("test.wait", None),
        waiting("test.graphics", Some(Work::Graphics)),
        waiting("test.network", Some(Work::Network)),
        join,
        count,
        write,
        copy,
        output,
        fail,
        hang,
    ]
}

impl Engine for TestEngine {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, capability: &str) -> Result<(), Unavailable> {
        let unavailable = self
            .unavailable
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if unavailable.iter().any(|name| name == capability) {
            Err(Unavailable::new(
                UnavailableCode::Missing,
                "its program is missing",
            ))
        } else {
            Ok(())
        }
    }

    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let ms = Duration::from_secs_f64(step.number("ms").unwrap_or(0.0) / 1000.0);
        let text = |name: &str| step.text(name).unwrap_or("").to_owned();
        let one = |name: &str, value: Value| Outputs::from([(name.to_owned(), value)]);
        match step.capability.as_str() {
            "test.wait" | "test.graphics" | "test.network" => {
                work(cx, ms, &text("mode"))?;
                Ok(one("text", Value::Text(text("text"))))
            }
            "test.join" => {
                work(cx, ms, "percent")?;
                let part = |name: &str| match step.inputs.get(name) {
                    Some(Value::Text(text)) => text.clone(),
                    _ => String::new(),
                };
                Ok(one("text", Value::Text(part("first") + &part("second"))))
            }
            "test.count" => {
                work(cx, ms, "percent")?;
                let count = step
                    .inputs
                    .get("files")
                    .map_or(0, |files| files.paths().len());
                Ok(one("text", Value::Text(count.to_string())))
            }
            "test.write" => {
                let path = PathBuf::from(text("path"));
                let mut file = cx.reserve(&path)?;
                file.write_all(text("content").as_bytes())
                    .map_err(|error| StepError::new(Reason::of_write(&error), error.to_string()))?;
                drop(file);
                work(cx, ms, "percent")?;
                // "canonical" reports the same file spelled as the system
                // spells it, as some real engines do.
                let path = if text("spell") == "canonical" {
                    fs::canonicalize(&path).unwrap_or(path)
                } else {
                    path
                };
                Ok(one("file", Value::File(path)))
            }
            "test.copy" => {
                let Some(Value::File(input)) = step.inputs.get("file") else {
                    return Err(StepError::new(Reason::Other, "no input file"));
                };
                let content = fs::read(input).map_err(|error| {
                    StepError::new(Reason::of_read(&error), error.to_string()).with_file(input)
                })?;
                let name = input.file_name().unwrap_or_default().to_string_lossy();
                let path = PathBuf::from(text("folder")).join(format!("{name}.copy"));
                let mut file = cx.reserve(&path)?;
                file.write_all(&content).map_err(|error| {
                    StepError::new(Reason::of_write(&error), error.to_string()).with_file(&path)
                })?;
                drop(file);
                work(cx, ms, "percent")?;
                Ok(one("file", Value::File(path)))
            }
            "test.output" => {
                let (ext, suffix, name) = (text("ext"), text("suffix"), text("name"));
                let mut request = OutputRequest::new(&ext).suffix(&suffix);
                if !name.is_empty() {
                    request = request.named(&name);
                }
                let content = text("content");
                let failed = |error: std::io::Error| {
                    StepError::new(Reason::of_write(&error), error.to_string())
                };
                match text("mode").as_str() {
                    "scratch" => {
                        let mut scratch = cx.scratch(&request)?;
                        scratch.file.write_all(content.as_bytes()).map_err(failed)?;
                        work(cx, ms, "percent")?;
                        Ok(one("file", Value::File(scratch.path)))
                    }
                    "hold" => {
                        let mut output = cx.output(&request)?;
                        output
                            .file()
                            .and_then(|file| file.write_all(content.as_bytes()))
                            .map_err(failed)?;
                        loop {
                            cx.progress(Progress::Working);
                            if cx.cancelled() {
                                return Err(StepError::cancelled());
                            }
                            thread::sleep(Duration::from_millis(10));
                        }
                    }
                    _ => {
                        let mut output = cx.output(&request)?;
                        output
                            .file()
                            .and_then(|file| file.write_all(content.as_bytes()))
                            .map_err(failed)?;
                        output.close();
                        work(cx, ms, "percent")?;
                        Ok(one("file", Value::File(cx.finish(output)?)))
                    }
                }
            }
            "test.fail" => {
                let path = text("path");
                if !path.is_empty() {
                    cx.reserve(&path)?
                        .write_all(b"unfinished")
                        .map_err(|error| {
                            StepError::new(Reason::of_write(&error), error.to_string())
                        })?;
                }
                work(cx, ms, "percent")?;
                let wanted = text("reason");
                let reason = FAIL_REASONS
                    .iter()
                    .find(|(name, _)| *name == wanted)
                    .and_then(|(_, reason)| *reason);
                let Some(reason) = reason else {
                    panic!("test.fail was told to panic");
                };
                let error = StepError::new(
                    reason,
                    format!("test.fail failed as told; secret: {}", text("secret")),
                );
                let file = text("file");
                Err(if file.is_empty() {
                    error
                } else {
                    error.with_file(file)
                })
            }
            "test.hang" => {
                let path = text("path");
                if text("mode") == "ignore" {
                    cx.progress(Progress::Working);
                    thread::sleep(ms);
                    if !path.is_empty() {
                        cx.reserve(&path)?.write_all(b"late").map_err(|error| {
                            StepError::new(Reason::of_write(&error), error.to_string())
                        })?;
                    }
                    return Ok(one("text", Value::Text(String::new())));
                }
                if !path.is_empty() {
                    cx.reserve(&path)?;
                }
                loop {
                    cx.progress(Progress::Working);
                    if cx.cancelled() {
                        return Err(StepError::cancelled());
                    }
                    thread::sleep(Duration::from_millis(10));
                }
            }
            other => Err(StepError::new(
                Reason::Other,
                format!("{} has no capability {other}", self.name),
            )),
        }
    }
}

/// Works for the time given, reporting progress in the mode given and
/// checking for a cancel every 10 ms.
fn work(cx: &StepContext, time: Duration, mode: &str) -> Result<(), StepError> {
    let start = Instant::now();
    loop {
        if cx.cancelled() {
            return Err(StepError::cancelled());
        }
        let elapsed = start.elapsed();
        let share = if time.is_zero() {
            1.0
        } else {
            (elapsed.as_secs_f64() / time.as_secs_f64()).min(1.0)
        };
        cx.progress(match mode {
            "working" => Progress::Working,
            "backwards" if share < 0.5 => Progress::Percent(80.0),
            "backwards" => Progress::Percent(20.0),
            _ => Progress::Percent(share * 100.0),
        });
        if elapsed >= time {
            return Ok(());
        }
        thread::sleep((time - elapsed).min(Duration::from_millis(10)));
    }
}

/// The modes of the test program that `test.child` can ask for.
pub const CHILD_MODES: [&str; 8] = [
    "wait", "hang", "ignore", "crash", "silent", "fail", "priority", "tree",
];

/// Runs `test.child` steps by starting the test program, as an engine
/// program written for the app is started (S003-R12, R18, R22, R29).
pub struct ChildEngine {
    program: PathBuf,
    capabilities: Vec<CapabilityDescription>,
}

impl ChildEngine {
    /// An engine that starts this program, which is `mediapp-test-step`.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        let mut child = CapabilityDescription::new("test.child");
        child.results = vec![Port::value("text", Kind::Text)];
        child.settings = vec![
            ms(),
            choice("mode", &CHILD_MODES),
            text_setting("path", ""),
            text_setting("pids", ""),
            text_setting("text", ""),
        ];
        let mut raw = child.clone();
        raw.id = "test.child-raw".into();
        ChildEngine {
            program: program.into(),
            capabilities: vec![child, raw],
        }
    }
}

impl Engine for ChildEngine {
    fn capabilities(&self) -> &[CapabilityDescription] {
        &self.capabilities
    }

    fn available(&self, _capability: &str) -> Result<(), Unavailable> {
        if self.program.is_file() {
            Ok(())
        } else {
            Err(Unavailable::new(
                UnavailableCode::Missing,
                "its program is missing",
            ))
        }
    }

    fn run(&self, step: &StepRun, cx: &StepContext) -> Result<Outputs, StepError> {
        let mut command = Command::new(&self.program);
        command.arg(step.text("mode").unwrap_or("wait"));
        let ms = step.number("ms").unwrap_or(0.0);
        command.args(["--ms".to_owned(), format!("{ms}")]);
        for name in ["path", "pids", "text"] {
            if let Some(value) = step.text(name).filter(|value| !value.is_empty()) {
                command.arg(format!("--{name}")).arg(value);
            }
        }
        if step.capability != "test.child-raw" {
            return cx.child(command)?.run();
        }
        let mut lines = Vec::new();
        let ended = cx
            .child(command)?
            .run_raw(|line| lines.push(line.to_owned()))?;
        let text = serde_json::json!({
            "lines": lines,
            "status": ended.status.code(),
            "errors": ended.errors,
        });
        Ok(Outputs::from([(
            "text".to_owned(),
            Value::Text(text.to_string()),
        )]))
    }
}

/// Whether a process is still running.
pub fn process_alive(pid: u32) -> bool {
    alive::process_alive(pid)
}

#[cfg(windows)]
mod alive {
    use std::ffi::c_void;

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    pub(super) fn process_alive(pid: u32) -> bool {
        // SAFETY: plain calls with valid arguments; the handle, when one is
        // opened, is closed before returning.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return false;
            }
            let mut code = 0;
            let read = GetExitCodeProcess(process, &mut code);
            CloseHandle(process);
            read != 0 && code == STILL_ACTIVE
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod alive {
    pub(super) fn process_alive(pid: u32) -> bool {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        // SAFETY: signal 0 only checks that the process exists.
        let exists = unsafe { libc::kill(pid, 0) == 0 };
        exists && !ended_unreaped(pid)
    }

    /// Whether a process has ended but has not been reaped yet.
    #[cfg(target_os = "linux")]
    fn ended_unreaped(pid: libc::pid_t) -> bool {
        // The state follows the program's name, which is in brackets.
        std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|stat| {
            stat.rsplit_once(')')
                .and_then(|(_, rest)| rest.trim_start().chars().next())
                .is_some_and(|state| state == 'Z' || state == 'X')
        })
    }

    #[cfg(target_os = "macos")]
    fn ended_unreaped(_pid: libc::pid_t) -> bool {
        false
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod alive {
    pub(super) fn process_alive(_pid: u32) -> bool {
        false
    }
}
