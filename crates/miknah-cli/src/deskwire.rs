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

fn misuse_body(m: &miknah_literals::misuse::Misuse, argv: &[String]) -> String {
    use crate::out::Subject;
    use miknah_literals::json::Out;
    let (reason, subject) = crate::verbwire::misuse_parts(m, argv);
    let subject = match subject {
        Subject::Program => Out::O(vec![("program", Out::B(true))]),
        Subject::Variable(name) => Out::O(vec![("variable", Out::S(name.to_string()))]),
        Subject::Flags(names) => Out::O(vec![("flags", Out::A(names.into_iter().map(|n| Out::S(n.to_string())).collect()))]),
        Subject::Placed { bytes, .. } | Subject::Endpoint { bytes, .. } | Subject::Unplaced { bytes } => Out::O(vec![("bytes", Out::N(bytes as u64))]),
    };
    let said = m.said();
    let v = Out::O(vec![(MISUSED, Out::O(vec![("reason", Out::S(reason.as_str().to_string())), ("subject", subject), ("zh", Out::S(said.zh.to_string())), ("en", Out::S(said.en.to_string()))]))]);
    String::from_utf8_lossy(&miknah_literals::json::write(&v)).into_owned()
}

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

pub fn door_exit(code: &str) -> miknah_literals::schema::Exit {
    match crate::codes_own::desk_reason(code) {
        Some((reason, _)) => miknah_literals::schema::class(reason.as_str()),
        None => miknah_literals::schema::Exit::Unanswered,
    }
}

pub fn refusal(code: String, tail: String, zh: String, en: String) -> crate::door::Reply {
    use miknah_literals::schema::Exit;
    match door_exit(&code) {
        Exit::Partial => crate::door::Reply::Partial { code, tail, zh, en },
        exit => crate::door::Reply::Refused { code, tail, network: exit == Exit::Unanswered, zh, en },
    }
}

pub struct Lent {
    pub session: miknah_vault::session::Session,
}

fn as_typed(req: &crate::door::Request) -> Vec<String> {
    let mut argv = vec![req.verb.clone(), "--data".to_string(), req.home.clone()];
    argv.extend(req.args.iter().flat_map(|(k, v)| [format!("--{k}"), v.clone()]));
    if req.one("now").is_none() {
        argv.extend(["--now".to_string(), miknah_vault::store::now_secs().to_string()]);
    }
    argv
}

pub fn read_request(req: &crate::door::Request) -> Result<(&'static str, &'static str, crate::shared::Flags), String> {
    let argv = as_typed(req);
    let Some((seat, verb)) = crate::verbwire::split(&req.verb) else {
        return Err(misuse_body(&miknah_literals::misuse::Misuse::new(miknah_literals::misuse::Reason::Args, miknah_literals::misuse::Subject::Program, miknah_literals::misuse::UNREADABLE), &argv));
    };
    crate::shared::Flags::read(argv.get(1..).unwrap_or_default()).and_then(|f| crate::verbwire::judge(seat, verb, &f).map(|()| (seat, verb, f))).map_err(|m| misuse_body(&m, &argv))
}

pub fn run_for_desktop(req: &crate::door::Request, l: Lent) -> Option<String> {
    crate::verbwire::split(&req.verb)?;
    let (seat, verb, f) = match read_request(req) {
        Ok(x) => x,
        Err(body) => return Some(body),
    };
    if f.one("--roots").is_some() {
        return Some(written(&crate::answer::refuse(&crate::fault::Fault::Arg("经桌面时不收 --roots:桌面这一趟已在用自己信的根证书;请不带 --desktop 直接运行".into()))));
    }
    let c = match crate::home::Ctx::of(&f, crate::seam::seat_of(seat)) {
        Ok(c) => c.lent(l.session),
        Err(m) => return Some(misuse_body(&m, &as_typed(req))),
    };
    Some(written(&crate::verbwire::answered(verb, &c, &f)))
}

pub fn looked<X>(req: &crate::door::Request, l: Lent, look: impl FnOnce(&crate::home::Ctx, &crate::shared::Flags) -> crate::fault::R<X>) -> crate::fault::R<X> {
    let unread = || crate::fault::Fault::Arg(req.verb.clone());
    let (seat, _, f) = read_request(req).map_err(|_| unread())?;
    let c = crate::home::Ctx::of(&f, crate::seam::seat_of(seat)).map_err(|_| unread())?.lent(l.session);
    look(&c, &f)
}

pub fn written(v: &miknah_literals::json::Out) -> String {
    String::from_utf8_lossy(&miknah_literals::json::write(v)).into_owned()
}
