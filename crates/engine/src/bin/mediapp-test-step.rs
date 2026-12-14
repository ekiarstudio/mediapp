//! A program that runs test steps as a separate process, speaking the
//! engine's line protocol as an engine program written for the app would
//! (S003-R12, R18, R22, R29). Built only with the `test-steps` feature.
//!
//! `mediapp-test-step <mode> [--ms N] [--path P] [--pids FOLDER] [--text T]`
//!
//! With `--pids`, the program first writes its process id to
//! `<FOLDER>/<mode>.pid`. The modes:
//!
//! - `wait`: reports progress for `ms`, then gives the result `text`.
//! - `hang`: reserves `path` if given and writes `unfinished` to it, then
//!   runs until its input closes.
//! - `ignore`: ignores its input and runs for `ms`, then exits with no
//!   result.
//! - `crash`: reports progress, then exits with a failure status.
//! - `silent`: exits with status 0 and no result.
//! - `fail`: reports the failure "file cannot be read", naming `path` if
//!   given.
//! - `priority`: gives its own priority as the result `text`:
//!   `below-normal` or `normal` on Windows, the nice value elsewhere.
//! - `tree`: starts another copy of itself in the mode `ignore` for 30 s
//!   (with the same `--pids`), then runs until its input closes.
//! - `app`: plays the app: runs one `test.child` step in the mode `tree`
//!   through the engine's queue, then runs until its own input closes.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_engine::test_steps::ChildEngine;
use mediapp_engine::{Config, Queue, Registry, Value};
use serde_json::{Value as Json, json};

struct Args {
    mode: String,
    ms: u64,
    path: Option<PathBuf>,
    pids: Option<PathBuf>,
    text: String,
}

fn args() -> Args {
    let mut all = std::env::args_os().skip(1);
    let mode = all
        .next()
        .map(|mode| mode.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut args = Args {
        mode,
        ms: 0,
        path: None,
        pids: None,
        text: String::new(),
    };
    while let (Some(name), Some(value)) = (all.next(), all.next()) {
        match name.to_string_lossy().as_ref() {
            "--ms" => {
                args.ms = value
                    .to_string_lossy()
                    .parse::<f64>()
                    .map_or(0, |ms| ms.max(0.0) as u64)
            }
            "--path" => args.path = Some(value.into()),
            "--pids" => args.pids = Some(value.into()),
            "--text" => args.text = value.to_string_lossy().into_owned(),
            other => fail_to_start(&format!("unknown argument {other}")),
        }
    }
    args
}

fn fail_to_start(text: &str) -> ! {
    eprintln!("mediapp-test-step: {text}");
    std::process::exit(2);
}

/// Writes one line of the protocol.
fn say(message: Json) {
    let mut output = io::stdout().lock();
    if writeln!(output, "{message}")
        .and_then(|()| output.flush())
        .is_err()
    {
        // The app has gone.
        std::process::exit(0);
    }
}

/// Writes the program's id where the tests look for it.
fn write_pid(folder: &Path, mode: &str) {
    let path = folder.join(format!("{mode}.pid"));
    let part = folder.join(format!("{mode}.pid.part"));
    let written = std::fs::write(&part, std::process::id().to_string())
        .and_then(|()| std::fs::rename(&part, &path));
    if let Err(error) = written {
        fail_to_start(&format!("{} cannot be written: {error}", path.display()));
    }
}

/// The app's side of the protocol: answers to reservations, and whether
/// the input has closed.
struct Input {
    closed: Arc<AtomicBool>,
    answers: Receiver<Result<(), String>>,
}

impl Input {
    fn watch() -> Input {
        let closed = Arc::new(AtomicBool::new(false));
        let (sender, answers) = mpsc::channel();
        let flag = Arc::clone(&closed);
        thread::spawn(move || {
            for line in io::stdin().lock().lines() {
                let Ok(line) = line else { break };
                let Ok(answer) = serde_json::from_str::<Json>(&line) else {
                    continue;
                };
                let answer = if answer.get("reserved").is_some() {
                    Ok(())
                } else {
                    Err(answer["text"].as_str().unwrap_or("refused").to_owned())
                };
                if sender.send(answer).is_err() {
                    break;
                }
            }
            flag.store(true, Ordering::SeqCst);
        });
        Input { closed, answers }
    }

    fn closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Asks the app to create a file, and waits for its answer.
    fn reserve(&self, path: &Path) -> Result<(), String> {
        say(json!({ "reserve": path.to_string_lossy() }));
        self.answers
            .recv()
            .unwrap_or_else(|_| Err("the input closed".into()))
    }

    /// Runs until the input closes, reporting "working"; then exits.
    fn until_closed(&self) -> ! {
        while !self.closed() {
            say(json!({ "progress": "working" }));
            thread::sleep(Duration::from_millis(20));
        }
        std::process::exit(0);
    }
}

fn main() {
    let args = args();
    if let Some(folder) = &args.pids {
        write_pid(folder, &args.mode);
    }
    let ms = Duration::from_millis(args.ms);
    match args.mode.as_str() {
        "wait" => {
            let input = Input::watch();
            let start = Instant::now();
            loop {
                if input.closed() {
                    std::process::exit(0);
                }
                let elapsed = start.elapsed();
                let share = if ms.is_zero() {
                    1.0
                } else {
                    (elapsed.as_secs_f64() / ms.as_secs_f64()).min(1.0)
                };
                say(json!({ "progress": share * 100.0 }));
                if elapsed >= ms {
                    break;
                }
                thread::sleep((ms - elapsed).min(Duration::from_millis(10)));
            }
            say(json!({ "result": { "text": { "text": args.text } } }));
        }
        "hang" => {
            let input = Input::watch();
            if let Some(path) = &args.path {
                if let Err(text) = input.reserve(path) {
                    say(json!({ "error": { "reason": "cannot-write", "text": text } }));
                    return;
                }
                // The app created the file; the program only writes it.
                let written = std::fs::OpenOptions::new()
                    .write(true)
                    .open(path)
                    .and_then(|mut file| file.write_all(b"unfinished"));
                if let Err(error) = written {
                    say(
                        json!({ "error": { "reason": "cannot-write", "text": error.to_string() } }),
                    );
                    return;
                }
            }
            input.until_closed();
        }
        "ignore" => thread::sleep(ms),
        "crash" => {
            say(json!({ "progress": 10 }));
            eprintln!("mediapp-test-step crashed as told");
            std::process::exit(101);
        }
        "silent" => {}
        "fail" => {
            let mut error =
                json!({ "reason": "cannot-read", "text": "the program failed as told" });
            if let Some(path) = &args.path {
                error["file"] = json!(path.to_string_lossy());
            }
            say(json!({ "error": error }));
        }
        "priority" => say(json!({ "result": { "text": { "text": priority() } } })),
        "tree" => {
            let input = Input::watch();
            let mut command = Command::new(std::env::current_exe().expect("own path"));
            command
                .args(["ignore", "--ms", "30000"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if let Some(folder) = &args.pids {
                command.arg("--pids").arg(folder);
            }
            no_window(&mut command);
            if let Err(error) = command.spawn() {
                fail_to_start(&format!("the grandchild did not start: {error}"));
            }
            input.until_closed();
        }
        "app" => app(&args),
        other => fail_to_start(&format!("unknown mode {other:?}")),
    }
}

/// Plays the app: runs a `tree` step through the queue, then waits until
/// its own input closes.
fn app(args: &Args) {
    let mut registry = Registry::new();
    let program = std::env::current_exe().expect("own path");
    registry.register(Arc::new(ChildEngine::new(program)));
    let queue = Queue::start(registry, Config::default());
    let mut settings = json!({ "mode": { "value": "tree" } });
    if let Some(folder) = &args.pids {
        settings["pids"] = json!({ "value": folder.to_string_lossy() });
    }
    let workflow = json!({
        "format": "mediapp-workflow",
        "version": 1,
        "readableBy": "0.1.0",
        "name": "Tree",
        "inputs": [],
        "steps": [{ "id": "tree", "capability": "test.child", "inputs": {}, "settings": settings }],
        "results": [],
    });
    let values: BTreeMap<String, Value> = BTreeMap::new();
    if let Err(error) = queue.submit(&workflow.to_string(), values) {
        fail_to_start(&error.to_string());
    }
    let _ = io::stdin().lock().read_to_end(&mut Vec::new());
}

#[cfg(windows)]
fn no_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_window(_command: &mut Command) {}

#[cfg(windows)]
fn priority() -> String {
    use std::ffi::c_void;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    const NORMAL_PRIORITY_CLASS: u32 = 0x0000_0020;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetPriorityClass(process: *mut c_void) -> u32;
    }
    // SAFETY: the pseudo handle of the current process is always valid.
    match unsafe { GetPriorityClass(GetCurrentProcess()) } {
        BELOW_NORMAL_PRIORITY_CLASS => "below-normal".into(),
        NORMAL_PRIORITY_CLASS => "normal".into(),
        other => format!("{other:#x}"),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn priority() -> String {
    // SAFETY: a plain call about this process.
    unsafe { libc::getpriority(libc::PRIO_PROCESS, 0) }.to_string()
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn priority() -> String {
    "unknown".into()
}
