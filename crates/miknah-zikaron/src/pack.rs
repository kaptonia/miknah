use miknah_evidence as k6;
use miknah_galeed as k1;

use crate::fault::{Fault, R};
use crate::index::Kit;
use crate::seam;

pub use miknah_glue::read::UNPACK_HEAD;

pub type FileItem = k6::sheet::FileItem;
pub type Manifest = k6::sheet::Manifest;

fn prefix() -> &'static str {
    seam::kit_prefix()
}


pub fn items(kit: &Kit, media_type: &str) -> R<Vec<FileItem>> {
    if kit.sealed {
        return Err(Fault::Pack(format!("{} 是封给一把钥的加密记录包(索引行带 {}):只有收件人打得开,不收作证据", kit.path, seam::F_ONE_TIME)));
    }
    let t = tree(&kit.path)?;
    let listed = k6::listing::items_from_tree(t.root(), prefix(), media_type).map_err(|e| Fault::Pack(format!("{} 走不成清单项:{e:?}", kit.path)))?;
    match listed.links.first() {
        None => Ok(listed.files),
        Some(l) => Err(Fault::Pack(format!("{} 里的 {l} 是一枚链接,不是包里的档:这一包不完整,不收作证据", kit.path))),
    }
}

#[derive(Clone, Debug)]
pub struct Packed {
    pub items: Vec<FileItem>,
    pub root: String,
}

pub fn packed(kit: &Kit, media_type: &str) -> R<Packed> {
    Ok(Packed { items: items(kit, media_type)?, root: kit.path.clone() })
}

pub struct Tree {
    root: std::path::PathBuf,
    _room: Option<Room>,
}

impl Tree {
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }
}

fn room(_beside: &std::path::Path) -> std::io::Result<Room> {
    let mut n = String::new();
    for b in miknah_os::random(8)? {
        n.push_str(&format!("{b:02x}"));
    }
    let at = std::env::temp_dir().join(format!("{UNPACK_HEAD}{n}"));
    let mut d = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut d, 0o700);
    d.create(&at)?;
    Ok(Room(at))
}

struct Room(std::path::PathBuf);

impl Drop for Room {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const IN_ROOM: &str = "kit";

pub fn tree(path: &str) -> R<Tree> {
    let at = std::path::Path::new(path);
    if !miknah_glue::container::is_container_at(at) {
        return Ok(Tree { root: at.to_path_buf(), _room: None });
    }
    let room = room(at.parent().unwrap_or(at)).map_err(|e| Fault::Io(format!("建不出拆包用的夹:{e}")))?;
    let root = room.0.join(IN_ROOM);
    miknah_glue::container::unpack_to(at, &root).map_err(|b| Fault::Pack(format!("{path} 是单档记录包而拆不开({}:{})", b.code(), b.subject())))?;
    Ok(Tree { root, _room: Some(room) })
}

#[derive(Clone, Debug, Default)]
pub struct Gathered {
    pub files: Vec<FileItem>,
    pub from_kit: usize,
    pub origins: crate::origins::Origins,
    pub already: Vec<k6::naming::Already>,
    pub links: Vec<String>,
}

fn loose_files(at: &std::path::Path, media_type: &str) -> R<(Vec<FileItem>, k6::naming::Named, Vec<String>)> {
    let shown = at.display();
    let m = std::fs::symlink_metadata(at).map_err(|e| Fault::Io(format!("{shown}:{e}")))?;
    let unlisted = |why: String| Fault::Arg(format!("{shown} 走不成清单项:{why}"));
    if m.is_dir() {
        let (m, named, links) = k6::listing::from_directory(at, k1::Value::Null, "", media_type, None).map_err(|e| unlisted(format!("{e:?}")))?;
        return Ok((m.files, named, links));
    }
    if !m.is_file() || m.len() > k6::listing::FILE_BOUND {
        return Err(unlisted("不是一份档,或超过 16 MiB".into()));
    }
    let name = at.file_name().and_then(|n| n.to_str()).ok_or_else(|| unlisted("档名不是 UTF-8".into()))?.to_string();
    k6::listing::name_packable(&name).map_err(unlisted)?;
    let named = k6::naming::named(vec![(name, miknah_store::atomic::read_file(&at.to_string_lossy()).map_err(|e| Fault::Io(e.detail()))?)]);
    let files = named.kept.iter().map(|f| k6::sheet::listed(&f.name, &f.bytes, media_type).map_err(|u| unlisted(u.name().to_string()))).collect::<R<Vec<_>>>()?;
    Ok((files, named, Vec::new()))
}

pub fn gathered(kit: Option<&Kit>, loose: Option<&std::path::Path>, media_type: &str) -> R<Gathered> {
    let mut out = Gathered::default();
    if let Some(k) = kit {
        out.files = items(k, media_type)?;
        out.from_kit = out.files.len();
        out.origins.kit_root = Some(k.path.clone());
    }
    if let Some(at) = loose {
        let (files, named, links) = loose_files(at, media_type)?;
        out.files.extend(files);
        out.origins.drop = Some(at.display().to_string());
        out.origins.was = named.kept.into_iter().map(|f| (f.name, f.was)).collect();
        out.already = named.already;
        out.links = links;
    }
    Ok(out)
}

pub fn manifest(
    subject_ref: k1::Value,
    party: &str,
    files: Vec<FileItem>,
    note_md: Option<String>,
) -> Result<(Manifest, Vec<u8>, [u8; 32]), k1::Token> {
    let m = k6::listing::from_items(subject_ref, party, files, note_md);
    let bytes = k6::sheet::build(&m)?;
    let digest = k6::listing::claim_parameter(&m)?;
    Ok((m, bytes, digest))
}
