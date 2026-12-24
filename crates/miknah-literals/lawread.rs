fn first_quoted(text: &str) -> Option<&str> {
    let open = text.find('"')? + 1;
    let len = text[open..].find('"')?;
    Some(&text[open..open + len])
}

pub fn constant(source: &str, name: &str) -> Option<String> {
    let needle = format!(" constant {name} =");
    let mut at = source.match_indices(&needle).map(|(i, m)| i + m.len());
    let (Some(from), None) = (at.next(), at.next()) else { return None };
    let end = from + source[from..].find(';')?;
    first_quoted(&source[from..end]).map(str::to_string)
}

pub fn hashed_words(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (at, m) in text.match_indices("keccak256(") {
        if let Some(rest) = text.get(at + m.len()..).filter(|r| r.starts_with('"')) {
            if let Some(end) = rest[1..].find('"') {
                let w = rest[1..1 + end].to_string();
                if !out.contains(&w) {
                    out.push(w);
                }
            }
        }
    }
    out
}

pub fn table_rows(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter(|l| l.starts_with('|'))
        .filter_map(|l| {
            let cells: Vec<&str> = l.split('`').collect();
            (cells.len() == 5).then(|| (cells[1].to_string(), cells[3].to_string()))
        })
        .collect()
}

pub fn event(source: &str, name: &str) -> Option<String> {
    let needle = format!("event {name}(");
    let mut at = source.match_indices(&needle).map(|(i, m)| i + m.len());
    let (Some(from), None) = (at.next(), at.next()) else { return None };
    let inside = &source[from..from + source[from..].find(')')?];
    let types: Vec<&str> = inside.split(',').filter_map(|p| p.split_whitespace().next()).collect();
    Some(format!("{name}({})", types.join(",")))
}

pub const EVENTS: [(&str, &str, &str); 5] = [
    ("EVENT_OPENED", "store", "Opened"),
    ("EVENT_CONSENTED", "store", "Consented"),
    ("EVENT_PULLED", "store", "Pulled"),
    ("EVENT_FUND_BOUND", "store", "FundBound"),
    ("EVENT_ENGAGED", "panel", "Engaged"),
];

pub struct Law {
    pub strings: Vec<(&'static str, String)>,
}

pub struct Read<'a> {
    pub codehash: &'a str,
    pub logic: &'a str,
    pub store: &'a str,
    pub term: &'a str,
    pub verifier: &'a str,
    pub panel: &'a str,
}

pub const TYPES: [(&str, &str, &str); 14] = [
    ("TYPE_RUNG", "verifier", "S_RUNG"),
    ("TYPE_CLAIM_TYPE", "verifier", "S_CLAIM"),
    ("TYPE_CANDIDATE", "verifier", "S_CANDIDATE"),
    ("TYPE_OFFER", "verifier", "S_OFFER"),
    ("TYPE_CONTRACT_TERMS", "verifier", "S_CONTRACT"),
    ("TYPE_ITEM", "verifier", "S_ITEM"),
    ("TYPE_AMENDMENT", "verifier", "S_AMENDMENT"),
    ("TYPE_FILE_CLAIM", "term", "TH_FILE"),
    ("TYPE_RESPOND_PAY", "term", "TH_PAY"),
    ("TYPE_CONTEST", "term", "TH_CONTEST"),
    ("TYPE_FOLLOW_UP", "term", "TH_FOLLOW"),
    ("TYPE_SETTLE", "term", "TH_SETTLE"),
    ("TYPE_TERMINATE", "term", "TH_TERMINATE"),
    ("TYPE_RELEASE", "term", "TH_RELEASE"),
];

pub const IDENTITY: [(&str, &str); 15] = [
    ("LOGIC_INITCODE_HASH", "logicInitcodeHash"),
    ("LOGIC", "logic"),
    ("PROXY_CODE_HASH", "proxyCodeHash"),
    ("VERIFIER_INITCODE_HASH", "verifierInitcodeHash"),
    ("VERIFIER", "verifier"),
    ("VERIFIER_CODE_HASH", "verifierCodeHash"),
    ("PANEL_INITCODE_HASH", "panelInitcodeHash"),
    ("PANEL", "panel"),
    ("PANEL_CODE_HASH", "panelCodeHash"),
    ("TERM_INITCODE_HASH", "termInitcodeHash"),
    ("TERM", "term"),
    ("TERM_CODE_HASH", "termCodeHash"),
    ("BENCH_INITCODE_HASH", "benchInitcodeHash"),
    ("BENCH", "bench"),
    ("BENCH_CODE_HASH", "benchCodeHash"),
];

pub const SALTS: [(&str, &str); 5] = [("SALT_LOGIC", ""), ("SALT_VERIFIER", "/verify"), ("SALT_PANEL_BOOK", "/panel"), ("SALT_TERM", "/term"), ("SALT_BENCH", "/bench")];

pub fn read(r: &Read<'_>) -> Result<Law, String> {
    let mut strings: Vec<(&'static str, String)> = Vec::new();
    let of = |which: &str| match which {
        "verifier" => r.verifier,
        "term" => r.term,
        "store" => r.store,
        "panel" => r.panel,
        _ => r.logic,
    };
    for (name, file, constant_name) in TYPES {
        strings.push((name, constant(of(file), constant_name).ok_or_else(|| format!("{file}: no one constant {constant_name}"))?));
    }
    for (name, file, constant_name) in [("TYPE_EIP712_DOMAIN", "store", "TH_DOMAIN"), ("DOMAIN_NAME", "store", "NAME_HASH"), ("DOMAIN_VERSION", "store", "VERSION_HASH"), ("QUOTE_TYPE", "logic", "QUOTE_TYPE")] {
        strings.push((name, constant(of(file), constant_name).ok_or_else(|| format!("{file}: no one constant {constant_name}"))?));
    }
    for (name, file, event_name) in EVENTS {
        strings.push((name, event(of(file), event_name).ok_or_else(|| format!("{file}: no one event {event_name}"))?));
    }
    let rows = table_rows(r.codehash);
    if rows.len() != IDENTITY.len() {
        return Err(format!("CODEHASH.md: {} rows, not {}", rows.len(), IDENTITY.len()));
    }
    for (name, key) in IDENTITY {
        strings.push((name, rows.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()).ok_or_else(|| format!("CODEHASH.md: no row {key}"))?));
    }
    let salts = hashed_words(r.codehash);
    if salts.len() != SALTS.len() {
        return Err(format!("CODEHASH.md: {} salts, not {}", salts.len(), SALTS.len()));
    }
    for (name, tail) in SALTS {
        let hit: Vec<&String> = salts.iter().filter(|s| if tail.is_empty() { s.matches('/').count() == 1 } else { s.ends_with(tail) }).collect();
        match hit.as_slice() {
            [one] => strings.push((name, one.to_string())),
            _ => return Err(format!("CODEHASH.md: {} salts for {name}", hit.len())),
        }
    }
    Ok(Law { strings })
}
