use std::io::Write;
use std::path::{Path, PathBuf};

use crate::assemble::Assembled;
use crate::{why, Why, E_TAKEN, E_UNWRITABLE};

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

fn there(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok()
}

pub enum Name {
    Exact,
    Next,
}

const NAMES_TRIED: u32 = 10_000;

fn free(under: &Path, stem: &str, name: &Name) -> Result<PathBuf, Why> {
    let taken = || why(E_TAKEN, under.join(stem).display().to_string());
    let tried = if matches!(name, Name::Exact) { 1 } else { NAMES_TRIED };
    (1..=tried).map(|n| under.join(if n == 1 { stem.to_string() } else { format!("{stem}-{n}") })).find(|p| !there(p)).ok_or_else(taken)
}

fn staged(under: &Path, stem: &str) -> Result<Room, Why> {
    std::fs::create_dir_all(under).map_err(|e| why(E_UNWRITABLE, format!("{}: {e}", under.display())))?;
    let tail: String = miknah_os::random(8).map_err(|e| why(E_UNWRITABLE, e.to_string()))?.iter().map(|b| format!("{b:02x}")).collect();
    let at = under.join(format!(".{stem}.{tail}.partial"));
    std::fs::create_dir(&at).map_err(|e| why(E_UNWRITABLE, format!("{}: {e}", at.display())))?;
    Ok(Room(at))
}

fn gone(put: &[PathBuf]) {
    for p in put {
        let _ = if p.is_dir() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    }
}

fn laid(room: &Room, files: &[(String, Vec<u8>)]) -> Result<(), Why> {
    laid_in(room.path(), files)
}

fn laid_in(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<(), Why> {
    for (name, b) in files {
        let at = miknah_literals::seam::named_under(dir, name).map_err(|w| why(E_UNWRITABLE, w))?;
        let kept = std::fs::File::create(&at).and_then(|mut f| f.write_all(b).and_then(|()| f.sync_all()));
        kept.map_err(|e| why(E_UNWRITABLE, format!("{}: {e}", at.display())))?;
        if std::fs::read(&at).ok().as_deref() != Some(b.as_slice()) {
            return Err(why(E_UNWRITABLE, format!("{} 读回来与写的不同", at.display())));
        }
    }
    Ok(())
}

pub fn folder(under: &Path, stem: &str, name: Name, files: &[(String, Vec<u8>)]) -> Result<PathBuf, Why> {
    free(under, stem, &name)?;
    let room = staged(under, stem)?;
    laid(&room, files)?;
    loop {
        let at = free(under, stem, &name)?;
        match std::fs::rename(room.path(), &at) {
            Ok(()) => return Ok(at),
            Err(_) if there(&at) => {}
            Err(e) => return Err(why(E_UNWRITABLE, format!("{}: {e}", at.display()))),
        }
    }
}

pub fn together(under: &Path, files: &[(String, Vec<u8>)]) -> Result<Vec<PathBuf>, Why> {
    beside(under, files, None)
}

pub fn beside(under: &Path, files: &[(String, Vec<u8>)], folder: Option<(&str, &[(String, Vec<u8>)])>) -> Result<Vec<PathBuf>, Why> {
    let names: Vec<&str> = folder.iter().map(|(n, _)| *n).chain(files.iter().map(|(n, _)| n.as_str())).collect();
    let to: Vec<PathBuf> = names.iter().map(|n| under.join(n)).collect();
    if let Some(at) = to.iter().find(|p| there(p)) {
        return Err(why(E_TAKEN, at.display().to_string()));
    }
    let room = staged(under, "miknah-export")?;
    laid(&room, files)?;
    if let Some((name, inside)) = folder {
        let own = room.path().join(name);
        std::fs::create_dir(&own).map_err(|e| why(E_UNWRITABLE, format!("{}: {e}", own.display())))?;
        laid_in(&own, inside)?;
    }
    let mut put: Vec<PathBuf> = Vec::new();
    for (name, at) in names.iter().zip(&to) {
        let moved = if there(at) { Err(why(E_TAKEN, at.display().to_string())) } else { std::fs::rename(room.path().join(name), at).map_err(|e| why(E_UNWRITABLE, format!("{}: {e}", at.display()))) };
        if let Err(w) = moved {
            gone(&put);
            return Err(w);
        }
        put.push(at.clone());
    }
    Ok(to)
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

pub struct Checked {
    pub files: Vec<(String, Vec<u8>)>,
    pub dossier: miknah_dossier::check::Dossier,
}

pub fn checked(a: &Assembled) -> Result<Checked, Why> {
    let room = room("miknah-dossier-")?;
    for (name, b) in &a.files {
        std::fs::write(room.path().join(name), b).map_err(|e| why(E_UNWRITABLE, format!("{name}: {e}")))?;
    }
    let dossier = miknah_recheck::dossier::open(room.path()).map_err(|f| why(&f.name(), f.detail()))?;
    let files: Result<Vec<_>, Why> = a.files.iter().map(|(name, _)| std::fs::read(room.path().join(name)).map(|b| (name.clone(), b)).map_err(|e| why(E_UNWRITABLE, format!("{name}: {e}")))).collect();
    Ok(Checked { files: files?, dossier })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("miknah-landing-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn names(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        v.sort();
        v
    }

    fn files(names: &[&str]) -> Vec<(String, Vec<u8>)> {
        names.iter().map(|n| (n.to_string(), n.as_bytes().to_vec())).collect()
    }

    #[test]
    fn a_folder_lands_whole_under_a_name_nobody_has_and_leaves_nothing_when_it_cannot() {
        let d = dir("folder");
        let all = files(&["proposal.json", "a.json"]);
        assert_eq!(folder(&d, "x", Name::Next, &all).unwrap(), d.join("x"));
        assert_eq!(folder(&d, "x", Name::Next, &all).unwrap(), d.join("x-2"), "victim: one whose earlier proposal is written over");
        assert_eq!(folder(&d, "x", Name::Exact, &all).unwrap_err().0, E_TAKEN);
        assert_eq!(folder(&d, "y", Name::Next, &files(&["ok.json", "../out.json"])).unwrap_err().0, E_UNWRITABLE);
        assert_eq!((names(&d), names(&d.join("x-2"))), (vec!["x".into(), "x-2".into()], vec!["a.json".into(), "proposal.json".into()]));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn several_files_land_together_or_not_at_all() {
        let d = dir("together");
        assert_eq!(together(&d, &files(&["a.pdf", "a.zip"])).unwrap().len(), 2);
        std::fs::remove_file(d.join("a.zip")).unwrap();
        assert_eq!(together(&d, &files(&["a.zip", "a.pdf"])).unwrap_err().0, E_TAKEN);
        assert_eq!(beside(&d, &files(&["b.zip"]), Some(("b", &files(&["x.json"])))).unwrap(), [d.join("b"), d.join("b.zip")]);
        assert!(beside(&d, &files(&["c.zip"]), Some(("c", &files(&["../x"])))).is_err());
        std::fs::remove_dir_all(d.join("b")).unwrap();
        std::fs::remove_file(d.join("b.zip")).unwrap();
        assert_eq!(names(&d), ["a.pdf"], "victim: one who takes half an export for a whole one");
        let _ = std::fs::remove_dir_all(&d);
    }
}
