use std::path::{Path, PathBuf};

use miknah_galeed::hash::{hex_encode, sha256};
use miknah_link::payload::Payload;
use miknah_store::landing::{self, Readers, Trouble};

use crate::media;
use crate::read::judge;
use crate::refusal::Refusal;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub name: String,
    pub sha256: String,
    pub bytes: Vec<u8>,
}

pub fn of(p: &Payload) -> Result<Vec<Named>, Refusal> {
    let t = &p.terms;
    let classes = t.claim_types.iter().enumerate().map(|(i, c)| (format!("class-{i}.md"), c.class_hash.clone()));
    let first = t.claim_types.len();
    let annexes = t.annexes.iter().enumerate().map(|(i, a)| {
        let kind = p.enclosures.get(first + i).map_or(media::Media::Other, |b| media::of(b));
        (format!("annex-{i}.{}", kind.extension()), a.sha256.clone())
    });
    let files = std::iter::once(&p.document).chain(&p.enclosures);
    let rows = std::iter::once(("terms.md".to_string(), hex_encode(&t.terms_hash))).chain(classes).chain(annexes);
    rows.zip(files)
        .map(|((name, want), bytes)| {
            let got = hex_encode(&sha256(bytes));
            if got != want {
                return Err(Refusal::Mismatch(name));
            }
            Ok(Named { name, sha256: got, bytes: bytes.clone() })
        })
        .collect()
}

pub fn export(p: &Payload, dir: &Path) -> Result<Vec<(Named, PathBuf)>, Refusal> {
    let files: Vec<(Named, PathBuf)> = of(p)?.into_iter().map(|f| { let at = dir.join(&f.name); (f, at) }).collect();
    if let Some((_, at)) = files.iter().find(|(_, at)| std::fs::symlink_metadata(at).is_ok()) {
        return Err(Refusal::Exists(at.display().to_string()));
    }
    std::fs::create_dir_all(dir).map_err(|e| Refusal::Unwritten(format!("{}: {e}", dir.display())))?;
    for (i, (f, at)) in files.iter().enumerate() {
        if let Err(why) = laid(at, &f.bytes) {
            files[..i].iter().for_each(|(_, at)| landing::take_back(at, false));
            return Err(why);
        }
    }
    Ok(files)
}

pub fn save(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    judge(bytes)?;
    laid(path, bytes)
}

fn laid(at: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let shown = at.display().to_string();
    landing::land_bytes_for(Readers::Anyone, at, bytes).map_err(|e| match e {
        Trouble::Occupied(_) => Refusal::Exists(shown),
        Trouble::Io(_, said) => Refusal::Unwritten(said),
    })
}
