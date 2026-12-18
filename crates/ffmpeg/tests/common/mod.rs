//! Helpers shared by the FFmpeg engine's tests: the engine, a queue that
//! runs it, test media made by FFmpeg itself (S005-N3), workflows and
//! waiting for jobs.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use mediapp_engine::{
    Config, JobId, JobRecord, Limits, Log, Queue, Registry, SubmitOptions, Value,
};
use mediapp_ffmpeg::{FfmpegEngine, Programs};
use serde_json::{Value as Json, json};

/// Room for every step of these tests to run at once.
pub const ROOMY: Limits = Limits {
    processor: 16,
    graphics: 1,
    network: 4,
};

/// A time bound from the spec, widened on CI runners, which are slower and
/// shared.
pub fn bound(ms: u64) -> Duration {
    let factor = if std::env::var_os("CI").is_some() {
        3
    } else {
        1
    };
    Duration::from_millis(ms * factor)
}

/// Set in CI on Linux and macOS: a missing FFmpeg there fails the tests
/// instead of skipping them (S005-N2).
pub const REQUIRE_FFMPEG: &str = "MEDIAPP_REQUIRE_FFMPEG";

/// The engine as the app starts it, once per test program, or none, after
/// saying why, when no usable FFmpeg is found (S005-N2). When
/// `MEDIAPP_REQUIRE_FFMPEG` is set, none is a failure.
pub fn engine() -> Option<Arc<FfmpegEngine>> {
    static ENGINE: OnceLock<Arc<FfmpegEngine>> = OnceLock::new();
    let engine = ENGINE.get_or_init(|| Arc::new(FfmpegEngine::start()));
    match engine.wait_checked(Duration::from_secs(120)) {
        Ok(_) => Some(Arc::clone(engine)),
        Err(unavailable) => {
            assert!(
                std::env::var_os(REQUIRE_FFMPEG).is_none_or(|value| value.is_empty()),
                "{REQUIRE_FFMPEG} is set, but no usable FFmpeg was found: {}",
                unavailable.reason
            );
            eprintln!("skipped: no usable FFmpeg: {}", unavailable.reason);
            None
        }
    }
}

/// The programs the engine found.
pub fn programs(engine: &FfmpegEngine) -> Programs {
    engine.programs().expect("checked")
}

/// A queue that runs the engine, reporting progress often.
pub fn queue_with(engine: Arc<FfmpegEngine>, log: Option<Arc<Log>>) -> Queue {
    let mut registry = Registry::new();
    registry.register(engine);
    Queue::start(
        registry,
        Config {
            limits: ROOMY,
            log,
            progress_every: Duration::from_millis(20),
            ..Config::default()
        },
    )
}

pub fn queue(engine: Arc<FfmpegEngine>) -> Queue {
    queue_with(engine, None)
}

/// A new empty folder for one test.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mediapp-ffmpeg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the folder is created");
    dir
}

/// Makes a test file with FFmpeg: `args` come before the output path.
pub fn make(programs: &Programs, path: &Path, args: &[&str]) -> PathBuf {
    let output = Command::new(&programs.ffmpeg)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .arg(path)
        .output()
        .expect("FFmpeg runs");
    assert!(
        output.status.success(),
        "{} was not made: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    path.to_path_buf()
}

/// A short video with sound, of the size given, in the container its name
/// says.
pub fn clip(programs: &Programs, path: &Path, size: &str, seconds: u32) -> PathBuf {
    let video = format!("testsrc=size={size}:rate=25:duration={seconds}");
    let audio = format!("sine=frequency=440:duration={seconds}");
    make(
        programs,
        path,
        &[
            "-f",
            "lavfi",
            "-i",
            &video,
            "-f",
            "lavfi",
            "-i",
            &audio,
            "-pix_fmt",
            "yuv420p",
            "-shortest",
        ],
    )
}

/// A longer video that is quick to make and slow to convert: MPEG-4 in
/// Matroska, with sound.
pub fn long_clip(programs: &Programs, path: &Path, seconds: u32) -> PathBuf {
    let video = format!("testsrc=size=320x240:rate=25:duration={seconds}");
    let audio = format!("sine=frequency=440:duration={seconds}");
    make(
        programs,
        path,
        &[
            "-f",
            "lavfi",
            "-i",
            &video,
            "-f",
            "lavfi",
            "-i",
            &audio,
            "-c:v",
            "mpeg4",
            "-q:v",
            "10",
            "-c:a",
            "pcm_s16le",
            "-shortest",
            "-f",
            "matroska",
        ],
    )
}

/// One still picture.
pub fn picture(programs: &Programs, path: &Path, size: &str) -> PathBuf {
    let video = format!("testsrc=size={size}:rate=1:duration=1");
    make(
        programs,
        path,
        &[
            "-f",
            "lavfi",
            "-i",
            &video,
            "-frames:v",
            "1",
            "-update",
            "1",
        ],
    )
}

/// Sound only.
pub fn tone(programs: &Programs, path: &Path) -> PathBuf {
    make(
        programs,
        path,
        &["-f", "lavfi", "-i", "sine=frequency=440:duration=1"],
    )
}

/// What ffprobe says of a file, as JSON, or none when it cannot read it.
pub fn probed(programs: &Programs, path: &Path) -> Option<Json> {
    let output = Command::new(&programs.ffprobe)
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
            // A name such as `a%d.jpg` is read as it is, not as a pattern,
            // as the engine itself does (S005-R11).
            "-pattern_type",
            "none",
        ])
        .arg(path)
        .output()
        .expect("ffprobe runs");
    if !output.status.success() {
        return None;
    }
    serde_json::from_slice(&output.stdout).ok()
}

/// Whether the FFmpeg found reads animated WebP back. The pinned build does,
/// from FFmpeg 9 on (D-047); one found on macOS or Linux may be older
/// (S005-N2), and the part of a test that needs it is then skipped.
pub fn reads_moving_webp(programs: &Programs) -> bool {
    let decoders = Command::new(&programs.ffmpeg)
        .args(["-hide_banner", "-decoders"])
        .output()
        .expect("FFmpeg runs");
    let reads =
        mediapp_ffmpeg::has_encoder(&String::from_utf8_lossy(&decoders.stdout), "webp_anim");
    assert!(
        reads || !cfg!(windows),
        "the pinned build has no animated WebP decoder"
    );
    if !reads {
        eprintln!("skipped: this FFmpeg has no animated WebP decoder (webp_anim)");
    }
    reads
}

/// The kinds of the streams of a file, as ffprobe names them.
pub fn stream_kinds(json: &Json) -> Vec<String> {
    json["streams"]
        .as_array()
        .map(|streams| {
            streams
                .iter()
                .map(|stream| stream["codec_type"].as_str().unwrap_or("").to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// A workflow of one step of `capability` reading the input `media`, with
/// its result `out` taken from `result`.
pub fn one_step(capability: &str, settings: Json, result: &str) -> String {
    workflow(
        vec![json!({
            "id": "s", "capability": capability,
            "inputs": { "file": { "input": "media" } },
            "settings": settings,
        })],
        result,
    )
}

/// A workflow of these steps, with one input `media` and the result `out`
/// from the last step's `result`.
pub fn workflow(steps: Vec<Json>, result: &str) -> String {
    let last = steps.last().expect("a step")["id"]
        .as_str()
        .unwrap()
        .to_owned();
    json!({
        "format": "mediapp-workflow",
        "version": 1,
        "readableBy": "0.1.0",
        "name": "Test",
        "inputs": [{ "id": "media", "name": "media", "kind": "video", "files": "one" }],
        "steps": steps,
        "results": [{ "id": "out", "from": { "step": last, "result": result } }],
    })
    .to_string()
}

pub fn convert_to(format: &str) -> String {
    one_step(
        "media.convert",
        json!({ "format": { "value": format } }),
        "file",
    )
}

pub fn probe() -> String {
    one_step("media.probe", json!({}), "info")
}

pub fn values(file: &Path) -> BTreeMap<String, Value> {
    BTreeMap::from([("media".to_owned(), Value::File(file.to_path_buf()))])
}

/// Submits a workflow for one file; it must make one job.
pub fn submit(queue: &Queue, text: &str, file: &Path) -> JobId {
    submit_to(queue, text, file, None)
}

pub fn submit_to(queue: &Queue, text: &str, file: &Path, destination: Option<PathBuf>) -> JobId {
    let submitted = queue
        .submit_with(text, values(file), SubmitOptions { destination })
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(submitted.jobs.len(), 1);
    submitted.jobs[0]
}

/// Waits until a job has ended, and returns its record.
pub fn ended(queue: &Queue, job: JobId, within: Duration) -> JobRecord {
    let start = Instant::now();
    loop {
        let record = queue.job(job).expect("the job exists");
        if !record.state.is_active() {
            return record;
        }
        assert!(
            start.elapsed() < within,
            "{job} has not ended after {within:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Runs a workflow for one file and waits for its end.
pub fn run(queue: &Queue, text: &str, file: &Path) -> JobRecord {
    let job = submit(queue, text, file);
    ended(queue, job, bound(60_000))
}

/// The file a done job made.
pub fn made(record: &JobRecord) -> PathBuf {
    assert_eq!(
        record.state,
        mediapp_engine::JobState::Done,
        "{:?}",
        record.failure
    );
    match record.results.get("out") {
        Some(Value::File(path)) => path.clone(),
        other => panic!("no result file: {other:?}"),
    }
}

/// What `media.probe` gave, as JSON.
pub fn info(record: &JobRecord) -> Json {
    assert_eq!(
        record.state,
        mediapp_engine::JobState::Done,
        "{:?}",
        record.failure
    );
    match record.results.get("out") {
        Some(Value::Text(text)) => serde_json::from_str(text).expect("JSON"),
        other => panic!("no result text: {other:?}"),
    }
}

/// The names in a folder, sorted.
pub fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Waits until a folder holds exactly these names.
pub fn holds_only(dir: &Path, wanted: &[&str], within: Duration) {
    let start = Instant::now();
    let mut wanted: Vec<String> = wanted.iter().map(|name| (*name).to_owned()).collect();
    wanted.sort();
    loop {
        let found = names(dir);
        if found == wanted {
            return;
        }
        assert!(
            start.elapsed() < within,
            "{} holds {found:?}, not {wanted:?}",
            dir.display()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The FFmpeg processes this test program started, with their priority
/// class (Windows only).
#[cfg(windows)]
pub mod processes {
    use std::ffi::c_void;

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const INVALID_HANDLE_VALUE: isize = -1;
    pub const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

    #[repr(C)]
    struct ProcessEntry {
        size: u32,
        usage: u32,
        process_id: u32,
        default_heap_id: usize,
        module_id: u32,
        threads: u32,
        parent_process_id: u32,
        priority_base: i32,
        flags: u32,
        exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> *mut c_void;
        fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
        fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut c_void;
        fn GetPriorityClass(process: *mut c_void) -> u32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    /// The ids of the processes named `name` whose parent is this program.
    pub fn children_named(name: &str) -> Vec<u32> {
        let own = std::process::id();
        let mut found = Vec::new();
        // SAFETY: plain calls with valid arguments; the entry has the layout
        // and size the system expects, and the snapshot is closed.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot as isize == INVALID_HANDLE_VALUE {
                return found;
            }
            let mut entry: ProcessEntry = std::mem::zeroed();
            entry.size = std::mem::size_of::<ProcessEntry>() as u32;
            let mut more = Process32FirstW(snapshot, &mut entry) != 0;
            while more {
                let end = entry.exe_file.iter().position(|&c| c == 0).unwrap_or(260);
                let exe = String::from_utf16_lossy(&entry.exe_file[..end]);
                if entry.parent_process_id == own && exe.eq_ignore_ascii_case(name) {
                    found.push(entry.process_id);
                }
                more = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        found
    }

    /// A process's priority class, if it can be read.
    pub fn priority_class(pid: u32) -> Option<u32> {
        // SAFETY: plain calls; the handle, when opened, is closed.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if process.is_null() {
                return None;
            }
            let class = GetPriorityClass(process);
            CloseHandle(process);
            (class != 0).then_some(class)
        }
    }
}
