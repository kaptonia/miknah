use std::path::{Path, PathBuf};

use miknah_evidence as k6;
use miknah_literals::json::{In, Out};

use crate::pack::{self, Tree};
use crate::seam;

pub const CHANGED: &str = "E_EVIDENCE_CHANGED";
pub const UNLISTED: &str = "E_EVIDENCE_LIST";

pub type Why = (String, String);
pub type File = (String, String, Vec<u8>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins {
    pub kit_root: Option<String>,
    pub drop: Option<String>,
    pub was: Vec<(String, String)>,
}

const KIT: &str = "kit";
const DROP: &str = "drop";
const FILES: &str = "files";
const NAME: &str = "name";
const WAS: &str = "was";

impl Origins {
    pub fn face(&self) -> Out {
        let mut m = Vec::new();
        for (k, v) in [(DROP, &self.drop), (KIT, &self.kit_root)] {
            if let Some(v) = v {
                m.push((k, Out::S(v.clone())));
            }
        }
        m.push((FILES, Out::A(self.was.iter().map(|(n, w)| Out::O(vec![(NAME, Out::S(n.clone())), (WAS, Out::S(w.clone()))])).collect())));
        Out::O(m)
    }

    pub fn read(v: &In) -> Option<Origins> {
        let text = |v: &In, k: &str| v.get(k).map(|x| x.as_str().map(str::to_string));
        let one = |k: &str| match text(v, k) {
            None => Some(None),
            Some(None) => None,
            Some(s) => Some(s),
        };
        let In::Arr(rows) = v.get(FILES)? else { return None };
        let was = rows.iter().map(|r| Some((text(r, NAME)??, text(r, WAS)??))).collect::<Option<_>>()?;
        Some(Origins { kit_root: one(KIT)?, drop: one(DROP)?, was })
    }

    pub fn was_of(&self, name: &str) -> Option<&str> {
        self.was.iter().find(|(n, _)| n == name).map(|(_, w)| w.as_str())
    }

    pub fn is_empty(&self) -> bool {
        self.kit_root.is_none() && self.drop.is_none()
    }

    pub fn source(&self) -> String {
        self.drop.clone().or_else(|| self.kit_root.clone()).unwrap_or_default()
    }

    pub fn open(&self) -> Result<Open, Why> {
        let kit = self.kit_root.as_deref().map(pack::tree).transpose().map_err(|e| (e.name().to_string(), e.detail()))?;
        Ok(Open { kit, origins: self.clone() })
    }
}

pub struct Open {
    kit: Option<Tree>,
    origins: Origins,
}

impl Open {
    pub fn place(&self, name: &str) -> Result<PathBuf, String> {
        let under = |root: &Path, name: &str| miknah_literals::seam::named_under(root, name);
        if let (Some(rest), Some(kit)) = (name.strip_prefix(seam::kit_prefix()), self.kit.as_ref()) {
            return under(kit.root(), rest);
        }
        let lost = || format!("找不到 {name} 的原件所在");
        let was = self.origins.was_of(name).ok_or_else(lost)?;
        let p = Path::new(self.origins.drop.as_deref().ok_or_else(lost)?);
        if p.is_file() {
            return if p.file_name().and_then(|n| n.to_str()) == Some(was) { Ok(p.to_path_buf()) } else { Err(lost()) };
        }
        under(p, was)
    }
}

#[derive(Clone, Debug)]
pub struct Held {
    origins: Origins,
    manifest: Vec<u8>,
    files: Vec<File>,
}

impl Held {
    pub fn origins(&self) -> &Origins {
        &self.origins
    }

    pub fn manifest(&self) -> &[u8] {
        &self.manifest
    }

    pub fn files(&self) -> &[File] {
        &self.files
    }

    pub fn into_files(self) -> Vec<File> {
        self.files
    }
}

pub fn held(o: &Origins, manifest: &[u8]) -> Result<Held, Why> {
    let changed = |d: String| (CHANGED.to_string(), d);
    let m = k6::sheet::check(manifest).map_err(|e| (UNLISTED.to_string(), format!("清单读不成:{e:?}")))?;
    let open = o.open()?;
    let mut files = Vec::with_capacity(m.files.len());
    for f in &m.files {
        let from = open.place(f.name()).map_err(changed)?;
        let b = std::fs::read(&from).map_err(|e| changed(format!("读不到原件 {}:{e}", from.display())))?;
        let (len, sha) = k6::sheet::file_view(&b);
        if len != f.bytes() || !miknah_galeed::hash::hex_encode(&sha).eq_ignore_ascii_case(f.sha256()) {
            return Err(changed(format!("{} 已不是清单所列的那一份(列的是 {} 字节)", f.name(), f.bytes())));
        }
        files.push((f.name().to_string(), f.media_type().to_string(), b));
    }
    Ok(Held { origins: o.clone(), manifest: manifest.to_vec(), files })
}
