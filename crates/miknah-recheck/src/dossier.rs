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

pub fn step_of(token: &str) -> u8 {
    match token {
        "E_FILE_UNREADABLE" | "E_FILE_HASH" => 2,
        "E_DOSSIER_PAYLOAD" => 3,
        "E_DOSSIER_RECEIPT" => 4,
        "E_DOSSIER_BIND" => 5,
        "E_DOSSIER_MISMATCH" => 6,
        "E_DOSSIER_AMENDMENTS" => 7,
        "E_DOSSIER_TEXT" | "E_DOSSIER_DUP_TEXT" => 8,
        "E_DOSSIER_CLAIM_TYPE" | "E_DOSSIER_CLAIM_RUNG" => 9,
        "E_DOSSIER_SEAT_PICK" | "E_DOSSIER_SEAT_JUDGE" => 10,
        "E_DOSSIER_ENTRIES" => 11,
        "E_DOSSIER_ENTRY" | "E_DOSSIER_ENTRY_TYPE" | "E_DOSSIER_ENTRY_SUBJECT" | "E_DOSSIER_ENTRY_SEAT" => 12,
        _ => 1,
    }
}

pub fn step_in(said: &str) -> Option<(u8, String)> {
    let v = miknah_literals::json::read(said.as_bytes()).ok()?;
    let token = v.get("token")?.as_str()?.to_string();
    Some((step_of(&token), token))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_names_which_of_the_twelve_steps_it_stopped_at() {
        let said = r#"{"key":"payload","ok":false,"token":"E_FILE_HASH"}"#;
        assert_eq!(step_in(said), Some((2, "E_FILE_HASH".into())));
        assert_eq!((step_of("E_DOSSIER_CHAIN"), step_of("E_DOSSIER_BIND"), step_of("E_DOSSIER_ENTRY_SEAT"), step_in("x")), (1, 5, 12, None));
    }
}
