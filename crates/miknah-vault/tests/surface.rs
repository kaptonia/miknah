use std::path::{Path, PathBuf};

const LOOKED_AT: [(&str, &str); 39] = [
    ("cryptx.rs", "derive"),
    ("cryptx.rs", "entropy_of"),
    ("cryptx.rs", "finish"),
    ("home.rs", "machine_pointer_bytes"),
    ("identity.rs", "fresh"),
    ("identity.rs", "from_words"),
    ("identity.rs", "phrase_line"),
    ("identity.rs", "to_bytes"),
    ("identity.rs", "twin"),
    ("identity.rs", "words"),
    ("identity.rs", "words_of"),
    ("kept.rs", "expanded"),
    ("key.rs", "from_hex"),
    ("key.rs", "generate"),
    ("key.rs", "load"),
    ("key.rs", "random"),
    ("key.rs", "take"),
    ("keybox.rs", "add_pass"),
    ("keybox.rs", "get"),
    ("keyfile.rs", "write"),
    ("keystore.rs", "decrypt"),
    ("keystore.rs", "decrypt_typed"),
    ("local.rs", "envelope"),
    ("local.rs", "open_with"),
    ("local.rs", "read"),
    ("local.rs", "seal"),
    ("local.rs", "seal_at"),
    ("local.rs", "seal_with"),
    ("local.rs", "to_bytes"),
    ("local.rs", "unseal"),
    ("machine.rs", "plain_bytes"),
    ("machine.rs", "sealed_bytes"),
    ("machine.rs", "to_bytes"),
    ("reading.rs", "get"),
    ("records.rs", "envelope_on_disk"),
    ("restore.rs", "export"),
    ("sign.rs", "expanded"),
    ("sign.rs", "text"),
    ("store.rs", "part"),
];

fn shipped(p: &Path) -> String {
    let text = std::fs::read_to_string(p).expect("source");
    text.split("#[cfg(test)]\nmod ").next().unwrap_or_default().to_string()
}

fn answers(text: &str) -> Vec<(String, String)> {
    text.match_indices("pub fn ")
        .filter_map(|(at, _)| {
            let rest = &text[at + 7..];
            let sign = &rest[..rest.find('{')?];
            let name = sign.split(['(', '<']).next()?.to_string();
            let said = sign.rsplit_once("->").map_or("", |(_, s)| s).trim().to_string();
            Some((name, said))
        })
        .collect()
}

#[test]
fn every_public_function_that_answers_bytes_or_a_secret_is_on_the_list_looked_at() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("lib.rs");
    let hidden: Vec<PathBuf> = lib.lines().filter_map(|l| l.strip_prefix("pub(crate) mod ")?.strip_suffix(';')).map(|m| src.join(format!("{m}.rs"))).chain([src.join("testing.rs")]).collect();
    let mut found: Vec<(String, String)> = Vec::new();
    for e in std::fs::read_dir(&src).expect("src").flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "rs") || hidden.contains(&p) {
            continue;
        }
        let file = p.file_name().expect("a name").to_string_lossy().into_owned();
        found.extend(answers(&shipped(&p)).into_iter().filter(|(_, said)| ["[u8;", "Vec<u8>", "Secret", "Fresh"].iter().any(|b| said.contains(b))).map(|(n, _)| (file.clone(), n)));
    }
    found.sort();
    let listed: Vec<(String, String)> = LOOKED_AT.iter().map(|(f, n)| (f.to_string(), n.to_string())).collect();
    assert_eq!(found, listed, "victim: one whose private key or twelve words leave this crate by a function nobody looked at");
}

fn names_the_key_modules(text: &str) -> bool {
    const KEPT: [&str; 4] = ["cryptx", "identity", "key", "keybox"];
    let apart = |c: char| !(c.is_ascii_alphanumeric() || c == '_');
    text.match_indices("miknah_vault::").any(|(at, head)| {
        let rest = &text[at + head.len()..];
        let said = if rest.starts_with('{') { rest.split('}').next() } else { rest.split(|c: char| apart(c) && c != '*').next() }.unwrap_or(rest);
        said.starts_with('*') || said.split(apart).any(|w| KEPT.contains(&w))
    })
}

#[test]
fn only_the_window_asks_the_modules_that_answer_keys_and_words() {
    assert!(names_the_key_modules("use miknah_vault::{home, keybox};") && names_the_key_modules("miknah_vault::key::load(") && names_the_key_modules("use miknah_vault::*;"));
    assert!(!names_the_key_modules("miknah_vault::keystore::x"));
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let (mut seen, mut asks) = (0, Vec::new());
    for c in std::fs::read_dir(&crates).expect("the crates").flatten() {
        if ["app", "miknah-vault"].iter().any(|x| c.file_name() == *x) {
            continue;
        }
        let mut dirs = vec![c.path().join("src")];
        while let Some(d) = dirs.pop() {
            for p in std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()) {
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    seen += 1;
                    if names_the_key_modules(&shipped(&p)) {
                        asks.push(p);
                    }
                }
            }
        }
    }
    assert!(seen > 200, "the scan reached the sources: {seen}");
    assert!(asks.is_empty(), "victim: one whose private key is asked for by a business crate, with no passcode in between: {asks:?}");
}
