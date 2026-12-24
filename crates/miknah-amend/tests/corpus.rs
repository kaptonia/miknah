use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use miknah_amend::answer::answer;
use miknah_amend::token::{Token, CHAIN_BOUND};
use miknah_galeed::canon::read_open;
use miknah_galeed::Value;
use miknah_terms::derive::Party;
use miknah_terms::sig::Answer;

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn read(p: &OsStr) -> Option<Vec<u8>> {
    std::fs::read(p).ok()
}

#[test]
fn every_case_of_the_corpus_gets_the_criterions_answer_byte_for_byte() {
    let root = conformance().join("amendment-corpus");
    let manifest = read_open(&std::fs::read(root.join("manifest.json")).expect("the corpus")).expect("a JSON manifest");
    let cases = manifest.get("cases").and_then(Value::as_arr).expect("cases");
    let mut apart: Vec<String> = Vec::new();
    let mut misuse = 0;
    for case in cases {
        let mut argv: Vec<OsString> = Some(text(case, "cmd")).filter(|c| !c.is_empty()).map(OsString::from).into_iter().collect();
        argv.extend(case.get("args").and_then(Value::as_arr).expect("args").iter().filter_map(Value::as_str).map(|a| match a.strip_prefix('@') {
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
    assert!(apart.is_empty(), "{} of {} cases apart; victim: two parties whose programs read one document two ways:\n{}", apart.len(), cases.len(), apart.join("\n"));
    let counted = manifest.get("counts").and_then(|c| c.get("cases")).and_then(Value::as_int);
    assert_eq!((cases.len(), counted, misuse), (395, Some(395), 19), "every case was asked");
}

#[test]
fn the_tokens_are_the_criterions_vocabulary_and_none_beside_it() {
    let source = std::fs::read_to_string(conformance().join("compare.py")).expect("the comparator");
    let own = source.split("\"amendment\": CANON + SIG5 + REFS + \"\"\"").nth(1).and_then(|r| r.split("\"\"\"").next()).expect("the amendment vocabulary");
    let want: BTreeSet<&str> = own.split_whitespace().collect();
    let have: BTreeSet<&str> = Token::OWN.iter().map(|t| t.name()).chain([CHAIN_BOUND, "E_OVERFLOW"]).chain(Party::ALL.iter().map(|p| p.name())).chain(Answer::ALL.iter().map(|a| a.name())).collect();
    assert_eq!(have, want);
    assert_eq!(have.len() + 8 + 5 + 8, 82, "beside the canonical tokens, the five of a signature and the eight of a reference");
}
