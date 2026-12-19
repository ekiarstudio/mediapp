//! Engine programs that run as separate processes (S003-R12, R18, R22, R29).
//!
//! Known limit: a cancelled step ends only its own program. A program that
//! program started keeps running until the app ends, when the job object or
//! the closed input ends it. Real engines with helper programs need a job
//! object per step first. FFmpeg and ffprobe (spec 005) start no programs of
//! their own, so the limit does not affect them.
//!
//! Every engine program is started through [`ChildProgram`], which:
//!
//! - runs it below normal priority: the "below normal" priority class on
//!   Windows, a nice value of 10 on Linux and macOS (R12);
//! - on Windows, opens no console window and puts it in one job object,
//!   made with "kill on job close" and a handle that is not inheritable, so
//!   that the system ends it, and every program it starts, when the app
//!   ends for any reason (R29);
//! - on Linux, sets a death signal and checks that its parent is still the
//!   app, so that it ends when the thread that started it ends; the step's
//!   thread starts the program and waits for it, and does not return before
//!   it has been reaped (R29);
//! - keeps the program's standard input open while it runs: a program
//!   written for the app stops when it closes, which the app does to ask it
//!   to stop and the system does when the app ends (R18, R29; on macOS this
//!   is the only tie, spec N2).
//!
//! # The line protocol
//!
//! A program written for the app writes one JSON object per line on its
//! standard output, flushed after each line:
//!
//! - `{"progress": 42.5}` or `{"progress": "working"}`;
//! - `{"reserve": "<path>"}`: asks the app to create a file before the
//!   program writes it (R28). The app answers with one line on the
//!   program's standard input: `{"reserved": "<path>"}`, after which the
//!   program opens the existing file and writes it, or
//!   `{"refused": "<path>", "text": "<why>"}`;
//! - `{"result": {"<name>": <value>, ...}}`, where a value is
//!   `{"file": "<path>"}`, `{"files": ["<path>", ...]}`, `{"text": "..."}`
//!   or `{"number": 1.5}`; the program then exits with status 0;
//! - `{"error": {"reason": "<reason>", "file": "<path>", "text": "..."}}`,
//!   where the reason is `file-not-found`, `cannot-read`, `no-space`,
//!   `cannot-write`, `engine-stopped` or `other`, and `file` and `text`
//!   may be left out.
//!
//! A program that exits with a failure status before its result, or whose
//! output ends before it gave a result or an error, fails the step with
//! "the engine stopped" (R22). A line the app cannot read fails the step
//! with "other".
//!
//! # Raw mode
//!
//! A program that was not written for the app, such as FFmpeg (spec 005),
//! is run with [`ChildProgram::run_raw`]: each line of its output is handed
//! to the step as it is, and the step reads the outcome from the exit
//! status and the end of the error output. A cancel ends it as in the line
//! protocol: its input is closed, and it is ended by force [`KILL_AFTER`]
//! later and reaped before the step returns, so its unfinished files can be
//! removed at once.
//!
//! [`StepContext::child_bytes`] is raw mode for a program whose output is one
//! file in bytes, such as a picture, and not lines.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::{Outputs, Progress, Reason, StepContext, StepError, Value};

/// How often a running program's step checks for a cancel (R18 asks for at
/// least every 100 ms).
const POLL: Duration = Duration::from_millis(50);

/// How long a program asked to stop has before it is ended by force (R18).
pub const KILL_AFTER: Duration = Duration::from_millis(300);

/// How long the app waits for the last lines of a program that has exited.
const DRAIN: Duration = Duration::from_millis(100);

/// How much of a program's error output is kept for the log.
const ERROR_TAIL: usize = 64 * 1024;

/// The longest part of an unreadable line quoted in a step's failure.
const QUOTED: usize = 1000;

impl StepContext {
    /// Starts an engine program for this step: below normal priority, tied
    /// to the app, with its input, output and error output connected to the
    /// app. Call it on the step's own thread, and run or drop the program
    /// before the step returns.
    pub fn child(&self, command: Command) -> Result<ChildProgram, StepError> {
        ChildProgram::start(self.clone(), command, None)
    }

    /// Runs a program whose output is bytes, not lines, and gives them with
    /// how it ended. A cancel ends it as in raw mode.
    pub fn child_bytes(&self, command: Command) -> Result<(RawEnd, Vec<u8>), StepError> {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let child = ChildProgram::start(self.clone(), command, Some(Arc::clone(&bytes)))?;
        let ended = child.run_raw(|_| {})?;
        let bytes = std::mem::take(&mut *bytes.lock().unwrap_or_else(PoisonError::into_inner));
        Ok((ended, bytes))
    }
}

/// Ends at once every engine program the app started, and every program
/// they started (S003-R26, R29). On Windows the system ends every process
/// in the app's job object. Elsewhere it does nothing: cancelling the steps
/// closes each program's input and ends it by force [`KILL_AFTER`] later.
///
/// Cancel the jobs first, so that their steps report a cancel rather than
/// a program that stopped.
pub fn end_all_programs() {
    platform::end_all();
}

/// An engine program started for a step. [`ChildProgram::run`] speaks the
/// line protocol with it until it gives a result or an error, stops, or the
/// step is cancelled. Dropping it ends the program by force.
pub struct ChildProgram {
    cx: StepContext,
    child: Child,
    input: Option<ChildStdin>,
    lines: Receiver<String>,
    errors: Arc<Mutex<Vec<u8>>>,
    errors_read: Receiver<()>,
    ended: bool,
}

/// How a program run in raw mode ended by itself.
#[derive(Debug)]
pub struct RawEnd {
    pub status: ExitStatus,
    /// The end of its error output, at most 64 KB, as text.
    pub errors: String,
}

/// How a program ended once the app asked it to stop.
enum Ended {
    Exited(ExitStatus),
    Killed,
}

impl fmt::Display for Ended {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ended::Exited(status) => write!(f, "{status}"),
            Ended::Killed => write!(f, "ended by force"),
        }
    }
}

impl ChildProgram {
    /// With `bytes`, the output is kept there instead of read as lines.
    fn start(
        cx: StepContext,
        mut command: Command,
        bytes: Option<Arc<Mutex<Vec<u8>>>>,
    ) -> Result<ChildProgram, StepError> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        platform::prepare(&mut command);
        let program = command.get_program().to_string_lossy().into_owned();
        let mut child = command.spawn().map_err(|error| {
            StepError::new(
                Reason::Other,
                format!("the engine program {program} did not start: {error}"),
            )
        })?;
        // The few microseconds between the start and this are an accepted
        // gap: a crash of the app exactly then would leave this program.
        platform::adopt(&child);

        let input = child.stdin.take();
        let (output, error_output) = match (child.stdout.take(), child.stderr.take()) {
            (Some(output), Some(error_output)) => (output, error_output),
            _ => unreachable!("both are piped"),
        };
        let (sender, lines) = mpsc::channel();
        let errors = Arc::new(Mutex::new(Vec::new()));
        let (read_sender, errors_read) = mpsc::channel();
        let tail = Arc::clone(&errors);
        let readers = thread::Builder::new()
            .name("mediapp-child-output".into())
            .spawn(move || match bytes {
                // The sender is dropped once every byte is kept, which is
                // how the end of the output is seen.
                Some(bytes) => {
                    keep(output, &bytes, usize::MAX);
                    drop(sender);
                }
                None => read_lines(output, &sender),
            })
            .and_then(|_| {
                thread::Builder::new()
                    .name("mediapp-child-errors".into())
                    .spawn(move || {
                        keep(error_output, &tail, ERROR_TAIL);
                        let _ = read_sender.send(());
                    })
            });
        let mut started = ChildProgram {
            cx,
            child,
            input,
            lines,
            errors,
            errors_read,
            ended: false,
        };
        if let Err(error) = readers {
            started.kill();
            return Err(StepError::new(
                Reason::Other,
                format!("the engine program {program} could not be read: {error}"),
            ));
        }
        Ok(started)
    }

    /// Speaks the line protocol until the program gives a result or an
    /// error, stops, or the step is cancelled; then the program is asked to
    /// stop, ended by force if it has not within 300 ms, and reaped.
    pub fn run(mut self) -> Result<Outputs, StepError> {
        let mut exited_at: Option<Instant> = None;
        loop {
            if self.cx.cancelled() {
                self.stop();
                return Err(StepError::cancelled());
            }
            match self.lines.recv_timeout(POLL) {
                Ok(line) if line.trim().is_empty() => {}
                Ok(line) => match serde_json::from_str::<Line>(&line) {
                    Ok(Line::Progress(progress)) => self.cx.progress(progress.into()),
                    Ok(Line::Reserve(path)) => self.reserve(path),
                    Ok(Line::Result(values)) => {
                        // A program that has given its result is done: it
                        // stands unless the program then reports a failure.
                        return match self.stop() {
                            Ended::Exited(status) if !status.success() => {
                                Err(self.stopped(&Ended::Exited(status)))
                            }
                            _ => Ok(values
                                .into_iter()
                                .map(|(name, value)| (name, value.into()))
                                .collect()),
                        };
                    }
                    Ok(Line::Error(error)) => {
                        self.stop();
                        return Err(error.into());
                    }
                    Err(error) => {
                        self.stop();
                        let quoted: String = line.chars().take(QUOTED).collect();
                        return Err(StepError::new(
                            Reason::Other,
                            format!(
                                "the engine program wrote a line the app cannot read ({error}): {quoted}"
                            ),
                        ));
                    }
                },
                Err(RecvTimeoutError::Timeout) => match exited_at {
                    // A program that started one of its own may have exited
                    // while that one still holds its output open.
                    None => {
                        if let Ok(Some(_)) = self.child.try_wait() {
                            exited_at = Some(Instant::now());
                        }
                    }
                    Some(at) if at.elapsed() >= DRAIN => break,
                    Some(_) => {}
                },
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        // The output ended, or the program exited, before a result.
        let ended = self.stop();
        Err(self.stopped(&ended))
    }

    /// Runs a program that does not speak the line protocol: hands each
    /// line of its output to `on_line` until it exits, then gives its exit
    /// status and the end of its error output. If the step is cancelled,
    /// the program is asked to stop, ended by force if it has not within
    /// 300 ms, reaped, and the step's cancel is returned.
    pub fn run_raw(mut self, mut on_line: impl FnMut(&str)) -> Result<RawEnd, StepError> {
        let mut output_open = true;
        let mut status: Option<ExitStatus> = None;
        let mut exited_at: Option<Instant> = None;
        loop {
            if self.cx.cancelled() {
                self.stop();
                return Err(StepError::cancelled());
            }
            if output_open {
                match self.lines.recv_timeout(POLL) {
                    Ok(line) => {
                        on_line(&line);
                        continue;
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => output_open = false,
                }
            } else {
                thread::sleep(Duration::from_millis(5));
            }
            match exited_at {
                None => {
                    if let Ok(Some(ended)) = self.child.try_wait() {
                        status = Some(ended);
                        exited_at = Some(Instant::now());
                        if !output_open {
                            break;
                        }
                    }
                }
                // A program that started one of its own may have exited
                // while that one still holds its output open.
                Some(at) if !output_open || at.elapsed() >= DRAIN => break,
                Some(_) => {}
            }
        }
        while let Ok(line) = self.lines.try_recv() {
            on_line(&line);
        }
        let status = match status {
            Some(status) => status,
            None => self.child.wait().map_err(|error| {
                StepError::new(
                    Reason::Other,
                    format!("the engine program could not be waited for: {error}"),
                )
            })?,
        };
        self.ended = true;
        drop(self.input.take());
        Ok(RawEnd {
            status,
            errors: self.error_tail(),
        })
    }

    /// The end of the program's error output, once it has been read or
    /// after a short wait.
    fn error_tail(&self) -> String {
        // Give the reader a moment to take the last of the error output.
        let _ = self.errors_read.recv_timeout(DRAIN);
        let errors = self
            .errors
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        String::from_utf8_lossy(&errors).trim().to_owned()
    }

    /// Reserves a file the program asked for, and answers it.
    fn reserve(&mut self, path: PathBuf) {
        let shown = path.to_string_lossy().into_owned();
        let answer = match self.cx.reserve(&path) {
            Ok(file) => {
                drop(file);
                serde_json::json!({ "reserved": shown })
            }
            Err(error) => serde_json::json!({ "refused": shown, "text": error.to_string() }),
        };
        if let Some(input) = &mut self.input {
            // A program that has gone is noticed through its output.
            let _ = writeln!(input, "{answer}").and_then(|()| input.flush());
        }
    }

    /// The failure of a program that stopped before giving a result, with
    /// the end of its error output.
    fn stopped(&self, ended: &Ended) -> StepError {
        let errors = self.error_tail();
        let mut text = format!("the engine program stopped before giving a result ({ended})");
        if !errors.is_empty() {
            text.push_str(": ");
            text.push_str(&errors);
        }
        StepError::new(Reason::EngineStopped, text)
    }

    /// Asks the program to stop by closing its input, ends it by force if
    /// it has not exited within 300 ms, and reaps it.
    fn stop(&mut self) -> Ended {
        self.ended = true;
        drop(self.input.take());
        let deadline = Instant::now() + KILL_AFTER;
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return Ended::Exited(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(5)),
                _ => break,
            }
        }
        self.kill();
        Ended::Killed
    }

    /// Ends the program by force and reaps it.
    fn kill(&mut self) {
        self.ended = true;
        drop(self.input.take());
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for ChildProgram {
    fn drop(&mut self) {
        if !self.ended {
            self.kill();
        }
    }
}

/// Sends each line of the program's output until it ends.
fn read_lines(output: impl Read, sender: &mpsc::Sender<String>) {
    let mut reader = BufReader::new(output);
    let mut line = Vec::new();
    loop {
        line.clear();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {
                let text = String::from_utf8_lossy(&line);
                if sender.send(text.trim_end().to_owned()).is_err() {
                    return;
                }
            }
        }
    }
}

/// Keeps the last `most` bytes of an output.
fn keep(mut output: impl Read, tail: &Mutex<Vec<u8>>, most: usize) {
    let mut buffer = [0; 16 * 1024];
    loop {
        match output.read(&mut buffer) {
            Ok(0) | Err(_) => return,
            Ok(read) => {
                let mut tail = tail.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                tail.extend_from_slice(&buffer[..read]);
                if tail.len() > most {
                    let extra = tail.len() - most;
                    tail.drain(..extra);
                }
            }
        }
    }
}

/// One line a program writes.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Line {
    Progress(WireProgress),
    Reserve(PathBuf),
    Result(BTreeMap<String, WireValue>),
    Error(WireError),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum WireProgress {
    Percent(f64),
    Working(Working),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Working {
    Working,
}

impl From<WireProgress> for Progress {
    fn from(progress: WireProgress) -> Self {
        match progress {
            WireProgress::Percent(value) => Progress::Percent(value),
            WireProgress::Working(Working::Working) => Progress::Working,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum WireValue {
    File(PathBuf),
    Files(Vec<PathBuf>),
    Text(String),
    Number(f64),
}

impl From<WireValue> for Value {
    fn from(value: WireValue) -> Self {
        match value {
            WireValue::File(path) => Value::File(path),
            WireValue::Files(paths) => Value::Files(paths),
            WireValue::Text(text) => Value::Text(text),
            WireValue::Number(number) => Value::Number(number),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireError {
    reason: WireReason,
    #[serde(default)]
    file: Option<PathBuf>,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum WireReason {
    FileNotFound,
    CannotRead,
    NoSpace,
    CannotWrite,
    EngineStopped,
    Other,
}

impl From<WireError> for StepError {
    fn from(error: WireError) -> Self {
        let reason = match error.reason {
            WireReason::FileNotFound => Reason::FileNotFound,
            WireReason::CannotRead => Reason::CannotRead,
            WireReason::NoSpace => Reason::NoSpace,
            WireReason::CannotWrite => Reason::CannotWrite,
            WireReason::EngineStopped => Reason::EngineStopped,
            WireReason::Other => Reason::Other,
        };
        let step = StepError::new(reason, error.text);
        match error.file {
            Some(file) => step.with_file(file),
            None => step,
        }
    }
}

/// The nice value an engine program runs at on Linux and macOS (R12).
#[cfg(any(target_os = "linux", target_os = "macos"))]
const NICE: libc::c_int = 10;

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::os::windows::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::OnceLock;

    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operations: u64,
        write_operations: u64,
        other_operations: u64,
        read_bytes: u64,
        write_bytes: u64,
        other_bytes: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> *mut c_void;
        fn SetInformationJobObject(
            job: *mut c_void,
            class: i32,
            information: *const c_void,
            length: u32,
        ) -> i32;
        fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        fn TerminateJobObject(job: *mut c_void, exit_code: u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    /// The job object every engine program is put in. Its handle is never
    /// closed by the app, so the system closes it when the app ends, for
    /// any reason, and that ends every program in it.
    struct Job(*mut c_void);

    // SAFETY: a job object handle may be used from any thread.
    unsafe impl Send for Job {}
    // SAFETY: as above; the handle is only read once made.
    unsafe impl Sync for Job {}

    static JOB: OnceLock<Option<Job>> = OnceLock::new();

    fn create() -> Option<Job> {
        // SAFETY: no attributes (so the handle is not inheritable) and no
        // name are valid arguments.
        let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
        if handle.is_null() {
            return None;
        }
        let limits = ExtendedLimits {
            basic: BasicLimits {
                limit_flags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
                ..BasicLimits::default()
            },
            ..ExtendedLimits::default()
        };
        // SAFETY: the handle is the job just made, and the structure has the
        // layout and length this information class expects.
        let set = unsafe {
            SetInformationJobObject(
                handle,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                (&raw const limits).cast(),
                std::mem::size_of::<ExtendedLimits>() as u32,
            )
        };
        if set == 0 {
            // SAFETY: the handle is open and closed only here.
            unsafe { CloseHandle(handle) };
            return None;
        }
        Some(Job(handle))
    }

    pub(super) fn prepare(command: &mut Command) {
        // The app has no console, so a console program would otherwise open
        // a window of its own.
        command.creation_flags(BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW);
    }

    /// Puts the program in the job. If the system refuses, the program
    /// still runs; it then ends with the app only through its closed input.
    pub(super) fn adopt(child: &Child) {
        if let Some(job) = JOB.get_or_init(create) {
            // SAFETY: both handles are open: the job is never closed and the
            // child's handle lives as long as `child`.
            unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) };
        }
    }

    /// Ends every process in the job. The job stays open, so programs
    /// started later are still put in it.
    pub(super) fn end_all() {
        if let Some(Some(job)) = JOB.get() {
            // SAFETY: the job's handle is open: the app never closes it.
            unsafe { TerminateJobObject(job.0, 1) };
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    pub(super) fn prepare(command: &mut Command) {
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: the closure runs in the child between fork and exec. It
        // calls only functions that are safe there and allocates nothing.
        unsafe {
            command.pre_exec(move || {
                // Where the priority cannot be lowered, work runs at normal
                // priority (spec N2).
                libc::setpriority(libc::PRIO_PROCESS, 0, super::NICE);
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // The app may have ended before the death signal was set.
                if libc::getppid() != parent {
                    return Err(io::Error::from_raw_os_error(libc::ESRCH));
                }
                Ok(())
            });
        }
    }

    pub(super) fn adopt(_child: &Child) {}

    pub(super) fn end_all() {}
}

#[cfg(target_os = "macos")]
mod platform {
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};

    pub(super) fn prepare(command: &mut Command) {
        // SAFETY: the closure runs in the child between fork and exec. It
        // calls only a function that is safe there and allocates nothing.
        unsafe {
            command.pre_exec(|| {
                // Where the priority cannot be lowered, work runs at normal
                // priority (spec N2).
                libc::setpriority(libc::PRIO_PROCESS, 0, super::NICE);
                Ok(())
            });
        }
    }

    pub(super) fn adopt(_child: &Child) {}

    pub(super) fn end_all() {}
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use std::process::{Child, Command};

    pub(super) fn prepare(_command: &mut Command) {}

    pub(super) fn adopt(_child: &Child) {}

    pub(super) fn end_all() {}
}
