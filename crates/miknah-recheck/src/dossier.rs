use std::path::Path;

use miknah_dossier::check::{check, Dossier, Stop};
use miknah_dossier::folder::Folder;

use crate::fault::{Fault, R};

pub fn open(dir: &Path) -> R<Dossier> {
    let folder = Folder::open(dir).ok_or_else(|| Fault::Dossier(format!("{} 读不动", dir.display())))?;
    check(&folder).map_err(|stop| match stop {
        Stop::Law(f) => Fault::Dossier(String::from_utf8_lossy(&miknah_galeed::schema::answer_bytes(&f.to_value(|t| t.name()))).into_owned()),
        Stop::Refused(key) => Fault::Dossier(format!("{key} 读不动")),
    })
}
