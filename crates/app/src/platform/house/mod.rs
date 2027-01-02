#[cfg(unix)]
mod unix;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as sys;

pub fn downloads_dir(home: &str) -> String {
    sys::downloads_dir(home)
}

pub fn system_home() -> String {
    sys::system_home()
}

pub fn reveal(path: &str) -> Result<(), String> {
    sys::reveal(path)
}

pub const E_URL_SCHEME: &str = "E_APP_URL_SCHEME";

pub fn foreign_ok(url: &str) -> Result<String, &'static str> {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let (full, rest) = if lower.starts_with("https://") {
        (url.to_string(), &url[8..])
    } else if lower.starts_with("http://") {
        (url.to_string(), &url[7..])
    } else if bare_host(url) {
        (format!("https://{url}"), url)
    } else {
        return Err(E_URL_SCHEME);
    };
    if rest.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(E_URL_SCHEME);
    }
    Ok(full)
}

fn bare_host(url: &str) -> bool {
    let head = url.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match head.split_once(':') {
        Some((h, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => h,
        Some(_) => return false,
        None => head,
    };
    host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !host.contains("..") && !host.chars().any(|c| c.is_whitespace() || c.is_control() || c == '@')
}

pub fn open_wallet(uri: &str) -> Result<(), String> {
    if !uri.starts_with("ethereum:0x") || uri.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(E_URL_SCHEME.to_string());
    }
    sys::open_url(uri)
}

pub fn open_foreign(url: &str) -> Result<(), String> {
    let full = foreign_ok(url).map_err(str::to_string)?;
    sys::open_url(&full)
}

pub fn open_kept(path: &str) -> Result<(), String> {
    let at = std::path::Path::new(path);
    if !at.is_absolute() || !at.is_file() {
        return Err(path.to_string());
    }
    sys::open_url(path)
}

#[cfg(any(test, target_os = "linux"))]
fn desktop_entry(exe: &str) -> String {
    use miknah_literals::literals as lit;
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" {} {} %u\nNoDisplay=true\nTerminal=false\nMimeType=x-scheme-handler/{};{};\n",
        crate::app_name::APP_NAME,
        exe.replace('\\', "\\\\").replace('"', "\\\""),
        crate::house::seam::V_WINDOW,
        crate::house::seam::OPEN,
        lit::URL_SCHEME,
        lit::DOCUMENT_MIME
    )
}

#[cfg(any(test, target_os = "linux"))]
const MIME_TYPES: &str = include_str!("../../../../../packaging/linux/miknah.xml");

#[cfg(any(test, windows))]
fn registry_rows(exe: &str) -> Vec<(String, Option<&'static str>, String)> {
    use miknah_literals::literals as lit;
    let command = format!("\"{exe}\" {} {} \"%1\"", crate::house::seam::V_WINDOW, crate::house::seam::OPEN);
    let link = format!("Software\\Classes\\{}", lit::URL_SCHEME);
    let document = format!("Software\\Classes\\{}", lit::DOCUMENT_CLASS_WINDOWS);
    vec![
        (link.clone(), None, format!("URL:{}", lit::URL_SCHEME)),
        (link.clone(), Some("URL Protocol"), String::new()),
        (format!("{link}\\shell\\open\\command"), None, command.clone()),
        (format!("Software\\Classes\\.{}", lit::DOCUMENT_EXT), None, lit::DOCUMENT_CLASS_WINDOWS.to_string()),
        (format!("{document}\\shell\\open\\command"), None, command),
    ]
}

#[cfg(test)]
mod registered_tests {
    use super::*;

    #[test]
    fn what_the_system_is_told_to_run_is_the_line_the_app_takes() {
        let entry = desktop_entry("/opt/a \"b\"/miknah-app");
        assert!(entry.contains("Exec=\"/opt/a \\\"b\\\"/miknah-app\" window --open %u\n"), "victim: one who clicks a link and sees nothing open: {entry}");
        assert!(entry.contains("MimeType=x-scheme-handler/miknah;application/vnd.miknah;\n"));
        let read = |p: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/linux").join(p)).expect(p);
        assert!(read("miknah-url.desktop").contains("window --open %u\n") && read("miknah-url.desktop").contains("MimeType=x-scheme-handler/miknah;application/vnd.miknah;\n"), "the installed package registers what the program does");
        assert!(MIME_TYPES.contains("type=\"application/vnd.miknah\"") && MIME_TYPES.contains("pattern=\"*.miknah\""), "victim: one whose system does not know what an offer file is");
        let command = "\"C:\\m\\miknah-app.exe\" window --open \"%1\"";
        let rows = registry_rows("C:\\m\\miknah-app.exe");
        for class in ["miknah", "Miknah.Document"] {
            assert!(rows.iter().any(|(at, _, v)| *at == format!("Software\\Classes\\{class}\\shell\\open\\command") && v == command), "victim: the same one on Windows: {class}");
        }
        assert!(rows.iter().any(|(at, _, v)| at == "Software\\Classes\\.miknah" && v == "Miknah.Document"));
    }
}

#[cfg(test)]
mod foreign_tests {
    use super::*;

    #[test]
    fn only_http_and_https_addresses_from_others_documents_open() {
        for ok in ["https://chenheng.law", "http://a.example/x?y=1#z", "HTTPS://A.EXAMPLE", "Http://a"] {
            assert_eq!(foreign_ok(ok), Ok(ok.to_string()), "{ok}");
        }
        for (bare, full) in [
            ("chenheng.law", "https://chenheng.law"),
            ("shop.example:8443/item/7?x=1#top", "https://shop.example:8443/item/7?x=1#top"),
            ("a.example/path", "https://a.example/path"),
            ("律师.中国/主页", "https://律师.中国/主页"),
        ] {
            assert_eq!(foreign_ok(bare), Ok(full.to_string()), "victim: one clicking a judge's homepage written without https: {bare}");
        }
        for bad in [
            "",
            "https://",
            "http://",
            "http:/a.example",
            "ftp://a.example",
            "file:///Applications/Calculator.app",
            "javascript:alert(1)",
            "x-man-page://ls",
            "mailto:someone",
            " https://a.example",
            "https://a.example/a b",
            "https://a.example\n",
            "https://a.example\u{7}",
            "xhttps://a.example",
            "localhost",
            "localhost:8080/x",
            "chenheng.law:http",
            "a.example@b",
            ".a.example",
            "a.example.",
            " a.example",
        ] {
            assert_eq!(foreign_ok(bad), Err(E_URL_SCHEME), "{bad:?}");
            assert_eq!(open_foreign(bad), Err(E_URL_SCHEME.to_string()), "nothing is handed to the system: {bad:?}");
        }
    }
}

pub const LINK_DELIVERY: &str = sys::LINK_DELIVERY;

pub fn arm_links() -> Result<(), String> {
    sys::arm_links()
}

pub fn console() -> bool {
    sys::console()
}

pub fn alert(text: &str) {
    sys::alert(text);
}

static START: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);

const START_FRESH: std::time::Duration = std::time::Duration::from_secs(2);

pub fn dialog_starts_in(dir: &str) {
    if let Ok(mut g) = START.lock() {
        *g = (!dir.is_empty()).then(|| (std::time::Instant::now(), dir.to_string()));
    }
}

pub(crate) fn take_start() -> Option<String> {
    let got = START.lock().ok()?.take()?;
    (got.0.elapsed() < START_FRESH).then_some(got.1)
}

#[cfg(all(feature = "desktop", not(target_os = "macos")))]
pub(crate) fn dialog_in(d: rfd::FileDialog, start: Option<String>) -> rfd::FileDialog {
    match start {
        Some(dir) => d.set_directory(dir),
        None => d,
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn start_panel(panel: *mut std::ffi::c_void) {
    if let Some(dir) = take_start() {
        macos::panel_in(panel, &dir);
    }
}

#[cfg(test)]
mod start_tests {
    #[test]
    fn a_dialog_folder_is_taken_once_and_a_stale_one_not_at_all() {
        super::dialog_starts_in("/srv/me/Downloads");
        assert_eq!(super::take_start().as_deref(), Some("/srv/me/Downloads"));
        assert_eq!(super::take_start(), None, "taken once");
        super::dialog_starts_in("");
        assert_eq!(super::take_start(), None, "empty sets nothing");
        if let Ok(mut g) = super::START.lock() {
            *g = Some((std::time::Instant::now() - super::START_FRESH - std::time::Duration::from_millis(1), "/old".into()));
        }
        assert_eq!(super::take_start(), None, "stale");
    }
}
