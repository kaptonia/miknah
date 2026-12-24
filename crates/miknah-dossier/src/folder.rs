use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::Read as _;
use std::path::{Path, PathBuf};

pub const FILE_BOUND: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unread {
    NoSuchFile,
    Refused,
}

#[derive(Clone, Debug)]
pub struct Folder {
    at: PathBuf,
    names: BTreeSet<OsString>,
}

impl Folder {
    pub fn open(at: &Path) -> Option<Folder> {
        let names = std::fs::read_dir(at).ok()?.map(|e| e.map(|e| e.file_name())).collect::<Result<_, _>>().ok()?;
        Some(Folder { at: at.to_path_buf(), names })
    }

    pub fn read(&self, name: &str) -> Result<Vec<u8>, Unread> {
        if !self.names.contains(OsStr::new(name)) {
            return Err(Unread::NoSuchFile);
        }
        let at = self.at.join(name);
        let kind = std::fs::symlink_metadata(&at);
        if !kind.map_err(|_| Unread::Refused)?.is_file() {
            return Err(Unread::NoSuchFile);
        }
        let mut b = Vec::new();
        std::fs::File::open(&at).and_then(|f| f.take(FILE_BOUND + 1).read_to_end(&mut b)).map_err(|_| Unread::Refused)?;
        if b.len() as u64 > FILE_BOUND { Err(Unread::Refused) } else { Ok(b) }
    }
}
