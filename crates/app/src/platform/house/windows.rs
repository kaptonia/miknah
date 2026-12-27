use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::sync::OnceLock;

pub const LINK_DELIVERY: &str = "argv";

const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const ERROR_ACCESS_DENIED: u32 = 5;
const SW_SHOWNORMAL: i32 = 1;
const REG_SZ: u32 = 1;
const MB_ICONERROR: u32 = 0x0000_0010;

#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(hwnd: *mut c_void, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn AttachConsole(pid: u32) -> i32;
    fn GetStdHandle(which: u32) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegSetKeyValueW(key: *mut c_void, sub: *const u16, name: *const u16, kind: u32, data: *const c_void, len: u32) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

static CONSOLE: OnceLock<bool> = OnceLock::new();

pub fn console() -> bool {
    *CONSOLE.get_or_init(|| {
        // SAFETY: plain calls; the error is read right after the call that set it.
        unsafe {
            let attached = AttachConsole(ATTACH_PARENT_PROCESS) != 0 || GetLastError() == ERROR_ACCESS_DENIED;
            let out = GetStdHandle(STD_OUTPUT_HANDLE);
            attached || (!out.is_null() && out as isize != -1)
        }
    })
}

pub fn alert(text: &str) {
    if console() {
        return;
    }
    let (t, c) = (wide(text), wide(crate::app_name::APP_NAME));
    // SAFETY: two NUL-terminated strings; no owner window.
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_ICONERROR) };
}

pub fn open_url(url: &str) -> Result<(), String> {
    let (op, u) = (wide("open"), wide(url));
    // SAFETY: two NUL-terminated strings; no window, parameters or directory.
    let r = unsafe { ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), u.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
    if r > 32 { Ok(()) } else { Err(format!("ShellExecuteW 答 {r}")) }
}

fn hkcu() -> *mut c_void {
    0x8000_0001u32 as i32 as isize as *mut c_void
}

fn reg(sub: &str, name: Option<&str>, value: &str) -> i32 {
    let (s, n, v) = (wide(sub), name.map(wide), wide(value));
    // SAFETY: NUL-terminated strings; the data length counts the terminating NUL, in bytes.
    unsafe { RegSetKeyValueW(hkcu(), s.as_ptr(), n.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32) }
}

pub fn arm_links() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("登记不了 miknah:// 链接:找不到本程序的位置:{e}"))?;
    for (sub, name, value) in super::registry_rows(&exe.display().to_string()) {
        let st = reg(&sub, name, &value);
        if st != 0 {
            return Err(format!("登记不了 miknah:// 链接:写不进 HKCU\\{sub}(答 {st})"));
        }
    }
    Ok(())
}
