#![allow(unsafe_code)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

pub fn make_executable(path: &Path) -> std::io::Result<()> {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(target_os = "macos")]
const QUARANTINE: &std::ffi::CStr = c"com.apple.quarantine";

#[cfg(target_os = "macos")]
fn c_path(file: &Path) -> std::io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(file.as_os_str().as_bytes()).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn setxattr(path: *const std::ffi::c_char, name: *const std::ffi::c_char, value: *const std::ffi::c_void, size: usize, position: u32, options: std::ffi::c_int) -> std::ffi::c_int;
    fn getxattr(path: *const std::ffi::c_char, name: *const std::ffi::c_char, value: *mut std::ffi::c_void, size: usize, position: u32, options: std::ffi::c_int) -> isize;
}

#[cfg(target_os = "macos")]
pub fn mark_received(file: &Path, now: u64) -> std::io::Result<()> {
    let (path, value) = (c_path(file)?, format!("0081;{now:08x};{};", super::CAME_BY));
    // SAFETY: both names are NUL-terminated and the value is read for exactly its length.
    let got = unsafe { setxattr(path.as_ptr(), QUARANTINE.as_ptr(), value.as_ptr().cast(), value.len(), 0, 0) };
    if got == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

#[cfg(target_os = "macos")]
pub fn received_mark(file: &Path) -> std::io::Result<Option<String>> {
    const ABSENT: i32 = 93;
    let path = c_path(file)?;
    let mut held = [0u8; 512];
    // SAFETY: both names are NUL-terminated and at most the buffer's length is written into it.
    let n = unsafe { getxattr(path.as_ptr(), QUARANTINE.as_ptr(), held.as_mut_ptr().cast(), held.len(), 0, 0) };
    if n >= 0 {
        return Ok(Some(String::from_utf8_lossy(&held[..n.unsigned_abs()]).into_owned()));
    }
    let e = std::io::Error::last_os_error();
    if e.raw_os_error() == Some(ABSENT) { Ok(None) } else { Err(e) }
}

#[cfg(not(target_os = "macos"))]
pub fn mark_received(file: &Path, _now: u64) -> std::io::Result<()> {
    let mode = std::fs::metadata(file)?.permissions().mode();
    std::fs::set_permissions(file, std::fs::Permissions::from_mode(mode & 0o666))
}

#[cfg(not(target_os = "macos"))]
pub fn received_mark(file: &Path) -> std::io::Result<Option<String>> {
    std::fs::metadata(file).map(|_| None)
}

pub fn at_exit(cb: extern "C" fn()) {
    unsafe extern "C" {
        fn atexit(cb: extern "C" fn()) -> std::os::raw::c_int;
    }
    // SAFETY: `atexit` takes a no-argument C callback and keeps it until exit; the caller's callback does not unwind.
    unsafe {
        atexit(cb);
    }
}

pub fn zone_rules() -> Option<super::Zone> {
    let tzif = |b: Vec<u8>| if b.starts_with(b"TZif") { Some(super::Zone::File(b)) } else { None };
    match std::env::var("TZ") {
        Ok(tz) if !tz.trim().is_empty() => {
            let name = tz.trim().trim_start_matches(':');
            let path = if name.starts_with('/') { std::path::PathBuf::from(name) } else { std::path::Path::new("/usr/share/zoneinfo").join(name) };
            match std::fs::read(&path) {
                Ok(b) => tzif(b),
                Err(_) => Some(super::Zone::Rule(name.to_string())),
            }
        }
        _ => std::fs::read("/etc/localtime").ok().and_then(tzif),
    }
}
