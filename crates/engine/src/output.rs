//! Output naming and safe writing (spec 004): where a result goes, what it
//! is called, what happens when the name is taken, and how a file being
//! written is told apart from a finished one.
//!
//! An engine asks its [`StepContext`] for an [`Output`] and, when the file
//! is complete, calls `finish`. Between the two the file lives in the
//! destination folder as `name.ext.part`. A step whose file only feeds
//! another step asks for a [`Scratch`] file instead, which never gets a final
//! name. The context is the only place that decides names (S004).

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::{Reason, ReserveError, StepContext, StepError};

/// What an unfinished output's name ends with (S004-R4).
pub const PART: &str = ".part";

/// What a scratch file's name ends with. It differs from an output's
/// unfinished name, so a scratch file never makes a final name look taken.
pub const SCRATCH: &str = ".scratch.part";

/// The highest number tried in `name (N).ext` (S004-R8).
pub const MAX_NUMBER: u32 = 10_000;

/// What a step asks for when it wants a file to write (S004-R2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutputRequest<'a> {
    /// The output's extension, without the dot. May be empty.
    pub extension: &'a str,
    /// The step's own suffix, such as `speed_2x`. Empty adds nothing.
    pub suffix: &'a str,
    /// A name the user typed: used, cleaned, without suffixes.
    pub name: Option<&'a str>,
}

impl<'a> OutputRequest<'a> {
    pub fn new(extension: &'a str) -> Self {
        OutputRequest {
            extension,
            suffix: "",
            name: None,
        }
    }

    /// The step's own suffix.
    pub fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// A name the user typed, to be used in place of the source's name and
    /// the suffixes.
    pub fn named(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }
}

/// What the job gives one of its steps for naming outputs. Set by the
/// scheduler; a context made without it has no source and no destination.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    pub(crate) step: String,
    pub(crate) source: Option<PathBuf>,
    pub(crate) destination: Option<PathBuf>,
    /// Every input file of the job, as absolute paths (S004-R9).
    pub(crate) inputs: Arc<Vec<PathBuf>>,
    /// The steps this one is downstream of, the earliest first.
    pub(crate) ancestors: Vec<String>,
    /// The suffix each step of the job has used, by step id, shared by the
    /// whole job so that a later step's name carries the earlier ones.
    pub(crate) suffixes: Arc<Mutex<BTreeMap<String, String>>>,
    /// True for a step that only feeds another step.
    pub(crate) feeds_only: bool,
}

impl Scope {
    /// The parts of the names for a request, and this step's
    /// suffix added to the job's chain.
    fn naming(&self, folder: PathBuf, request: &OutputRequest<'_>, limits: Limits) -> Naming {
        let own = replace_illegal(request.suffix);
        let (base, suffixes) = match request.name {
            Some(typed) => (clean_name(typed), String::new()),
            None => {
                let mut suffixes = String::new();
                let mut chain = lock(&self.suffixes);
                for step in &self.ancestors {
                    if let Some(suffix) = chain.get(step).filter(|suffix| !suffix.is_empty()) {
                        suffixes.push('_');
                        suffixes.push_str(suffix);
                    }
                }
                if !own.is_empty() {
                    suffixes.push('_');
                    suffixes.push_str(&own);
                }
                chain.insert(self.step.clone(), own);
                (self.source_stem(), suffixes)
            }
        };
        let extension = replace_illegal(request.extension);
        let extension = extension
            .trim_start_matches('.')
            .trim_end_matches(['.', ' '])
            .to_owned();
        Naming {
            folder,
            base,
            suffixes,
            extension,
            limits,
        }
    }

    /// The source's name without its last extension, or `output` (S004-R2).
    fn source_stem(&self) -> String {
        self.source
            .as_deref()
            .and_then(Path::file_stem)
            .map(|stem| stem.to_string_lossy().into_owned())
            .filter(|stem| !stem.is_empty())
            .unwrap_or_else(|| "output".to_owned())
    }
}

/// The limits on a name, set by the file system (S004-R8, N2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// The longest file name.
    pub(crate) name: usize,
    /// The longest full path, where there is a limit.
    pub(crate) path: Option<usize>,
    /// Whether lengths count UTF-16 units (Windows) or bytes.
    pub(crate) utf16: bool,
    /// The highest number tried.
    pub(crate) max_number: u32,
}

impl Limits {
    pub(crate) fn this_system() -> Limits {
        if cfg!(windows) {
            // Long paths are not assumed on: the engine's programs do not
            // all handle them.
            Limits {
                name: 255,
                path: Some(259),
                utf16: true,
                max_number: MAX_NUMBER,
            }
        } else {
            Limits {
                name: 255,
                path: None,
                utf16: false,
                max_number: MAX_NUMBER,
            }
        }
    }

    pub(crate) fn units(&self, text: &str) -> usize {
        if self.utf16 {
            text.encode_utf16().count()
        } else {
            text.len()
        }
    }

    /// The start of the text that takes at most `room` units, cut on a
    /// character boundary.
    fn cut<'t>(&self, text: &'t str, room: usize) -> &'t str {
        let mut used = 0;
        let mut end = 0;
        for (at, character) in text.char_indices() {
            let width = if self.utf16 {
                character.len_utf16()
            } else {
                character.len_utf8()
            };
            if used + width > room {
                break;
            }
            used += width;
            end = at + character.len_utf8();
        }
        &text[..end]
    }
}

/// The parts of the names one request can make.
#[derive(Clone, Debug)]
pub(crate) struct Naming {
    pub(crate) folder: PathBuf,
    /// The part taken from the source's name, or the typed name. The only
    /// part that is shortened.
    pub(crate) base: String,
    /// `_suffix` for each suffix, in step order.
    pub(crate) suffixes: String,
    pub(crate) extension: String,
    pub(crate) limits: Limits,
}

impl Naming {
    /// The name for number `n` (1 is the plain name), shortened so that it
    /// and `tail` fit the limits; none if even the shortened name cannot
    /// fit (S004-R3, R8).
    pub(crate) fn name(&self, n: u32, tail: &str) -> Option<String> {
        let number = if n > 1 {
            format!(" ({n})")
        } else {
            String::new()
        };
        let dotted = if self.extension.is_empty() {
            String::new()
        } else {
            format!(".{}", self.extension)
        };
        let after = format!("{}{number}{dotted}", self.suffixes);
        let mut room = self.limits.name;
        if let Some(path) = self.limits.path {
            let folder = self.limits.units(&self.folder.to_string_lossy());
            room = room.min(path.checked_sub(folder + 1)?);
        }
        let room = room.checked_sub(self.limits.units(&after) + self.limits.units(tail))?;
        let mut base = self.limits.cut(&self.base, room);
        if base.len() < self.base.len() && after.is_empty() {
            base = base.trim_end_matches(['.', ' ']);
        }
        if base.is_empty() && after.is_empty() {
            return None;
        }
        Some(format!("{base}{after}"))
    }
}

/// An output being written: a reserved `name.ext.part` in the destination
/// folder. Write to [`Output::part`] or [`Output::file`], then give it to
/// `StepContext::finish`.
#[derive(Debug)]
pub struct Output {
    /// The unfinished file. Private: `finish` renames only the file the job
    /// reserved, never a path an engine puts here (S004-R5).
    part: PathBuf,
    file: Option<File>,
    naming: Naming,
    number: u32,
}

impl Output {
    /// The unfinished file's path.
    pub fn part(&self) -> &Path {
        &self.part
    }

    /// The open unfinished file, for an engine that writes it itself.
    pub fn file(&mut self) -> io::Result<&mut File> {
        self.file
            .as_mut()
            .ok_or_else(|| io::Error::other("the output file is closed"))
    }

    /// Closes the open file, for an engine whose program writes the
    /// unfinished file by its path.
    pub fn close(&mut self) {
        self.file = None;
    }
}

/// A file that only feeds another step: unfinished, never given a final
/// name, removed when the job ends (S004-R2).
#[derive(Debug)]
pub struct Scratch {
    pub path: PathBuf,
    pub file: File,
}

/// What a typed name becomes as one file name (S004-R11): separators, the
/// characters `< > : " / \ | ? *` and control characters become `_`,
/// trailing dots and spaces go, a reserved Windows name gets a `_` in front,
/// and an empty name becomes `output`.
pub fn clean_name(typed: &str) -> String {
    let replaced = replace_illegal(typed);
    let trimmed = replaced.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "output".to_owned();
    }
    let first = trimmed.split('.').next().unwrap_or("").trim_end();
    if is_reserved(first) {
        format!("_{trimmed}")
    } else {
        trimmed.to_owned()
    }
}

/// The name a source's output would be given now, without reserving anything
/// (S018-R21): the same rules as [`StepContext::output`]. Another one may
/// still take it before the job runs.
pub fn proposed_name(source: &Path, request: &OutputRequest<'_>) -> Option<String> {
    let scope = Scope {
        source: Some(source.to_path_buf()),
        ..Scope::default()
    };
    let folder = absolute(source).parent()?.to_path_buf();
    let taken = |name: &str| {
        [name.to_owned(), format!("{name}{PART}")]
            .iter()
            .any(|name| folder.join(name).symlink_metadata().is_ok())
    };
    let naming = scope.naming(folder.clone(), request, Limits::this_system());
    (1..=MAX_NUMBER)
        .map_while(|n| naming.name(n, PART))
        .find(|name| !taken(name))
}

fn replace_illegal(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() || "<>:\"/\\|?*".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect()
}

/// The names Windows reserves, with or without an extension.
fn is_reserved(name: &str) -> bool {
    let upper = name.to_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    ["COM", "LPT"].iter().any(|device| {
        upper.strip_prefix(device).is_some_and(|rest| {
            let mut characters = rest.chars();
            matches!(
                (characters.next(), characters.next()),
                (Some('0'..='9' | '¹' | '²' | '³'), None)
            )
        })
    })
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The failure for a folder that cannot be written (S004-R7).
fn cannot_write(folder: &Path, why: impl std::fmt::Display) -> StepError {
    StepError::new(
        Reason::CannotWrite,
        format!("cannot write to the folder: {why}"),
    )
    .with_file(folder)
}

/// The failure for a file that could not be created or moved in the folder.
fn write_failure(folder: &Path, path: &Path, error: &io::Error) -> StepError {
    match Reason::of_write(error) {
        Reason::CannotWrite => cannot_write(folder, error),
        reason => StepError::new(reason, format!("cannot write the file: {error}")).with_file(path),
    }
}

impl StepContext {
    /// Starts a named output: reserves `name.ext.part` in the destination
    /// folder, under the first free name (S004-R1 to R4, R7 to R11). Only a
    /// step that gives a final result of the workflow may ask for one.
    pub fn output(&self, request: &OutputRequest<'_>) -> Result<Output, StepError> {
        self.output_with(request, Limits::this_system())
    }

    /// Gives the finished output its final name with a rename that never
    /// replaces a file: if the name was taken while the job ran, the next
    /// free name is used. Returns the final path (S004-R5).
    pub fn finish(&self, output: Output) -> Result<PathBuf, StepError> {
        self.finish_with(output)
    }

    /// Reserves a scratch file for a step whose file only feeds another step
    /// (S004-R2). It is removed when the job ends.
    pub fn scratch(&self, request: &OutputRequest<'_>) -> Result<Scratch, StepError> {
        self.scratch_with(request, Limits::this_system())
    }

    /// Stops the job from removing a path it reserved, without deleting it:
    /// for a file that has been renamed to a name the job does not own.
    pub fn release(&self, path: impl AsRef<Path>) {
        let path = absolute(path.as_ref());
        lock(&self.files).retain(|kept| *kept != path);
    }

    /// Records a file the job created by a means other than `reserve`.
    fn own(&self, path: &Path) {
        let path = absolute(path);
        let mut files = lock(&self.files);
        if !files.contains(&path) {
            files.push(path);
        }
    }

    /// True when the job reserved or made the path.
    fn owns(&self, path: &Path) -> bool {
        let path = absolute(path);
        lock(&self.files).contains(&path)
    }

    pub(crate) fn output_with(
        &self,
        request: &OutputRequest<'_>,
        limits: Limits,
    ) -> Result<Output, StepError> {
        if self.outside {
            return Err(StepError::new(
                Reason::Other,
                crate::contract::outside_refusal().to_string(),
            ));
        }
        if self.scope.feeds_only {
            return Err(StepError::new(
                Reason::Other,
                "a step that only feeds another step writes a scratch file, not an output",
            ));
        }
        let naming = self.naming(request, limits)?;
        for number in 1..=limits.max_number {
            let Some(name) = naming.name(number, PART) else {
                return Err(no_name(&naming.folder));
            };
            let path = naming.folder.join(&name);
            if self
                .taken(&path)
                .map_err(|error| write_failure(&naming.folder, &path, &error))?
            {
                continue;
            }
            let part = naming.folder.join(format!("{name}{PART}"));
            match self.reserve(&part) {
                Ok(file) => {
                    return Ok(Output {
                        part,
                        file: Some(file),
                        naming,
                        number,
                    });
                }
                // A leftover of an earlier crash, or another job's: taken.
                Err(ReserveError::Exists(_)) => continue,
                Err(ReserveError::Io { path, error }) => {
                    return Err(write_failure(&naming.folder, &path, &error));
                }
            }
        }
        Err(no_name(&naming.folder))
    }

    pub(crate) fn finish_with(&self, mut output: Output) -> Result<PathBuf, StepError> {
        output.close();
        let naming = &output.naming;
        // Only the file this job reserved is renamed into the folder: never
        // an input or a file some other job or the user made.
        if !self.owns(&output.part) {
            return Err(StepError::new(
                Reason::Other,
                format!(
                    "{} is not a file this job reserved, so it is not given a final name",
                    output.part.display()
                ),
            ));
        }
        for number in output.number..=naming.limits.max_number {
            let Some(name) = naming.name(number, PART) else {
                return Err(no_name(&naming.folder));
            };
            let path = naming.folder.join(name);
            if self.place(&output.part, &path, &naming.folder)? {
                return Ok(path);
            }
        }
        Err(no_name(&naming.folder))
    }

    pub(crate) fn scratch_with(
        &self,
        request: &OutputRequest<'_>,
        limits: Limits,
    ) -> Result<Scratch, StepError> {
        if self.outside {
            return Err(StepError::new(
                Reason::Other,
                crate::contract::outside_refusal().to_string(),
            ));
        }
        let naming = self.naming(request, limits)?;
        for number in 1..=limits.max_number {
            let Some(name) = naming.name(number, SCRATCH) else {
                return Err(no_name(&naming.folder));
            };
            let path = naming.folder.join(format!("{name}{SCRATCH}"));
            match self.reserve(&path) {
                Ok(file) => return Ok(Scratch { path, file }),
                Err(ReserveError::Exists(_)) => continue,
                Err(ReserveError::Io { path, error }) => {
                    return Err(write_failure(&naming.folder, &path, &error));
                }
            }
        }
        Err(no_name(&naming.folder))
    }

    /// Moves the unfinished file to `to` unless something is there. True
    /// when it was moved; false when the name is taken.
    pub(crate) fn place(&self, part: &Path, to: &Path, folder: &Path) -> Result<bool, StepError> {
        self.place_with(part, to, folder, &noreplace::rename, &link_file)
    }

    /// `place` with the system's calls given, so a test can make the system
    /// lack them. The unfinished name is released before the move, so that it
    /// is never on the removal list once another job may reserve it; the job
    /// owns it again if the file stays there.
    pub(crate) fn place_with(
        &self,
        part: &Path,
        to: &Path,
        folder: &Path,
        rename: &dyn Fn(&Path, &Path) -> io::Result<noreplace::Moved>,
        link: &dyn Fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<bool, StepError> {
        self.release(part);
        let placed = match rename(part, to) {
            Ok(noreplace::Moved::Done) => Ok(true),
            Ok(noreplace::Moved::Exists) => Ok(false),
            Ok(noreplace::Moved::Unsupported) => self.place_without_rename(part, to, folder, link),
            Err(error) => Err(write_failure(folder, to, &error)),
        };
        match placed {
            Ok(true) => self.own(to),
            // Still there, so the job must still remove it on failure.
            _ => self.own(part),
        }
        placed
    }

    /// The way to give a name where the system has no rename that refuses to
    /// replace: a hard link, which fails with "exists" where something is at
    /// the new name, then the removal of the unfinished name. Where the file
    /// system has no hard links either, reserve the final name with an
    /// exclusive create and rename over that empty file, which is the job's
    /// own.
    fn place_without_rename(
        &self,
        part: &Path,
        to: &Path,
        folder: &Path,
        link: &dyn Fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<bool, StepError> {
        match link(part, to) {
            Ok(()) => {
                // Both names now hold the file; the job owns the new one, and
                // the old one stays on its list when it cannot be removed.
                self.own(to);
                if fs::remove_file(part).is_err() {
                    self.own(part);
                }
                Ok(true)
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            // No hard links here, or none for this folder.
            Err(_) => self.place_by_reservation(part, to, folder),
        }
    }

    /// Reserves the final name with an exclusive create, then renames over
    /// that empty file. A last resort: another process can delete the empty
    /// file and make its own in the gap.
    pub(crate) fn place_by_reservation(
        &self,
        part: &Path,
        to: &Path,
        folder: &Path,
    ) -> Result<bool, StepError> {
        match self.reserve(to) {
            Ok(file) => drop(file),
            Err(ReserveError::Exists(_)) => return Ok(false),
            Err(ReserveError::Io { path, error }) => {
                return Err(write_failure(folder, &path, &error));
            }
        }
        // The final path is reserved, so it is the job's own to replace. If
        // this fails, both files stay on the job's list and are removed.
        fs::rename(part, to).map_err(|error| write_failure(folder, to, &error))?;
        Ok(true)
    }

    /// True when something is at the path, or it is an input of the job
    /// (S004-R3, R9).
    fn taken(&self, path: &Path) -> io::Result<bool> {
        if self.scope.inputs.iter().any(|input| input == path) {
            return Ok(true);
        }
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }

    fn naming(&self, request: &OutputRequest<'_>, limits: Limits) -> Result<Naming, StepError> {
        Ok(self.scope.naming(self.folder()?, request, limits))
    }

    /// The folder the job writes in: the destination, else the source's
    /// folder; it must exist (S004-R1, R6, R7).
    fn folder(&self) -> Result<PathBuf, StepError> {
        let folder = match (&self.scope.destination, &self.scope.source) {
            (Some(destination), _) => absolute(destination),
            (None, Some(source)) => match absolute(source).parent() {
                Some(parent) => parent.to_path_buf(),
                None => return Err(cannot_write(source, "the source has no folder")),
            },
            (None, None) => {
                return Err(StepError::new(
                    Reason::CannotWrite,
                    "cannot write to the folder: the job has no source file and no destination",
                ));
            }
        };
        match fs::metadata(&folder) {
            Ok(metadata) if metadata.is_dir() => Ok(folder),
            Ok(_) => Err(cannot_write(&folder, "it is not a folder")),
            Err(error) => Err(cannot_write(&folder, error)),
        }
    }
}

fn no_name(folder: &Path) -> StepError {
    cannot_write(folder, "no free name could be made")
}

/// A hard link, for `place_with`.
fn link_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to)
}

/// A path made absolute, or as given if that is not possible.
pub(crate) fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// A rename that never replaces what is at the new name, where the system
/// has one (S004-R5).
pub(crate) mod noreplace {
    use std::io;
    use std::path::Path;

    // Windows has the rename, so it never answers `Unsupported`.
    #[cfg_attr(windows, allow(dead_code))]
    pub(crate) enum Moved {
        Done,
        /// Something is at the new name; nothing was changed.
        Exists,
        /// The system or its file system has no such rename.
        Unsupported,
    }

    /// Windows: `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`.
    #[cfg(windows)]
    pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<Moved> {
        use std::os::windows::ffi::OsStrExt;

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
        }
        const ERROR_FILE_EXISTS: i32 = 80;
        const ERROR_ALREADY_EXISTS: i32 = 183;

        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect::<Vec<u16>>()
        };
        let (from, to) = (wide(from), wide(to));
        // SAFETY: both names end with a NUL and stay alive for the call; no
        // flag is given, so an existing file at the new name is never
        // replaced.
        let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) };
        if moved != 0 {
            return Ok(Moved::Done);
        }
        let error = io::Error::last_os_error();
        match error.raw_os_error() {
            Some(ERROR_FILE_EXISTS | ERROR_ALREADY_EXISTS) => Ok(Moved::Exists),
            _ => Err(error),
        }
    }

    /// Linux: `renameat2` with `RENAME_NOREPLACE`. macOS: `renamex_np` with
    /// `RENAME_EXCL`.
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<Moved> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;

        let name = |path: &Path| {
            CString::new(path.as_os_str().as_bytes())
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))
        };
        let (from, to) = (name(from)?, name(to)?);
        if call(&from, &to) == 0 {
            return Ok(Moved::Done);
        }
        let error = io::Error::last_os_error();
        let code = error.raw_os_error();
        if code == Some(libc::EEXIST) {
            return Ok(Moved::Exists);
        }
        // The system or the file system has no such rename.
        let unsupported = [libc::ENOSYS, libc::EINVAL, libc::ENOTSUP, libc::EOPNOTSUPP];
        if code.is_some_and(|code| unsupported.contains(&code)) {
            return Ok(Moved::Unsupported);
        }
        Err(error)
    }

    #[cfg(target_os = "linux")]
    fn call(from: &std::ffi::CString, to: &std::ffi::CString) -> libc::c_int {
        // SAFETY: both are valid NUL-terminated names that outlive the call.
        unsafe {
            libc::renameat2(
                libc::AT_FDCWD,
                from.as_ptr(),
                libc::AT_FDCWD,
                to.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        }
    }

    #[cfg(target_os = "macos")]
    fn call(from: &std::ffi::CString, to: &std::ffi::CString) -> libc::c_int {
        // SAFETY: both are valid NUL-terminated names that outlive the call.
        unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) }
    }

    /// Any other system has none: the caller reserves the name first.
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    pub(crate) fn rename(_from: &Path, _to: &Path) -> io::Result<Moved> {
        Ok(Moved::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::StepShared;
    use std::io::Write;
    use std::time::{Duration, Instant};

    fn folder(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mediapp-output-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the folder is made");
        dir
    }

    type Files = Arc<Mutex<Vec<PathBuf>>>;

    /// A context for a final step of a job whose source is `clip.mov` in
    /// `dir`, and the list of files the job would remove.
    fn context(dir: &Path) -> (StepContext, Files) {
        let files = Files::default();
        let cx =
            StepContext::new(Arc::new(StepShared::new()), Arc::clone(&files)).with_scope(Scope {
                step: "s".into(),
                source: Some(dir.join("clip.mov")),
                ..Scope::default()
            });
        (cx, files)
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn small(name: usize, utf16: bool) -> Limits {
        Limits {
            name,
            path: None,
            utf16,
            max_number: MAX_NUMBER,
        }
    }

    fn naming(base: &str, suffixes: &str, limits: Limits) -> Naming {
        Naming {
            folder: PathBuf::from("folder"),
            base: base.into(),
            suffixes: suffixes.into(),
            extension: "mp4".into(),
            limits,
        }
    }

    #[test]
    fn s004_r11_typed_name_cannot_escape_folder() {
        for typed in [
            "..\\x",
            "../x",
            "a/b/../c",
            "C:\\temp\\x",
            "/etc/passwd",
            "\\\\server\\share",
        ] {
            let clean = clean_name(typed);
            assert!(!clean.contains(['/', '\\', ':']), "{typed} -> {clean}");
            assert_eq!(Path::new(&clean).components().count(), 1, "{clean}");
        }
        assert_eq!(clean_name("..\\x"), ".._x");
        assert_eq!(clean_name(".."), "output");
    }

    #[test]
    fn s004_r11_reserved_windows_name() {
        assert_eq!(clean_name("CON"), "_CON");
        assert_eq!(clean_name("nul.txt"), "_nul.txt");
        assert_eq!(clean_name("Com1"), "_Com1");
        assert_eq!(clean_name("LPT9"), "_LPT9");
        assert_eq!(clean_name("aux "), "_aux");
        // Not reserved: only the whole first part counts.
        assert_eq!(clean_name("console"), "console");
        assert_eq!(clean_name("COM10"), "COM10");
        assert_eq!(clean_name("my.con"), "my.con");
    }

    #[test]
    fn s004_r11_characters_replaced_and_trailing_removed() {
        assert_eq!(clean_name("a<b>c:d\"e|f?g*h"), "a_b_c_d_e_f_g_h");
        assert_eq!(clean_name("x\u{7}y\tz"), "x_y_z");
        assert_eq!(clean_name("name. . "), "name");
        assert_eq!(clean_name("My Movie"), "My Movie");
        assert_eq!(clean_name(""), "output");
        assert_eq!(clean_name("..."), "output");
        assert_eq!(clean_name("   "), "output");
    }

    #[test]
    fn s004_r8_cut_on_character_boundary() {
        // Bytes: each "é" takes two. 20 - "_ab" (3) - ".mp4" (4) - ".part" (5).
        let bytes = naming("ééééééé", "_ab", small(20, false));
        assert_eq!(bytes.name(1, PART).as_deref(), Some("éééé_ab.mp4"));
        // UTF-16 units: each emoji takes two. 17 - 3 - 4 - 5 = 5 units.
        let units = naming("😀😀😀😀", "_ab", small(17, true));
        assert_eq!(units.name(1, PART).as_deref(), Some("😀😀_ab.mp4"));
    }

    #[test]
    fn s004_r8_suffixes_number_and_extension_kept_whole() {
        let long = "x".repeat(400);
        let naming = naming(&long, "_speed_2x_muted", small(255, false));
        for number in [1, 2, 99, 10_000] {
            let name = naming.name(number, PART).expect("it fits");
            assert!(name.len() + PART.len() <= 255, "{}", name.len());
            assert!(
                name.ends_with("_speed_2x_muted.mp4")
                    || name.ends_with(&format!("_speed_2x_muted ({number}).mp4")),
                "{name}"
            );
        }
        // The number sits before the extension, after the suffixes.
        assert!(
            naming
                .name(10_000, PART)
                .unwrap()
                .ends_with("_speed_2x_muted (10000).mp4")
        );
    }

    #[test]
    fn s004_r8_path_length_limit() {
        // A folder of 240 units leaves 259 - 241 = 18 for the name.
        let folder = format!("C:\\{}", "d".repeat(237));
        assert_eq!(folder.len(), 240);
        let limits = Limits {
            name: 255,
            path: Some(259),
            utf16: true,
            max_number: MAX_NUMBER,
        };
        let naming = Naming {
            folder: PathBuf::from(folder),
            base: "a_very_long_source_name".into(),
            suffixes: String::new(),
            extension: "mp4".into(),
            limits,
        };
        let name = naming.name(1, PART).expect("it fits");
        assert_eq!(name, "a_very_lo.mp4");
        // The folder, the separator and the unfinished name fill 259 exactly.
        assert_eq!(240 + 1 + name.len() + PART.len(), 259);
    }

    #[test]
    fn s004_r8_cannot_fit_fails_the_job_naming_the_folder() {
        let dir = folder("cannot-fit");
        let (cx, files) = context(&dir);
        // The suffix and the extension alone are longer than the limit.
        let request = OutputRequest::new("mp4").suffix("a_suffix_longer_than_it_can_hold");
        let error = cx.output_with(&request, small(16, false)).unwrap_err();
        assert_eq!(error.reason, Reason::CannotWrite);
        assert_eq!(error.file.as_deref(), Some(dir.as_path()));
        assert!(names(&dir).is_empty());
        assert!(files.lock().unwrap().is_empty());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r8_number_search_stops_at_the_limit() {
        let dir = folder("search-limit");
        let (cx, _) = context(&dir);
        let limits = Limits {
            max_number: 3,
            ..small(255, false)
        };
        for name in ["clip.mp4", "clip (2).mp4", "clip (3).mp4"] {
            fs::write(dir.join(name), "theirs").unwrap();
        }
        let error = cx
            .output_with(&OutputRequest::new("mp4"), limits)
            .unwrap_err();
        assert_eq!(error.reason, Reason::CannotWrite);
        assert_eq!(error.file.as_deref(), Some(dir.as_path()));
        // Nothing was created.
        assert_eq!(names(&dir).len(), 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r4_part_is_reserved_through_the_engine() {
        let dir = folder("part-reserved");
        let (cx, files) = context(&dir);
        let output = cx.output(&OutputRequest::new("mp4")).unwrap();
        assert_eq!(output.part, dir.join("clip.mp4.part"));
        assert!(output.part.is_file());
        assert_eq!(*files.lock().unwrap(), vec![output.part().to_path_buf()]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_part_not_in_removal_list_after_finish() {
        let dir = folder("part-released");
        let (cx, files) = context(&dir);
        let mut output = cx.output(&OutputRequest::new("mp4")).unwrap();
        output.file().unwrap().write_all(b"video").unwrap();
        let part = output.part.clone();
        let done = cx.finish(output).unwrap();
        assert_eq!(done, dir.join("clip.mp4"));
        assert_eq!(fs::read(&done).unwrap(), b"video");
        assert!(!part.exists());
        // Only the final file is the job's, so a later job that reserves
        // the same unfinished name is never touched by this job's removal.
        assert_eq!(*files.lock().unwrap(), vec![done]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_release_removes_from_the_list_without_deleting() {
        let dir = folder("release");
        let (cx, files) = context(&dir);
        let output = cx.output(&OutputRequest::new("mp4")).unwrap();
        cx.release(&output.part);
        assert!(files.lock().unwrap().is_empty());
        assert!(output.part.is_file());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_final_name_taken_during_job_gets_next_number() {
        let dir = folder("taken-meanwhile");
        let (cx, files) = context(&dir);
        let mut output = cx.output(&OutputRequest::new("mp4")).unwrap();
        output.file().unwrap().write_all(b"mine").unwrap();
        fs::write(dir.join("clip.mp4"), "theirs").unwrap();
        let done = cx.finish(output).unwrap();
        assert_eq!(done, dir.join("clip (2).mp4"));
        assert_eq!(fs::read(dir.join("clip.mp4")).unwrap(), b"theirs");
        assert_eq!(fs::read(&done).unwrap(), b"mine");
        assert_eq!(names(&dir), ["clip (2).mp4", "clip.mp4"]);
        assert_eq!(*files.lock().unwrap(), vec![done]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_rename_never_replaces() {
        let dir = folder("no-replace");
        let (from, taken, free) = (dir.join("from"), dir.join("taken"), dir.join("free"));
        fs::write(&from, "new").unwrap();
        fs::write(&taken, "old").unwrap();
        let first = noreplace::rename(&from, &taken).unwrap();
        if matches!(first, noreplace::Moved::Unsupported) {
            eprintln!("skipped: this file system has no rename that refuses to replace");
            return;
        }
        assert!(matches!(first, noreplace::Moved::Exists));
        assert_eq!(fs::read(&taken).unwrap(), b"old");
        assert_eq!(fs::read(&from).unwrap(), b"new");
        // A folder at the new name is never replaced either.
        let sub = dir.join("sub");
        fs::create_dir(&sub).unwrap();
        assert!(matches!(
            noreplace::rename(&from, &sub).unwrap(),
            noreplace::Moved::Exists
        ));
        assert!(sub.is_dir());
        assert!(matches!(
            noreplace::rename(&from, &free).unwrap(),
            noreplace::Moved::Done
        ));
        assert_eq!(fs::read(&free).unwrap(), b"new");
        assert!(!from.exists());
        let _ = fs::remove_dir_all(dir);
    }

    fn hard_link(from: &Path, to: &Path) -> io::Result<()> {
        fs::hard_link(from, to)
    }

    /// A system with no rename that refuses to replace.
    fn no_rename(_: &Path, _: &Path) -> io::Result<noreplace::Moved> {
        Ok(noreplace::Moved::Unsupported)
    }

    /// A file system with no hard links.
    fn no_link(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }

    /// A job that reserved `clip.mp4.part`, holding "new".
    fn reserved_part(name: &str) -> (PathBuf, StepContext, Files, PathBuf) {
        let dir = folder(name);
        let (cx, files) = context(&dir);
        let part = dir.join("clip.mp4.part");
        drop(cx.reserve(&part).unwrap());
        fs::write(&part, "new").unwrap();
        (dir, cx, files, part)
    }

    #[test]
    fn s004_r5_hard_link_fallback_never_replaces() {
        // The rename is forced to be unsupported: the hard link decides.
        let (dir, cx, files, part) = reserved_part("link-fallback");
        let taken = dir.join("clip.mp4");
        fs::write(&taken, "old").unwrap();
        assert!(
            !cx.place_with(&part, &taken, &dir, &no_rename, &hard_link)
                .unwrap()
        );
        assert_eq!(fs::read(&taken).unwrap(), b"old");
        assert_eq!(fs::read(&part).unwrap(), b"new");
        // The file is still there, so the job still removes it.
        assert_eq!(*files.lock().unwrap(), vec![part.clone()]);

        // A free name: the file takes it and the unfinished name goes.
        let free = dir.join("clip (2).mp4");
        assert!(
            cx.place_with(&part, &free, &dir, &no_rename, &hard_link)
                .unwrap()
        );
        assert_eq!(fs::read(&free).unwrap(), b"new");
        assert!(!part.exists());
        assert_eq!(*files.lock().unwrap(), vec![free]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_reservation_fallback_never_replaces() {
        // Neither the rename nor a hard link: the name is reserved first.
        let (dir, cx, files, part) = reserved_part("fallback");
        let taken = dir.join("clip.mp4");
        fs::write(&taken, "old").unwrap();
        // A name that is taken: nothing changes.
        assert!(
            !cx.place_with(&part, &taken, &dir, &no_rename, &no_link)
                .unwrap()
        );
        assert_eq!(fs::read(&taken).unwrap(), b"old");
        assert_eq!(fs::read(&part).unwrap(), b"new");
        assert_eq!(*files.lock().unwrap(), vec![part.clone()]);
        // A free name: the unfinished file takes it and disappears.
        let free = dir.join("clip (2).mp4");
        assert!(
            cx.place_with(&part, &free, &dir, &no_rename, &no_link)
                .unwrap()
        );
        assert_eq!(fs::read(&free).unwrap(), b"new");
        assert!(!part.exists());
        assert_eq!(*files.lock().unwrap(), vec![free]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_part_stays_owned_when_the_move_fails() {
        let (dir, cx, files, part) = reserved_part("move-fails");
        let broken = |_: &Path, _: &Path| -> io::Result<noreplace::Moved> {
            Err(io::Error::from(io::ErrorKind::PermissionDenied))
        };
        let free = dir.join("clip.mp4");
        assert!(
            cx.place_with(&part, &free, &dir, &broken, &hard_link)
                .is_err()
        );
        assert_eq!(*files.lock().unwrap(), vec![part.clone()]);
        assert!(part.is_file());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r5_finish_refuses_a_file_the_job_did_not_reserve() {
        let dir = folder("not-reserved");
        let (cx, files) = context(&dir);
        let mut output = cx.output(&OutputRequest::new("mp4")).unwrap();
        // A file of the user's, which an engine put in the output's place.
        let theirs = dir.join("theirs.mov");
        fs::write(&theirs, "theirs").unwrap();
        let reserved = output.part().to_path_buf();
        output.part = theirs.clone();
        let error = cx.finish(output).unwrap_err();
        assert_eq!(error.reason, Reason::Other);
        assert_eq!(fs::read(&theirs).unwrap(), b"theirs");
        assert!(!dir.join("clip.mp4").exists());
        // The job's list is as it was, and never took the user's file.
        assert_eq!(*files.lock().unwrap(), vec![reserved]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r2_step_that_only_feeds_another_cannot_write_a_named_output() {
        let dir = folder("feeds-only");
        let files = Files::default();
        let cx =
            StepContext::new(Arc::new(StepShared::new()), Arc::clone(&files)).with_scope(Scope {
                source: Some(dir.join("clip.mov")),
                feeds_only: true,
                ..Scope::default()
            });
        let error = cx.output(&OutputRequest::new("mp4")).unwrap_err();
        assert_eq!(error.reason, Reason::Other);
        assert!(names(&dir).is_empty());
        // A scratch file is allowed, with a name that is not a final one.
        let scratch = cx.scratch(&OutputRequest::new("mp4")).unwrap();
        assert_eq!(scratch.path, dir.join("clip.mp4.scratch.part"));
        assert_eq!(*files.lock().unwrap(), vec![scratch.path.clone()]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_r2_suffix_chain_follows_the_steps_upstream_only() {
        let dir = folder("chain");
        let suffixes: Arc<Mutex<BTreeMap<String, String>>> = Arc::default();
        let step = |id: &str, ancestors: &[&str]| {
            StepContext::new(Arc::new(StepShared::new()), Files::default()).with_scope(Scope {
                step: id.into(),
                source: Some(dir.join("clip.mov")),
                ancestors: ancestors.iter().map(|id| (*id).to_owned()).collect(),
                suffixes: Arc::clone(&suffixes),
                ..Scope::default()
            })
        };
        let request = |suffix| OutputRequest::new("mp4").suffix(suffix);
        let a = step("a", &[]).scratch(&request("speed_2x")).unwrap();
        let b = step("b", &["a"]).output(&request("muted")).unwrap();
        let c = step("c", &["a"]).output(&request("gray")).unwrap();
        assert_eq!(a.path, dir.join("clip_speed_2x.mp4.scratch.part"));
        assert_eq!(b.part, dir.join("clip_speed_2x_muted.mp4.part"));
        assert_eq!(c.part, dir.join("clip_speed_2x_gray.mp4.part"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_n1_name_after_1000_taken_under_100ms() {
        let dir = folder("thousand");
        fs::write(dir.join("clip.mp4"), "").unwrap();
        for number in 2..=1000 {
            fs::write(dir.join(format!("clip ({number}).mp4")), "").unwrap();
        }
        // The median of five, so that one slow disk answer does not decide.
        let mut times = Vec::new();
        for _ in 0..5 {
            let (cx, _) = context(&dir);
            let start = Instant::now();
            let output = cx.output(&OutputRequest::new("mp4")).unwrap();
            times.push(start.elapsed());
            assert!(
                output.part.to_string_lossy().contains("(10"),
                "{:?}",
                output.part
            );
        }
        times.sort();
        assert!(times[2] < Duration::from_millis(100), "{times:?}");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s004_n2_name_limits_follow_the_system() {
        let limits = Limits::this_system();
        assert_eq!(limits.name, 255);
        assert_eq!(limits.utf16, cfg!(windows));
        assert_eq!(limits.path, cfg!(windows).then_some(259));
        assert_eq!(limits.max_number, 10_000);
    }

    #[test]
    fn s004_r4_reservations_only_through_the_engine() {
        // No crate outside the engine reserves a file by itself: operations
        // get their output paths through the rules of this spec.
        fn scan(dir: &Path, found: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    scan(&path, found);
                } else if path.extension().is_some_and(|ext| ext == "rs")
                    && fs::read_to_string(&path).is_ok_and(|text| text.contains(".reserve("))
                {
                    found.push(path);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let mut found = Vec::new();
        scan(&root.join("src-tauri").join("src"), &mut found);
        for crate_dir in fs::read_dir(root.join("crates")).unwrap().flatten() {
            if crate_dir.file_name() != "engine" {
                scan(&crate_dir.path().join("src"), &mut found);
            }
        }
        assert!(found.is_empty(), "{found:?}");
    }
}
