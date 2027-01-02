use std::path::{Path, PathBuf};
use std::process::Command;

use miknah_galeed::canon::canonical;
use miknah_galeed::hash::{hex_encode, keccak256, sha256};
use miknah_galeed::Value;
use miknah_literals::constants::{STANDARD_TABLE, WRITE_DEFAULT};

const TOKEN: &str = "0x00000000000000000000000000000000000000c1";
const COVENANT: &str = "A judge of this guild answers inside the window, and says why.\n";

fn a(n: u64) -> String {
    format!("0x{:040x}", 0xb000_0000 + n)
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn o(rows: Vec<(&str, Value)>) -> Value {
    Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn published(by: &str, block: u64, document: Value) -> Value {
    let bytes = canonical(&document).expect("a document");
    o(vec![("emitter", s(by)), ("blockNumber", Value::Int(block)), ("logIndex", Value::Int(0)), ("document", Value::Str(hex_encode(&bytes))), ("word", Value::Str(hex_encode(&keccak256(&bytes))))])
}

struct Case {
    logs: Value,
    book: Value,
}

fn setting() -> Case {
    let chain = Value::Int(WRITE_DEFAULT.chain_id);
    let (guild, serving_before, serving, paying) = (a(1), a(2), a(3), a(4));
    let (judge, judge_before) = (a(10), a(11));
    let spelled = |token: &str| miknah_literals::seam::quote_key(WRITE_DEFAULT.chain_id, STANDARD_TABLE.proxy_code_hash, token);
    let roster = o(vec![("kind", s("galeed.roster/1")), ("guild", s(&guild)), ("chainId", chain.clone()), ("issued", Value::Int(1)), ("judges", Value::Arr(vec![s(&judge_before), s(&serving_before), s(&a(12))]))]);
    let quotes = Value::Obj(vec![(spelled(TOKEN), s("0x01")), (spelled(&a(90)), s("one"))]);
    let covenant = o(vec![("kind", s("galeed.guildamanah/1")), ("guild", s(&guild)), ("chainId", chain), ("issued", Value::Int(1)), ("version", Value::Int(1)), ("text_md", s(COVENANT)), ("quotes", quotes)]);
    let own = o(vec![
        ("kind", s("galeed.judge/1")),
        ("judge", s(&judge)),
        ("issued", Value::Int(2)),
        ("amanah", o(vec![("entry_id", Value::Str(hex_encode(&[0x33; 32])))])),
        ("ledger", o(vec![("root", s(&judge_before)), ("basis", o(vec![("chains", Value::Arr(vec![o(vec![("chainId", Value::Int(1)), ("fromBlock", Value::Int(0)), ("toBlock", Value::Int(9)), ("registries", Value::Arr(vec![])), ("senders", Value::Arr(vec![]))])]))]))])),
        ("note_md", s("判官的自述")),
    ]);
    let place = |by: &str, block: u64, index: u64| vec![("emitter", s(by)), ("blockNumber", Value::Int(block)), ("logIndex", Value::Int(index))];
    let declared = |from: &str, to: &str, block: u64| o([place(from, block, 1), vec![("to", s(to))]].concat());
    let acceded = |holder: &str, to: &str, block: u64| o([place(to, block, 2), vec![("holder", s(holder)), ("root", s(holder))]].concat());
    let logs = o(vec![
        ("publications", Value::Arr(vec![published(&guild, 1, roster), published(&guild, 2, covenant), published(&judge, 9, own)])),
        ("statuses", Value::Arr(vec![])),
        ("declarations", Value::Arr(vec![declared(&serving_before, &serving, 3), declared(&judge_before, &judge, 4)])),
        ("accessions", Value::Arr(vec![acceded(&serving_before, &serving, 5), acceded(&judge_before, &judge, 6)])),
    ]);
    let word = hex_encode(&sha256(COVENANT.as_bytes()));
    let record = |index: u64, expires: u64, members: &[&str], panel: Option<&str>| {
        let all: Vec<Value> = members.iter().map(|m| s(m)).collect();
        let mut rows = vec![
            ("root", s(&guild)),
            ("termsHash", s(STANDARD_TABLE.proxy_code_hash)),
            ("index", Value::Int(index)),
            ("amanahHashes", Value::Arr(vec![s(&word); all.len()])),
            ("members", Value::Arr(all)),
            ("rosterHash", Value::Str(hex_encode(&[0x44; 32]))),
            ("expires", Value::Int(expires)),
        ];
        rows.extend(panel.map(|p| ("panelHash", s(p))));
        o(rows)
    };
    let zero = format!("0x{}", "0".repeat(40));
    let wrong = hex_encode(&[0x55; 32]);
    let book = o(vec![(
        "records",
        Value::Arr(vec![record(0, 9_000, &[&a(12)], Some(&wrong)), record(1, 5_000, &[&judge, &serving_before, &zero, &judge, &paying, &a(12)], None), record(2, 1_000, &[&a(12)], None)]),
    )]);
    Case { logs, book }
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn mkj(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_mkj")).args(args).output().expect("mkj starts");
    (out.status.code(), String::from_utf8(out.stdout).expect("text"))
}

fn paths() -> [String; 3] {
    ["logs.json", "book.json", "covenant.md"].map(|n| fixture(n).display().to_string())
}

fn pool(pointer: &str, covenant: &str, token: &str, parties: &str, now: &str) -> (Option<i32>, String) {
    let [logs, book, _] = paths();
    mkj(&["pool", &logs, &book, pointer, covenant, token, parties, now])
}

#[test]
fn the_kept_setting_is_the_one_written_here() {
    let c = setting();
    for (name, v) in [("logs.json", canonical(&c.logs)), ("book.json", canonical(&c.book)), ("covenant.md", Ok(COVENANT.as_bytes().to_vec()))] {
        let want = v.expect("canonical");
        if std::env::var_os("LAY_FIXTURES").is_some() {
            std::fs::write(fixture(name), &want).expect("laid");
        }
        assert!(std::fs::read(fixture(name)).is_ok_and(|b| b == want), "{name} is not what this test writes: start it once with LAY_FIXTURES=1");
    }
}

#[test]
fn a_pool_is_answered_with_its_places_and_each_way_it_fails_by_name() {
    let pointer = format!("galeed:guild:{}:{}", WRITE_DEFAULT.chain_id, a(1));
    let sides = format!("{},{}", a(3), a(4));
    let [_, _, covenant] = paths();
    let (code, said) = pool(&pointer, &covenant, TOKEN, &sides, "2000");
    let places = format!("\"eligible\":[\"0x{}21\"]", "0".repeat(62));
    assert_eq!(code, Some(0));
    assert!(said.contains(&places) && said.contains("\"members\":2") && said.contains("\"seq\":1"), "places 0 and 5: the serving side's former key, zero, a repeat and the paying key stay out: {said}");
    let refused = |r: (Option<i32>, String), token: &str| assert_eq!(r, (Some(0), format!("{{\"ok\":false,\"token\":\"{token}\"}}")));
    refused(pool(&format!("galeed:guild:1:{}", a(1)), &covenant, TOKEN, &sides, "2000"), "E_POOL_POINTER");
    refused(pool(&pointer, &paths()[0], TOKEN, &sides, "2000"), "E_POOL_TERMS_DIGEST");
    refused(pool(&pointer, &covenant, &a(90), &sides, "2000"), "E_POOL_QUOTE_FORM");
    refused(pool(&pointer, &covenant, &a(91), &sides, "2000"), "E_POOL_NO_QUOTE");
    refused(pool(&pointer, &covenant, TOKEN, &sides, "6000"), "E_POOL_PANEL_HASH");
    refused(pool(&pointer, &covenant, TOKEN, &sides, "9001"), "E_POOL_PANEL_EXPIRED");
}

#[test]
fn the_other_commands_read_the_same_setting() {
    let [logs, _, _] = paths();
    let (_, said) = mkj(&["guild", &logs, &a(1)]);
    assert!(said.contains(&format!("\"judges\":[\"{}\",\"{}\",\"{}\"]", a(10), a(3), a(12))), "each judge under the key in office: {said}");
    let pointer = format!("galeed:guild:{}:{}", WRITE_DEFAULT.chain_id, a(1));
    let (_, said) = mkj(&["candidate-set", &logs, &pointer, "", &a(3)]);
    assert!(said.contains(&format!("\"candidates\":[\"{}\",\"{}\"]", a(10), a(12))), "the serving side is no candidate under any key of its record: {said}");
    let (_, said) = mkj(&["judge", &logs, &a(10)]);
    assert!(said.contains("\"note_md\":\"判官的自述\"") && said.ends_with(&format!("\"verdict\":\"JUDGE\",\"word\":\"{}\"}}", hex_encode(&keccak256(&document(&setting().logs))))), "{said}");
    let eligible = format!("0x{}21", "0".repeat(62));
    let word = |b: u8| hex_encode(&[b; 32]);
    let first = mkj(&["draw", &word(7), &word(8), "0", &eligible, ""]).1;
    let drawn = |place: u32| format!("0x{}{:02x}", "0".repeat(62), 1 << place);
    let place = if first.contains("\"place\":0") { 0 } else { 5 };
    assert_eq!(first, format!("{{\"ok\":true,\"place\":{place}}}"));
    assert_eq!(mkj(&["draw", &word(7), &word(8), "1", &eligible, &drawn(place)]).1, format!("{{\"ok\":true,\"place\":{}}}", 5 - place));
    assert_eq!(mkj(&["draw", &word(7), &word(8), "2", &eligible, &eligible]).1, "{\"ok\":true,\"place\":null}");
    assert_eq!(mkj(&["draw", &word(7), &word(8), "2", &eligible]), (Some(2), String::new()));
}

#[test]
fn a_candidate_taken_by_call_is_shown_only_where_its_consent_is_registered() {
    let word = |b: u8| hex_encode(&[b; 32]);
    let by_call = |n: u64, d: u8| o(vec![("candidate", Value::Int(n)), ("digest", s(&word(d)))]);
    let asked = o(vec![
        ("byCall", Value::Arr(vec![by_call(1, 1), by_call(2, 2), by_call(3, 3)])),
        ("candidates", Value::Int(4)),
        ("registry", Value::Obj(vec![(word(1), s("held")), (word(2), s("not-held"))])),
    ]);
    let at = std::env::temp_dir().join(format!("miknah-mkj-test-gate-{}.json", std::process::id()));
    std::fs::write(&at, canonical(&asked).expect("canonical")).expect("a file");
    let (code, said) = mkj(&["gate", &at.display().to_string()]);
    let _ = std::fs::remove_file(&at);
    assert_eq!(code, Some(0));
    for part in ["\"choosable\":[0,1]", "\"candidate\":0,\"note\":\"\",\"state\":\"signed\"", "\"candidate\":2,\"note\":\"服务方尚未登记\",\"state\":\"hidden\"", "\"candidate\":3,\"note\":\"登记信息未能经多个节点核实\""] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

fn document(logs: &Value) -> Vec<u8> {
    let last = logs.get("publications").and_then(Value::as_arr).and_then(|p| p.last()).and_then(|p| p.get("document")).and_then(Value::as_str).expect("the judge's document");
    miknah_galeed::hexform::decode_form(last)
}
