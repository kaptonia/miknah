use std::path::Path;

use galeed_evidence::answer;
use miknah_evidence::recipients::{form_ok, pick, seal, usable, Pick, Unsealed};
use miknah_evidence::sheet;
use miknah_galeed::canon::{canonical, read_open};
use miknah_galeed::Value;

fn file(rel: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance/evidence-corpus2").join(rel)).expect(rel)
}

fn audit(rel: &str) -> Option<Value> {
    read_open(&file(rel))
}

#[test]
fn manifests_digests_recipients_and_picks_are_read_as_the_evidence_law_reads_them() {
    let manifest = read_open(&file("manifest.json")).expect("the corpus");
    let mut asked = [0; 4];
    for c in manifest.get("cases").and_then(Value::as_arr).expect("cases") {
        let (Some(cmd), Some(want)) = (c.get("cmd").and_then(Value::as_str), c.get("predicted").filter(|p| p.as_obj().is_some())) else { continue };
        let arg = c.get("args").and_then(Value::as_arr).and_then(|a| a.first()).and_then(Value::as_str).expect("an argument");
        let (kind, said) = match cmd {
            "check" => {
                let b = file(arg);
                (0, answer::check(&sheet::check(&b).and_then(|_| sheet::manifest(&b))))
            }
            "digest" => {
                let (bytes, sha256) = sheet::file_view(&file(arg));
                (1, answer::digest(bytes, &sha256))
            }
            "recipient-check" => (2, answer::recipient(form_ok(arg))),
            _ => (3, answer::pick(&audit(arg).map_or(Pick::Unread, |a| pick(&a)))),
        };
        assert_eq!(canonical(&said), canonical(want), "{cmd} {:.80}; victim: one who seals his evidence to a key the judge did not name", arg);
        asked[kind] += 1;
    }
    assert_eq!(asked, [151, 3, 52, 152]);
}

#[test]
fn nothing_is_sealed_to_a_key_that_cannot_be_used_and_the_reason_is_the_one_asked_beforehand() {
    let manifest = read_open(&file("manifest.json")).expect("the corpus");
    let mut refused = 0;
    for c in manifest.get("cases").and_then(Value::as_arr).expect("cases").iter().filter(|c| c.get("cmd").and_then(Value::as_str) == Some("pick-recipient") && c.get("predicted").is_some_and(Value::is_obj)) {
        let path = c.get("path").and_then(Value::as_str).expect("a path");
        let Some(Pick::One(to)) = audit(path).map(|a| pick(&a)) else { continue };
        let why = usable(to.recipient()).expect_err("the corpus spells keys nobody made");
        assert!(matches!(seal(&to, "minutes.txt", "text/plain", b"the minutes"), Err(Unsealed::Recipient(said)) if said == why), "{path}; victim: one whose evidence is sealed to a key nobody can open, or goes in the clear");
        refused += 1;
    }
    assert_eq!(refused, 87);
}
