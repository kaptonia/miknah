use std::path::PathBuf;

use miknah_evidence::listing::{self, ListError};
use miknah_evidence::{naming, sheet};
use miknah_galeed::Value;
use miknah_zikaron as a4;
use miknah_zikaron::index::Kit;

use crate::{why, Why};

pub const MEDIA: &str = "application/octet-stream";

pub const E_NONE: &str = "E_EVIDENCE_NONE";
pub const E_MANY: &str = "E_EVIDENCE_MANY";
pub const E_NAME: &str = "E_EVIDENCE_NAME";
pub const E_LARGE: &str = "E_EVIDENCE_LARGE";
pub const E_READ: &str = "E_EVIDENCE_UNREAD";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub was: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Evidence {
    pub digest: [u8; 32],
    pub bytes: Vec<u8>,
    pub files: Vec<File>,
    pub links: Vec<String>,
    pub same: Vec<String>,
}

pub struct Ask<'a> {
    pub subject: Value,
    pub party: &'a str,
    pub dossier: Vec<(String, Vec<u8>)>,
    pub kit: Option<&'a Kit>,
    pub loose: &'a [PathBuf],
    pub note: Option<String>,
}

fn unlisted(e: ListError) -> Why {
    match e {
        ListError::TooBig => why(E_LARGE, ""),
        ListError::NameNotPortable(said) => why(E_NAME, listing::charset_refused(&said).unwrap_or(&said)),
        ListError::NameNotUtf8 => why(E_NAME, ""),
        e => why(E_READ, format!("{e:?}")),
    }
}

fn of_kit(k: &Kit) -> Result<Vec<File>, Why> {
    let listed = a4::pack::gathered(Some(k), None, MEDIA).map_err(|e| why(e.name(), e.detail()))?.files;
    let tree = a4::pack::tree(&k.path).map_err(|e| why(e.name(), e.detail()))?;
    let head = a4::seam::kit_prefix();
    listed
        .iter()
        .map(|f| {
            let rel = f.name().strip_prefix(head).unwrap_or(f.name());
            let at = miknah_literals::seam::named_under(tree.root(), rel).map_err(|w| why(a4::origins::CHANGED, w))?;
            let bytes = std::fs::read(&at).map_err(|e| why(a4::origins::CHANGED, format!("{rel}: {e}")))?;
            Ok(File { name: f.name().to_string(), was: rel.to_string(), bytes })
        })
        .collect()
}

pub fn compile(a: Ask<'_>) -> Result<Evidence, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let paths: Vec<&std::path::Path> = a.loose.iter().map(PathBuf::as_path).collect();
    let found = listing::loose(&paths).map_err(unlisted)?;
    if found.files.len() > listing::AT_ONCE {
        return Err(why(E_MANY, found.files.len().to_string()));
    }
    let named = naming::named(found.files);
    let mut files: Vec<File> = a.dossier.into_iter().map(|(name, bytes)| File { was: name.clone(), name, bytes }).collect();
    if let Some(k) = a.kit {
        files.extend(of_kit(k)?);
    }
    files.extend(named.kept.into_iter().map(|f| File { name: f.name, was: f.was, bytes: f.bytes }));
    if files.is_empty() {
        return Err(why(E_NONE, found.links.join(", ")));
    }
    let items = files.iter().map(|f| sheet::listed(&f.name, &f.bytes, MEDIA).map_err(|u| why(E_NAME, format!("{} {}", f.name, u.name())))).collect::<Result<Vec<_>, _>>()?;
    let (m, bytes, digest) = a4::pack::manifest(a.subject, a.party, items, a.note).map_err(|t| why("E_EVIDENCE_LIST", t.name()))?;
    let place = |f: &File| m.files.iter().position(|x| x.name() == f.name);
    files.sort_by_key(place);
    Ok(Evidence { digest, bytes, files, links: found.links, same: named.already.into_iter().map(|x| x.was).collect() })
}
