use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use miknah_cli::bench::Kept;
use miknah_cli::standing::Table;
use miknah_contracts::table::{At as Stood, Row};
use miknah_terms::derive::Party;
use miknah_watch::clock;
use miknah_watch::draw;
use miknah_watch::seat::Drew;

use crate::house::bychain;
use crate::house::desk::Site;
use crate::house::docs::{mine, note};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Page, Said};
use crate::house::shell::{Seat, Write};
use crate::house::term::Of;
use crate::shell::Shell;
use crate::task::Kind;

pub fn party(seat: Seat) -> Party {
    if seat == Seat::Serving { Party::Serving } else { Party::Paying }
}

#[derive(Clone, Debug)]
pub struct Draws {
    pub next: u64,
    pub block_ms: u64,
    pub pending: bool,
    pub why: Option<Said>,
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub table: Option<Result<Arc<Table>, Said>>,
    pub seg: usize,
    pub q: String,
    pub draws: BTreeMap<(u64, String), Draws>,
    pub rang: u64,
    pub keys: BTreeMap<(u64, String), Option<Result<String, &'static str>>>,
    pub keys_due: std::collections::BTreeSet<(u64, String)>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "deals::Held({})", self.table.is_some())
    }
}

const RING_APART_MS: u64 = 3_000;

impl Held {
    pub fn row(&self, k: &Of) -> Option<&Row> {
        self.table.as_ref()?.as_ref().ok()?.rows.iter().find(|r| r.chain == k.chain && r.instance.eq_ignore_ascii_case(&k.contract))
    }

    fn watch(&mut self, t: &Table) {
        let now = clock::beat();
        let mut left = std::mem::take(&mut self.draws);
        for r in t.rows.iter().filter(|r| r.draws()) {
            let Stood::Stands(s) = &r.at else { continue };
            let key = (r.chain, r.instance.to_ascii_lowercase());
            let pending = s.live.status.pending_draw;
            let was = left.remove(&key);
            let next = was.as_ref().filter(|w| w.pending == pending).map_or(now, |w| w.next);
            self.draws.insert(key, Draws { next, block_ms: s.read.block_ms, pending, why: was.and_then(|w| w.why).filter(|_| pending) });
        }
    }
}

impl Shell {
    pub(crate) fn deals(&mut self) -> &mut Held {
        if self.desk.held.deals.me != self.desk.addr {
            self.desk.held.deals = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.deals
    }

    pub(crate) fn contracts_read(&mut self) -> bool {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        self.house_spawn(Kind::Contracts, Site::Page, false, move || {
            let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let part = bychain::parts(|t| Landed::Contracts(me.clone(), t));
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| miknah_cli::standing::table_by(&c, part).map_err(said)).map(Arc::new);
            Landed::Contracts(me, got)
        })
    }

    pub(crate) fn clock_turn(&mut self) {
        let (now, wall) = (clock::beat(), self.desk.pace_now());
        if self.house_in_flight(Kind::Contracts) || self.house_in_flight(Kind::Term) || now.saturating_sub(self.deals().rang) < RING_APART_MS {
            return;
        }
        let rings = |r: &Row| matches!(&r.at, Stood::Stands(s) if clock::rung(&s.deal, &s.live, &s.read) || s.read.slept(wall));
        let listed = self.desk.held.deals.table.as_ref().and_then(|t| t.as_ref().ok()).is_some_and(|t| t.rows.iter().any(rings));
        let shown = self.desk.held.term.at.last().map(|a| a.of().clone());
        let open = shown.filter(|k| self.desk.held.term.stands(k).is_some_and(|s| clock::rung(&s.deal, &s.live, &s.read) || s.read.slept(wall) || s.read.since() >= miknah_literals::constants::DETAIL_READ_SECS));
        if !listed && open.is_none() {
            return;
        }
        self.deals().rang = now;
        if let Some(k) = open {
            self.keys_again();
            self.term_look(&k);
        }
        if listed {
            self.contracts_read();
        }
    }

    pub(crate) fn clock_due(&self) -> Option<u64> {
        let h = &self.desk.held;
        let listed = h.deals.table.as_ref().and_then(|t| t.as_ref().ok());
        let rows = listed.into_iter().flat_map(|t| t.rows.iter()).filter_map(|r| if let Stood::Stands(s) = &r.at { clock::next_ring(&s.deal, &s.live, &s.read) } else { None });
        let open = h.term.at.last().and_then(|a| h.term.stands(a.of())).map(|s| miknah_literals::constants::DETAIL_READ_SECS.saturating_sub(s.read.since()).min(clock::next_ring(&s.deal, &s.live, &s.read).unwrap_or(u64::MAX)));
        let beat = clock::beat();
        let draws = h.deals.draws.values().map(|d| d.next.saturating_sub(beat).div_ceil(1_000));
        rows.chain(open).chain(draws).min()
    }

    pub(crate) fn draw_turn(&mut self) {
        if self.house_in_flight(Kind::Draw) {
            return;
        }
        let now = clock::beat();
        let due = self.deals().draws.iter().find(|(_, d)| d.next <= now).map(|(k, d)| (k.clone(), d.clone()));
        let Some(((chain, contract), d)) = due else { return };
        if self.write_cause(Write::Chain(chain)).is_some() {
            return;
        }
        let Ok(session) = self.desk.session.fork() else { return };
        let (data, me, seat, wall) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let key = (chain, contract.clone());
        let started = self.house_spawn(Kind::Draw, Site::Page, false, move || {
            let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, wall).and_then(|c| miknah_cli::bench::keep_drawing(&c, chain, &contract).map_err(said));
            Landed::Drew(me, Of::new(chain, &contract), got)
        });
        if started && let Some(x) = self.deals().draws.get_mut(&key) {
            x.next = now + ms(draw::pace(d.pending, d.block_ms));
        }
    }

    pub(crate) fn draws_left(&mut self, was: &str) {
        let h = &self.desk.held.deals;
        if was.is_empty() || !h.me.eq_ignore_ascii_case(was) {
            return;
        }
        let Some(Ok(t)) = &h.table else { return };
        let by: Vec<Option<u64>> = t.rows.iter().filter(|r| r.draws()).map(|r| if let Stood::Stands(s) = &r.at { clock::draw_by(&s.read.live(&s.live), s.read.block_ms) } else { None }).collect();
        let unsure = t.rows.iter().any(|r| matches!(r.at, Stood::Reading | Stood::Unread(_)));
        if by.is_empty() && !unsure {
            return;
        }
        let head = if t.whole() { crate::fill!(Key::DwLeft; by.len().to_string()) } else { crate::house::i18n::t(Key::DwLeftSome) };
        let next = by.iter().flatten().min().map(|t| crate::fill!(Key::DwLeftBy; miknah_contracts::when::minute(*t))).unwrap_or_default();
        note(self, head, next);
    }

    pub(crate) fn judge_key(&mut self, chain: u64, judge: &str) -> Option<Result<String, &'static str>> {
        let at = (chain, judge.to_ascii_lowercase());
        let known = self.deals().keys.get(&at).cloned();
        if let Some(k) = &known && !self.deals().keys_due.contains(&at) {
            return k.clone();
        }
        let Ok(session) = self.desk.session.fork() else { return known.flatten() };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let (who, k) = (me.clone(), at.clone());
        let started = self.house_spawn(Kind::Audit, Site::Page, false, move || {
            let unread = miknah_claims::recipient::No::Unread.word();
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).ok().and_then(|c| miknah_cli::evidence::recipient_of(&c, k.0, &k.1).ok()).map_or(Err(unread), miknah_cli::evidence::key_word);
            Landed::JudgeKey(who, k, got)
        });
        if started {
            self.deals().keys_due.remove(&at);
            self.deals().keys.entry(at).or_insert(None);
        }
        known.flatten()
    }

    pub(crate) fn keys_again(&mut self) {
        let h = self.deals();
        h.keys_due = h.keys.keys().cloned().collect();
    }

    pub(crate) fn contract_page_of(&mut self, at: crate::house::term::At) {
        use crate::house::term::{At, Tab};
        if !matches!(self.term().at.first(), Some(At::Contract(k)) if k == at.of()) || self.desk.sh.page() != Some(Page::Contracts) {
            self.contract_open(at.of().clone(), if matches!(at, At::Amend(..)) { Tab::Amendments } else { Tab::Overview });
        }
        self.term_go(at);
    }

    pub(crate) fn contract_open(&mut self, k: Of, tab: crate::house::term::Tab) {
        self.desk.goto = Some(Some(Page::Contracts));
        self.desk.sh.set_page(Some(Page::Contracts));
        self.term_back(true);
        self.term().tab = tab;
        self.term_go(crate::house::term::At::Contract(k));
        if self.deals().table.is_none() {
            self.contracts_read();
        }
    }
}

pub(crate) fn keyed(sh: &mut Shell, me: &str, at: (u64, String), got: Result<String, &'static str>) {
    if mine(sh, me) {
        sh.deals().keys.insert(at, Some(got));
    }
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

pub(crate) fn listed(sh: &mut Shell, me: &str, got: Result<Arc<Table>, Said>) {
    if !mine(sh, me) {
        return;
    }
    let h = sh.deals();
    let got = bychain::over(&h.table, got).map(|t| match &h.table {
        Some(Ok(was)) if !t.told.unread.is_empty() => {
            let mut t = Table::clone(&t);
            t.keeps_what_was_told(was);
            Arc::new(t)
        }
        _ => t,
    });
    let names = got.as_ref().ok().map(|t| t.names.clone());
    if let Ok(t) = &got {
        h.watch(t);
    }
    bychain::keep(&mut h.table, got);
    if let (Some(names), Some(b)) = (names, &mut sh.desk.held.book) {
        b.entries = Some(Ok(names));
    }
    sh.book_meets();
}

pub(crate) fn drew(sh: &mut Shell, me: &str, k: Of, got: Result<Kept, Said>) {
    if !mine(sh, me) {
        return;
    }
    let key = (k.chain, k.contract.clone());
    let was = sh.deals().draws.get(&key).is_some_and(|d| d.pending);
    let mut again = true;
    match got {
        Ok(Kept::Over) => drop(sh.deals().draws.remove(&key)),
        Ok(Kept::Seated) => {
            if let Some(d) = sh.deals().draws.get_mut(&key) {
                (d.pending, d.why) = (false, None);
            }
            again = was;
        }
        Ok(Kept::Waits) => {
            if let Some(d) = sh.deals().draws.get_mut(&key) {
                again = !d.pending;
                d.pending = true;
                d.next = clock::beat() + ms(draw::pace(true, d.block_ms));
            }
        }
        Ok(Kept::Drew(what)) => {
            if let Some(d) = sh.deals().draws.get_mut(&key) {
                (d.pending, d.why) = (false, None);
            }
            told(sh, what);
        }
        Err(s) => {
            again = false;
            if let Some(d) = sh.deals().draws.get_mut(&key) {
                again = !d.pending || d.why.is_none();
                d.pending = true;
                d.why = Some(s);
            }
        }
    }
    if again {
        sh.contracts_read();
        if sh.desk.held.term.at.last().is_some_and(|a| *a.of() == k) {
            sh.term_look(&k);
        }
    }
}

pub(crate) fn told(sh: &mut Shell, what: Option<Drew>) {
    let head = match what {
        Some(Drew::Judge(j)) => crate::fill!(Key::BeDrawn; judge_name(sh, &j)),
        Some(Drew::Voided) => t(Key::BeVoided),
        Some(Drew::NoJudge) => t(Key::BeSpent),
        Some(Drew::Armed) => t(Key::BeArmed),
        None => t(Key::BeBeaten),
    };
    note(sh, head, String::new());
}

pub(crate) fn judge_name(sh: &Shell, address: &str) -> String {
    let known = sh.desk.held.cands.rows.as_ref().and_then(|r| r.as_ref().ok());
    known.and_then(|k| k.iter().find(|x| x.row.address.eq_ignore_ascii_case(address))).map_or_else(|| sh.name_of(address), |x| x.row.label.clone())
}
