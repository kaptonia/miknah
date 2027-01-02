pub use super::unix::{alert, console, downloads_dir, system_home};

pub fn reveal(path: &str) -> Result<(), String> {
    let dir = std::path::Path::new(path).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    super::unix::launch("xdg-open", &[&dir])
}

pub fn open_url(url: &str) -> Result<(), String> {
    super::unix::launch("xdg-open", &[url])
}

pub const LINK_DELIVERY: &str = "argv";

pub fn arm_links() -> Result<(), String> {
    let exe = match std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        Some(image) => std::path::PathBuf::from(image),
        None => std::env::current_exe().map_err(|e| format!("登记不了 miknah:// 链接:找不到本程序的位置:{e}"))?,
    };
    let scheme = miknah_literals::literals::URL_SCHEME;
    let base = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| std::path::Path::new(&system_home()).join(".local").join("share"));
    let dir = base.join("applications");
    let name = format!("{scheme}-url.desktop");
    let entry = super::desktop_entry(&exe.display().to_string());
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(&name), entry)).map_err(|e| format!("登记不了 miknah:// 链接:写不进 {}:{e}", dir.display()))?;
    let types = base.join("mime");
    let packages = types.join("packages");
    std::fs::create_dir_all(&packages).and_then(|()| std::fs::write(packages.join(format!("{scheme}.xml")), super::MIME_TYPES)).map_err(|e| format!("登记不了 .miknah 文件:写不进 {}:{e}", packages.display()))?;
    super::unix::run("xdg-mime", &["default", &name, &format!("x-scheme-handler/{scheme}")]).map_err(|e| format!("登记不了 miknah:// 链接:{e}"))?;
    super::unix::run("update-mime-database", &[&types.display().to_string()]).map_err(|e| format!("登记不了 .miknah 文件:{e}"))?;
    super::unix::run("xdg-mime", &["default", &name, miknah_literals::literals::DOCUMENT_MIME]).map_err(|e| format!("登记不了 .miknah 文件:{e}"))
}
