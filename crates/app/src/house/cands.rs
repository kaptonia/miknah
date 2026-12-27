use std::sync::Arc;

use miknah_cands::bound::Bound;
use miknah_cands::fault::Absent;
use miknah_cands::judge::Unread;
use miknah_cands::state::State;
use miknah_cands::table::Row;
use miknah_cands::view::Detail;
use miknah_cli::cands::{Book, Seated};

use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::parts::Said;
use crate::house::shell::Seat;
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct At {
    pub address: String,
    pub member: String,
    pub quote: Option<(u64, String)>,
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub rows: Option<Result<Vec<Row>, Said>>,
    pub book: Option<Result<Arc<Book>, Said>>,
    pub from: Vec<(String, String)>,
    pub guild: bool,
    pub open: Option<At>,
    pub tab: usize,
    pub up_tab: usize,
    pub told: bool,
    pub beside: String,
    pub law: Option<(String, Bound)>,
    pub asked: crate::house::docs::Asked,
    pub audits: std::collections::BTreeMap<String, Audit>,
}

#[derive(Clone, Debug, Default)]
pub struct Audit {
    pub pressed: bool,
    pub got: Option<Result<Box<miknah_claims::audit::Audit>, Said>>,
}

pub struct Came {
    pub beside: String,
    pub rows: Vec<Row>,
    pub from: Vec<(String, String)>,
    pub book: Book,
    pub law: Option<(String, Bound)>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cands::Held({:?})", self.open)
    }
}

impl Held {
    pub fn seen(&self, address: &str) -> Option<&miknah_cands::view::Seen> {
        self.book.as_ref()?.as_ref().ok()?.seen.iter().find(|s| s.row.address.eq_ignore_ascii_case(address))
    }

    pub fn bound(&self, key: &str) -> Option<&Bound> {
        self.law.as_ref().filter(|(k, _)| k == key).map(|(_, b)| b)
    }

    pub fn owing(&self, address: &str) -> Vec<String> {
        let Some(Ok(b)) = &self.book else { return Vec::new() };
        let Some(x) = self.seen(address) else { return Vec::new() };
        b.owing(x).iter().map(|id| b.title(id).to_string()).collect()
    }

    pub fn state(&self, address: &str) -> State {
        match (&self.book, self.seen(address)) {
            (Some(Ok(b)), Some(s)) => s.state(&b.signed),
            _ => State::Unread,
        }
    }
}

pub fn unread_word(u: &Unread) -> String {
    t(match u {
        Unread::Ledger(_) => Key::CandsUnreadLedger,
        Unread::Stranger => Key::CandsUnreadStranger,
        Unread::Undecided => Key::CandsUnreadNotIn,
        Unread::Broken => Key::CandsUnreadBroken,
        Unread::Discarded => Key::CandsUnreadDiscarded,
        Unread::GuildTrack => Key::ErrEACTGUILDTRACK,
    })
}

pub fn law_word(d: &Detail) -> String {
    let versioned = |v: Option<u64>| v.map(|v| format!("{} {}", t(Key::CandsLaw), crate::fill!(Key::CandsVersion; v.to_string())));
    let unread = |why: String| format!("{} \u{b7} {why}", t(Key::CandsLawUnread));
    let bare = || unread(t(Key::CandsUnreadNoVersion));
    match d {
        Detail::Judge(j) => match j.law() {
            Err(u) => unread(unread_word(&u)),
            Ok(()) => versioned(j.version).unwrap_or_else(bare),
        },
        Detail::Guild(g) => g.covenant.as_ref().and_then(|c| versioned(c.version)).unwrap_or_else(bare),
    }
}

pub fn absent_words(a: &Absent, guild: bool) -> (String, String) {
    match a {
        Absent::Unreachable(why) => (t(Key::CandsAbsentUnreachable), crate::fill!(Key::CdCannotReach; crate::house::refusal::line(crate::lang::lang(), why.split(':').next().unwrap_or_default(), why))),
        Absent::NoDocument => (t(Key::CandsAbsentUnreachable), t(if guild { Key::CdNoDocGuild } else { Key::CdNoDoc })),
        Absent::Malformed(why) => (t(Key::CandsFlawed), crate::fill!(Key::CdCheckFailed; why)),
        Absent::Unverified(why) => (t(Key::CandsAvailBad), crate::fill!(Key::CdCheckFailed; why)),
        Absent::Retired => (t(Key::CdRetired), t(Key::CdRetired)),
        Absent::Succeeded { to, block } => (t(Key::CdHanded), crate::fill!(Key::CdHandedSay; miknah_contracts::table::short(to), block.to_string())),
    }
}

pub fn state_word(s: State) -> Key {
    match s {
        State::Unread => Key::SetNotRead,
        State::Malformed => Key::CandsFlawed,
        State::Unreachable => Key::CandsAbsentUnreachable,
        State::Failed => Key::CandsAvailBad,
        State::Closed => Key::CdRetired,
        State::HandedOn => Key::CdHanded,
        State::Paused => Key::CandsClosedPill,
        State::NeedsResign => Key::CandsResign,
        State::NoCovenant => Key::CdNoOwnLaw,
        State::NoGuildLane => Key::CandsUnlaned,
        State::WindowShort => Key::CdUnpaced,
        State::Undecided => Key::LedgerUndecided,
        State::Selectable => Key::HomeChoosable,
        State::NoQuote => Key::CandsNoQuote,
    }
}

pub const DONE: [Step; 3] = [Step::CandAdd, Step::CandRename, Step::CandRemove];

impl Shell {
    pub(crate) fn cands(&mut self) -> &mut Held {
        if self.desk.held.cands.me != self.desk.addr {
            self.desk.held.cands = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.cands
    }

    pub(crate) fn cands_listed(&mut self) {
        let (data, me) = (self.desk.data.clone(), self.desk.addr.clone());
        let got = miknah_cands::table::read(&data, &me).map_err(|f| Said::bad(f.name(), f.detail()));
        self.cands().rows = Some(got);
    }

    pub(crate) fn cands_read(&mut self, told: bool) -> bool {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return false;
        }
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let Ok(session) = self.desk.session.fork() else { return false };
        let beside = self.bench_chosen();
        let key = beside.as_ref().map(Seated::key).filter(|k| !matches!(self.cands().bound(k), Some(Bound::Held(_))));
        let due = key.clone();
        let started = self.house_spawn(Kind::Cands, Site::Page, false, move || {
            let read = || -> Result<Came, Said> {
                let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now)?;
                let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
                let (rows, from) = miknah_cli::cands::directory(&c).map_err(said)?;
                let more = beside.as_ref().filter(|b| !rows.iter().any(|r| r.row.address.eq_ignore_ascii_case(&b.address))).map(Seated::row);
                let (book, law) = miknah_cli::cands::read_bound(&c, rows.iter().cloned().chain(more).collect(), beside.as_ref().filter(|_| due.is_some())).map_err(said)?;
                Ok(Came { beside: beside.map(|b| b.address).unwrap_or_default(), rows, from, book, law: due.clone().zip(law) })
            };
            let got = read().map(Arc::new);
            Landed::Cands(me, got)
        });
        if started {
            self.cands().told = told;
            if let Some(k) = key {
                self.cands().asked.sent(&k);
            }
        }
        started
    }

    pub(crate) fn bench_chosen(&self) -> Option<Seated> {
        let crate::house::term::At::Bench(k) = self.desk.held.term.at.last()? else { return None };
        let s = self.desk.held.term.stands(k)?;
        let (guild, picked) = (s.deal.by_guild(), s.deal.picked());
        let (side, who) = if guild { (miknah_cands::table::Side::Guild, &picked.guild) } else { (miknah_cands::table::Side::Judge, &picked.judge) };
        Some(Seated { side, address: who.to_ascii_lowercase(), chain: k.chain, word: miknah_standard::order::hex_of(&picked.amanah_hash) })
    }

    pub(crate) fn bench_reads(&mut self) {
        let Some(x) = self.bench_chosen() else { return };
        let key = x.key();
        let h = self.cands();
        let missing = h.book.is_none() || h.seen(&x.address).is_none() && !h.beside.eq_ignore_ascii_case(&x.address);
        let lawless = h.bound(&key).is_none_or(|b| matches!(b, Bound::Unread(_))) && h.asked.wants(&key);
        if (missing || lawless) && !self.house_in_flight(Kind::Cands) {
            self.cands_read(false);
        }
    }

    pub(crate) fn cand_open(&mut self, at: Option<At>) {
        let serving = self.desk.seat() == Seat::Serving;
        let h = self.cands();
        (h.tab, h.up_tab) = match (&h.open, &at) {
            (Some(was), Some(now)) if was.address == now.address && was.member == now.member => (h.tab, h.up_tab),
            (Some(was), Some(now)) if was.address == now.address && was.member.is_empty() => (0, h.tab),
            (Some(was), Some(now)) if was.address == now.address && now.member.is_empty() => (h.up_tab, 0),
            _ => (0, 0),
        };
        let fresh = at.as_ref().is_some_and(|a| h.open.as_ref().is_none_or(|o| o.address != a.address));
        h.open = at;
        if fresh && serving {
            self.cands_read(false);
        }
    }
}

impl Shell {
    pub(crate) fn cand_audit(&mut self, address: &str, pressed: bool) -> String {
        let address = address.to_ascii_lowercase();
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let Ok(session) = self.desk.session.fork() else { return String::new() };
        let chain = self.cands().seen(&address).and_then(|x| x.best()).map(|(c, _)| *c);
        let Some(chain) = chain else { return String::new() };
        let at = address.clone();
        let started = self.house_spawn(Kind::Audit, Site::Page, false, move || {
            let read = || -> Result<miknah_claims::audit::Audit, Said> {
                let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now)?;
                miknah_cli::cands::audited(&c, chain, &at).map_err(|f| Said::bad(f.token(), f.detail()))
            };
            let got = read().map(Box::new);
            Landed::Audit(me, at, got)
        });
        let a = self.cands().audits.entry(address).or_default();
        a.pressed |= pressed;
        if started && pressed {
            a.got = None;
        }
        if started { "审计" } else { "忙" }.into()
    }
}

pub(crate) fn audited(sh: &mut Shell, me: &str, address: &str, got: Result<Box<miknah_claims::audit::Audit>, Said>) {
    if me.eq_ignore_ascii_case(&sh.desk.addr) {
        sh.cands().audits.entry(address.to_string()).or_default().got = Some(got);
    }
}

pub(crate) fn landed(sh: &mut Shell, me: &str, got: Result<Arc<Came>, Said>, stale: bool) {
    if !me.eq_ignore_ascii_case(&sh.desk.addr) {
        return;
    }
    let h = sh.cands();
    let told = std::mem::take(&mut h.told);
    match got {
        Ok(c) => {
            let listed = miknah_cands::table::read(&sh.desk.data, &sh.desk.addr).map(|r| r.len());
            let h = sh.cands();
            h.from = c.from.clone();
            h.beside = c.beside.clone();
            if let Some((key, b)) = &c.law {
                h.asked.came(matches!(b, Bound::Unread(_)));
                h.law = Some((key.clone(), b.clone()));
            }
            if listed.is_ok_and(|n| n + c.from.len() == c.rows.len()) {
                h.rows = Some(Ok(c.rows.clone()));
            }
            let c = c.clone();
            h.book = Some(Ok(Arc::new(Book { seen: c.book.seen.clone(), signed: c.book.signed.clone(), titles: c.book.titles.clone() })));
            if told && !stale {
                sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head: t(Key::CdRead), next: String::new(), detail: None });
            }
        }
        Err(e) => {
            h.asked.came(e.unread());
            h.book = Some(Err(e));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_state_has_its_word_and_one_not_read_is_never_said_as_refused() {
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let words: Vec<String> = State::ALL.iter().map(|s| crate::house::i18n::get(lang, state_word(*s)).0).collect();
            assert!(words.iter().all(|w| !w.is_empty()));
            let of = |s: State| crate::house::i18n::get(lang, state_word(s)).0;
            for refused in [State::Closed, State::Paused, State::NoCovenant, State::NoGuildLane, State::WindowShort, State::NoQuote] {
                assert!(of(refused) != of(State::Unread) && of(refused) != of(State::Unreachable), "victim: one told his judge will not serve when nobody answered: {refused:?}");
            }
        }
    }
}
