use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use miknah_galeed::canon::read_open;
use miknah_galeed::Value;
use miknah_link::answer::{answer, RECEIPT_ANSWERS, RELEASE_ANSWERS, SETTLE_ANSWERS};
use miknah_link::token::Token;
use miknah_link::transport::Kind;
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
    let root = conformance().join("link-corpus");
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
    assert_eq!((cases.len(), counted, misuse), (728, Some(728), 20), "every case was asked");
}

#[test]
fn the_tokens_are_the_criterions_vocabulary_and_none_beside_it() {
    let source = std::fs::read_to_string(conformance().join("compare.py")).expect("the comparator");
    let own = source.split("\"link\": CANON + SIG5 + TEXT + \"\"\"").nth(1).and_then(|r| r.split("\"\"\"").next()).expect("the link vocabulary");
    let named = source.split("TEXT = [").nth(1).and_then(|r| r.split(']').next()).expect("the text tokens").split('"').skip(1).step_by(2);
    let want: BTreeSet<&str> = own.split_whitespace().chain(named).collect();
    let carried = ["E_CONTRACT_PICK", "E_CONTRACT_PAYING", "E_CONTRACT_FUND", "E_CONTRACT_NAMED", "E_CONTRACT_CAP", "draft", "offer"];
    let have: BTreeSet<&str> = Token::OWN
        .iter()
        .map(|t| t.name())
        .chain(carried)
        .chain(Kind::ALL.iter().map(|k| k.name()))
        .chain(Answer::ALL.iter().map(|a| a.name()))
        .chain([RECEIPT_ANSWERS, SETTLE_ANSWERS, RELEASE_ANSWERS].concat())
        .collect();
    assert_eq!(have, want);
    assert_eq!(have.len() + 8 + 5, 92, "beside the eight canonical tokens and the five of a signature");
}
