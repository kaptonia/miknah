use std::path::Path;

use miknah_evidence::recipients::{self, Binding, Unsealed};
use miknah_literals::seam::named_under;

use crate::evidence::{File, MEDIA};
use crate::{why, Why};

pub const E_RECIPIENT: &str = "E_EVIDENCE_NO_RECIPIENT";
pub const E_EXISTS: &str = "E_EVIDENCE_EXISTS";
pub const E_WRITE: &str = "E_APP_WRITE";

pub const MANIFEST_NAME: &str = "manifest.json";
const MANIFEST_MEDIA: &str = "application/json";
pub const SEALED_SUFFIX: &str = ".age";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealed {
    pub dir: String,
    pub files: Vec<String>,
}

fn one(to: &Binding, name: &str, media: &str, b: &[u8]) -> Result<Vec<u8>, Why> {
    match recipients::seal(to, name, media, b) {
        Ok(s) => Ok(s.ciphertext),
        Err(Unsealed::Recipient(r)) => Err(why(E_RECIPIENT, r.name())),
        Err(Unsealed::Listing(u)) => Err(why("E_EVIDENCE_CHANGED", format!("{name} {}", u.name()))),
    }
}

pub fn sealed(to: &Binding, manifest: &[u8], files: &[File]) -> Result<Vec<(String, Vec<u8>)>, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let mut out = files.iter().map(|f| Ok((format!("{}{SEALED_SUFFIX}", f.name), one(to, &f.name, MEDIA, &f.bytes)?))).collect::<Result<Vec<_>, Why>>()?;
    out.push((format!("{MANIFEST_NAME}{SEALED_SUFFIX}"), one(to, MANIFEST_NAME, MANIFEST_MEDIA, manifest)?));
    Ok(out)
}

pub fn export(all: &[(String, Vec<u8>)], under: &Path, name: &str) -> Result<Sealed, Why> {
    let bad = |at: &Path, e: std::io::Error| why(E_WRITE, format!("{}: {e}", at.display()));
    let target = under.join(name);
    if std::fs::symlink_metadata(&target).is_ok() {
        return Err(why(E_EXISTS, target.display().to_string()));
    }
    std::fs::create_dir_all(under).map_err(|e| bad(under, e))?;
    let stage = under.join(format!(".{name}.partial"));
    let _ = std::fs::remove_dir_all(&stage);
    let laid = (|| -> Result<(), Why> {
        std::fs::create_dir(&stage).map_err(|e| bad(&stage, e))?;
        for (n, b) in all {
            let at = named_under(&stage, n).map_err(|w| why("E_EVIDENCE_CHANGED", w))?;
            if let Some(up) = at.parent() {
                std::fs::create_dir_all(up).map_err(|e| bad(up, e))?;
            }
            std::fs::write(&at, b).map_err(|e| bad(&at, e))?;
        }
        std::fs::rename(&stage, &target).map_err(|e| bad(&target, e))
    })();
    if laid.is_err() {
        let _ = std::fs::remove_dir_all(&stage);
    }
    laid.map(|()| Sealed { dir: target.display().to_string(), files: all.iter().map(|(n, _)| n.clone()).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_lands_whole_under_a_new_name_and_never_over_another() {
        let root = std::env::temp_dir().join(format!("miknah-seal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let all = vec![("a/b.txt.age".to_string(), vec![1, 2]), ("manifest.json.age".to_string(), vec![3])];
        let s = export(&all, &root, "sealed-1").expect("lands");
        assert_eq!((std::fs::read(root.join("sealed-1/a/b.txt.age")).expect("there"), s.files.len()), (vec![1, 2], 2));
        assert_eq!(export(&all, &root, "sealed-1").expect_err("taken").0, E_EXISTS, "victim: one whose package for the former judge is gone");
        assert_eq!(export(&[("../x".into(), vec![])], &root, "sealed-2").expect_err("a name that leaves the folder").0, "E_EVIDENCE_CHANGED");
        assert!(!root.join("sealed-2").exists() && !root.join(".sealed-2.partial").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
