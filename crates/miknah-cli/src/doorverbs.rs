use std::sync::LazyLock;

use crate::verbs_own::BOOK;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Value,
    File,
    Out,
    Place,
}

impl Flag {
    pub fn is_path(self) -> bool {
        !matches!(self, Flag::Value)
    }
}

pub type Home = (&'static str, Vec<(&'static str, Flag)>);

pub const PLACES: [&str; 17] = ["body-file", "data", "export-proposal", "file", "forget", "kit", "machine", "manifest-dir", "manifest-file", "mnemonic-out", "new-home", "note-md", "out", "rest-key-file", "roots", "table", "zikaron-dir"];

pub fn is_place(flag: &str) -> bool {
    PLACES.contains(&flag)
}

const NOT_THROUGH: [&str; 8] = ["data", "rest-keys", "passcode", "new-passcode", "again", "file-passcode", "phrase", crate::verbs::HOME_FLAG];

pub static HOME: LazyLock<Vec<Home>> = LazyLock::new(|| {
    BOOK.iter()
        .filter(|r| r.own.contains(&crate::verbs::HOME_FLAG))
        .map(|r| {
            let of = |f: &&'static str| (*f, if is_place(f) { Flag::Place } else { Flag::Value });
            (r.name, r.shared.iter().chain(r.own).filter(|f| !NOT_THROUGH.contains(f)).map(of).collect())
        })
        .collect()
});

pub fn names(row: &[(&'static str, Flag)]) -> Vec<&'static str> {
    row.iter().map(|(f, _)| *f).collect()
}

pub fn kind(verb: &str, flag: &str) -> Option<Flag> {
    HOME.iter().find(|(v, _)| *v == verb)?.1.iter().find(|(f, _)| *f == flag).map(|(_, k)| *k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_is_never_handed_a_secret_or_a_folder_it_has_open() {
        assert_eq!(HOME.len(), 345 - 6 - 2 * 5);
        for (verb, row) in HOME.iter() {
            assert!(row.iter().all(|(f, _)| !miknah_literals::schema::SECRET_FLAGS.contains(f) && !NOT_THROUGH.contains(f)), "{verb}");
        }
        assert_eq!(kind("serving-template-new", "file"), Some(Flag::Place));
        assert_eq!(kind("serving-template-new", "set"), Some(Flag::Value));
        assert_eq!(kind("serving-vault-list", "chain"), None, "answered without the desktop");
    }
}
