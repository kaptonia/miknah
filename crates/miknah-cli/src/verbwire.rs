use crate::args::Args;
use crate::codes::{Exit, Reason};
use crate::fault::R;
use crate::home::Ctx;
use crate::out::{self, Answer, Subject};
use crate::shared::Flags;
use crate::verbs_own::Kind;
use miknah_literals::json::Out;
use miknah_literals::misuse::Misuse;

pub use crate::verbs_own::split;

type Group = fn(&str, &Ctx, &Flags) -> Option<R<Out>>;

const GROUPS: [Group; 25] = [
    crate::export::run,
    crate::company::run,
    crate::labels::run,
    crate::deskport::run,
    crate::rotate::verb,
    crate::vaultverbs::run,
    crate::consents::run,
    crate::funds::run,
    crate::walletport::run,
    crate::settings::run,
    crate::chains::run,
    crate::direct::run,
    crate::cands::run,
    crate::templates::run,
    crate::drafts::run,
    crate::offers::run,
    crate::renew::run,
    crate::contracts::run,
    crate::amends::run,
    crate::claims::run,
    crate::settles::run,
    crate::bench::run,
    crate::evidence::run,
    crate::post::run,
    crate::notes::run,
];

pub fn run(a: &Args) -> Answer {
    let (seat, verb) = split(a.verb()).unwrap_or_else(|| out::misuse(Reason::Args, Subject::Placed { at: 1, bytes: a.verb().len() }, out::Said::NotAVerb));
    let argv: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    miknah_literals::misuse::keep_arguments(&argv);
    let feature = match seat {
        crate::seam::SEAT_PAYING => miknah_literals::trace::Feature::V2,
        _ => miknah_literals::trace::Feature::V1,
    };
    miknah_literals::trace::entry(crate::verbs_own::PROGRAM, feature, a.verb());
    let f = Flags::read(argv.get(1..).unwrap_or_default()).unwrap_or_else(|m| misused(m, &argv));
    unsaid_secrets(verb, &f);
    judge(seat, verb, &f).unwrap_or_else(|m| misused(m, &argv));
    miknah_chain::transport::follow_the_terminal();
    let c = Ctx::of(&f, crate::seam::seat_of(seat)).unwrap_or_else(|m| misused(m, &argv));
    answer_of(&answered(verb, &c, &f))
}

pub fn answered(verb: &str, c: &Ctx, f: &Flags) -> Out {
    let row = crate::verbs_own::BOOK.iter().find(|r| r.verb == verb);
    let sends = row.is_some_and(|r| matches!(r.kind, Kind::Sign | Kind::Send));
    let first = match row.map(|r| r.kind) {
        Some(Kind::Write | Kind::Sign | Kind::Send | Kind::Post) if !OPENS_ITSELF.contains(&verb) => c.writer_here(),
        _ => Ok(()),
    };
    let got = first.and_then(|()| GROUPS.iter().find_map(|g| g(verb, c, f)).unwrap_or_else(|| Err(crate::fault::Fault::State(format!("{verb} 没有接上")))));
    let got = got.map_err(|e| e.in_coins(c));
    let got = if sends { got } else { got.map_err(crate::fault::Fault::of_a_read) };
    let got = if crate::stop::stopped() { got.map_err(|_| crate::stop::cancelled()) } else { got };
    let Out::O(mut rows) = got.unwrap_or_else(|e| crate::answer::refuse(&c.desktop_holds(e))) else { return crate::answer::refuse(&crate::fault::Fault::State(verb.to_string())) };
    let refused = rows.iter().any(|(k, v)| *k == "ok" && matches!(v, Out::B(false)));
    if refused && !c.sent.borrow().is_empty() && !rows.iter().any(|(k, _)| *k == "txs") {
        rows.push(("txs", c.txs()));
    }
    let more: Vec<String> = c.notes.take().into_iter().chain(opening_trouble()).collect();
    Out::O(if more.is_empty() { rows } else { crate::answer::with_trouble(rows, more) })
}

fn opening_trouble() -> Vec<String> {
    let held = miknah_vault::local::take_opened().map(|o| o.troubles).unwrap_or_default();
    held.iter().map(crate::said::of_vault).collect()
}

const OPENS_ITSELF: [&str; 6] = ["consent-list", "vault-init", "vault-recover", "vault-rebuild", "backup-restore", "vault-restore"];

const SECRET_SAID_FROM: usize = 8;

const ADDRESS_TWICE: [&str; 2] = ["fund-set", "payout-set"];

fn unsaid_secrets(verb: &str, f: &Flags) {
    let in_text = |q: String| q.replace('\\', "\\\\").replace('"', "\\\"");
    for name in miknah_literals::schema::SECRET_FLAGS.into_iter().filter(|n| *n != "again" || !ADDRESS_TWICE.contains(&verb)) {
        for v in f.many(&format!("--{name}")) {
            let said = format!("({} bytes)", v.len());
            if !v.is_empty() {
                miknah_literals::echo::hide(&in_text(format!("{v:?}")), &in_text(format!("{said:?}")));
            }
            if v.trim().len() >= SECRET_SAID_FROM {
                miknah_literals::echo::hide(&v, &said);
            }
        }
    }
}

const INPUT_FILES: [&str; 7] = ["--body-file", "--file", "--manifest-file", "--note-md", "--rest-key-file", "--roots", "--table"];

fn readable_file(path: &str) -> bool {
    std::fs::File::open(path).and_then(|x| x.metadata()).is_ok_and(|m| m.is_file())
}

pub fn judge(seat: &str, verb: &str, f: &Flags) -> Result<(), Misuse> {
    crate::shared::shape(&format!("{seat}-{verb}"), f)?;
    for (k, v) in f.pairs() {
        let folder_too = k == "--file" && matches!(verb, "commit" | "seal" | "claim-file" | "claim-contest" | "claim-follow") && std::path::Path::new(v).is_dir();
        if INPUT_FILES.contains(&k.as_str()) && !v.is_empty() && !folder_too && !readable_file(v) {
            return Err(Misuse::unreadable(v, miknah_literals::misuse::UNREADABLE));
        }
    }
    if let Some(p) = f.one("--proxy") {
        if miknah_chain::transport::choice_of(p).is_err() {
            use miknah_literals::misuse::{Reason, Subject, PROXY};
            return Err(Misuse::new(Reason::Args, Subject::flag("--proxy"), PROXY));
        }
    }
    Ok(())
}

pub fn answer_of(v: &Out) -> Answer {
    let a = answer_bytes(&miknah_literals::json::write(v), miknah_literals::schema::exit_of(v));
    let at = |k: &str| a.value.member(k).and_then(miknah::json::Value::as_str);
    let detail = at(crate::codes::Key::Detail.as_str()).unwrap_or_default();
    let name = ["downToken", crate::codes::Key::Reason.as_str()].iter().find_map(|k| at(k)).and_then(|n| crate::said::line(crate::said::told_as(n, detail)));
    match name {
        Some(line) if a.told.is_none() => a.telling(line.to_string()),
        _ => a,
    }
}

pub fn answer_bytes(bytes: &[u8], code: u8) -> Answer {
    let exit = match code {
        0 => Exit::Affirmed,
        3 => Exit::Partial,
        4 => Exit::Unanswered,
        _ => Exit::Denied,
    };
    match miknah::json::parse(bytes) {
        Ok(value) if exit == Exit::Unanswered => unanswered_as_is(family_form(value)),
        Ok(value) => out::verbatim(exit, family_form(value)),
        Err(_) => out::unanswered(Reason::Desktop, vec![(crate::codes::Key::Detail, out::s(crate::codes::Door::Broken.as_str()))]),
    }
}

fn family_form(v: miknah::json::Value) -> miknah::json::Value {
    use miknah::json::Value;
    let Value::Obj(mut ms) = v else { return v };
    let refused = ms.iter().any(|(k, x)| k == "ok" && matches!(x, Value::Bool(false)));
    if refused && !ms.iter().any(|(k, _)| k == "reason") {
        if let Some(m) = ms.iter_mut().find(|(k, _)| k == "token") {
            m.0 = crate::codes::Key::Reason.as_str().to_string();
        }
    }
    Value::Obj(ms)
}

pub(crate) fn misused(m: Misuse, argv: &[String]) -> ! {
    let (reason, subject) = misuse_parts(&m, argv);
    let said = m.said();
    out::misuse(reason, subject, out::Said::Words(said.zh, said.en))
}

pub(crate) fn misuse_parts(m: &Misuse, argv: &[String]) -> (Reason, Subject) {
    use miknah_literals::misuse::{Reason as R, Subject as S};
    let reason = match m.reason() {
        R::Args => Reason::Args,
        R::Unreadable => Reason::Unreadable,
        R::Key => Reason::Key,
    };
    let subject = match m.subject() {
        S::Program => Subject::Program,
        S::Flags(names) => Subject::Flags(names.iter().map(|n| n.trim_start_matches("--")).collect()),
        S::Placed { at, bytes } => match argv.get(at.wrapping_sub(1)).and_then(|x| x.strip_prefix("--")).and_then(crate::verbs::flag_named) {
            Some(name) => Subject::flag(name),
            None => Subject::Placed { at: *at, bytes: *bytes },
        },
        S::Unplaced { bytes } => Subject::Unplaced { bytes: *bytes },
    };
    (reason, subject)
}

pub fn scrub(bytes: Vec<u8>) -> Vec<u8> {
    miknah_literals::echo::scrub(&bytes)
}



#[cfg(test)]
mod tests {
    #[test]
    fn a_read_refused_by_the_limit_on_questions_leaves_with_four_and_says_the_limit_on_stderr() {
        let over = miknah_chain::fault::Fault::OverAsks(String::new()).name();
        let line = crate::out::over_asks_line();
        let (what, next) = (miknah_glue::book::OVER_ASKS_WORDS, miknah_glue::book::OVER_ASKS_NEXT_WORDS);
        assert!(line.contains(crate::out::say(what.0, what.1)) && line.contains(crate::out::say(next.0, next.1)), "{line}");
        let a = super::answer_bytes(format!(r#"{{"ok":false,"token":"{over}","detail":"eth_getLogs OVER_ASKS 256"}}"#).as_bytes(), 4);
        assert_eq!((a.exit.code(), a.told.as_deref()), (4, Some(line.as_str())));
        let other = super::answer_bytes(br#"{"ok":false,"token":"E_CHAIN_TRANSPORT","detail":"connect refused"}"#, 4);
        assert_eq!(other.exit.code(), 4);
        assert_ne!(other.told.as_deref(), Some(line.as_str()), "another refusal does not say the limit");
    }

    #[test]
    fn a_read_the_log_index_did_not_serve_leaves_with_four_and_says_what_to_do_on_stderr() {
        let name = miknah_chain::fault::Fault::LogIndex(String::new()).name();
        let line = super::log_index_line();
        let (what, next) = (miknah_glue::book::LOG_INDEX_WORDS, miknah_glue::book::LOG_INDEX_NEXT_WORDS);
        assert!(line.contains(crate::out::say(what.0, what.1)) && line.contains(crate::out::say(next.0, next.1)), "{line}");
        let a = super::answer_bytes(format!(r#"{{"ok":false,"token":"{name}","detail":"http://127.0.0.1:1 LOG_INDEX eth_getLogs HTTP_503"}}"#).as_bytes(), 4);
        assert_eq!((a.exit.code(), a.told.as_deref()), (4, Some(line.as_str())), "victim: one told nothing on stderr, or told to change nodes, while the log index node failed");
        assert_ne!(a.told.as_deref(), Some(crate::out::over_asks_line().as_str()));
    }
}

fn over_asks_in(value: &miknah::json::Value) -> bool {
    named_in(value, miknah_chain::fault::Fault::OverAsks(String::new()).name())
}

fn log_index_in(value: &miknah::json::Value) -> bool {
    named_in(value, miknah_chain::fault::Fault::LogIndex(String::new()).name())
}

fn named_in(value: &miknah::json::Value, name: &str) -> bool {
    ["downToken", crate::codes::Key::Reason.as_str(), crate::codes::Key::Token.as_str()].iter().any(|k| value.member(k).and_then(miknah::json::Value::as_str) == Some(name))
}

pub fn log_index_line() -> String {
    let (what, next) = (miknah_glue::book::LOG_INDEX_WORDS, miknah_glue::book::LOG_INDEX_NEXT_WORDS);
    format!("{} {}", crate::out::say(what.0, what.1), crate::out::say(next.0, next.1))
}

pub(crate) fn unanswered_as_is(value: miknah::json::Value) -> crate::out::Answer {
    let asked = value.member(crate::codes::Key::Detail.as_str()).and_then(miknah::json::Value::as_str).and_then(miknah_chain::rpc::proxy_credentials_of);
    let over = over_asks_in(&value);
    let unindexed = log_index_in(&value);
    let a = crate::out::verbatim(crate::codes::Exit::Unanswered, value);
    match asked {
        Some(true) => a.telling(crate::out::Said::ProxyCredentialsRefused.text().to_string()),
        Some(false) => a.telling(crate::out::Said::ProxyCredentialsMissing.text().to_string()),
        None if over => a.telling(crate::out::over_asks_line()),
        None if unindexed => a.telling(log_index_line()),
        None => match miknah_chain::rpc::script_trouble_last() {
            Some(x) => a.telling(crate::out::script_line(x)),
            None => a,
        },
    }
}
