//! The free space of a folder, to tell a full disk from another failed
//! write (S005-R8).

use std::path::Path;

/// The bytes the current user may still write in the folder's volume, if
/// the system says.
pub fn free(folder: &Path) -> Option<u64> {
    platform::free(folder)
}

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }

    pub(super) fn free(folder: &Path) -> Option<u64> {
        let wide: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let mut available = 0;
        // SAFETY: the name ends with a zero, and the outputs that are not
        // wanted may be null.
        let read = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut available,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        (read != 0).then_some(available)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod platform {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;

    pub(super) fn free(folder: &Path) -> Option<u64> {
        let name = CString::new(folder.as_os_str().as_bytes()).ok()?;
        // SAFETY: an all-zero statvfs is a valid value to be written over.
        let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
        // SAFETY: the name ends with a zero and the structure is valid.
        if unsafe { libc::statvfs(name.as_ptr(), &mut stats) } != 0 {
            return None;
        }
        #[allow(clippy::useless_conversion)]
        let available = u64::from(stats.f_bavail).saturating_mul(u64::from(stats.f_frsize));
        Some(available)
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod platform {
    use std::path::Path;

    pub(super) fn free(_folder: &Path) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s005_r8_free_space_read() {
        let dir = std::env::temp_dir();
        if !cfg!(any(windows, target_os = "linux", target_os = "macos")) {
            eprintln!("skipped: this system gives no way to read free space");
            return;
        }
        assert!(free(&dir).is_some_and(|bytes| bytes > 0));
        assert_eq!(free(&dir.join("mediapp-no-such-folder-here")), None);
    }
}
