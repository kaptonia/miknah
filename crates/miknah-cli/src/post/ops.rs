use std::path::Path;

use miknah_casepost::host::{Host, Known};
use miknah_casepost::letter::Line;
use miknah_casepost::outbox;
use miknah_casepost::post::{self, Book, CaseRef, Delivery, Entry, Out as Went, Sent};
use miknah_casepost::refuse;
use miknah_literals::json::Out;

use super::facts::{self, Facts};
use super::host::{bound, case_ref, directory, fault, Home, Threads, Voice};
use crate::answer::s;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;

pub const E_COMPANY: &str = "E_MSG_COMPANY";

pub struct Case<'a> {
    pub c: &'a Ctx,
    pub me: String,
    pub facts: Facts,
    pub case: CaseRef,
}

fn asked(c: &Ctx) -> R<(u64, String)> {
    let chain = c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
    Ok((chain, c.flags.need("--contract")?.to_ascii_lowercase()))
}

fn mine(c: &Ctx, f: Facts) -> R<Case<'_>> {
    if !f.owner_is(facts::party(c.seat), &c.keys()?) {
        return Err(Fault::down("M1", facts::E_NO_CASE, "这份合同的这一席不是本席的钥"));
    }
    Ok(Case { c, me: c.who()?, case: case_ref(&f, c.seat)?, facts: f })
}

impl<'a> Case<'a> {
    pub fn of(c: &'a Ctx) -> R<Case<'a>> {
        let (chain, at) = asked(c)?;
        Case::at(c, chain, &at)
    }

    pub fn at(c: &'a Ctx, chain: u64, instance: &str) -> R<Case<'a>> {
        super::mark::mark();
        match facts::known(&c.data, &c.who()?, chain, instance) {
            Some(f) => mine(c, f),
            None => Case::fresh(c, chain, instance),
        }
    }

    pub fn anew(c: &'a Ctx) -> R<Case<'a>> {
        let (chain, at) = asked(c)?;
        Case::fresh(c, chain, &at)
    }

    pub fn fresh(c: &'a Ctx, chain: u64, instance: &str) -> R<Case<'a>> {
        let f = facts::read(c, chain, instance).map_err(fault)?;
        if f.over && f.parties.iter().all(String::is_empty) {
            return Err(Fault::down("M1", facts::E_NO_CASE, instance));
        }
        mine(c, f)
    }

    pub fn home(&self) -> R<Home<'a>> {
        Home::of(self.c)
    }

    pub fn book(&self) -> R<Book> {
        post::book_of(&self.home()?, &self.me, &self.case).map_err(fault)
    }

    pub fn line(&self, word: &str) -> R<Line> {
        let m = self.facts.members().map_err(fault)?;
        post::line_of(word, &m, &self.me).map_err(|(n, d)| if n == post::E_ARGS { Fault::Arg("--line 取 all 或 judge".into()) } else { fault((n, d)) })
    }
}

pub fn company(c: &Ctx) -> R<bool> {
    Ok(miknah_vault::store::read_identity(&c.data, &c.who()?).is_ok_and(|i| i.company_on()))
}

pub fn no_company(c: &Ctx) -> R<()> {
    if company(c)? { Err(Fault::down("M1", E_COMPANY, "")) } else { Ok(()) }
}

pub fn need_on(h: &Home<'_>) -> R<miknah_casepost::host::Set> {
    post::need_on(h).map_err(fault)
}

pub fn card_out(h: &Voice<'_>, owner: &str) {
    if let Ok(set) = post::need_on(&**h).and_then(|s| Ok(s)) {
        let _ = post::publish(&**h, owner, &set, false);
    }
}

pub fn wanting(d: &Delivery) -> bool {
    !d.done()
}

fn undelivered(h: &Home<'_>, x: &Case<'_>, id: &str) -> R<Went> {
    let _g = post::guard();
    let mut b = post::book_of(h, &x.me, &x.case).map_err(fault)?;
    let rows: Vec<Delivery> = b.deliveries(id).into_iter().map(|d| if d.state == post::SENDING { Delivery { state: post::FAILED.into(), why: Some(outbox::WHY_RELAY_DOWN.into()), ..d } } else { d }).collect();
    b.set_deliveries(id, rows);
    b.queued.retain(|q| q != id);
    b.save(h).map_err(fault)?;
    Ok(Went { id: id.to_string(), seq: b.entry(id).map_or(0, |e| e.seq), to: b.told(id) })
}

fn goes(h: &Voice<'_>, x: &Case<'_>, id: &str) -> R<Went> {
    if !bound(h, &x.me) {
        return undelivered(h, x, id);
    }
    let _moving = miknah_casepost::moving::under(id.to_string());
    Ok(match post::deliver(&**h, &x.me, &x.case, id, &Threads).map_err(fault)? {
        Sent::Done(o) | Sent::Pending(o) => o,
    })
}

pub fn unsent(o: &Went, aimed: &dyn Fn(&Delivery) -> bool) -> Option<Fault> {
    let rows: Vec<&Delivery> = o.to.iter().filter(|d| aimed(d)).collect();
    if !rows.is_empty() && rows.iter().all(|d| d.state == post::NOT_CURRENT) {
        return Some(Fault::down("M1", post::E_NOT_CURRENT, o.id.clone()));
    }
    let lost = rows.iter().any(|d| d.state == post::FAILED) && !rows.iter().any(|d| d.done());
    lost.then(|| Fault::down("M1", post::E_UNSENT, o.id.clone()))
}

pub fn resends(state: &str, why: &str) -> bool {
    match state {
        post::NONE => true,
        post::FAILED => why != post::NOT_MEMBER,
        _ => false,
    }
}

pub fn to_rows(to: &[Delivery]) -> Out {
    let mut to: Vec<&Delivery> = to.iter().collect();
    to.sort_by_key(|d| ["serving", "paying", super::JUDGE].iter().position(|s| *s == d.seat));
    Out::A(
        to.into_iter()
            .map(|d| {
                let why = d.why.as_deref().unwrap_or_default();
                Out::O(vec![("address", s(&d.address)), ("resend", Out::B(resends(&d.state, why))), ("seat", s(&d.seat)), ("state", s(&d.state)), ("why", if why.is_empty() { Out::Null } else { s(why) })])
            })
            .collect(),
    )
}

pub fn went(o: &Went) -> Rows {
    vec![("id", s(&o.id)), ("seq", Out::N(o.seq)), ("to", to_rows(&o.to))]
}

pub struct Letter<'a> {
    pub line: &'a str,
    pub text: &'a str,
    pub file: Option<&'a str>,
    pub hidden: bool,
    pub queue: bool,
}

fn file_in(path: &str) -> R<(String, Vec<u8>)> {
    let unread = |e: std::io::Error| Fault::Io(format!("{path}: {e}"));
    let len = std::fs::metadata(path).map_err(unread)?.len();
    if len > miknah_casepost::FILE_MAX {
        return Err(Fault::down("M1", refuse::TOO_LARGE, format!("{len}")));
    }
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok((name, std::fs::read(path).map_err(unread)?))
}

pub fn send(v: Voice<'_>, x: &Case<'_>, l: &Letter<'_>) -> R<(Went, Option<Fault>)> {
    send_by(v, x, l, &|_| ())
}

fn changed_here(x: &Case<'_>) -> R<()> {
    crate::rotate::done_on(x.c, x.case.case.chain)
}

pub fn send_by(v: Voice<'_>, x: &Case<'_>, l: &Letter<'_>, entered: &dyn Fn(&Went)) -> R<(Went, Option<Fault>)> {
    no_company(x.c)?;
    changed_here(x)?;
    super::host::reach(x.c)?;
    let h = v.anew();
    need_on(&h)?;
    let file = l.file.map(file_in).transpose()?;
    let k = h.current(&x.me, x.case.case.chain, facts::stamp());
    match k {
        Known::Is(f) if !f.value.eq_ignore_ascii_case(&x.me) => return Err(Fault::down("M1", post::E_NOT_CURRENT, x.me.clone())),
        Known::Is(_) => {}
        Known::No(e) => return Err(fault(e)),
        Known::NotYet => return Err(Fault::down("M1", post::E_CHAIN_UNREAD, "")),
    }
    card_out(&h, &x.me);
    let hide = (l.hidden).then(|| super::hidden::hide(super::hidden::of_kind(l.file.is_some())));
    let o = post::enter(&*h, &x.me, &x.case, Entry::note(l.line, l.text, file).hidden(hide)).map_err(fault)?;
    if let Some(p) = l.file {
        let _g = post::guard();
        if let Ok(mut b) = post::book_of(&*h, &x.me, &x.case) {
            b.set_file(&o.id, "sent", Some(p.to_string()));
            let _ = b.save(&*h);
        }
    }
    entered(&o);
    if l.queue {
        facts::ring();
        return Ok((o, None));
    }
    let o = goes(&h, x, &o.id)?;
    let lost = unsent(&o, &|_| true);
    Ok((o, lost))
}

pub fn resend(v: Voice<'_>, x: &Case<'_>, id: &str, only: Option<&str>) -> R<(Went, Option<Fault>)> {
    no_company(x.c)?;
    changed_here(x)?;
    super::host::reach(x.c)?;
    let h = v.anew();
    need_on(&h)?;
    card_out(&h, &x.me);
    let picked = |d: &Delivery| only.is_none_or(|t| d.address.eq_ignore_ascii_case(t) || d.stands_for.eq_ignore_ascii_case(t));
    let was: Vec<Delivery> = post::book_of(&*h, &x.me, &x.case).map_err(fault)?.told(id).into_iter().filter(|d| wanting(d) && picked(d)).collect();
    if !bound(&h, &x.me) {
        return undelivered(&h, x, id).map(|o| {
            let lost = unsent(&o, &picked);
            (o, lost)
        });
    }
    let o = post::resend(&*h, &x.me, &x.case, id, only, &Threads).map_err(fault)?.out();
    let aimed = |d: &Delivery| if was.is_empty() { picked(d) } else { was.iter().any(|w| w.same_seat(d) || (!w.seat.is_empty() && w.seat != super::JUDGE && w.seat == d.seat)) };
    let lost = unsent(&o, &aimed);
    Ok((o, lost))
}

pub struct Switched {
    pub closed: bool,
    pub notice: Went,
    pub told: bool,
}

pub fn receiving(v: Voice<'_>, x: &Case<'_>, on: bool) -> R<Switched> {
    no_company(x.c)?;
    changed_here(x)?;
    super::host::reach(x.c)?;
    let h = v.anew();
    need_on(&h)?;
    card_out(&h, &x.me);
    let got = post::receiving(&*h, &x.me, &x.case, on).map_err(fault)?;
    let notice = got.told.out();
    let told = unsent(&notice, &|_| true).is_none();
    Ok(Switched { closed: got.book.closed, notice, told })
}

pub fn marked(c: &Ctx, at: &Path) {
    if miknah_os::mark_received(at, c.now).is_err() {
        c.note(crate::said::line("E_FILE_UNMARKED").unwrap_or_default().to_string());
    }
}

pub fn landed(dir: &Path, name: &str, bytes: &[u8]) -> R<String> {
    landed_with(dir, name, bytes, &|_| ())
}

pub fn received(c: &Ctx, dir: &Path, name: &str, bytes: &[u8]) -> R<String> {
    landed_with(dir, name, bytes, &|at| marked(c, at))
}

fn landed_with(dir: &Path, name: &str, bytes: &[u8], staged: &dyn Fn(&Path)) -> R<String> {
    let io = |e: std::io::Error| Fault::named("E_APP_WRITE", format!("{}: {e}", dir.display()));
    std::fs::create_dir_all(dir).map_err(io)?;
    let tag = miknah_casepost::hexs::lower(&miknah_casepost::file::sha256(bytes)[..8]);
    let stage = dir.join(format!(".{tag}.part"));
    std::fs::write(&stage, bytes).map_err(io)?;
    staged(&stage);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1..=50 {
        let at = if n == 1 { dir.join(name) } else { dir.join(format!("{stem} ({n}){ext}")) };
        match miknah_os::land_new(&stage, &at) {
            Ok(l) => {
                if l == miknah_os::Landed::Linked {
                    let _ = std::fs::remove_file(&stage);
                }
                return Ok(at.display().to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => {
                let _ = std::fs::remove_file(&stage);
                return Err(io(e));
            }
        }
    }
    let _ = std::fs::remove_file(&stage);
    Err(Fault::Exists(dir.join(name).display().to_string()))
}

pub struct Fetched {
    pub file: String,
    pub bytes: u64,
    pub sha256: String,
    pub receipt: String,
}

pub fn fetch(x: &Case<'_>, id: &str, dir: &Path) -> R<Fetched> {
    super::host::reach(x.c)?;
    let (h, v) = (x.home()?, Voice::while_reading(x.c)?);
    need_on(&h)?;
    if let Some(v) = &v {
        card_out(v, &x.me);
    }
    let _moving = miknah_casepost::moving::under(id.to_string());
    let (e, f) = post::fetch_file(&h, &x.me, &x.case, id).map_err(fault)?;
    let file = received(x.c, dir, &f.blob.name, &f.plain)?;
    let receipt = match &v {
        Some(v) => post::fetched(&**v, &x.me, &x.case, &e, &f, &file).map_err(fault)?,
        None => {
            let _g = post::guard();
            let mut b = post::book_of(&h, &x.me, &x.case).map_err(fault)?;
            b.set_file(id, "fetched", Some(file.clone()));
            b.save(&h).map_err(fault)?;
            if e.mine { "none".to_string() } else { format!("failed: {}", crate::home::E_CLI_QUEUE_ONLY) }
        }
    };
    Ok(Fetched { file, bytes: f.plain.len() as u64, sha256: miknah_casepost::hexs::prefixed(&miknah_casepost::file::sha256(&f.plain)), receipt })
}

pub fn pulled(c: &Ctx) -> R<Option<u64>> {
    let h = Home::of(c)?;
    let me = c.who()?;
    let last = || Some(post::mine_of(&h, &me)).and_then(|m| m.marks.iter().map(|(_, t)| *t).max());
    let Some(set) = h.set().filter(|s| s.on) else { return Ok(last()) };
    if c.is_lent() || c.write().is_err() || company(c)? {
        return Ok(last());
    }
    super::host::reach(c)?;
    let v = Voice::while_reading(c)?;
    if let Some(v) = &v {
        let _ = post::publish(&**v, &me, &set, false);
    }
    let ring = post::Ring::of(&h, &me).map_err(fault)?;
    let got = post::pull_one(&h, &me, c.seat.word(), &ring, &set).map_err(fault)?;
    if let Some(v) = &v {
        round(v, &me);
    }
    Ok(if got.reached > 0 { Some(c.now) } else { last() })
}

pub fn round(h: &Voice<'_>, owner: &str) -> usize {
    if !bound(h, owner) {
        return 0;
    }
    post::resume(&**h, owner, &Threads) + super::evidence::carry(h, owner)
}

pub fn stations_down() -> Fault {
    Fault::down("M1", refuse::RELAY_DOWN, directory().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_answered_first_the_rows_of_one_letter_stand_in_the_order_of_the_contract() {
        let one = |seat: &str| Delivery { address: String::new(), stands_for: String::new(), seat: seat.into(), state: post::DELIVERED.into(), why: None };
        let seats = |v: &[&str]| match to_rows(&v.iter().map(|s| one(s)).collect::<Vec<_>>()) {
            Out::A(rows) => rows.iter().map(|r| match r {
                Out::O(m) => m.iter().find(|(k, _)| *k == "seat").and_then(|(_, v)| if let Out::S(x) = v { Some(x.clone()) } else { None }).unwrap_or_default(),
                _ => String::new(),
            }).collect::<Vec<_>>(),
            _ => Vec::new(),
        };
        assert_eq!((seats(&["judge", "serving"]), seats(&["judge", "paying"])), (vec!["serving".to_string(), "judge".into()], vec!["paying".to_string(), "judge".into()]), "victim: one who reads the first row as the other party and it is the judge's");
    }
}
