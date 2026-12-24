use crate::out::Answer;

pub fn values(a: &crate::args::Args, flag: &'static str) -> Vec<String> {
    let given = a.many(flag);
    if crate::doorverbs::kind(a.verb(), flag).is_some_and(crate::doorverbs::Flag::is_path) {
        given.iter().map(|p| whole(p)).collect()
    } else {
        given
    }
}

pub fn answered(body: String) -> Answer {
    match miknah_literals::json::read(body.as_bytes()) {
        Ok(v) => match v.get(MISUSED) {
            Some(m) => misused_here(m),
            None => crate::verbwire::answer_bytes(body.as_bytes(), miknah_literals::schema::exit_of_read(&v)),
        },
        Err(_) => crate::verbwire::answer_bytes(b"", 4),
    }
}

const MISUSED: &str = "misused";

fn misused_here(m: &miknah_literals::json::In) -> Answer {
    use crate::codes::Reason;
    use crate::out::Subject;
    let text = |k: &str| m.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let reason = match text("reason").as_deref() {
        Some(r) if r == Reason::Args.as_str() => Reason::Args,
        Some(r) if r == Reason::Unreadable.as_str() => Reason::Unreadable,
        Some(r) if r == Reason::Key.as_str() => Reason::Key,
        _ => return crate::verbwire::answer_bytes(b"", 4),
    };
    let subject = match m.get("subject") {
        Some(s) if s.get("program").is_some() => Subject::Program,
        Some(s) if s.get("variable").and_then(|v| v.as_str()) == Some(miknah_os::DATA_VAR) => Subject::Variable(miknah_os::DATA_VAR),
        Some(s) if s.get("flags").is_some() => {
            let names: Option<Vec<&'static str>> = s.get("flags").and_then(|f| f.as_arr()).map(|a| a.iter().map(|n| n.as_str().and_then(crate::verbs::flag_named)).collect()).flatten();
            match names {
                Some(n) if !n.is_empty() => Subject::Flags(n),
                _ => return crate::verbwire::answer_bytes(b"", 4),
            }
        }
        Some(s) => match s.get("bytes") {
            Some(miknah_literals::json::In::Int(n)) if *n >= 0 => Subject::Unplaced { bytes: *n as usize },
            _ => return crate::verbwire::answer_bytes(b"", 4),
        },
        None => return crate::verbwire::answer_bytes(b"", 4),
    };
    let (Some(zh), Some(en)) = (text("zh"), text("en")) else { return crate::verbwire::answer_bytes(b"", 4) };
    crate::out::misuse(reason, subject, crate::out::Said::Words(Box::leak(zh.into_boxed_str()), Box::leak(en.into_boxed_str())))
}

fn whole(p: &str) -> String {
    match std::fs::canonicalize(p) {
        Ok(x) => x.display().to_string(),
        Err(_) => std::path::absolute(p).map(|x| x.display().to_string()).unwrap_or_else(|_| p.to_string()),
    }
}

pub fn partial(a: Answer) -> Answer {
    match a.exit {
        crate::codes::Exit::Denied => Answer { exit: crate::codes::Exit::Partial, ..a },
        _ => a,
    }
}
