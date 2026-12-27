use std::collections::BTreeSet;

use miknah_galeed as k1;

const RESERVED: [&str; 6] = ["terms.md", "payload.json", "receipt.json", "dossier.json", "manifest.json", "transcript.html"];

const RESERVED_NUMBERED: [(&str, Option<&str>); 5] = [("class-", Some("md")), ("annex-", None), ("amendment-", Some("json")), ("entry-", Some("json")), ("unlisted-entry-", Some("json"))];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub was: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Already {
    pub name: String,
    pub was: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub kept: Vec<File>,
    pub already: Vec<Already>,
}

fn parts(name: &str) -> (&str, Option<&str>) {
    let own = name.rfind('/').map_or(0, |i| i + 1);
    match name[own..].rfind('.') {
        Some(dot) if dot > 0 => (&name[..own + dot], Some(&name[own + dot + 1..])),
        _ => (name, None),
    }
}

pub fn reserved(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let (stem, ext) = parts(&name);
    let numbered = |(head, only): (&str, Option<&str>)| {
        let digits = stem.strip_prefix(head).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        digits && ext.is_some() && (only.is_none() || only == ext)
    };
    RESERVED.contains(&name.as_str()) || RESERVED_NUMBERED.into_iter().any(numbered)
}

fn numbered(name: &str, n: usize) -> String {
    match parts(name) {
        (stem, Some(ext)) => format!("{stem}-{n}.{ext}"),
        (stem, None) => format!("{stem}-{n}"),
    }
}

fn free(name: &str, taken: &BTreeSet<String>) -> String {
    if !reserved(name) && !taken.contains(&name.to_ascii_lowercase()) {
        return name.to_string();
    }
    let mut n = 2;
    loop {
        let next = numbered(name, n);
        if reserved(&next) {
            return free(&next, taken);
        }
        if !taken.contains(&next.to_ascii_lowercase()) {
            return next;
        }
        n += 1;
    }
}

pub fn named(files: Vec<(String, Vec<u8>)>) -> Named {
    let mut arriving: Vec<([u8; 32], String, Vec<u8>)> = files.into_iter().map(|(was, bytes)| (k1::hash::sha256(&bytes), was, bytes)).collect();
    arriving.sort_by(|a, b| (&a.1, a.0).cmp(&(&b.1, b.0)));
    let mut out = Named::default();
    let mut taken = BTreeSet::new();
    let mut hashes: Vec<[u8; 32]> = Vec::new();
    for (hash, was, bytes) in arriving {
        if let Some(i) = hashes.iter().position(|h| *h == hash) {
            out.already.push(Already { name: out.kept[i].name.clone(), was });
            continue;
        }
        let name = free(&was, &taken);
        taken.insert(name.to_ascii_lowercase());
        hashes.push(hash);
        out.kept.push(File { name, was, bytes });
    }
    out.kept.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(files: &[(&str, &str)]) -> Vec<(String, String)> {
        named(files.iter().map(|(n, b)| (n.to_string(), b.as_bytes().to_vec())).collect()).kept.into_iter().map(|f| (f.was, f.name)).collect()
    }

    fn one(name: &str) -> String {
        names(&[(name, "x")])[0].1.clone()
    }

    #[test]
    fn a_name_the_dossier_keeps_for_itself_is_numbered_on_the_way_in() {
        for (was, name) in [
            ("manifest.json", "manifest-2.json"),
            ("Manifest.JSON", "Manifest-2.JSON"),
            ("terms.md", "terms-2.md"),
            ("transcript.html", "transcript-2.html"),
            ("class-0.md", "class-0-2.md"),
            ("annex-12.pdf", "annex-12-2.pdf"),
            ("entry-1.json", "entry-1-2.json"),
            ("amendment-1.json", "amendment-1-2.json"),
        ] {
            assert_eq!(one(was), name, "victim: one whose own {was} makes the whole dossier unreadable");
        }
        for kept in ["manifest.txt", "class-0.txt", "class-a.md", "annex-1", "annex-.pdf", "entry.json", "notes/manifest.json", "photo.png", ".profile"] {
            assert_eq!(one(kept), kept);
        }
    }

    #[test]
    fn two_files_of_one_name_are_numbered_and_letter_case_does_not_part_them() {
        let same = |a: &str, b: &str| names(&[(a, "1"), (b, "2"), ("other", "3")]);
        let after = |all: Vec<(String, String)>| all.into_iter().map(|(_, n)| n).collect::<Vec<_>>();
        assert_eq!(after(same("photo.png", "photo.png")), ["other", "photo-2.png", "photo.png"]);
        assert_eq!(after(same("Photo.png", "photo.png")), ["Photo.png", "other", "photo-2.png"], "victim: a judge whose disk keeps one of the two");
        assert_eq!(after(same("README", "README")), ["README", "README-2", "other"]);
        assert_eq!(after(same(".env", ".env")), [".env", ".env-2", "other"]);
        assert_eq!(after(names(&[("a.txt", "1"), ("a.txt", "2"), ("a.txt", "3"), ("a-2.txt", "4")])), ["a-2.txt", "a-3.txt", "a-4.txt", "a.txt"]);
        assert_eq!(after(names(&[("class.md", "1"), ("class.md", "2")])), ["class-2-2.md", "class.md"], "class-2.md is the dossier's own, and so is every class-<n>.md after it");
    }

    #[test]
    fn one_content_is_kept_once_whatever_it_is_called_and_the_order_of_arrival_changes_nothing() {
        let files = [("b.txt", "same"), ("a.txt", "same"), ("c.txt", "one"), ("c.txt", "two"), ("manifest.json", "{}")];
        let all: Vec<(String, Vec<u8>)> = files.iter().map(|(n, b)| (n.to_string(), b.as_bytes().to_vec())).collect();
        let want = named(all.clone());
        assert_eq!(want.already, [Already { name: "a.txt".into(), was: "b.txt".into() }]);
        assert_eq!(want.kept.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a.txt", "c-2.txt", "c.txt", "manifest-2.json"]);
        for turn in 1..all.len() {
            let mut again = all.clone();
            again.rotate_left(turn);
            assert_eq!(named(again.clone()), want);
            again.reverse();
            assert_eq!(named(again), want, "victim: a party whose second listing of the same files does not match the hash on the chain");
        }
    }
}
