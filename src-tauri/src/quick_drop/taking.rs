//! Taking dropped or chosen items as waiting files (S010-R6 to R9).
//!
//! Plain `std::fs`, run on Quick Drop's own thread, never on the window's
//! thread: a folder on a slow drive may take long to list.
//!
//! - Each item is looked at without following a link (R7). A folder is
//!   listed one level deep; every entry that is not a folder is taken as a
//!   file, links included, as given; subfolders are not entered (R6). Any
//!   other item, a link to a folder included, is taken as a file as given,
//!   and reading then finds whether it is usable.
//! - Inside a dropped folder, hidden and system files are left out (R8); a
//!   hidden file dropped by itself is taken.
//! - A folder that cannot be listed is one file that cannot be read, named
//!   by its path (R9); so is an entry that fails during the listing.
//! - Paths are made absolute lexically; each has a key, compared as the
//!   file system compares names, so a file is taken once (R7).

use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use super::platform;

/// How many files are handed over at once while a folder is listed, so the
/// count of waiting files grows during a long listing (S010-R12).
const CHUNK: usize = 512;

/// One file taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    /// The path as given, made absolute.
    pub path: PathBuf,
    /// What the path is compared by (R7).
    pub key: OsString,
    /// True for a folder that could not be listed (R9): it cannot be read.
    pub unreadable: bool,
}

impl Taken {
    fn file(path: PathBuf) -> Taken {
        Taken {
            key: platform::key(&path),
            path,
            unreadable: false,
        }
    }

    fn unreadable(path: PathBuf) -> Taken {
        Taken {
            key: platform::key(&path),
            path,
            unreadable: true,
        }
    }
}

/// The path made absolute without touching the disk, so a link is never
/// followed; on Windows `.` and `..` are resolved too.
fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Lists the items, handing the files found to `batch` in order, a chunk at
/// a time. Gives how many files were found, before any is compared with the
/// files already waiting; none means the screen says no file was found.
pub fn list(items: &[PathBuf], mut batch: impl FnMut(Vec<Taken>)) -> usize {
    let mut found = 0;
    let mut chunk = Vec::new();
    let mut push = |taken: Taken, chunk: &mut Vec<Taken>| {
        found += 1;
        chunk.push(taken);
        if chunk.len() >= CHUNK {
            batch(std::mem::take(chunk));
        }
    };
    for item in items {
        let path = absolute(item);
        let folder = fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.is_dir());
        if !folder {
            push(Taken::file(path), &mut chunk);
            continue;
        }
        match fs::read_dir(&path) {
            Err(_) => push(Taken::unreadable(path), &mut chunk),
            Ok(entries) => {
                let mut files = Vec::new();
                let mut failed = false;
                for entry in entries {
                    let Ok(entry) = entry else {
                        failed = true;
                        continue;
                    };
                    // The entry's own type: a link to a folder is not one.
                    if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                        continue;
                    }
                    if platform::is_hidden(&entry) {
                        continue;
                    }
                    files.push(entry.path());
                }
                files.sort();
                for file in files {
                    push(Taken::file(file), &mut chunk);
                }
                if failed {
                    push(Taken::unreadable(path), &mut chunk);
                }
            }
        }
    }
    if !chunk.is_empty() {
        batch(chunk);
    }
    found
}

/// The files of a chunk whose key is not taken yet; their keys are taken
/// (R7).
pub fn keep_new(keys: &mut HashSet<OsString>, chunk: Vec<Taken>) -> Vec<Taken> {
    chunk
        .into_iter()
        .filter(|taken| keys.insert(taken.key.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mediapp-taking-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("the folder is created");
        dir
    }

    fn touch(path: &Path) -> PathBuf {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).unwrap();
        }
        fs::write(path, "x").unwrap();
        path.to_path_buf()
    }

    /// Takes the items as the core does: listed, then each key once.
    fn take(items: &[PathBuf]) -> (Vec<Taken>, usize) {
        let mut keys = HashSet::new();
        let mut taken = Vec::new();
        let found = list(items, |chunk| taken.extend(keep_new(&mut keys, chunk)));
        (taken, found)
    }

    fn paths(taken: &[Taken]) -> Vec<PathBuf> {
        taken.iter().map(|taken| taken.path.clone()).collect()
    }

    #[test]
    fn s010_r6_files_and_first_level_of_folders() {
        let dir = temp_dir("r6-first-level");
        let alone = touch(&dir.join("alone.mp4"));
        let folder = dir.join("folder");
        let b = touch(&folder.join("b.png"));
        let a = touch(&folder.join("a.gif"));
        touch(&folder.join("inner").join("deep.mp4"));
        let (taken, found) = take(&[alone.clone(), folder]);
        // The file as it is, then the folder's own files, in name order.
        assert_eq!(paths(&taken), [alone, a, b]);
        assert_eq!(found, 3);
        assert!(taken.iter().all(|taken| !taken.unreadable));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r6_subfolders_not_entered() {
        let dir = temp_dir("r6-subfolders");
        let folder = dir.join("folder");
        let top = touch(&folder.join("top.mp4"));
        touch(&folder.join("sub").join("below.mp4"));
        touch(&folder.join("sub").join("deeper").join("lowest.mp4"));
        let (taken, _) = take(std::slice::from_ref(&folder));
        assert_eq!(paths(&taken), [top]);

        // Edge case: a folder with only subfolders adds nothing, and the
        // take says no file was found.
        let only = dir.join("only-folders");
        touch(&only.join("sub").join("x.mp4"));
        let (taken, found) = take(&[only]);
        assert!(taken.is_empty());
        assert_eq!(found, 0);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r7_same_file_taken_once() {
        let dir = temp_dir("r7-once");
        let folder = dir.join("folder");
        let clip = touch(&folder.join("Clip.mp4"));
        // The same file twice, and the file with its folder.
        let (taken, found) = take(&[clip.clone(), clip.clone(), folder.clone()]);
        assert_eq!(paths(&taken), std::slice::from_ref(&clip));
        assert_eq!(found, 3);
        // Relative paths are made absolute.
        let relative = std::env::current_dir()
            .ok()
            .and_then(|current| clip.strip_prefix(&current).ok().map(Path::to_path_buf));
        if let Some(relative) = relative {
            let (taken, _) = take(&[relative, clip.clone()]);
            assert_eq!(taken.len(), 1);
        }
        if cfg!(windows) {
            // `..` is resolved lexically, never through a link.
            let round = folder.join("..").join("folder").join("Clip.mp4");
            let (taken, _) = take(&[clip.clone(), round]);
            assert_eq!(paths(&taken), std::slice::from_ref(&clip));
        } else {
            eprintln!("skipped the `..` case: outside Windows a path is kept with its `..`");
        }
        if cfg!(any(windows, target_os = "macos")) {
            // Names are compared without case, as the file system does.
            let upper = folder.join("CLIP.MP4");
            let lower = folder.join("clip.mp4");
            let (taken, _) = take(&[clip.clone(), upper, lower]);
            assert_eq!(paths(&taken), [clip]);
        } else {
            eprintln!("skipped the case part: this file system tells names by case");
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// Makes a link to a file, or says why it cannot.
    fn link_file(target: &Path, link: &Path) -> std::io::Result<()> {
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_file(target, link)
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link)
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = (target, link);
            Err(std::io::Error::other("no links on this system"))
        }
    }

    /// Makes a link to a folder, or says why it cannot. On Windows a
    /// junction is made when a symbolic link needs a privilege the user
    /// lacks.
    fn link_folder(target: &Path, link: &Path) -> std::io::Result<()> {
        #[cfg(windows)]
        {
            std::os::windows::fs::symlink_dir(target, link).or_else(|why| {
                let made = std::process::Command::new("cmd")
                    .args(["/C", "mklink", "/J"])
                    .arg(link)
                    .arg(target)
                    .output()?;
                if made.status.success() {
                    Ok(())
                } else {
                    Err(why)
                }
            })
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(target, link)
        }
        #[cfg(not(any(windows, unix)))]
        {
            let _ = (target, link);
            Err(std::io::Error::other("no links on this system"))
        }
    }

    #[test]
    fn s010_r7_links_used_as_given() {
        let dir = temp_dir("r7-links");
        let elsewhere = dir.join("elsewhere");
        let target = touch(&elsewhere.join("target.mp4"));
        let folder = dir.join("folder");
        fs::create_dir_all(&folder).unwrap();

        // A link to a folder, inside a dropped folder and dropped by
        // itself: a file as given, never entered.
        let folder_link = folder.join("linked-folder");
        match link_folder(&elsewhere, &folder_link) {
            Ok(()) => {
                let (taken, _) = take(std::slice::from_ref(&folder));
                assert_eq!(paths(&taken), std::slice::from_ref(&folder_link));
                let (taken, _) = take(std::slice::from_ref(&folder_link));
                assert_eq!(paths(&taken), std::slice::from_ref(&folder_link));
                // A folder link is a folder on Windows and a file elsewhere.
                #[cfg(windows)]
                fs::remove_dir(&folder_link).unwrap();
                #[cfg(not(windows))]
                fs::remove_file(&folder_link).unwrap();
            }
            Err(why) => eprintln!("skipped the folder link: none can be made here: {why}"),
        }

        // A link to a file: taken as it is, never as its target, so a
        // link and its target are two paths.
        let link = folder.join("link.mp4");
        match link_file(&target, &link) {
            Ok(()) => {
                let (taken, _) = take(std::slice::from_ref(&folder));
                assert_eq!(paths(&taken), std::slice::from_ref(&link));
                let (taken, _) = take(&[link.clone(), target]);
                assert_eq!(paths(&taken)[0], link);
                assert_eq!(taken.len(), 2);
            }
            Err(why) => eprintln!("skipped the file link: none can be made here: {why}"),
        }
        let _ = fs::remove_dir_all(dir);
    }

    /// Marks a file hidden, or as a system file, as the system does.
    #[cfg(windows)]
    fn mark(path: &Path, system: bool) -> bool {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn SetFileAttributesW(name: *const u16, attributes: u32) -> i32;
        }
        const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
        const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let attributes = if system {
            FILE_ATTRIBUTE_SYSTEM
        } else {
            FILE_ATTRIBUTE_HIDDEN
        };
        // SAFETY: the name is a valid path ending in a zero.
        unsafe { SetFileAttributesW(name.as_ptr(), attributes) != 0 }
    }

    /// The files of a test folder that the system would hide: by attribute
    /// on Windows, by a name with a dot elsewhere.
    fn hidden_files(folder: &Path) -> Vec<PathBuf> {
        #[cfg(windows)]
        {
            let hidden = touch(&folder.join("hidden.mp4"));
            let system = touch(&folder.join("system.mp4"));
            assert!(
                mark(&hidden, false) && mark(&system, true),
                "attributes set"
            );
            vec![hidden, system]
        }
        #[cfg(not(windows))]
        {
            vec![touch(&folder.join(".hidden.mp4"))]
        }
    }

    #[test]
    fn s010_r8_hidden_and_system_files_left_out() {
        let dir = temp_dir("r8-hidden");
        let folder = dir.join("folder");
        let shown = touch(&folder.join("shown.mp4"));
        let hidden = hidden_files(&folder);
        assert!(!hidden.is_empty());
        let (taken, _) = take(&[folder]);
        assert_eq!(paths(&taken), [shown]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn s010_r8_hidden_file_dropped_alone_is_taken() {
        let dir = temp_dir("r8-hidden-alone");
        let hidden = hidden_files(&dir.join("folder"));
        let (taken, _) = take(&hidden);
        assert_eq!(paths(&taken), hidden);
        let _ = fs::remove_dir_all(dir);
    }

    /// Makes a folder that refuses to be listed, or says it cannot.
    fn lock_listing(folder: &Path) -> bool {
        let locked = if cfg!(windows) {
            std::process::Command::new("icacls")
                .arg(folder)
                .args(["/deny", "*S-1-1-0:(RD)"])
                .output()
                .is_ok_and(|output| output.status.success())
        } else {
            std::process::Command::new("chmod")
                .arg("000")
                .arg(folder)
                .output()
                .is_ok_and(|output| output.status.success())
        };
        // A user who may list anyway (root) cannot test this.
        if locked && fs::read_dir(folder).is_ok() {
            unlock_listing(folder);
            return false;
        }
        locked
    }

    fn unlock_listing(folder: &Path) {
        if cfg!(windows) {
            let _ = std::process::Command::new("icacls")
                .arg(folder)
                .args(["/remove:d", "*S-1-1-0"])
                .output();
        } else {
            let _ = std::process::Command::new("chmod")
                .arg("755")
                .arg(folder)
                .output();
        }
    }

    #[test]
    fn s010_r9_unlistable_folder_is_one_unreadable_file() {
        let dir = temp_dir("r9-unlistable");
        let folder = dir.join("closed");
        touch(&folder.join("inside.mp4"));
        if !lock_listing(&folder) {
            eprintln!("skipped: this system cannot make a folder that refuses to be listed");
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let (taken, found) = take(std::slice::from_ref(&folder));
        unlock_listing(&folder);
        assert_eq!(
            taken,
            [Taken {
                key: platform::key(&folder),
                path: folder,
                unreadable: true,
            }]
        );
        assert_eq!(found, 1);
        let _ = fs::remove_dir_all(dir);
    }
}
