use std::path::Path;

use miknah_galeed as k1;

use crate::mark;
use crate::naming::{named, Named};
use crate::sheet::{self, FileItem, Manifest};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ListError {
    NotDirectory,
    Unreadable,
    NameNotUtf8,
    TooBig,
    NameNotPortable(String),
    Unlisted(&'static str),
}

fn junk(rel: &str) -> bool {
    rel.split('/').any(|seg| sheet::JUNK_SEGMENTS.contains(&seg))
}

fn item(name: String, bytes: &[u8], media_type: &str) -> Result<FileItem, ListError> {
    sheet::listed(&name, bytes, media_type).map_err(|u| ListError::Unlisted(u.name()))
}

const CHARSET_HEAD: &str = "文件名「";
const CHARSET_TAIL: &str = "」含清单不支持的字符(仅支持 ASCII 可见字符)。请重命名后再选择";

pub fn name_packable(name: &str) -> Result<(), String> {
    miknah_literals::seam::name_portable(name)?;
    if name.bytes().all(|b| b.is_ascii_graphic()) { Ok(()) } else { Err(format!("{CHARSET_HEAD}{name}{CHARSET_TAIL}")) }
}

pub fn charset_refused(said: &str) -> Option<&str> {
    let rest = &said[said.find(CHARSET_HEAD)? + CHARSET_HEAD.len()..];
    rest.find(CHARSET_TAIL).map(|j| &rest[..j])
}

pub const FILE_BOUND: u64 = 16 * 1024 * 1024;

fn in_order(out: &mut [(String, Vec<u8>)]) {
    out.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed<T> {
    pub files: Vec<T>,
    pub links: Vec<String>,
}

pub fn from_directory(
    dir: &Path,
    subject_ref: k1::Value,
    party: &str,
    media_type: &str,
    note_md: Option<String>,
) -> Result<(Manifest, Named, Vec<String>), ListError> {
    mark::mark(mark::FEATURE);
    let found = tree_of(dir)?;
    let names = named(found.files);
    let files = names.kept.iter().map(|f| item(f.name.clone(), &f.bytes, media_type)).collect::<Result<Vec<_>, _>>()?;
    Ok((Manifest { subject_ref, party: party.to_string(), files, note_md }, names, found.links))
}

pub fn items_from_tree(
    root: &Path,
    prefix: &str,
    media_type: &str,
) -> Result<Listed<FileItem>, ListError> {
    mark::mark(mark::FEATURE);
    let out = tree_of(root)?;
    let files = out.files.into_iter().map(|(rel, bytes)| item(format!("{prefix}{rel}"), &bytes, media_type)).collect::<Result<_, _>>()?;
    Ok(Listed { files, links: out.links })
}

pub const AT_ONCE: usize = 150;

pub fn loose(paths: &[&Path]) -> Result<Listed<(String, Vec<u8>)>, ListError> {
    mark::mark(mark::FEATURE);
    let mut out = Listed { files: Vec::new(), links: Vec::new() };
    for p in paths {
        let m = std::fs::symlink_metadata(p).map_err(|_| ListError::Unreadable)?;
        if m.is_dir() {
            walk(p, "", &mut out)?;
            continue;
        }
        let name = p.file_name().and_then(|n| n.to_str()).ok_or(ListError::NameNotUtf8)?.to_string();
        if m.is_symlink() {
            out.links.push(name);
            continue;
        }
        name_packable(&name).map_err(ListError::NameNotPortable)?;
        if m.len() > FILE_BOUND {
            return Err(ListError::TooBig);
        }
        out.files.push((name, std::fs::read(p).map_err(|_| ListError::Unreadable)?));
    }
    in_order(&mut out.files);
    out.links.sort();
    Ok(out)
}

fn tree_of(root: &Path) -> Result<Listed<(String, Vec<u8>)>, ListError> {
    let mut out = Listed { files: Vec::new(), links: Vec::new() };
    walk(root, "", &mut out)?;
    in_order(&mut out.files);
    out.links.sort();
    Ok(out)
}

fn walk(dir: &Path, at: &str, out: &mut Listed<(String, Vec<u8>)>) -> Result<(), ListError> {
    let meta = std::fs::symlink_metadata(dir).map_err(|_| ListError::NotDirectory)?;
    if !meta.is_dir() {
        return Err(ListError::NotDirectory);
    }
    let entries = std::fs::read_dir(dir).map_err(|_| ListError::NotDirectory)?;
    for e in entries {
        let e = e.map_err(|_| ListError::NotDirectory)?;
        let p = e.path();
        let m = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(_) => return Err(ListError::Unreadable),
        };
        let name = e.file_name().into_string().map_err(|_| ListError::NameNotUtf8)?;
        let rel = if at.is_empty() { name } else { format!("{at}/{name}") };
        if junk(&rel) {
            continue;
        }
        if m.is_symlink() {
            out.links.push(rel);
            continue;
        }
        name_packable(&rel).map_err(ListError::NameNotPortable)?;
        if m.is_dir() {
            walk(&p, &rel, out)?;
            continue;
        }
        if !m.is_file() {
            continue;
        }
        if m.len() > FILE_BOUND {
            return Err(ListError::TooBig);
        }
        out.files.push((rel, std::fs::read(&p).map_err(|_| ListError::Unreadable)?));
    }
    Ok(())
}

pub fn from_items(
    subject_ref: k1::Value,
    party: &str,
    files: Vec<FileItem>,
    note_md: Option<String>,
) -> Manifest {
    mark::mark(mark::FEATURE);
    Manifest { subject_ref, party: party.to_string(), files, note_md }
}

pub fn claim_parameter(m: &Manifest) -> Result<[u8; 32], miknah_galeed::Token> {
    mark::mark(mark::FEATURE);
    let bytes = sheet::build(m)?;
    Ok(sheet::file_view(&bytes).1)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_link_to_what_lies_outside_is_named_and_never_listed() {
        let d = std::env::temp_dir().join(format!("miknah-listing-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("outside/deep")).unwrap();
        std::fs::create_dir_all(d.join("in")).unwrap();
        std::fs::write(d.join("outside/private.txt"), b"not evidence").unwrap();
        std::fs::write(d.join("outside/deep/more.txt"), b"nor this").unwrap();
        std::fs::write(d.join("in/a.txt"), b"evidence").unwrap();
        std::os::unix::fs::symlink(d.join("outside/private.txt"), d.join("in/file-link.txt")).unwrap();
        std::os::unix::fs::symlink(d.join("outside"), d.join("in/folder-link")).unwrap();
        let links = vec!["file-link.txt".to_string(), "folder-link".to_string()];
        let flat = from_directory(&d.join("in"), k1::Value::Null, "", "x", None);
        let deep = items_from_tree(&d.join("in"), "", "x");
        let itself = items_from_tree(&d.join("in/folder-link"), "", "x");
        let _ = std::fs::remove_dir_all(&d);
        let (m, _, named) = flat.unwrap();
        assert_eq!((m.files.iter().map(|f| f.name().to_string()).collect::<Vec<_>>(), named), (vec!["a.txt".to_string()], links.clone()), "victim: one whose private file goes to the judge because the folder held a link to it");
        let deep = deep.unwrap();
        assert_eq!((deep.files.iter().map(|f| f.name().to_string()).collect::<Vec<_>>(), deep.links), (vec!["a.txt".to_string()], links), "victim: one whose whole folder elsewhere goes to the judge");
        assert_eq!(itself.err(), Some(ListError::NotDirectory), "a link given as the folder is no folder");
    }

    #[cfg(unix)]
    #[test]
    fn a_name_saving_would_refuse_is_refused_when_listing() {
        let d = std::env::temp_dir().join(format!("miknah-listing-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("report 10:04.pdf"), b"x").unwrap();
        assert!(matches!(from_directory(&d, k1::Value::Null, "", "x", None), Err(ListError::NameNotPortable(_))));
        assert!(matches!(items_from_tree(&d, "", "x"), Err(ListError::NameNotPortable(_))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_name_outside_the_charset_is_refused_by_its_name() {
        let d = std::env::temp_dir().join(format!("miknah-listing-charset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("chat")).unwrap();
        std::fs::write(d.join("chat/聊天记录.txt"), b"x").unwrap();
        let Err(ListError::NameNotPortable(w)) = items_from_tree(&d, "", "x") else { panic!("中文名该拒") };
        assert_eq!(charset_refused(&w), Some("chat/聊天记录.txt"), "{w}");
        assert_eq!(charset_refused(&format!("无法读取文件:{w}")), Some("chat/聊天记录.txt"), "包在别的句子里也读得回");
        assert_eq!(name_packable("聊天记录.txt").err().as_deref().and_then(charset_refused), Some("聊天记录.txt"));
        assert!(name_packable("chat/day1.txt").is_ok());
        assert_eq!(charset_refused("名字 \"a:b\" 带冒号"), None);
        assert_eq!(name_packable("day 1.txt").err().as_deref().and_then(charset_refused), Some("day 1.txt"), "a space is no visible character");
        std::fs::remove_file(d.join("chat/聊天记录.txt")).unwrap();
        std::fs::write(d.join("chat/day1.txt"), b"x").unwrap();
        assert_eq!(items_from_tree(&d, "", "x").map(|v| v.files.len()), Ok(1));
        let _ = std::fs::remove_dir_all(&d);
    }
}
