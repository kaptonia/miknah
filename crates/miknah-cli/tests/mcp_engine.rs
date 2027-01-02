use miknah::json::Value;
use miknah_cli::mcp::{self, Table};
use miknah_cli::verbs;

fn told(tool: &str) -> &'static str {
    if tool == "serving-direct-resend" { "one" } else { "other" }
}

const KEPT: [&str; 3] = ["serving-direct-resend", "serving-template-delete", "documents-export"];

fn table() -> Table {
    let not_writes: Vec<&'static str> = verbs::HOME.iter().map(|(v, _)| *v).chain(verbs::VERBS.iter().copied()).filter(|v| !KEPT.contains(v) && !["serving-terms-hash", "serving-zikaron-status"].contains(v)).collect();
    Table {
        name: "engine-test",
        withheld: Box::leak(not_writes.into_boxed_slice()),
        reads: &[("serving-terms-hash", &["passcode"]), ("serving-zikaron-status", &["passcode"]), ("documents-export", &["passcode"])],
        writes_too: &["documents-export"],
        home_optional: &[],
        as_home: &[("serving-zikaron-status", "machine")],
        paths: &[("", "desktop")],
        joined: &[],
        sends: &["serving-direct-resend"],
        alone_home: ("data", ""),
        alone_more: &[],
        door_reads: &[],
        told,
        says,
        guide: || "",
    }
}

fn says(tool: &str, param: &str) -> Option<(verbs::Takes, &'static str, &'static str)> {
    use verbs::Takes;
    match param {
        "now" if tool == "serving-direct-resend" => Some((Takes::Moment { by_clock: true }, "此刻", "the present")),
        "now" => Some((Takes::Moment { by_clock: false }, "哪一刻", "which moment")),
        "wait" => Some((Takes::Moment { by_clock: true }, "", "")),
        "gas-limit" => Some((Takes::Whole, "多少", "how much")),
        "raise" => Some((Takes::OnOff, "抬", "raise")),
        "address" => Some((Takes::Address, "谁", "who")),
        "endpoint" | "tx" => Some((Takes::Hash, "哪条", "which")),
        _ => None,
    }
}

fn tool<'a>(list: &'a Value, name: &str) -> &'a Value {
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    all.iter().find(|t| t.member("name").and_then(Value::as_str) == Some(name)).unwrap_or_else(|| panic!("{name} listed"))
}

fn params(t: &Value) -> Vec<String> {
    match t.member("inputSchema").and_then(|s| s.member("properties")) {
        Some(Value::Obj(ms)) => ms.iter().map(|(k, _)| k.clone()).collect(),
        _ => panic!("properties"),
    }
}

fn required(t: &Value) -> bool {
    t.member("inputSchema").and_then(|s| s.member("required")).is_some()
}

fn required_names(t: &Value) -> Vec<String> {
    match t.member("inputSchema").and_then(|s| s.member("required")) {
        Some(Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

fn hint(t: &Value, k: &str) -> Option<bool> {
    match t.member("annotations").and_then(|a| a.member(k)) {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

#[test]
fn the_tools_are_read_off_the_verb_table_and_the_table_handed_in() {
    let t = table();
    let list = mcp::listed(&t);
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    let names: Vec<&str> = all.iter().filter_map(|t| t.member("name").and_then(Value::as_str)).collect();
    assert_eq!(names, ["serving-direct-resend", "serving-template-delete", "serving-terms-hash", "serving-zikaron-status", "documents-export"]);

    let handle = tool(&list, "serving-direct-resend");
    assert_eq!(params(handle), ["desktop", "now", "writer", "address", "chain", "endpoint", "table", "log-index", "roots", "proxy", "send", "wait", "gas-limit", "max-fee", "priority-fee", "tx", "raise"]);
    assert_eq!(required_names(handle), ["desktop", "tx"], "what this machine's clock fills in is not asked of the caller");
    assert_eq!((hint(handle, "readOnlyHint"), hint(handle, "destructiveHint"), hint(handle, "openWorldHint")), (Some(false), Some(true), Some(true)));
    assert_eq!(handle.member("description").and_then(Value::as_str), Some("one"));

    let label = tool(&list, "serving-template-delete");
    assert_eq!(hint(label, "destructiveHint"), None, "only the table's senders send");
    let endpoint = label.member("inputSchema").and_then(|s| s.member("properties")).and_then(|p| p.member("endpoint"));
    assert_eq!(endpoint.and_then(|e| e.member("type")).and_then(Value::as_str), Some("array"), "a repeated flag is a list");

    let hash = tool(&list, "serving-terms-hash");
    assert_eq!(params(hash), ["data", "now", "writer", "address", "chain", "endpoint", "table", "log-index", "roots", "proxy", "file"], "a withheld flag is no parameter");
    assert_eq!(hint(hash, "readOnlyHint"), Some(true));
    assert_eq!(required_names(hash), ["data", "now", "file"]);

    let status = tool(&list, "serving-zikaron-status");
    assert!(params(status).contains(&"desktop".to_string()) && !params(status).contains(&"machine".to_string()), "the flag given as the home is named home");
    assert!(!params(status).contains(&"passcode".to_string()));

    let export = tool(&list, "documents-export");
    assert_eq!(hint(export, "readOnlyHint"), Some(false), "a read tool that writes");
    assert!(required(export), "its home is required unless the table lets it be left out");
    assert!(!params(export).iter().any(|p| p == "passcode"));
}

#[test]
fn a_refused_token_is_named_where_it_stands() {
    assert_eq!(mcp::fault_at(br#"{"params":{"arguments":{"n":-1}}}"#), "params.arguments.n");
    assert_eq!(mcp::fault_at(br#"{"a":[1,2,3.5]}"#), "a.2");
    assert_eq!(mcp::fault_at(br#"{"a":9007199254740992}"#), "a");
    assert_eq!(mcp::fault_at(br#"{"a":9007199254740991,"b":1,"b":2}"#), "b");
    assert_eq!(mcp::fault_at(br#"{"a":01}"#), "a");
    let deep = format!("{}{}", "[".repeat(129), "]".repeat(129));
    assert_eq!(mcp::fault_at(deep.as_bytes()), (0..128).map(|_| "0").collect::<Vec<_>>().join("."));
    assert_eq!(mcp::fault_at(br#"{"a":"-1.5e3","b":[0,7]}"#), ".");
}

#[test]
fn a_row_of_the_desktops_verbs_can_be_offered_as_a_read_through_the_desktop() {
    let reads = Table { name: "engine-door-reads", door_reads: &["serving-template-delete"], ..table() };
    let list = mcp::listed(&reads);
    let label = tool(&list, "serving-template-delete");
    assert_eq!(hint(label, "readOnlyHint"), Some(true), "offered as a read");
    assert_eq!(required_names(label).first().map(String::as_str), Some("desktop"), "its home still required");
    let home = std::env::temp_dir().join("h");
    let given = vec![("desktop".to_string(), Value::Str(home.display().to_string()))];
    let through = mcp::argv_of(&reads, "serving-template-delete", &given, false).expect("a tool").expect("an argv");
    assert_eq!(&through[..3], ["serving-template-delete", "--desktop", &home.display().to_string()], "through the desktop, as a write goes");
    let alone = mcp::argv_of(&reads, "serving-template-delete", &given, true).expect("a tool").expect("an argv");
    assert_eq!(&alone[..3], ["serving-template-delete", "--data", &home.display().to_string()], "with the credential, as a write goes");
    assert_eq!(hint(tool(&mcp::listed(&table()), "serving-template-delete"), "readOnlyHint"), Some(false), "none named: it writes");
}


#[test]
fn a_parameters_type_and_words_come_from_the_flags_kind() {
    let (t, list) = (table(), mcp::listed(&table()));
    let schema = |name: &str, param: &str| tool(&list, name).member("inputSchema").and_then(|s| s.member("properties")).and_then(|p| p.member(param)).cloned().unwrap_or_else(|| panic!("{name} {param}"));
    let word = |v: &Value, k: &str| v.member(k).and_then(Value::as_str).map(str::to_string);
    let resend = "serving-direct-resend";
    assert_eq!(word(&schema(resend, "gas-limit"), "type").as_deref(), Some("integer"), "victim: an AI that sends words where a whole number is read");
    assert_eq!(schema(resend, "raise").member("enum"), Some(&Value::Arr(vec![Value::Str("on".into()), Value::Str("off".into())])), "victim: an AI that guesses yes");
    for (param, digits) in [("address", "40"), ("tx", "64")] {
        let said = word(&schema(resend, param), "description").expect("described");
        assert!(said.contains(digits) && ["who", "which", "谁", "哪条"].iter().any(|x| said.contains(x)), "{param}: {said}");
    }
    assert_eq!(schema(resend, "endpoint").member("items").and_then(|i| word(i, "type")).as_deref(), Some("string"), "a repeated flag's kind is its items'");
    assert_eq!(schema(resend, "writer"), Value::Obj(vec![("type".to_string(), Value::Str("string".into()))]), "a flag the table says nothing of stays a text");
    let home = std::env::temp_dir().join("h").display().to_string();
    let argv = |k: &str, v: Value| mcp::argv_of(&t, resend, &[("desktop".to_string(), Value::Str(home.clone())), (k.to_string(), v)], false).expect("a tool");
    let of = |argv: &[String], flag: &str| argv.iter().position(|x| x == flag).map(|i| argv[i + 1].clone());
    let by_number = argv("gas-limit", Value::Int(7)).expect("a whole number is taken as one");
    assert_eq!((of(&by_number, "--gas-limit").as_deref(), of(&argv("gas-limit", Value::Str("7".into())).expect("and as its digits, as an earlier list said"), "--gas-limit").as_deref()), (Some("7"), Some("7")));
    assert!(argv("writer", Value::Int(7)).is_err(), "a number where words are read is still refused");
}

#[test]
fn what_an_entry_itself_must_have_is_required_beside_the_home() {
    let list = mcp::listed(&miknah_cli::mcptools::TABLE);
    let names = required_names(tool(&list, "serving-settings-token-add"));
    assert_eq!(names, ["desktop", "token", "label"], "victim: an AI told of one missing flag a call");
}

#[test]
fn a_group_one_of_which_is_filled_in_asks_for_nothing_and_none_is_listed_twice() {
    let groups = |t: &Value| {
        let schema = t.member("inputSchema").cloned().expect("a schema");
        let mut all: Vec<Value> = ["oneOf", "anyOf"].iter().filter_map(|k| schema.member(k).map(|v| Value::Obj(vec![(k.to_string(), v.clone())]))).collect();
        if let Some(Value::Arr(more)) = schema.member("allOf") {
            all.extend(more.iter().cloned());
        }
        all
    };
    let real: &'static Table = &miknah_cli::mcptools::TABLE;
    let list = mcp::listed(real);
    let Some(Value::Arr(all)) = list.member("tools") else { panic!("tools") };
    for t in all {
        let said = groups(t);
        assert!(said.iter().enumerate().all(|(i, g)| !said[..i].contains(g)), "victim: an AI shown one choice twice: {:?} {said:?}", t.member("name"));
    }
    let any = |t: &Value| groups(t).iter().filter_map(|g| g.member("anyOf")).filter_map(|v| if let Value::Arr(a) = v { a.first().cloned() } else { None }).next();
    let (name, first) = all.iter().find_map(|t| Some((t.member("name")?.as_str()?.to_string(), any(t)?))).expect("a tool with a choice");
    let param = first.member("required").and_then(|v| if let Value::Arr(a) = v { a.first()?.as_str().map(str::to_string) } else { None }).expect("its first flag");
    static ONE: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();
    ONE.set((name.clone(), param)).expect("set once");
    fn clocked(tool: &str, param: &str) -> Option<(verbs::Takes, &'static str, &'static str)> {
        ONE.get().is_some_and(|(t, p)| (t.as_str(), p.as_str()) == (tool, param)).then_some((verbs::Takes::Moment { by_clock: true }, "", ""))
    }
    let filled: &'static Table = Box::leak(Box::new(Table { says: clocked, ..*real }));
    let now = mcp::listed(filled);
    assert!(groups(tool(&now, &name)).len() < groups(tool(&list, &name)).len(), "victim: an AI told to give what is filled in for it: {name}");
}

#[test]
fn a_moment_left_out_is_the_machines_clock_where_the_host_says_so_and_one_given_is_taken_as_given() {
    let clock = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("after 1970").as_secs();
    let (t, at) = (table(), std::env::temp_dir().join("g").display().to_string());
    let argv = |tool: &str, now: Option<Value>| {
        let mut given = vec![(if tool == "serving-direct-resend" { "desktop" } else { "data" }.to_string(), Value::Str(at.clone()))];
        given.extend(now.map(|v| ("now".to_string(), v)));
        mcp::argv_of(&t, tool, &given, false).expect("a tool")
    };
    let moment = |argv: &[String]| argv.iter().position(|x| x == "--now").map(|i| argv[i + 1].parse::<u64>().expect("a whole number"));
    let (sends, reads) = ("serving-direct-resend", "serving-terms-hash");
    let before = clock();
    let filled = moment(&argv(sends, None).expect("goes")).expect("victim: one whose AI has no clock and made a moment up");
    assert!((before..=clock()).contains(&filled), "{filled}");
    for given in [5, before - 1000, before + 1000] {
        assert_eq!(moment(&argv(sends, Some(Value::Int(given))).expect("goes")), Some(given), "taken as given");
        assert_eq!(moment(&argv(sends, Some(Value::Str(given.to_string()))).expect("goes")), Some(given));
    }
    assert_eq!(moment(&argv(reads, None).expect("goes")), None, "left to the verb where the host leaves it");
    assert_eq!(moment(&argv(reads, Some(Value::Int(5))).expect("goes")), Some(5));
}
