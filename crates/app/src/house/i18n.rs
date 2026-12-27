pub use crate::lang::{Key, Lang};

pub fn get(lang: Lang, key: Key) -> (String, bool) {
    let (zh, en) = crate::lang::both(key);
    (if lang == Lang::Zh { zh } else { en }.to_string(), true)
}

pub const NAMED: [(&str, Key); 14] = [
    ("seat.serving", Key::IdSeatAuthor),
    ("seat.paying", Key::IdSeatGrantee),
    ("write.locked", Key::WriteLocked),
    ("write.unheld", Key::WriteUnheld),
    ("write.markUnread", Key::SetMarkUnread),
    ("write.otherMachine", Key::SetOtherMachine),
    ("write.reader", Key::WriteReader),
    ("write.noKey", Key::ErrNoKey),
    ("write.noChain", Key::SyncNoEndpoints),
    ("write.badChain", Key::SyncBad),
    ("write.wrongChain", Key::SyncWrongChain),
    ("write.unread", Key::WriteUnread),
    ("kind.words", Key::IdKindWords),
    ("kind.existing", Key::IdKindExisting),
];

pub fn key_of(name: &str) -> Option<Key> {
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, k)| *k).or_else(|| Key::ALL.iter().copied().find(|k| format!("{k:?}") == name))
}

pub fn get_named(lang: Lang, name: &str) -> (String, bool) {
    match key_of(name) {
        Some(k) => get(lang, k),
        None => (format!("[{name}]"), false),
    }
}

pub fn lang_of(s: &str) -> Option<Lang> {
    Lang::ALL.into_iter().find(|l| l.as_str() == s)
}

pub fn set(lang: Lang) {
    crate::lang::set(lang);
}

pub fn t(key: Key) -> String {
    get(crate::lang::lang(), key).0
}

pub fn filln(key: Key, args: &[&str]) -> String {
    filln_in(crate::lang::lang(), key, args)
}

pub fn filln_in(lang: Lang, key: Key, args: &[&str]) -> String {
    fill_phrase(&get(lang, key).0, args)
}

pub fn fill_phrase(tpl: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut rest = tpl;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}').and_then(|j| after[..j].parse::<usize>().ok().map(|n| (j, n))) {
            Some((j, n)) if n < args.len() => {
                out.push_str(args[n]);
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn arg<S: AsRef<str> + ?Sized>(s: &S) -> &str {
    s.as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_answered_in_both_languages_and_a_missing_one_is_named_in_place() {
        for (name, k) in NAMED {
            let (zh, en) = (get_named(Lang::Zh, name), get_named(Lang::En, name));
            assert!(zh.1 && en.1 && zh.0 != en.0, "{name}: {zh:?} {en:?}");
            assert_eq!(key_of(name), Some(k));
        }
        assert_eq!(get_named(Lang::Zh, "no.such"), ("[no.such]".to_string(), false), "victim: one who sees an empty key and presses it");
        assert_eq!(fill_phrase("{0} of {1} {2}", &["1", "2"]), "1 of 2 {2}");
    }
}
