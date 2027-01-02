use miknah_addrbook::Entry;
use miknah_casepost::hexs;
use miknah_casepost::letter::{self, Line, Type};
use miknah_casepost::hidden::{Pairs, StandIn};
use miknah_casepost::member::Members;
use miknah_casepost::outbox::{self, Staged};
use miknah_casepost::post::{self, role_word, Book, Stored};
use miknah_claims::outbox::{At, Post};
use miknah_literals::json::Out;

use super::evidence::TRANSCRIPT;
use super::facts::Facts;
use super::{hidden, ALL, JUDGE};
use crate::answer::{maybe, s};
use crate::fault::Rows;

pub struct Shown<'a> {
    pub me: &'a str,
    pub book: &'a Book,
    pub facts: Option<&'a Facts>,
    pub members: Option<&'a Members>,
    pub names: &'a [Entry],
    pub outbox: &'a [Staged],
    pub pairs: &'a Pairs,
}

pub fn line_word(l: &Line) -> &'static str {
    match l {
        Line::Group => ALL,
        Line::Party(_) => JUDGE,
    }
}

pub fn label(names: &[Entry], a: &str) -> String {
    miknah_addrbook::named(names, a).map(|e| e.label.clone()).unwrap_or_default()
}

pub fn unread(e: &Stored, b: &Book) -> bool {
    !e.mine && e.seq > b.read_of(&e.line)
}

fn talks(l: &letter::Letter) -> bool {
    matches!(l.kind, Type::Note | Type::File | Type::Evidence)
}

pub fn unread_on(b: &Book, l: &Line, p: &Pairs) -> u64 {
    b.entries.iter().filter(|e| e.line == *l && unread(e, b) && !p.joined(&e.letter.id_hex()) && letter::read(&e.letter).is_some_and(|l| talks(&l))).count() as u64
}

fn files_of<'a>(names: impl Iterator<Item = &'a str>) -> u64 {
    names.filter(|n| !n.contains(TRANSCRIPT) && !n.starts_with(miknah_claims::seal::MANIFEST_NAME)).count() as u64
}

pub fn at_of(r: &Staged, f: Option<&Facts>) -> At {
    let sent = Post { staged: r, judge: f.map(|f| f.judge_now.as_str()).filter(|j| !j.is_empty()) }.at();
    match f {
        _ if sent.sent() => sent,
        Some(f) if !f.stands() && f.no_judge => At::NoJudge,
        Some(f) if !f.stands() && f.over => At::Over,
        Some(f) if !f.stands() => At::Draw,
        _ => sent,
    }
}

pub const WAITING: &str = outbox::WAITING;

pub fn waits(r: &Staged) -> bool {
    matches!(r.state.as_str(), outbox::STAGED | outbox::WAITING)
}

impl Shown<'_> {
    pub fn seat(&self, a: &str) -> String {
        let now = self.members.map(|m| role_word(m, a)).filter(|w| !w.is_empty());
        let once = || self.facts.map(|f| f.seat_of(a).to_string()).filter(|w| !w.is_empty());
        now.or_else(once).unwrap_or_else(|| if a.eq_ignore_ascii_case(self.me) { self.book.seat.clone() } else { String::new() })
    }

    fn who(&self, a: &str) -> Out {
        let me = a.eq_ignore_ascii_case(self.me);
        let former = !me && self.members.is_some_and(|m| m.roles_of(a).is_empty());
        Out::O(vec![("address", s(a)), ("former", Out::B(former)), ("label", s(label(self.names, a))), ("me", Out::B(me)), ("seat", s(self.seat(a)))])
    }

    fn evidence(&self, manifest: &str, files: u64, r: Option<&Staged>) -> Out {
        let mut m = vec![("files", Out::N(files)), ("manifest", s(manifest)), ("messages", Out::N(r.map_or(0, |r| r.messages)))];
        match r {
            Some(r) if waits(r) => m.push(("state", s(WAITING))),
            Some(r) => {
                let at = at_of(r, self.facts);
                m.push(("state", s(at.word())));
                m.extend(at.why().map(|w| ("why", s(w))));
                m.extend(at.why_name().map(|w| ("whyName", s(w))));
                m.extend(Some(&r.was_judge).filter(|w| !w.is_empty()).map(|w| ("was", s(w))));
                m.extend(Some(&r.judge).filter(|w| !w.is_empty()).map(|w| ("judge", s(w))));
                m.push(("id", s(&r.id)));
            }
            None => m.push(("state", s(outbox::DELIVERED))),
        }
        Out::O(m)
    }

    pub fn message(&self, e: &Stored) -> Option<Rows> {
        let l = letter::read(&e.letter)?;
        let id = e.letter.id_hex();
        if self.pairs.joined(&id) {
            return None;
        }
        let kind = match l.kind {
            Type::Note => "text",
            Type::File => "file",
            Type::Evidence => "evidence",
            Type::Receipt => return None,
            Type::Added | Type::Closed | Type::Opened => "system",
        };
        let mut m = vec![("at", Out::N(e.letter.created_at)), ("from", self.who(&e.from)), ("gotAt", Out::N(e.got_at)), ("id", s(&id)), ("kind", s(kind)), ("line", s(line_word(&e.line))), ("seq", Out::N(e.seq)), ("text", s(&e.letter.content)), ("unread", Out::B(unread(e, self.book) && talks(&l)))];
        m.extend(self.pairs.over(&id).or_else(|| self.pairs.stand(&id)).map(|x| ("hidden", hidden::out(x))));
        if let Some(b) = l.blobs.first().filter(|_| l.kind == Type::File) {
            let (state, path) = self.book.file_state(&id);
            let path = path.filter(|p| std::path::Path::new(p).is_file());
            let state = if e.mine { "sent" } else if state == "fetched" && path.is_none() { "new" } else { state.as_str() };
            m.push(("file", Out::O(vec![("bytes", Out::N(b.bytes.saturating_sub(16))), ("name", s(&b.name)), ("path", maybe(path)), ("sha256", s(hexs::prefixed(&b.ox))), ("state", s(state))])));
        }
        if l.kind == Type::Evidence {
            let r = self.outbox.iter().find(|x| x.letter.eq_ignore_ascii_case(&id)).filter(|_| e.mine);
            m.push(("evidence", self.evidence(l.manifest.as_deref().unwrap_or_default(), files_of(l.blobs.iter().map(|b| b.name.as_str())), r)));
        }
        if kind == "system" {
            let event = match (l.kind, e.mine) {
                (Type::Closed, true) => "selfClosed",
                (Type::Closed, false) => "memberClosed",
                (Type::Opened, true) => "selfReopened",
                (Type::Opened, false) => "memberReopened",
                _ => "judgeAdded",
            };
            m.push(("system", s(event)));
        }
        if e.mine && l.kind != Type::Evidence {
            let to = self.book.told(&id);
            m.push(("delivery", Out::O(vec![("sending", Out::B(to.iter().any(|d| d.state == post::SENDING))), ("to", super::ops::to_rows(&to))])));
        }
        Some(m)
    }

    fn pending(&self) -> Vec<Rows> {
        let venue = self.book.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default();
        let shown = |r: &&Staged| r.instance.eq_ignore_ascii_case(&venue) && !self.book.entries.iter().any(|e| !r.letter.is_empty() && e.letter.id_hex().eq_ignore_ascii_case(&r.letter));
        let one = |r: &Staged| {
            let files = miknah_evidence::sheet::check(&r.manifest_bytes).map(|m| m.files.iter().map(|f| f.name().to_string()).collect::<Vec<_>>()).unwrap_or_default();
            vec![("at", Out::N(r.at)), ("evidence", self.evidence(&r.manifest, files_of(files.iter().map(String::as_str)), Some(r))), ("from", self.who(self.me)), ("gotAt", Out::N(r.at)), ("id", s(&r.id)), ("kind", s("evidence")), ("line", s(JUDGE)), ("seq", Out::N(0)), ("text", s("")), ("unread", Out::B(false))]
        };
        self.outbox.iter().filter(shown).map(one).collect()
    }

    pub fn list(&self, ask: &Ask<'_>) -> Listed {
        let picks = |e: &&Stored| e.line == *ask.line && e.seq > ask.after && ask.one.is_none_or(|i| e.letter.id_hex() == i) && (!ask.unread || unread(e, self.book));
        let mut all: Vec<Rows> = self.book.entries.iter().filter(picks).filter_map(|e| self.message(e)).collect();
        let more = all.len() > ask.count;
        all.truncate(ask.count);
        let cursor = all.iter().map(|m| number(m, "seq")).max().unwrap_or(ask.after);
        if *ask.line != Line::Group && ask.one.is_none() && !ask.unread && ask.after == 0 {
            all.extend(self.pending());
            all.sort_by_key(|m| number(m, "at"));
        }
        Listed { rows: all, more, cursor }
    }

    pub fn members(&self, mine: &[Line], open: bool, states: &[(String, String)]) -> Vec<Rows> {
        let Some(m) = self.members else { return Vec::new() };
        let mut out: Vec<Rows> = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        for x in m.parties.iter().chain(&m.judges) {
            if seen.contains(&x.address.as_str()) {
                continue;
            }
            seen.push(&x.address);
            let me = x.address.eq_ignore_ascii_case(self.me);
            let state = match () {
                _ if me && !open => "none",
                _ if me && self.book.closed => "closed",
                _ if me => "ok",
                _ if self.book.member_closed(&x.address) => "closed",
                _ => states.iter().find(|(a, _)| a.eq_ignore_ascii_case(&x.address)).map_or("", |(_, w)| w.as_str()),
            };
            let on = mine.iter().filter(|l| m.holds(l, &x.address)).map(|l| s(line_word(l))).collect();
            out.push(vec![("address", s(&x.address)), ("inBook", Out::B(miknah_addrbook::named(self.names, &x.address).is_some())), ("label", s(label(self.names, &x.address))), ("lines", Out::A(on)), ("me", Out::B(me)), ("seat", s(role_word(m, &x.address))), ("state", s(state))]);
        }
        out
    }
}

pub struct Ask<'a> {
    pub line: &'a Line,
    pub after: u64,
    pub count: usize,
    pub unread: bool,
    pub one: Option<&'a str>,
}

pub struct Listed {
    pub rows: Vec<Rows>,
    pub more: bool,
    pub cursor: u64,
}

pub fn number(m: &Rows, k: &str) -> u64 {
    match m.iter().find(|(n, _)| *n == k) {
        Some((_, Out::N(n))) => *n,
        _ => 0,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Last {
    pub from: String,
    pub seat: String,
    pub me: bool,
    pub kind: &'static str,
    pub text: String,
    pub name: String,
    pub hidden: Option<StandIn>,
    pub at: u64,
    pub seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    pub chain: u64,
    pub instance: String,
    pub line: &'static str,
    pub unread: u64,
    pub muted: bool,
    pub count: u64,
    pub files: u64,
    pub last: Last,
    pub words: String,
    pub each: Vec<(u64, bool)>,
}

impl Last {
    pub fn say(&self) -> String {
        match self.kind {
            "file" => self.name.clone(),
            "evidence" => hidden::word(miknah_vault::lang::Key::OrdersEvidence),
            _ => self.hidden.as_ref().filter(|x| x.content.is_none()).map_or_else(|| self.text.clone(), hidden::alone),
        }
    }
}

impl Thread {
    pub fn within(&self, from: u64, until: u64) -> (usize, usize) {
        let held = || self.each.iter().filter(|(at, _)| (from..until).contains(at));
        (held().count(), held().filter(|(_, file)| *file).count())
    }
}

pub fn threads(b: &Book, f: Option<&Facts>) -> Vec<Thread> {
    let Some(case) = &b.case else { return Vec::new() };
    let pairs = hidden::pairs(b, f);
    let mut lines: Vec<&Line> = b.entries.iter().map(|e| &e.line).collect();
    lines.sort();
    lines.dedup();
    let of = |l: &Line| {
        let held: Vec<(&Stored, letter::Letter)> = b.entries.iter().filter(|e| e.line == *l && !pairs.joined(&e.letter.id_hex())).filter_map(|e| letter::read(&e.letter).filter(talks).map(|x| (e, x))).collect();
        let (e, x) = held.last()?;
        let kind = match x.kind {
            Type::File => "file",
            Type::Evidence => "evidence",
            _ => "text",
        };
        let named = |x: &letter::Letter| x.blobs.first().filter(|_| x.kind == Type::File).map(|b| b.name.clone()).unwrap_or_default();
        let seat = f.map(|f| f.seat_of(&e.from).to_string()).filter(|w| !w.is_empty()).unwrap_or_else(|| if e.mine { b.seat.clone() } else { String::new() });
        Some(Thread {
            chain: case.chain,
            instance: case.venue.clone(),
            line: line_word(l),
            unread: unread_on(b, l, &pairs),
            muted: b.mute,
            count: held.len() as u64,
            files: held.iter().filter(|(_, x)| x.kind == Type::File).count() as u64,
            last: Last { from: e.from.clone(), seat, me: e.mine, kind, text: e.letter.content.clone(), name: named(x), hidden: pairs.stand(&e.letter.id_hex()).or_else(|| pairs.over(&e.letter.id_hex())).cloned(), at: e.letter.created_at, seq: e.seq },
            words: held.iter().map(|(e, x)| format!("{} {}", pairs.stand(&e.letter.id_hex()).map_or_else(|| e.letter.content.clone(), hidden::alone), named(x))).collect::<Vec<_>>().join("\n"),
            each: held.iter().map(|(e, x)| (e.letter.created_at, x.kind == Type::File)).collect(),
        })
    };
    lines.into_iter().filter_map(of).collect()
}
