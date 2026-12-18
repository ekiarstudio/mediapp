//! Finding the FFmpeg programs and checking that they are the pinned build
//! (S005-R1, R3, N2).

use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use mediapp_engine::workflow::{Unavailable, UnavailableCode};
use sha2::{Digest, Sha256};

/// The environment variable that points debug builds and tests at another
/// folder holding the programs. A release build ignores it (S005-R1).
pub const OVERRIDE_VAR: &str = "MEDIAPP_FFMPEG_DIR";

/// The folder beside the app's executable that holds the bundled programs.
pub const BUNDLED_FOLDER: &str = "ffmpeg";

/// The record of the pinned build, read when the crate is compiled.
const BINARIES: &str = include_str!("../../../third_party/binaries.toml");

/// How long a check of the programs may take before it gives up.
const CHECK_LIMIT: Duration = Duration::from_secs(30);

/// The two programs, by absolute path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Programs {
    pub ffmpeg: PathBuf,
    pub ffprobe: PathBuf,
}

/// Where to look for the programs.
#[derive(Clone, Debug, Default)]
pub struct Search {
    /// The folder of the app's executable; the programs are looked for in
    /// its `ffmpeg` folder.
    pub exe_dir: Option<PathBuf>,
    /// The folder named by `MEDIAPP_FFMPEG_DIR`, used alone in a debug build.
    pub override_dir: Option<PathBuf>,
    /// The repository's copy, fetched by `scripts/ffmpeg.mjs`, used in a
    /// debug build.
    pub repo_dir: Option<PathBuf>,
    /// The `PATH` variable, used only outside Windows (S005-N2).
    pub path: Option<OsString>,
    /// True in a debug build or a test.
    pub debug: bool,
    /// True on Windows: only the bundled copy is used there.
    pub windows: bool,
}

impl Search {
    /// Where this app looks.
    pub fn this_app() -> Search {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf));
        Search {
            exe_dir,
            override_dir: std::env::var_os(OVERRIDE_VAR)
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from),
            repo_dir: repo_dir(),
            path: std::env::var_os("PATH"),
            debug: cfg!(debug_assertions),
            windows: cfg!(windows),
        }
    }
}

/// The repository's copy, in debug builds only, so that a release build
/// holds no path of the computer it was built on.
#[cfg(debug_assertions)]
fn repo_dir() -> Option<PathBuf> {
    Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/ffmpeg/bin"))
}

#[cfg(not(debug_assertions))]
fn repo_dir() -> Option<PathBuf> {
    None
}

/// A program's file name on this system.
fn program_name(name: &str, windows: bool) -> String {
    if windows {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

/// Both programs in one folder, if both are there.
fn in_folder(dir: &Path, windows: bool) -> Option<Programs> {
    let dir = std::path::absolute(dir).ok()?;
    let ffmpeg = dir.join(program_name("ffmpeg", windows));
    let ffprobe = dir.join(program_name("ffprobe", windows));
    (ffmpeg.is_file() && ffprobe.is_file()).then_some(Programs { ffmpeg, ffprobe })
}

/// Finds the programs: in a debug build, the override folder alone when it
/// is set; else the `ffmpeg` folder beside the executable, then in a debug
/// build the repository's copy, then outside Windows the folders of `PATH`.
/// Windows never uses `PATH` or the current folder (S005-R1).
pub fn locate(search: &Search) -> Result<Programs, String> {
    locate_coded(search).map_err(|unavailable| unavailable.reason)
}

/// Like [`locate`], with the reason's code: always `missing` (S005-R3).
pub(crate) fn locate_coded(search: &Search) -> Result<Programs, Unavailable> {
    let missing = |text: String| Unavailable::new(UnavailableCode::Missing, text);
    if search.debug
        && let Some(dir) = &search.override_dir
    {
        return in_folder(dir, search.windows).ok_or_else(|| {
            missing(format!(
                "FFmpeg was not found in {} ({OVERRIDE_VAR})",
                dir.display()
            ))
        });
    }
    let mut looked = Vec::new();
    if let Some(dir) = &search.exe_dir {
        let dir = dir.join(BUNDLED_FOLDER);
        if let Some(programs) = in_folder(&dir, search.windows) {
            return Ok(programs);
        }
        looked.push(dir.display().to_string());
    }
    if search.debug
        && let Some(dir) = &search.repo_dir
    {
        if let Some(programs) = in_folder(dir, search.windows) {
            return Ok(programs);
        }
        looked.push(dir.display().to_string());
    }
    if !search.windows
        && let Some(path) = &search.path
    {
        let ffmpeg = on_path(path, "ffmpeg");
        let ffprobe = on_path(path, "ffprobe");
        if let (Some(ffmpeg), Some(ffprobe)) = (ffmpeg, ffprobe) {
            return Ok(Programs { ffmpeg, ffprobe });
        }
        looked.push("PATH".to_owned());
    }
    Err(missing(format!(
        "FFmpeg was not found (looked in: {})",
        if looked.is_empty() {
            "nowhere".to_owned()
        } else {
            looked.join(", ")
        }
    )))
}

/// The first absolute folder of `PATH` holding the program.
fn on_path(path: &OsString, name: &str) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// What the programs found must be.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Expect {
    /// The version both programs report, such as `9.1-34-g0cad0744d7`.
    pub version: Option<String>,
    /// The SHA-256 of files of the programs' folder, by file name, checked
    /// before the programs run.
    pub hashes: Vec<(String, String)>,
    /// Encoders `ffmpeg -encoders` must list.
    pub encoders: Vec<String>,
}

impl Expect {
    /// On Windows, the pinned build: its version and the hashes of every
    /// file listed for it, the programs and the libraries they load (S005-R3).
    /// Elsewhere, an FFmpeg found on the computer that has the
    /// encoders the default conversions need (S005-N2).
    pub fn this_system() -> Expect {
        if cfg!(windows) {
            let pinned = pinned();
            Expect {
                version: Some(pinned.version),
                hashes: pinned.files,
                encoders: Vec::new(),
            }
        } else {
            Expect {
                version: None,
                hashes: Vec::new(),
                encoders: [
                    "libx264",
                    "libvpx-vp9",
                    "libopus",
                    "libvorbis",
                    "libwebp",
                    "libwebp_anim",
                ]
                .map(String::from)
                .to_vec(),
            }
        }
    }
}

/// The pinned build as `third_party/binaries.toml` records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pinned {
    pub version: String,
    /// Every shipped file's name and SHA-256.
    pub files: Vec<(String, String)>,
}

/// The ffmpeg entry of `third_party/binaries.toml`.
pub fn pinned() -> Pinned {
    read_pinned(BINARIES)
}

/// Reads the `[[binary]]` table named ffmpeg: its `version` and the
/// `{ path = "...", sha256 = "..." }` lines of its `files`.
fn read_pinned(text: &str) -> Pinned {
    let mut pinned = Pinned {
        version: String::new(),
        files: Vec::new(),
    };
    let mut in_ffmpeg = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_ffmpeg = false;
            continue;
        }
        if let Some(name) = quoted_after(line, "name =")
            && line.starts_with("name")
        {
            in_ffmpeg = name == "ffmpeg";
            continue;
        }
        if !in_ffmpeg {
            continue;
        }
        if line.starts_with("version")
            && let Some(version) = quoted_after(line, "version =")
        {
            pinned.version = version.to_owned();
        } else if let (Some(path), Some(sha256)) =
            (quoted_after(line, "path ="), quoted_after(line, "sha256 ="))
            && line.starts_with('{')
        {
            pinned.files.push((path.to_owned(), sha256.to_owned()));
        }
    }
    pinned
}

/// The quoted text after a key in a line.
fn quoted_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(key)? + key.len()..];
    let rest = rest.trim_start().strip_prefix('"')?;
    Some(&rest[..rest.find('"')?])
}

/// Checks that the programs are the build expected: their hashes first, so
/// that a changed file never runs, then that both run and report the
/// version, then the encoders (S005-R3).
pub fn check(programs: &Programs, expect: &Expect) -> Result<(), String> {
    check_coded(programs, expect).map_err(|unavailable| unavailable.reason)
}

/// Like [`check`], with the reason's code: `missing` for a file that is
/// gone, `changed` for a hash that differs, `cannot-run` for a program that
/// does not run, `other-version` for another version, `other` for anything
/// else (S005-R3 as amended for S010-R14).
pub(crate) fn check_coded(programs: &Programs, expect: &Expect) -> Result<(), Unavailable> {
    check_hashes(programs, expect)?;
    let cannot_run = |text: String| Unavailable::new(UnavailableCode::CannotRun, text);
    for program in [&programs.ffmpeg, &programs.ffprobe] {
        let output = quick(program, &["-hide_banner", "-version"]).map_err(cannot_run)?;
        let found = reported_version(&output).ok_or_else(|| {
            Unavailable::new(
                UnavailableCode::Other,
                format!(
                    "{} did not report an FFmpeg version: {}",
                    program.display(),
                    first_line(&output)
                ),
            )
        })?;
        if let Some(wanted) = &expect.version
            && !version_matches(found, wanted)
        {
            return Err(Unavailable::new(
                UnavailableCode::OtherVersion,
                format!(
                    "{} is version {found}, not the pinned version {wanted}",
                    program.display()
                ),
            ));
        }
    }
    if !expect.encoders.is_empty() {
        let listed = quick(&programs.ffmpeg, &["-hide_banner", "-encoders"]).map_err(cannot_run)?;
        for encoder in &expect.encoders {
            if !has_encoder(&listed, encoder) {
                return Err(Unavailable::new(
                    UnavailableCode::Other,
                    format!("{} has no {encoder} encoder", programs.ffmpeg.display()),
                ));
            }
        }
    }
    Ok(())
}

/// Every file of `expect.hashes`, looked for beside the programs, has the
/// hash expected.
fn check_hashes(programs: &Programs, expect: &Expect) -> Result<(), Unavailable> {
    for (name, wanted) in &expect.hashes {
        let path = [&programs.ffmpeg, &programs.ffprobe]
            .into_iter()
            .find(|path| path.file_name().is_some_and(|file| file == name.as_str()))
            .cloned()
            .unwrap_or_else(|| programs.ffmpeg.with_file_name(name));
        let bytes = std::fs::read(&path).map_err(|error| {
            let code = if error.kind() == std::io::ErrorKind::NotFound {
                UnavailableCode::Missing
            } else {
                UnavailableCode::Other
            };
            Unavailable::new(code, format!("{} cannot be read: {error}", path.display()))
        })?;
        let found = hex(&Sha256::digest(&bytes));
        if found != *wanted {
            return Err(Unavailable::new(
                UnavailableCode::Changed,
                format!(
                    "{} differs from the pinned build (SHA-256 {found}, expected {wanted})",
                    path.display()
                ),
            ));
        }
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("").trim()
}

/// The version in the first line of `-version`: `ffmpeg version <v> ...`
/// or `ffprobe version <v> ...`.
pub fn reported_version(output: &str) -> Option<&str> {
    let line = first_line(output);
    let rest = line
        .strip_prefix("ffmpeg version ")
        .or_else(|| line.strip_prefix("ffprobe version "))?;
    rest.split_whitespace().next()
}

/// True when a reported version is the pinned one: the release builds
/// report it with an `n` in front and the build date after it.
pub fn version_matches(found: &str, wanted: &str) -> bool {
    let found = found.strip_prefix('n').unwrap_or(found);
    found
        .strip_prefix(wanted)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

/// True when `ffmpeg -encoders` lists the encoder by name.
pub fn has_encoder(listed: &str, encoder: &str) -> bool {
    listed
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(encoder))
}

/// Runs a program briefly, with no window and below normal priority, and
/// gives its standard output; ends it if it takes too long.
fn quick(program: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::quiet(&mut command);
    let mut child = command
        .spawn()
        .map_err(|error| format!("{} could not run: {error}", program.display()))?;
    let mut stdout = child.stdout.take().expect("piped");
    let reader = thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stdout.read_to_end(&mut text);
        text
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < CHECK_LIMIT => thread::sleep(Duration::from_millis(5)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!(
                    "{} did not answer within {} s",
                    program.display(),
                    CHECK_LIMIT.as_secs()
                ));
            }
        }
    };
    let text = String::from_utf8_lossy(&reader.join().unwrap_or_default()).into_owned();
    if !status.success() {
        return Err(format!(
            "{} could not run ({status}): {}",
            program.display(),
            first_line(&text)
        ));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s005_r3_pinned_values_read_from_binaries_toml() {
        let pinned = pinned();
        assert!(!pinned.version.is_empty());
        for name in ["ffmpeg.exe", "ffprobe.exe"] {
            let (_, sha256) = pinned
                .files
                .iter()
                .find(|(file, _)| file == name)
                .unwrap_or_else(|| panic!("no hash for {name}"));
            assert_eq!(sha256.len(), 64);
            assert!(sha256.chars().all(|c| c.is_ascii_hexdigit()));
        }
        // Another table's values are never taken.
        let other = read_pinned(
            "[[binary]]\nname = \"other\"\nversion = \"9\"\nfiles = [\n  { path = \"x\", sha256 = \"y\" },\n]\n\
             [[binary]]\nname = \"ffmpeg\"\nversion = \"1.2\"\nfiles = [\n  { path = \"ffmpeg.exe\", sha256 = \"ab\" },\n]\n",
        );
        assert_eq!(
            other,
            Pinned {
                version: "1.2".into(),
                files: vec![("ffmpeg.exe".into(), "ab".into())],
            }
        );
    }

    #[test]
    fn s005_r3_every_pinned_file_is_hashed() {
        if cfg!(windows) {
            // The libraries hold the code that runs, so they are checked too.
            let expect = Expect::this_system();
            assert_eq!(expect.hashes, pinned().files);
            assert!(expect.hashes.iter().any(|(name, _)| name.ends_with(".dll")));
        }
    }

    #[test]
    fn s005_r3_changed_library_is_unavailable() {
        let dir = std::env::temp_dir().join(format!("mediapp-locate-dll-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut hashes = Vec::new();
        for (name, content) in [
            ("ffmpeg.exe", "one"),
            ("ffprobe.exe", "two"),
            ("avcodec-63.dll", "three"),
        ] {
            std::fs::write(dir.join(name), content).unwrap();
            hashes.push((name.to_owned(), hex(&Sha256::digest(content.as_bytes()))));
        }
        let programs = Programs {
            ffmpeg: dir.join("ffmpeg.exe"),
            ffprobe: dir.join("ffprobe.exe"),
        };
        let expect = Expect {
            hashes,
            ..Expect::default()
        };
        check_hashes(&programs, &expect).expect("the files match");

        // The programs match; one library changed.
        std::fs::write(dir.join("avcodec-63.dll"), "changed").unwrap();
        let error = check(&programs, &expect).expect_err("a changed library");
        assert!(
            error.contains("avcodec-63.dll") && error.contains("differs from the pinned build"),
            "{error}"
        );
        // And one that is gone.
        std::fs::remove_file(dir.join("avcodec-63.dll")).unwrap();
        let error = check(&programs, &expect).expect_err("a missing library");
        assert!(error.contains("avcodec-63.dll"), "{error}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn s005_r3_version_compared_with_pinned() {
        let line = "ffmpeg version n9.1-34-g0cad0744d7-20261214 Copyright (c) 2000-2026";
        let found = reported_version(line).unwrap();
        assert!(version_matches(found, "9.1-34-g0cad0744d7"));
        assert!(!version_matches(found, "9.1-3"));
        assert!(!version_matches(found, "9.1.4-34-g0cad0744d7"));
        assert!(!version_matches(
            "n8.1.4-24-ge1b5b997de-20261214",
            "9.1-34-g0cad0744d7"
        ));
        assert_eq!(
            reported_version("ffprobe version 6.1.1 Copyright"),
            Some("6.1.1")
        );
        assert_eq!(reported_version("usage: where [/r dir]"), None);
    }

    #[test]
    fn s005_r1_encoders_read_by_name() {
        let listed = " V....D libx264              libx264 H.264\n V....D libx264rgb  x\n";
        assert!(has_encoder(listed, "libx264"));
        assert!(!has_encoder(listed, "libx265"));
    }
}
