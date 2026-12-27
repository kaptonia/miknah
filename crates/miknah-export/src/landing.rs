use std::path::{Path, PathBuf};

use crate::assemble::Assembled;
use crate::{why, Why, E_UNWRITABLE};

pub struct Room(PathBuf);

impl Room {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn room(head: &str) -> Result<Room, Why> {
    let bad = |e: std::io::Error| why(E_UNWRITABLE, e.to_string());
    let tail: String = miknah_os::random(8).map_err(bad)?.iter().map(|b| format!("{b:02x}")).collect();
    let at = std::env::temp_dir().join(format!("{head}{tail}"));
    let mut d = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut d, 0o700);
    d.create(&at).map_err(bad)?;
    Ok(Room(at))
}

pub fn checked(a: &Assembled) -> Result<Vec<(String, Vec<u8>)>, Why> {
    let room = room("miknah-dossier-")?;
    for (name, b) in &a.files {
        std::fs::write(room.path().join(name), b).map_err(|e| why(E_UNWRITABLE, format!("{name}: {e}")))?;
    }
    miknah_recheck::dossier::open(room.path()).map_err(|f| why(&f.name(), f.detail()))?;
    a.files.iter().map(|(name, _)| std::fs::read(room.path().join(name)).map(|b| (name.clone(), b)).map_err(|e| why(E_UNWRITABLE, format!("{name}: {e}")))).collect()
}
