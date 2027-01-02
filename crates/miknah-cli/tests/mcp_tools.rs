use miknah::json::Value;
use miknah_cli::mcp;
use miknah_cli::flagsays::{says, ROWS};
use miknah_cli::mcptools::TABLE;
use miknah_cli::out::Said;
use miknah_cli::shared::{shape, Flags};
use miknah_cli::verbs::{Takes, HOME_FLAG as HOME};
use miknah_cli::verbs_own::{needed_told, BOOK};
use miknah_literals::misuse::Subject;

const WHOLE: &str = if cfg!(windows) { r"C:\a\whole\path" } else { "/a/whole/path" };

fn all() -> Vec<Value> {
    match mcp::listed(&TABLE).member("tools") {
        Some(Value::Arr(xs)) => xs.clone(),
        other => panic!("{other:?}"),
    }
}

fn word<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.member(k).and_then(Value::as_str)
}

fn schema(t: &Value) -> &Value {
    t.member("inputSchema").expect("each tool says what it takes")
}

fn params(t: &Value) -> Vec<(String, Value)> {
    match schema(t).member("properties") {
        Some(Value::Obj(ms)) => ms.clone(),
        other => panic!("{other:?}"),
    }
}

fn names(v: Option<&Value>) -> Vec<String> {
    match v {
        Some(Value::Arr(xs)) => xs.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

fn required_anywhere(v: &Value) -> Vec<Vec<String>> {
    let mut out = vec![names(v.member("required"))];
    for k in ["allOf", "anyOf", "oneOf"] {
        if let Some(Value::Arr(xs)) = v.member(k) {
            out.extend(xs.iter().flat_map(required_anywhere));
        }
    }
    out
}

#[test]
fn no_tool_requires_a_name_twice_or_one_it_does_not_take() {
    let tools = all();
    assert!(tools.len() > 250, "{}", tools.len());
    let mut wrong = Vec::new();
    for t in &tools {
        let (name, takes) = (word(t, "name").expect("named"), params(t));
        for group in required_anywhere(schema(t)) {
            let mut once = group.clone();
            once.sort();
            once.dedup();
            if once.len() != group.len() || group.iter().any(|x| !takes.iter().any(|(p, _)| p == x)) {
                wrong.push(format!("{name}: {group:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "victim: one whose AI client holds the list to the rules of JSON Schema and refuses {} of its tools: {:?}", wrong.len(), &wrong[..wrong.len().min(3)]);
}

#[test]
fn what_a_verb_cannot_do_without_is_told_with_it() {
    for t in &all() {
        let tool = word(t, "name").expect("named");
        let (takes, told) = (params(t), required_anywhere(schema(t)).concat());
        for need in needed_told(tool, false).iter().filter(|n| !n.flags().contains(&"data")) {
            for f in need.flags().into_iter().filter(|f| *f != "now" && takes.iter().any(|(p, _)| p == f)) {
                assert!(told.iter().any(|x| x == f), "victim: an AI that learns by one refusal a call what {tool} needs: {f}");
            }
        }
    }
}

const JUDGED_BY_THE_ACTION: [&str; 22] = [
    "amanah", "chain-kind", "decimals", "floor-tx", "fund", "identity", "manifest", "member", "payout", "preset", "role", "serving", "to", "to-again", "tx", "via", "was", "zone",
    "since", "until", "now", "max-fee",
];

fn wrong(kind: Takes) -> Option<&'static str> {
    match kind {
        Takes::Whole | Takes::Moment { .. } => Some("x7"),
        Takes::OnOff | Takes::Words(_) => Some("no-such-word"),
        Takes::Address | Takes::Hash => Some("0x12"),
        Takes::Text | Takes::Path => None,
    }
}

fn right(kind: Takes) -> Vec<String> {
    match kind {
        Takes::Whole | Takes::Moment { .. } => vec!["7".into()],
        Takes::OnOff => vec!["on".into(), "off".into()],
        Takes::Words(ws) => ws.iter().map(|w| w.to_string()).collect(),
        Takes::Address => vec![format!("0x{}", "1".repeat(40))],
        Takes::Hash => vec![format!("0x{}", "1".repeat(64))],
        Takes::Text | Takes::Path => vec!["words".into()],
    }
}

#[test]
fn every_parameter_says_what_it_is_and_the_kind_it_says_is_the_kind_its_reader_takes() {
    let (mut judged, mut unjudged, mut described, mut misled) = (0, std::collections::BTreeSet::new(), 0, Vec::new());
    let relative = |tool: &str, param: &str, homed: bool| {
        let mut given = vec![(param.to_string(), Value::Str("a/relative/path".into()))];
        if homed && param != HOME {
            given.push((HOME.to_string(), Value::Str(WHOLE.into())));
        }
        matches!(mcp::argv_of(&TABLE, tool, &given, false), Some(Err(e)) if e.contains(Said::McpAbsolute.text()))
    };
    for t in &all() {
        let tool = word(t, "name").expect("named");
        let homed = params(t).iter().any(|(p, _)| p == HOME);
        for (param, shown) in params(t) {
            let (kind, zh, en) = says(tool, &param).unwrap_or_else(|| panic!("victim: an AI that has to guess what {tool} means by {param}"));
            assert!(!zh.is_empty() && !en.is_empty() && word(&shown, "description").is_some_and(|x| x.contains(zh) || x.contains(en)), "{tool} {param}");
            misled.extend((relative(tool, &param, homed) != (kind == Takes::Path)).then(|| format!("{tool} {param}: a path is said exactly where a relative one is refused")));
            described += 1;
            let flag = format!("--{param}");
            let paired = match param.as_str() {
                "max-fee" => Flags::none().with("--priority-fee", "7"),
                "priority-fee" => Flags::none().with("--max-fee", "7"),
                _ => Flags::none(),
            };
            let refused = |v: &str| shape(tool, &paired.with(&flag, v)).err().filter(|m| matches!(m.subject(), Subject::Flags(fs) if fs.len() == 1 && fs[0].trim_start_matches('-') == param) || matches!(m.subject(), Subject::Placed { .. } | Subject::Unplaced { .. }));
            for good in right(kind) {
                misled.extend(refused(&good).map(|m| format!("{kind:?} of {tool} {param}, refused {good}: {m:?}")));
            }
            let Some(bad) = wrong(kind) else { continue };
            if refused(bad).is_some() {
                judged += 1;
            } else {
                unjudged.insert(param.clone());
            }
        }
    }
    assert!(misled.is_empty(), "victim: an AI told a kind and refused it: {} {:#?}", misled.len(), &misled[..misled.len().min(20)]);
    assert!(described > 4_000 && judged > 1_500, "{described} {judged}");
    let left: Vec<&String> = unjudged.iter().filter(|p| !JUDGED_BY_THE_ACTION.contains(&p.as_str())).collect();
    assert!(left.is_empty(), "victim: an AI told a kind the reader does not hold to: {left:?}");
}

#[test]
fn every_flag_has_its_row_and_no_row_speaks_of_a_flag_its_verb_does_not_take() {
    for r in BOOK.iter() {
        for f in r.shared.iter().chain(r.own) {
            assert!(says(r.name, f).is_some(), "{} {f}", r.name);
        }
    }
    for (verbs, flag, _, _, _) in ROWS {
        let takes = |verb: &str| BOOK.iter().any(|r| (verb.is_empty() || r.verb == verb) && r.shared.iter().chain(r.own).any(|f| *f == flag));
        assert!(verbs.split(' ').all(takes), "{verbs} {flag}");
        let twice = ROWS.iter().filter(|(v, f, _, _, _)| *f == flag && v.split(' ').any(|x| verbs.split(' ').any(|y| x == y))).count();
        assert_eq!(twice, 1, "{verbs} {flag}: one row speaks for a verb");
    }
}

#[test]
fn no_moment_is_required_and_any_that_is_given_is_taken() {
    for t in &all() {
        let tool = word(t, "name").expect("named");
        assert!(required_anywhere(schema(t)).iter().all(|g| !g.iter().any(|x| x == "now")), "{tool}");
        let takes = params(t);
        if !takes.iter().any(|(p, _)| p == "now") {
            continue;
        }
        assert_eq!(says(tool, "now").map(|(k, _, _)| k), Some(Takes::Moment { by_clock: true }), "{tool}");
        let mut given = vec![("now".to_string(), Value::Int(7))];
        given.extend(takes.iter().filter(|(p, _)| p == HOME).map(|_| (HOME.to_string(), Value::Str(WHOLE.into()))));
        let argv = mcp::argv_of(&TABLE, tool, &given, false).expect("a tool").unwrap_or_else(|e| panic!("{tool}: {e}"));
        assert!(argv.windows(2).any(|w| w[0] == "--now" && w[1] == "7"), "{tool}: what is given is what is used: {argv:?}");
    }
}
