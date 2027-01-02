use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    len: u64,
    at: std::time::SystemTime,
    node: u64,
}

pub fn open() -> bool {
    miknah_seal::keybox::with_master(|_| ()).is_ok()
}

pub fn of(p: &Path) -> Option<Stands> {
    let m = std::fs::metadata(p).ok()?;
    #[cfg(unix)]
    let node = std::os::unix::fs::MetadataExt::ino(&m);
    #[cfg(not(unix))]
    let node = 0;
    Some(Stands { len: if m.is_dir() { 0 } else { m.len() }, at: m.modified().ok()?, node })
}

pub fn let_go() {
    *face_held() = None;
    expanded_held().clear();
}

struct Made([u8; 32]);

impl Drop for Made {
    fn drop(&mut self) {
        miknah_os::wipe(&mut self.0);
    }
}

type Expanded = std::collections::BTreeMap<(String, String), Made>;

fn expanded_held() -> std::sync::MutexGuard<'static, Expanded> {
    static HELD: Mutex<Expanded> = Mutex::new(Expanded::new());
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn expanded(s: &crate::session::Session, address: &str, info: &str) -> crate::vfault::R<[u8; 32]> {
    crate::session::need_open(s)?;
    let key = (address.to_ascii_lowercase(), info.to_string());
    if let Some(k) = expanded_held().get(&key).filter(|_| open()) {
        return Ok(k.0);
    }
    let made = crate::sign::expanded_of(s, address, info)?;
    let mut held = expanded_held();
    if open() {
        held.insert(key, Made(made));
    }
    Ok(made)
}

type Face = Option<(PathBuf, [Option<Stands>; 2], std::sync::Arc<crate::machine::Machine>)>;

fn face_held() -> std::sync::MutexGuard<'static, Face> {
    static HELD: Mutex<Face> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn face() -> Result<std::sync::Arc<crate::machine::Machine>, crate::fault::Fault> {
    let at = crate::machine::sealed_path()?;
    let now = || [of(&at), crate::machine::path().ok().as_deref().and_then(of)];
    let stands = now();
    if let (true, Some((path, was, m))) = (open(), face_held().as_ref()) {
        if *path == at && *was == stands {
            return Ok(m.clone());
        }
    }
    let m = std::sync::Arc::new(crate::machine::read_face()?);
    let mut held = face_held();
    *held = (m.held() && now() == stands && open()).then(|| (at.clone(), stands, m.clone()));
    Ok(m)
}
