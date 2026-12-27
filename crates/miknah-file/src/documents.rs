use std::path::{Path, PathBuf};

use miknah_galeed::hash::{hex_encode, sha256};
use miknah_link::payload::Payload;
use miknah_store::landing::{self, Readers, Trouble};

use crate::media;
use crate::read::judge;
use crate::refusal::{Refusal, Spot};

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
        return Err(Refusal::Exists(Spot::Own(at.clone())));
    }
    std::fs::create_dir_all(dir).map_err(|e| Refusal::Unwritten(Spot::Own(dir.to_path_buf()), format!("{}: {e}", dir.display())))?;
    for (i, (f, at)) in files.iter().enumerate() {
        if let Err(why) = laid(&Spot::Own(at.clone()), &f.bytes) {
            files[..i].iter().for_each(|(_, at)| landing::take_back(at, false));
            return Err(why);
        }
    }
    Ok(files)
}

pub fn lay(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    laid(&Spot::Own(path.to_path_buf()), bytes)
}

pub fn save(spot: &Spot, bytes: &[u8]) -> Result<(), Refusal> {
    judge(bytes)?;
    laid(spot, bytes)
}

fn laid(spot: &Spot, bytes: &[u8]) -> Result<(), Refusal> {
    let at = spot.at();
    landing::land_bytes_for(Readers::Anyone, &at, bytes).map_err(|e| match e {
        Trouble::Occupied(_) => Refusal::Exists(spot.clone()),
        Trouble::Io(_, said) => spot.unwritten(&said),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_annex_of_any_kind_is_written_as_it_is_and_never_over_another_file() {
        let at = std::env::temp_dir().join(format!("miknah-lay-{}.pdf", std::process::id()));
        let _ = std::fs::remove_file(&at);
        lay(&at, b"%PDF-1.7").expect("victim: one who can never save the plan annexed to his contract because it is no .miknah paper");
        assert!(matches!(lay(&at, b"other"), Err(Refusal::Exists(_))));
        assert_eq!(std::fs::read(&at).expect("there"), b"%PDF-1.7");
        let _ = std::fs::remove_file(&at);
    }
}
