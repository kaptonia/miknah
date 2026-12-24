use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use miknah_galeed::canon::read_open;
use miknah_galeed::Value;
use miknah_terms::answer::answer;
use miknah_terms::sig::Answer;
use miknah_terms::token::Token;

fn conformance() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance")
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    match v {
        Value::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, x)| x).unwrap_or(&Value::Null),
        _ => &Value::Null,
    }
}

fn text(v: &Value) -> &str {
    match v {
        Value::Str(s) => s,
        _ => "",
    }
}

fn list(v: &Value) -> &[Value] {
    match v {
        Value::Arr(a) => a,
        _ => &[],
    }
}

fn read(p: &OsStr) -> Option<Vec<u8>> {
    std::fs::read(p).ok()
}

#[test]
fn every_case_of_the_corpus_gets_the_criterions_answer_byte_for_byte() {
    let root = conformance().join("terms-corpus");
    let manifest = read_open(&std::fs::read(root.join("manifest.json")).expect("the corpus")).expect("a JSON manifest");
    let cases = list(get(&manifest, "cases"));
    let mut apart: Vec<String> = Vec::new();
    for case in cases {
        let mut argv: Vec<OsString> = Some(text(get(case, "cmd"))).filter(|c| !c.is_empty()).map(OsString::from).into_iter().collect();
        argv.extend(list(get(case, "args")).iter().map(|a| match text(a).strip_prefix('@') {
            Some(rel) => root.join(rel).into_os_string(),
            None => OsString::from(text(a)),
        }));
        let said = answer(&argv, &read);
        let want = get(case, "predicted");
        let same = match (get(want, "exit"), &said) {
            (Value::Int(0), Ok(b)) => b == text(get(want, "stdout")).as_bytes(),
            (Value::Int(2), Err(_)) => true,
            _ => false,
        };
        if !same {
            apart.push(format!("{}: {:?} is not {:?}", text(get(case, "slug")), said.map(|b| String::from_utf8_lossy(&b).into_owned()), want));
        }
    }
    assert!(apart.is_empty(), "{} of {} cases apart; victim: two parties whose programs read one document two ways:\n{}", apart.len(), cases.len(), apart.join("\n"));
    let counted = get(get(&manifest, "counts"), "cases");
    assert_eq!((cases.len(), counted), (881, &Value::Int(881)), "every case was asked");
}

#[test]
fn the_tokens_are_the_criterions_vocabulary_and_none_beside_it() {
    let source = std::fs::read_to_string(conformance().join("compare.py")).expect("the comparator");
    let named = |head: &str| -> Vec<String> {
        let body = source.split(head).nth(1).expect(head);
        body[..body.find(']').expect("a list")].split('"').skip(1).step_by(2).map(str::to_string).collect()
    };
    let own = source.split("\"terms\": CANON[1:] + SIG5 + REFS + \"\"\"").nth(1).and_then(|r| r.split("\"\"\"").next()).expect("the terms vocabulary");
    let mut want: Vec<String> = named("CANON = [").into_iter().skip(1).chain(named("SIG5 = [")).chain(named("REFS = [")).chain(own.split_whitespace().map(str::to_string)).collect();
    let canon = ["E_JSON", "E_DEPTH", "E_NUMBER", "E_DUP_KEY", "E_KEY_CHARSET", "E_VALUE_CHARSET", "E_NOT_CANONICAL"];
    let mut have: Vec<String> = Token::OWN.iter().map(|t| t.name()).chain(Answer::ALL.iter().map(|a| a.name())).chain(canon).map(str::to_string).collect();
    want.sort();
    have.sort();
    assert_eq!(have, want);
    assert_eq!(have.len(), 113);
}
