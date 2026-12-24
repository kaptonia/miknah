use std::path::{Path, PathBuf};

use crate::fault::{Fault, Known};
use crate::vfault::R;

pub struct Paper(PathBuf);

const READERS: miknah_store::landing::Readers = miknah_store::landing::Readers::Owner;

impl Paper {
    pub fn at(path: &str) -> R<Paper> {
        let at = crate::home::landing(path)?;
        if std::fs::symlink_metadata(&at).is_ok() {
            return Err(Fault::known(Known::VExists, at.display().to_string()).into());
        }
        if !at.parent().is_some_and(Path::is_dir) {
            return Err(Fault::known(Known::NotAFolder, at.parent().unwrap_or(&at).display().to_string()).into());
        }
        Ok(Paper(at))
    }

    pub(crate) fn write(&self, words: &str) -> R<String> {
        let mut bytes = format!("{words}\n").into_bytes();
        let laid = miknah_store::landing::land_bytes_for(READERS, &self.0, &bytes);
        miknah_os::wipe(&mut bytes);
        laid.map_err(unlaid)?;
        Ok(self.0.display().to_string())
    }
}

pub(crate) fn unlaid(t: miknah_store::landing::Trouble) -> Fault {
    match t {
        miknah_store::landing::Trouble::Occupied(p) => Fault::known(Known::VExists, p),
        t => Fault::of_landing(t),
    }
}
