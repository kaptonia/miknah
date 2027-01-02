use std::path::PathBuf;

use miknah_casepost::letter::{self, Line, Type};
use miknah_casepost::outbox;
use miknah_casepost::post;
use miknah_claims::evidence as made;
use miknah_literals::json::Out;
use miknah_standard::gate::Act;
use miknah_standard::order::hex_of;

use super::evidence::{ids_of, picked, same_group, TRANSCRIPT};
use super::facts;
use super::host::{directory, fault, set_in, Home, Voice};
use super::log::{self, Form};
use super::ops::{self, company, no_company, Case, Letter};
use super::rows::{self, label, line_word, Ask, Last, Shown, Thread};
use super::{hidden, settings, ALL, JUDGE};
use crate::answer::{count, maybe, ok, s};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{Sending, Then};
use crate::shared::{flag_on, Flags};

const MOST: usize = 200;

fn at_least(f: &Flags, k: &str) -> R<Option<u64>> {
    f.int(k)
}

pub fn outward(m: Rows) -> Rows {
    let from = m.iter().find(|(k, _)| *k == "from").map(|(_, v)| v.clone());
    let cell = |k: &str| match &from {
        Some(Out::O(x)) => x.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone()),
        _ => None,
    };
    if matches!(cell("me"), Some(Out::B(true)) | None) {
        return m;
    }
    let mut words: Rows = Vec::new();
    let mut out: Rows = Vec::new();
    for (k, v) in m {
        match (k, v) {
            ("text", v) => words.push(("text", v)),
            ("file", Out::O(f)) => {
                let (name, rest): (Rows, Rows) = f.into_iter().partition(|(k, _)| *k == "name");
                words.extend(name);
                out.push(("file", Out::O(rest)));
            }
            (k, v) => out.push((k, v)),
        }
    }
    out.push((crate::theirs::KEY, Out::O(vec![("by", cell("seat").unwrap_or(Out::Null)), ("text", Out::O(words))])));
    out
}

fn states(x: &Case<'_>) -> R<Vec<(String, String)>> {
    use miknah_casepost::book::{Find, Session};
    super::host::reach(x.c)?;
    let _ = x.home()?;
    let m = x.facts.members().map_err(fault)?;
    let mut dir = Session::directory(&directory(), x.c.now);
    let mut out: Vec<(String, String)> = Vec::new();
    for a in m.parties.iter().chain(&m.judges).map(|p| &p.address) {
        if a.eq_ignore_ascii_case(&x.me) || out.iter().any(|(b, _)| b == a) {
            continue;
        }
        let word = match dir.find(a) {
            Find::Open { .. } => "ok",
            Find::Off { .. } => "closed",
            Find::NotSetUp => "none",
            Find::Unreachable => "unreachable",
            Find::Conflict => "conflict",
        };
        out.push((a.clone(), word.to_string()));
    }
    Session::close(dir);
    Ok(out)
}

pub struct View {
    pub lines: Vec<(&'static str, u64)>,
    pub members: Vec<Rows>,
    pub muted: bool,
    pub closed: bool,
    pub rows: Vec<Rows>,
    pub line: &'static str,
    pub over: bool,
    pub no_judge: bool,
    pub draw: bool,
    pub talked: bool,
    pub judge_accepted: bool,
}

pub fn members_say(c: &Ctx, chain: u64, instance: &str) -> R<Vec<(String, String)>> {
    states(&Case::fresh(c, chain, instance)?)
}

pub fn view(c: &Ctx, chain: u64, instance: &str, line: &str) -> R<View> {
    let x = Case::at(c, chain, instance)?;
    let set = set_in(c)?;
    let b = x.book()?;
    let m = x.facts.members().map_err(fault)?;
    let names = crate::labels::entries(c)?;
    let staged = super::evidence::staged(c, &x.me);
    let mine: Vec<Line> = m.lines().into_iter().filter(|l| m.holds(l, &x.me)).collect();
    let on = if line == JUDGE { mine.iter().find(|l| **l != Line::Group).cloned().unwrap_or(Line::Group) } else { Line::Group };
    let pairs = hidden::pairs(&b, Some(&x.facts));
    let sh = Shown { me: &x.me, book: &b, facts: Some(&x.facts), members: Some(&m), names: &names, outbox: &staged, pairs: &pairs };
    let got = sh.list(&Ask { line: &on, after: 0, count: usize::MAX, unread: false, one: None });
    let talked = b.entries.iter().any(|e| letter::read(&e.letter).is_some_and(|l| matches!(l.kind, Type::Note | Type::File | Type::Evidence)));
    Ok(View {
        lines: mine.iter().map(|l| (line_word(l), rows::unread_on(&b, l, &pairs))).collect(),
        members: sh.members(&mine, set.is_some_and(|s| s.on), &[]),
        muted: b.mute,
        closed: b.closed,
        rows: got.rows,
        line: line_word(&on),
        over: x.facts.over,
        no_judge: x.facts.no_judge,
        draw: x.facts.draw,
        talked: talked || !got_none(&staged, &x),
        judge_accepted: m.judge_accepted(),
    })
}

fn got_none(staged: &[outbox::Staged], x: &Case<'_>) -> bool {
    !staged.iter().any(|s| s.chain == x.facts.chain && s.instance.eq_ignore_ascii_case(&x.facts.venue))
}

fn here(x: &Case<'_>) -> Rows {
    vec![("chainId", Out::N(x.facts.chain)), ("instance", s(&x.facts.venue))]
}

fn lines(c: &Ctx) -> R<Out> {
    no_company(c)?;
    let at = ops::pulled(c)?;
    let x = Case::anew(c).or_else(|e| if e.token() == post::E_CHAIN_UNREAD { Case::of(c) } else { Err(e) })?;
    let set = set_in(c)?;
    let b = x.book()?;
    let m = x.facts.members().map_err(fault)?;
    let names = crate::labels::entries(c)?;
    let mine: Vec<Line> = m.lines().into_iter().filter(|l| m.holds(l, &x.me)).collect();
    let on = set.as_ref().is_some_and(|s| s.on);
    let said = if on { states(&x)? } else { Vec::new() };
    let pairs = hidden::pairs(&b, Some(&x.facts));
    let sh = Shown { me: &x.me, book: &b, facts: Some(&x.facts), members: Some(&m), names: &names, outbox: &[], pairs: &pairs };
    let each = mine.iter().map(|l| Out::O(vec![("line", s(line_word(l))), ("readThrough", Out::N(b.read_of(l))), ("unread", Out::N(rows::unread_on(&b, l, &pairs)))]));
    let mut a = here(&x);
    a.extend([
        ("company", Out::B(false)),
        ("judgeAccepted", Out::B(m.judge_accepted())),
        ("lines", Out::A(each.collect())),
        ("live", Out::B(c.is_lent())),
        ("members", Out::A(sh.members(&mine, on, &said).into_iter().map(Out::O).collect())),
        ("muted", Out::B(b.mute)),
        ("on", Out::B(on)),
        ("pulledAt", at.map_or(Out::Null, Out::N)),
        ("receiving", Out::B(!b.closed)),
        ("setUp", Out::B(set.is_some())),
        ("unread", Out::N(mine.iter().map(|l| rows::unread_on(&b, l, &pairs)).sum())),
    ]);
    Ok(ok(a))
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    no_company(c)?;
    let at = ops::pulled(c)?;
    let x = Case::of(c)?;
    let line = x.line(f.one("--line").unwrap_or(ALL))?;
    let b = x.book()?;
    let one = f.one("--message").map(str::to_ascii_lowercase);
    if let Some(i) = one.as_ref().filter(|i| b.entry(i).is_none()) {
        return Err(Fault::down("M1", post::E_NO_MESSAGE, i.clone()));
    }
    let m = x.facts.members().map_err(fault)?;
    let names = crate::labels::entries(c)?;
    let staged = super::evidence::staged(c, &x.me);
    let pairs = hidden::pairs(&b, Some(&x.facts));
    let sh = Shown { me: &x.me, book: &b, facts: Some(&x.facts), members: Some(&m), names: &names, outbox: &staged, pairs: &pairs };
    let many = at_least(f, "--count")?.and_then(|n| usize::try_from(n).ok()).unwrap_or(MOST);
    let got = sh.list(&Ask { line: &line, after: at_least(f, "--after")?.unwrap_or(0), count: many, unread: f.on("--unread"), one: one.as_deref() });
    let mut a = here(&x);
    a.extend([
        ("cursor", Out::N(got.cursor)),
        ("line", s(line_word(&line))),
        ("live", Out::B(c.is_lent())),
        ("messages", Out::A(got.rows.into_iter().map(outward).map(Out::O).collect())),
        ("more", Out::B(got.more)),
        ("pulledAt", at.map_or(Out::Null, Out::N)),
    ]);
    Ok(ok(a))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub thread: Thread,
    pub title: String,
    pub who: String,
    pub past: bool,
}

pub fn talks(c: &Ctx) -> R<Vec<Talk>> {
    let me = c.who()?;
    let h = Home::of(c)?;
    let names = crate::labels::entries(c)?;
    let mut out = Vec::new();
    for b in post::books(&h, &me).map_err(fault)? {
        let Some(case) = b.case.clone() else { continue };
        let f = facts::known(&c.data, &me, case.chain, &case.venue);
        let past = log::is_past(&b, f.as_ref());
        let title = f.as_ref().map(|f| f.title.clone()).unwrap_or_default();
        out.extend(rows::threads(&b, f.as_ref()).into_iter().map(|t| Talk { who: label(&names, &t.last.from), title: title.clone(), past, thread: t }));
    }
    out.sort_by_key(|t| std::cmp::Reverse((t.thread.last.at, t.thread.last.seq)));
    Ok(out)
}

pub fn waiting(c: &Ctx) -> R<usize> {
    Ok(talks(c)?.iter().filter(|t| t.thread.unread > 0 && !t.thread.muted).count())
}

fn last_row(l: &Last, who: &str) -> Out {
    let row = vec![("at", Out::N(l.at)), ("from", Out::O(vec![("address", s(&l.from)), ("label", s(who)), ("me", Out::B(l.me)), ("seat", s(&l.seat))])), ("kind", s(l.kind)), ("name", s(&l.name)), ("say", s(l.say())), ("seq", Out::N(l.seq)), ("text", s(&l.text))];
    let hidden = l.hidden.as_ref().map(|x| ("hidden", hidden::out(x)));
    let row: Rows = row.into_iter().chain(hidden).collect();
    if l.me {
        return Out::O(row);
    }
    let (words, mut rest): (Rows, Rows) = row.into_iter().partition(|(k, _)| matches!(*k, "name" | "say" | "text"));
    rest.push((crate::theirs::KEY, Out::O(vec![("by", s(&l.seat)), ("text", Out::O(words))])));
    Out::O(rest)
}

fn inbox(c: &Ctx) -> R<Out> {
    super::mark::mark();
    no_company(c)?;
    let at = ops::pulled(c)?;
    let all = talks(c)?;
    let row = |t: &Talk| {
        let x = &t.thread;
        Out::O(vec![("active", Out::B(!t.past)), ("chainId", Out::N(x.chain)), ("instance", s(&x.instance)), ("last", last_row(&x.last, &t.who)), ("line", s(x.line)), ("muted", Out::B(x.muted)), ("title", s(&t.title)), ("unread", Out::N(x.unread))])
    };
    Ok(ok(vec![
        ("count", count(all.iter().filter(|t| t.thread.unread > 0 && (!t.thread.muted)).count())),
        ("live", Out::B(c.is_lent())),
        ("pulledAt", at.map_or(Out::Null, Out::N)),
        ("setUp", Out::B(set_in(c)?.is_some())),
        ("threads", Out::A(all.iter().map(row).collect())),
    ]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Station {
    pub url: String,
    pub state: &'static str,
}

pub fn checked(c: &Ctx, relay: bool, url: &str) -> R<Station> {
    super::host::reach(c)?;
    let h = Home::of(c)?;
    let state = if relay {
        match miknah_casepost::relay::Relay::open(url) {
            Ok(r) => {
                miknah_casepost::relay::Relay::close(r);
                "ok"
            }
            Err(_) => "unreachable",
        }
    } else {
        let me = h.me(&c.who()?)?;
        miknah_casepost::blossom::probe(url, &me.comm, c.now).word()
    };
    Ok(Station { url: url.to_string(), state })
}

fn status(c: &Ctx, f: &Flags) -> R<Out> {
    super::mark::mark();
    let set = set_in(c)?;
    let at = ops::pulled(c)?;
    let me = c.who()?;
    let h = Home::of(c)?;
    let shown = set.clone().unwrap_or_else(super::host::defaults);
    let check = f.on("--check");
    let station = |relay: bool, url: &String| -> R<Out> {
        let state = if check { checked(c, relay, url)?.state } else { "unknown" };
        Ok(Out::O(vec![("state", s(state)), ("url", s(url))]))
    };
    let mine = post::mine_of(&h, &me);
    let published = mine.published.iter().map(|(_, t)| *t).max();
    let current = miknah_vault::accounts::who(&c.data, c.seat).is_ok_and(|k| k.eq_ignore_ascii_case(&me));
    Ok(ok(vec![
        ("address", s(&me)),
        ("company", Out::B(company(c)?)),
        ("currentKey", Out::B(current)),
        ("files", Out::A(shown.files.iter().map(|u| station(false, u)).collect::<R<_>>()?)),
        ("inbox", Out::A(shown.inbox.iter().map(|u| station(true, u)).collect::<R<_>>()?)),
        ("key", maybe(h.me(&me).ok().map(|m| miknah_casepost::hexs::lower(&m.key)))),
        ("live", Out::B(c.is_lent())),
        ("on", Out::B(set.as_ref().is_some_and(|s| s.on))),
        ("publishedAt", published.map_or(Out::Null, Out::N)),
        ("pulledAt", at.map_or(Out::Null, Out::N)),
        ("setUp", Out::B(set.is_some())),
    ]))
}

fn read(c: &Ctx, f: &Flags) -> R<Out> {
    no_company(c)?;
    let x = Case::of(c)?;
    let line = x.line(f.one("--line").unwrap_or(ALL))?;
    let b = post::mark_read(&x.home()?, &x.me, &x.case, &line, f.int("--through")?).map_err(fault)?;
    let mut a = here(&x);
    a.extend([("line", s(line_word(&line))), ("through", Out::N(b.read_of(&line))), ("unread", Out::N(rows::unread_on(&b, &line, &hidden::pairs(&b, Some(&x.facts)))))]);
    Ok(ok(a))
}

fn answered(x: &Case<'_>, (o, lost): (post::Out, Option<Fault>)) -> R<Out> {
    let mut a = here(x);
    a.extend(ops::went(&o));
    let b = x.book()?;
    let over = hidden::pairs(&b, Some(&x.facts)).over(&o.id).map(hidden::out);
    a.push(("judgeReads", Out::B(over.is_none())));
    a.extend(over.map(|h| ("hidden", h)));
    match lost {
        Some(e) => Err(e.with(a)),
        None => Ok(ok(a)),
    }
}

fn send(c: &Ctx, f: &Flags, file: bool) -> R<Out> {
    let (v, x) = (Voice::of(c)?, Case::anew(c)?);
    let l = Letter { line: f.one("--line").unwrap_or(ALL), text: if file { f.one("--text").unwrap_or_default() } else { f.need("--text")? }, file: if file { Some(f.need("--file")?) } else { None }, hidden: f.on("--hidden"), queue: f.on("--queue") };
    x.line(l.line)?;
    answered(&x, ops::send(v, &x, &l)?)
}

fn resend(c: &Ctx, f: &Flags) -> R<Out> {
    let h = Voice::of(c)?;
    no_company(c)?;
    let x = Case::anew(c)?;
    let id = f.need("--message")?.to_ascii_lowercase();
    let staged = super::evidence::staged(c, &x.me);
    let one = staged.iter().find(|r| r.id == id || (!r.letter.is_empty() && r.letter == id));
    let Some(r) = one else { return answered(&x, ops::resend(h, &x, &id, f.one("--to"))?) };
    let digest = miknah_standard::order::b32_of("清单", &r.manifest)?;
    super::host::reach(c)?;
    ops::need_on(&h)?;
    ops::card_out(&h, &x.me);
    if !super::host::bound(&h, &x.me) {
        return Err(ops::stations_down());
    }
    super::evidence::carry_only(&h, &x.me, |s| s.id == r.id);
    let o = book::asked(c)?;
    let row = crate::evidence::outbox_rows(c, &o, &digest)?;
    let now = super::evidence::posted(c, &o, &digest)?;
    let mut a = here(&x);
    a.extend([("id", s(&r.id)), ("outbox", row)]);
    if now.is_some_and(|p| p.as_post().at().sent()) {
        return Ok(ok(a));
    }
    Err(Fault::down("M1", post::E_UNSENT, r.id.clone()).with(a))
}

fn downloads() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    home.join("Downloads")
}

fn fetch(c: &Ctx, f: &Flags) -> R<Out> {
    no_company(c)?;
    let x = Case::of(c)?;
    let dir = match f.one("--out") {
        Some(d) => std::path::absolute(d).map_err(|e| Fault::Io(format!("{d}: {e}")))?,
        None => downloads(),
    };
    let got = ops::fetch(&x, &f.need("--message")?.to_ascii_lowercase(), &dir)?;
    let mut a = here(&x);
    a.extend([("bytes", Out::N(got.bytes)), ("file", s(got.file)), ("receipt", s(got.receipt)), ("sha256", s(got.sha256))]);
    Ok(ok(a))
}

fn mute(c: &Ctx, f: &Flags) -> R<Out> {
    no_company(c)?;
    let x = Case::of(c)?;
    let b = post::mute(&x.home()?, &x.me, &x.case, flag_on(f, "--on")?).map_err(fault)?;
    let mut a = here(&x);
    a.push(("muted", Out::B(b.mute)));
    Ok(ok(a))
}

fn receiving(c: &Ctx, f: &Flags) -> R<Out> {
    let (v, x) = (Voice::of(c)?, Case::anew(c)?);
    let got = ops::receiving(v, &x, flag_on(f, "--on")?)?;
    let mut a = here(&x);
    a.extend([("notice", Out::O(ops::went(&got.notice))), ("receiving", Out::B(!got.closed)), ("told", Out::B(got.told))]);
    Ok(ok(a))
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    let only = match (f.one("--contract"), c.asked_chain) {
        (Some(at), Some(chain)) => Some((chain, at.to_ascii_lowercase())),
        (Some(_), None) => return Err(Fault::Arg("给了 --contract 时要写明 --chain".into())),
        (None, _) => None,
    };
    let form = match f.one("--format").unwrap_or("pdf") {
        "pdf" => Form::Pdf,
        "json" => Form::Json,
        _ => return Err(Fault::Arg("--format 取 pdf 或 json".into())),
    };
    let ask = log::Ask { past: f.one("--tab").filter(|_| only.is_none()).map(|t| t == "done"), since: f.int("--since")?.unwrap_or(0), until: f.int("--until")?.unwrap_or(u64::MAX), only };
    let l = log::gather(c, &ask)?;
    let out = f.need("--out")?;
    let dir = std::path::absolute(out).map_err(|e| Fault::Io(format!("{out}: {e}")))?;
    let file = log::write(c, &l, form, &dir, ask.only.as_ref())?;
    Ok(ok(vec![("attachments", Out::N(l.files())), ("conversations", Out::N(l.conversations())), ("file", s(file)), ("messages", Out::N(l.messages()))]))
}

struct Lodged {
    evidence: made::Evidence,
    tx: Option<String>,
}

fn group(c: &Ctx, o: &mut Opening, ids: &[String]) -> R<Option<Lodged>> {
    let (mine, me) = (c.keys()?, c.who()?);
    let mut spare = None;
    for e in crate::evidence::kept_all(c, o)? {
        let Some(html) = e.files.iter().find(|f| f.name == TRANSCRIPT) else { continue };
        let Some(by) = same_group(&html.bytes, ids, &mine) else { continue };
        if let Some(tx) = crate::evidence::committed(c, o, &e.digest)? {
            return Ok(Some(Lodged { evidence: e, tx: Some(tx) }));
        }
        if by.eq_ignore_ascii_case(&me) {
            spare = Some(Lodged { evidence: e, tx: None });
        }
    }
    Ok(spare)
}

fn others_files(x: &Case<'_>, ids: &[String]) -> R<Vec<String>> {
    let book = x.book()?;
    let theirs = ids.iter().filter_map(|i| book.entry(i)).filter(|e| !e.mine).filter_map(|e| miknah_casepost::letter::read(&e.letter));
    Ok(theirs.flat_map(|l| l.blobs.into_iter().map(|b| b.name)).collect())
}

fn copied(c: &Ctx, files: &[made::File], theirs: &[String], out: &str, name: &str) -> R<String> {
    let base = std::path::absolute(out).map_err(|e| Fault::Io(format!("{out}: {e}")))?;
    let dir = (1..=50).map(|n| base.join(if n == 1 { name.to_string() } else { format!("{name} ({n})") })).find(|d| std::fs::symlink_metadata(d).is_err()).ok_or_else(|| Fault::Exists(base.join(name).display().to_string()))?;
    for f in files {
        if theirs.iter().any(|n| *n == f.was || *n == f.name) { ops::received(c, &dir, &f.name, &f.bytes)? } else { ops::landed(&dir, &f.name, &f.bytes)? };
    }
    Ok(dir.display().to_string())
}

fn evidence(c: &Ctx, f: &Flags) -> R<Out> {
    no_company(c)?;
    let ids = ids_of(f.need("--messages")?)?;
    let mut o = book::asked(c)?;
    let x = Case::anew(c)?;
    let claim = crate::evidence::claim_of(f, &o)?;
    let had = group(c, &mut o, &ids)?;
    let (e, tx) = match had {
        Some(l) => (l.evidence, l.tx),
        None => {
            let p = picked(&x, &ids)?;
            let mut files = vec![(TRANSCRIPT.to_string(), p.transcript)];
            files.extend(p.files);
            (crate::evidence::of_bytes(c, &o, claim, files)?, None)
        }
    };
    let listed = e.files.iter().map(|x| Out::O(vec![("bytes", Out::N(x.bytes.len() as u64)), ("name", s(&x.name)), ("sha256", s(miknah_casepost::hexs::prefixed(&miknah_casepost::file::sha256(&x.bytes))))])).collect();
    let mut m = o.triple();
    m.extend([("files", Out::A(listed)), ("manifest", s(hex_of(&e.digest))), ("messages", count(ids.len()))]);
    m.extend(claim.map(|n| ("claim", Out::N(n + 1))));
    if let Some(tx) = tx {
        m.extend([("action", s("commit")), ("already", Out::B(true)), ("sent", Out::B(false)), ("txHash", s(tx))]);
        if c.flags.sends() {
            super::evidence::hand(c, &o, &e.digest, &e.bytes, ids.len() as u64)?;
        }
        m.push(("outbox", crate::evidence::outbox_rows(c, &o, &e.digest)?));
        return Ok(ok(m));
    }
    let run = Sending::on(c, o.contract.chain)?;
    if c.flags.sends() {
        crate::evidence::keep(c, &o, &e, None)?;
    }
    let (rows, _) = run.single(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), "E_EVIDENCE_NONE", Then::Done)?;
    m.extend(rows);
    if c.flags.sends() {
        crate::evidence::handed_on(c, &o, &e, ids.len() as u64, &mut m);
        if let Some(out) = f.one("--out") {
            let short = |x: &str| x.trim_start_matches("0x").get(..8).unwrap_or_default().to_string();
            let dir = copied(c, &e.files, &others_files(&x, &ids)?, out, &format!("miknah-{}-{}", short(&o.contract.instance), short(&hex_of(&e.digest))))?;
            m.push(("folder", s(dir)));
        }
    } else {
        m.push(("quote", Out::B(true)));
    }
    m.push(("outbox", crate::evidence::outbox_rows(c, &o, &e.digest)?));
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    if let Some(got) = settings::run(verb, c, f) {
        super::mark::mark();
        return Some(got);
    }
    Some(match verb {
        "message-lines" => lines(c),
        "message-list" => list(c, f),
        "message-inbox" => inbox(c),
        "message-status" => status(c, f),
        "message-read" => read(c, f),
        "message-send" => send(c, f, false),
        "message-send-file" => send(c, f, true),
        "message-resend" => resend(c, f),
        "message-fetch" => fetch(c, f),
        "message-mute" => mute(c, f),
        "message-export" => export(c, f),
        "message-receiving" => receiving(c, f),
        "message-evidence" => evidence(c, f),
        _ => return None,
    })
}
