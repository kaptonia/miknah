use std::path::{Path, PathBuf};

const LOOKED_AT: [(&str, &str); 19] = [
    ("home.rs", "machine_pointer_bytes"),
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
    let hidden: Vec<PathBuf> = lib.lines().filter_map(|l| l.strip_prefix("pub(crate) mod ")?.strip_suffix(';')).map(|m| src.join(format!("{m}.rs"))).chain([src.join("key.rs"), src.join("testing.rs")]).collect();
    for kept in ["cryptx.rs", "identity.rs", "keybox.rs", "key.rs"] {
        assert!(hidden.contains(&src.join(kept)), "{kept} answers private keys or words, and this crate alone may ask it");
    }
    assert!(lib.contains("pub(crate) use sign::key;") && !lib.contains("pub use sign::key;"));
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
