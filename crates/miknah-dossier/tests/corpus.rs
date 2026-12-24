use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use miknah_dossier::answer::answer;
use miknah_dossier::token::Token;
use miknah_galeed::canon::read_open;
use miknah_galeed::Value;
use miknah_terms::sig::Answer;

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_arr).map(Vec::as_slice).unwrap_or_default()
}

fn read(p: &OsStr) -> Option<Vec<u8>> {
    std::fs::read(p).ok()
}

fn corpus() -> (PathBuf, Value) {
    let root = conformance().join("dossier-corpus");
    let manifest = read_open(&std::fs::read(root.join("manifest.json")).expect("the corpus")).expect("a JSON manifest");
    (root, manifest)
}

fn asked(root: &Path, manifest: &Value, skip: impl Fn(&Value) -> bool) -> (usize, usize) {
    let (mut cases, mut misuse, mut apart) = (0, 0, Vec::new());
    for case in list(manifest, "cases").iter().filter(|c| !skip(c)) {
        cases += 1;
        let mut argv: Vec<OsString> = Some(text(case, "cmd")).filter(|c| !c.is_empty()).map(OsString::from).into_iter().collect();
        argv.extend(list(case, "args").iter().filter_map(Value::as_str).map(|a| match a.strip_prefix('@') {
            Some(rel) => root.join(rel).into_os_string(),
            None => OsString::from(a),
        }));
        let said = answer(&argv, &read);
        let want = case.get("predicted").expect("a prediction");
        let same = match (want.get("exit").and_then(Value::as_int), &said) {
            (Some(0), Ok(b)) => b == text(want, "stdout").as_bytes(),
            (Some(2), Err(_)) => {
                misuse += 1;
                true
            }
            _ => false,
        };
        if !same {
            apart.push(format!("{}: {:?} is not {:?}", text(case, "slug"), said.map(|b| String::from_utf8_lossy(&b).into_owned()), want));
        }
    }
    assert!(apart.is_empty(), "{} of {cases} cases apart; victim: a judge whose program refuses the dossier a party's program passed:\n{}", apart.len(), apart.join("\n"));
    (cases, misuse)
}

#[cfg(unix)]
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for e in std::fs::read_dir(from).expect("the corpus") {
        let e = e.expect("an entry");
        let (at, into) = (e.path(), to.join(e.file_name()));
        let kind = e.file_type().expect("its kind");
        if kind.is_symlink() {
            std::os::unix::fs::symlink(std::fs::read_link(&at).expect("its target"), &into).expect("a link");
        } else if kind.is_dir() {
            copied(&at, &into);
        } else {
            std::fs::copy(&at, &into).expect("a copy");
        }
    }
}

#[cfg(unix)]
#[test]
fn every_case_of_the_corpus_gets_the_criterions_answer_byte_for_byte() {
    use std::os::unix::fs::FileTypeExt;
    let (from, manifest) = corpus();
    let root = std::env::temp_dir().join(format!("miknah-mkd-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copied(&from, &root);
    for link in list(&manifest, "links") {
        let made = std::fs::read_link(root.join(text(link, "path"))).expect("a link stays a link");
        assert_eq!(made, Path::new(text(link, "target")));
    }
    for dir in list(&manifest, "dirs").iter().filter_map(Value::as_str) {
        assert!(root.join(dir).is_dir(), "{dir}");
    }
    let mut kept = Vec::new();
    for special in list(&manifest, "specials") {
        let at = root.join(text(special, "path"));
        match text(special, "kind") {
            "fifo" => assert!(std::process::Command::new("mkfifo").arg(&at).status().expect("mkfifo starts").success()),
            _ => {
                let short = std::env::temp_dir().join(format!("mk{}.s", std::process::id()));
                kept.push(std::os::unix::net::UnixListener::bind(&short).expect("a socket on a short path"));
                std::fs::rename(&short, &at).expect("moved to its long one");
            }
        }
        let kind = std::fs::symlink_metadata(&at).expect("made").file_type();
        assert!(kind.is_fifo() || kind.is_socket());
    }
    assert_eq!((list(&manifest, "links").len(), list(&manifest, "dirs").len(), list(&manifest, "specials").len(), kept.len()), (8, 3, 3, 1));
    let said = asked(&root, &manifest, |_| false);
    let _ = std::fs::remove_dir_all(&root);
    let counted = manifest.get("counts").and_then(|c| c.get("cases")).and_then(Value::as_int);
    assert_eq!((said, counted), ((416, 8), Some(416)), "every case was asked");
}

#[cfg(not(unix))]
#[test]
fn the_corpus_but_its_eleven_cases_of_links_and_special_files_gets_the_criterions_answer() {
    let (root, manifest) = corpus();
    let odd: BTreeSet<&str> = ["links", "specials"].iter().flat_map(|k| list(&manifest, k)).filter_map(|x| text(x, "path").rsplit_once('/')).map(|(dir, _)| dir).collect();
    let stands_on = |c: &Value| list(c, "args").iter().filter_map(Value::as_str).any(|a| a.strip_prefix('@').is_some_and(|rel| odd.contains(rel)));
    assert_eq!(asked(&root, &manifest, stands_on), (405, 8));
}

#[test]
fn the_tokens_are_the_criterions_vocabulary_and_none_beside_it() {
    let source = std::fs::read_to_string(conformance().join("compare.py")).expect("the comparator");
    let own = source.split("\"dossier\": CANON + SIG5 + \"\"\"").nth(1).and_then(|r| r.split("\"\"\"").next()).expect("the dossier vocabulary");
    let want: BTreeSet<&str> = own.split_whitespace().collect();
    let entry = ["E_ENVELOPE", "E_ENVELOPE_MISSING", "E_ENVELOPE_CLOSED", "E_SPEC", "E_ENTRYTYPE", "E_JUDGE", "E_SEQ", "E_PREV", "E_PREV_SEQ", "E_BODY", "E_SIG_FORM", "E_GENESIS_PLACE", "E_BODY_FIELD"];
    let have: BTreeSet<&str> = Token::OWN.iter().map(|t| t.name()).chain(entry).chain(Answer::ALL.iter().map(|a| a.name())).collect();
    assert_eq!(have, want);
    assert_eq!(have.len() + 8 + 5, 90, "beside the eight canonical tokens and the five of a signature");
}
