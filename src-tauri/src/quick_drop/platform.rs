//! The two rules of taking files that differ by system (S010-R7, R8), so
//! that `taking.rs` has no `cfg` of its own.
//!
//! - Hidden and system files inside a dropped folder: on Windows the
//!   entry's attributes, read without following a link; on macOS and Linux
//!   a name starting with a dot.
//! - The key two paths are compared by, as the file system compares names
//!   (S004-R3): on Windows the path upper-cased with the invariant locale
//!   (no Turkish-i surprise; close to the table NTFS uses); on macOS
//!   lower-cased (the default APFS ignores case); on Linux the bytes as
//!   they are.

use std::ffi::OsString;
use std::fs::DirEntry;
use std::path::Path;

/// True for an entry of a dropped folder that the system marks as hidden
/// or as a system file (S010-R8).
pub fn is_hidden(entry: &DirEntry) -> bool {
    imp::is_hidden(entry)
}

/// The key a path is compared by when files are taken (S010-R7).
pub fn key(path: &Path) -> OsString {
    imp::key(path)
}

#[cfg(windows)]
mod imp {
    use std::ffi::{OsString, c_void};
    use std::fs::DirEntry;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::MetadataExt;
    use std::path::Path;

    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    const FILE_ATTRIBUTE_SYSTEM: u32 = 0x4;
    const LCMAP_UPPERCASE: u32 = 0x0000_0200;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LCMapStringEx(
            locale: *const u16,
            flags: u32,
            source: *const u16,
            source_length: i32,
            destination: *mut u16,
            destination_length: i32,
            version: *mut c_void,
            reserved: *mut c_void,
            sort_handle: isize,
        ) -> i32;
    }

    pub(super) fn is_hidden(entry: &DirEntry) -> bool {
        // The entry's own attributes, from the folder listing: a link is
        // not followed.
        entry.metadata().is_ok_and(|metadata| {
            metadata.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0
        })
    }

    pub(super) fn key(path: &Path) -> OsString {
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        let Ok(length) = i32::try_from(wide.len()) else {
            return path.as_os_str().to_owned();
        };
        if length == 0 {
            return OsString::new();
        }
        // LOCALE_NAME_INVARIANT is the empty name.
        let invariant = [0u16];
        // SAFETY: the source holds `length` units; the first call writes
        // nothing and gives the length needed, the second writes at most
        // the length of the buffer given.
        unsafe {
            let needed = LCMapStringEx(
                invariant.as_ptr(),
                LCMAP_UPPERCASE,
                wide.as_ptr(),
                length,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            if needed <= 0 {
                return path.as_os_str().to_owned();
            }
            let mut upper = vec![0u16; needed as usize];
            let written = LCMapStringEx(
                invariant.as_ptr(),
                LCMAP_UPPERCASE,
                wide.as_ptr(),
                length,
                upper.as_mut_ptr(),
                needed,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                0,
            );
            if written <= 0 {
                return path.as_os_str().to_owned();
            }
            upper.truncate(written as usize);
            OsString::from_wide(&upper)
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::ffi::OsString;
    use std::fs::DirEntry;
    use std::path::Path;

    pub(super) fn is_hidden(entry: &DirEntry) -> bool {
        entry.file_name().to_string_lossy().starts_with('.')
    }

    #[cfg(target_os = "macos")]
    pub(super) fn key(path: &Path) -> OsString {
        // Names on macOS are always Unicode text.
        OsString::from(path.to_string_lossy().to_lowercase())
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn key(path: &Path) -> OsString {
        path.as_os_str().to_owned()
    }
}
