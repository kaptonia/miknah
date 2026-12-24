use std::path::{Path, PathBuf};

use galeed_roster::answer;
use galeed_roster::harness::publication_of;
use miknah_galeed::canon::{canonical, read_open};
use miknah_galeed::Value;
use miknah_roster::adapter::{self, Logs};

fn corpus(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance/roster-corpus").join(rel)
}

fn file(rel: &str) -> Value {
    read_open(&std::fs::read(corpus(rel)).expect(rel)).expect(rel)
}

fn logs(rel: &str) -> Logs {
    adapter::logs_of(&file(rel)).expect(rel)
}

fn addresses(q: &Value, key: &str) -> Vec<String> {
    q.get(key).and_then(Value::as_arr).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn answered(cmd: &str, args: &[&str]) -> Option<Value> {
    let chain = || adapter::int_spelling(args[1]).expect("a chain");
    Some(match (cmd, args) {
        ("decode", [p]) => answer::decode(&adapter::decode(&publication_of(&file(p)).expect(p))),
        ("resolve-identity", [l, _, who]) => answer::identity(&adapter::resolve_identity(&logs(l), who)),
        ("resolve-guild", [l, _, g]) => answer::guild(&adapter::guild_of(&logs(l), chain(), g)),
        ("guild-card", [l, g]) => adapter::card_answer(&adapter::guild_card_of(&logs(l), g)),
        ("judge", [l, j]) => adapter::judge_answer(&adapter::judge_of(&logs(l), j)),
        ("resolve-judge", [l, _, j]) => answer::resolved_judge(&adapter::resolve_judge(&logs(l), j)),
        ("covenant", [l, _, g]) => answer::covenant(&adapter::covenant_of(&logs(l), chain(), g)),
        ("quote", [q, _, contract, code_hash, token @ ..]) => answer::quote(&adapter::quote_of(&file(q), chain(), contract, code_hash, token.first().copied())),
        ("candidates", [l, _, q]) => {
            let q = file(q);
            answer::candidates(&adapter::candidates(&logs(l), chain(), &addresses(&q, "pointers"), &addresses(&q, "allow"), &addresses(&q, "deny")))
        }
        _ => return None,
    })
}

#[test]
fn judges_guilds_covenants_cards_and_quotes_are_read_as_the_roster_law_reads_them() {
    let manifest = file("manifest.json");
    let mut asked = std::collections::BTreeMap::new();
    for c in manifest.get("cases").and_then(Value::as_arr).expect("cases") {
        let (Some(cmd), Some(want)) = (c.get("cmd").and_then(Value::as_str), c.get("predicted").filter(|p| p.as_obj().is_some())) else { continue };
        let args: Vec<&str> = c.get("args").and_then(Value::as_arr).expect("args").iter().filter_map(Value::as_str).collect();
        let Some(said) = answered(cmd, &args) else { continue };
        assert_eq!(canonical(&said), canonical(want), "{cmd} {args:?}; victim: one who picks a judge by a document another program reads otherwise");
        *asked.entry(cmd.to_string()).or_insert(0) += 1;
    }
    let count = asked.values().sum::<i32>();
    assert_eq!((asked.len(), count), (9, 453), "{asked:?}");
}
