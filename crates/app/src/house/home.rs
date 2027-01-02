use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use miknah_claims::outbox::At as Post;
use miknah_cli::consents::Seen;
use miknah_cli::notes::{self as cli, Sources};
use miknah_cli::standing::{ByChain, Table};
use miknah_contracts::table::At as Stood;
use miknah_home::cards::{self, Act as Event, Sums};
use miknah_home::facts::{Draft, Facts, Leg, Move, Sent};
use miknah_home::notes::{self, Mark, Note, To};
use miknah_home::words::{self, Names};
use miknah_literals::json::Out;
use miknah_terms::u256::U256;
use miknah_wallet::flows::State as Flow;

use crate::house::desk::Site;
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Page, Tone};
use crate::house::queue::State as Queued;
use crate::house::shell::{Seat, Toast};
use crate::house::term::{Of, Tab};
use crate::shell::Shell;
use crate::task::Kind;

const SETTLED_IN: &str = "USDC";

pub const SLOW_SECS: u64 = miknah_literals::constants::READ_STALE_SECS;

#[derive(Clone, Debug, Default)]
pub struct Local {
    pub marks: Vec<Mark>,
    pub drafts: Vec<Draft>,
    pub placed: Vec<miknah_cli::post::evidence::Placed>,
    pub backed_up: bool,
}

impl Local {
    pub fn read(c: &miknah_cli::home::Ctx) -> Option<Local> {
        Some(Local { marks: cli::marks(c).ok()?, drafts: miknah_cli::drafts::to_review(c).ok()?, placed: miknah_cli::post::evidence::placed(c).ok()?, backed_up: cli::backed_up(c) })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Other {
    pub id: String,
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Find {
    pub q: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring {
    pub key: String,
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub local: Option<Local>,
    pub last: BTreeMap<u64, Arc<Table>>,
    pub regs: BTreeMap<u64, Seen>,
    pub open: Vec<Note>,
    pub made: Option<(u64, u64)>,
    pub others: Vec<Other>,
    pub slow_at: Option<u64>,
    pub find: Option<Find>,
    pub rung: BTreeSet<String>,
    pub ringing: Vec<Ring>,
    pub unrung: BTreeSet<String>,
    pub unsent: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whole {
    Yes,
    Reading,
    NotYet,
    Away(Vec<u64>),
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "home::Held({})", self.open.len())
    }
}

struct Voice<'a>(&'a Shell);

impl Names for Voice<'_> {
    fn chain(&self, chain: u64) -> String {
        self.0.house_chain_named(chain)
    }

    fn sum(&self, chain: u64, token: &str, amount: &U256) -> String {
        if token.is_empty() { t(Key::SetNotRead) } else { self.0.money_said(chain, token, amount) }
    }

    fn party(&self, address: &str) -> String {
        self.0.name_of(address)
    }

    fn renew(&self, why: &str, address: &str, guild: bool) -> String {
        let why = miknah_cli::renew::Why::of(why).unwrap_or(miknah_cli::renew::Why::Expiry);
        self.0.cause_word(&miknah_cli::renew::Cause { why, address: address.to_string(), guild })
    }

    fn undelivered(&self, at: Post) -> String {
        crate::house::post::words::cause(at)
    }

    fn flow(&self, id: &str) -> String {
        self.0.desk.held.purse.flow(id).map(|r| self.0.flow_head(r)).unwrap_or_default()
    }

    fn act(&self, what: &str, period: Option<u64>) -> String {
        crate::house::queue::act_named(what, period)
    }

    fn unread(&self, why: &str) -> String {
        t(crate::house::sync::next_of(why))
    }
}

pub fn moves(all: &[miknah_wallet::flows::Row]) -> Vec<Move> {
    all.iter().filter(|r| r.claim()).map(|r| Move { flow: r.flow.id.clone(), leg: if matches!(r.state, Flow::Provable | Flow::Reprove) { Leg::Prove } else { Leg::Claim }, to: r.flow.to, on_network_page: cli::on_network_page(&r.flow.kind) }).collect()
}

fn sent(all: &[crate::house::queue::Row]) -> Vec<Sent> {
    let ended = all.iter().filter(|r| r.listed() && matches!(r.state, Queued::Lost | Queued::Reverted));
    ended.map(|r| Sent { chain: r.chain, tx: r.tx.clone(), what: r.what.clone(), period: r.period, lost: r.state == Queued::Lost }).collect()
}

const fn tab_of(t: notes::Tab) -> Tab {
    match t {
        notes::Tab::Overview => Tab::Overview,
        notes::Tab::Periods => Tab::Periods,
        notes::Tab::Amendments => Tab::Amendments,
        notes::Tab::Claims => Tab::Claims,
        notes::Tab::Judge => Tab::Judge,
    }
}

impl Shell {
    pub(crate) fn home_held(&mut self) -> &mut Held {
        if !self.desk.held.home.me.eq_ignore_ascii_case(&self.desk.addr) {
            self.desk.held.home = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.home
    }

    pub(crate) fn table(&self) -> Option<&Arc<Table>> {
        self.desk.held.deals.table.as_ref()?.as_ref().ok()
    }

    fn sources<'a>(&'a self, none: &'a Table, local: &'a Local) -> Sources<'a> {
        let h = &self.desk.held;
        Sources {
            party: crate::house::deals::party(self.desk.seat()),
            address: &self.desk.addr,
            wall: self.desk.now(),
            table: self.table().map_or(none, |t| t.as_ref()),
            last: &h.home.last,
            regs: h.home.regs.values().collect(),
            regs_unread: h.keys.watch.iter().flat_map(|w| &w.regs).filter(|r| r.seat == self.desk.seat()).filter_map(|r| Some((r.chain, r.got.as_ref().err()?.name.clone()))).collect(),
            offers: &h.papers.lists.offers,
            drafts: &local.drafts,
            placed: h.post.mail().filter(|m| m.set.is_some()).map_or(&local.placed, |m| &m.places),
            moves: moves(h.purse.flows()),
            sent: sent(self.desk.sh.queue.as_ref().map_or(&[], |q| q.list())),
            backed_up: self.backed_up_now().unwrap_or(local.backed_up),
        }
    }

    fn backed_up_now(&self) -> Option<bool> {
        let me = &self.desk.addr;
        let row = self.identities.as_ref()?.rows.iter().find(|r| r.seats().into_iter().any(|s| r.current(s).is_some_and(|a| a.hex().eq_ignore_ascii_case(me))))?;
        Some(row.backed())
    }

    fn with_facts<X>(&self, run: impl FnOnce(&Facts<'_>) -> X) -> X {
        let (none, blank) = (Table::default(), Local { backed_up: true, ..Local::default() });
        let local = self.desk.held.home.local.as_ref().unwrap_or(&blank);
        run(&cli::facts(&self.sources(&none, local)))
    }

    pub(crate) fn home_turn(&mut self) {
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        let at = (self.desk.rows_gen, miknah_watch::clock::beat() / 1_000);
        if self.home_held().made == Some(at) {
            return;
        }
        self.keeps_what_was_read();
        let marks = self.desk.held.home.local.as_ref().map(|l| l.marks.clone()).unwrap_or_default();
        let open = notes::open(self.with_facts(notes::gather), &marks);
        let ready = self.desk.held.home.local.is_some() && self.table().is_some_and(|t| !t.waits());
        let due: Vec<Note> = if ready { notes::to_ring(&open, &marks).into_iter().cloned().collect() } else { Vec::new() };
        let h = self.home_held();
        (h.open, h.made) = (open, Some(at));
        self.rings(&due);
        self.mail_rings();
        self.ring_turn();
    }

    fn keeps_what_was_read(&mut self) {
        let table = self.table().cloned();
        let seat = self.desk.seat();
        let seen: Vec<Seen> = self.desk.held.keys.watch.iter().flat_map(|w| &w.regs).filter(|r| r.seat == seat).filter_map(|r| r.got.as_ref().ok().cloned()).collect();
        let h = self.home_held();
        for s in seen {
            h.regs.insert(s.chain, s);
        }
        if let Some(t) = table {
            let whole: Vec<u64> = t.clocks.keys().copied().filter(|c| t.whole_on(*c)).collect();
            for c in whole {
                h.last.insert(c, t.clone());
            }
        }
        let chains: Vec<u64> = self.settings.chains.iter().map(|c| c.chain_id).collect();
        let h = self.home_held();
        h.last.retain(|c, _| chains.contains(c));
        h.regs.retain(|c, _| chains.contains(c));
    }

    pub(crate) fn note_line(&self, n: &Note) -> words::Line {
        words::of(n, &Voice(self))
    }

    pub(crate) fn notes_open(&self) -> usize {
        self.desk.held.home.open.len()
    }

    pub(crate) fn note_open(&mut self, key: &str) -> crate::house::act::Said {
        let n = self.home_held().open.iter().find(|n| n.key == key).cloned().ok_or_else(|| format!("没有这一条:{key}"))?;
        let section = |sh: &mut Shell, s: crate::nav::Section| {
            sh.go_page_now(Some(Page::Settings));
            sh.desk.goto_section = Some(s);
        };
        let paper = |sh: &mut Shell, seg: usize, at: crate::house::docs::At| {
            sh.go_page_now(Some(Page::Papers));
            sh.papers().seg = seg;
            sh.doc_go(at);
        };
        match n.to {
            To::Contract { chain, contract, tab } => self.contract_open(Of::new(chain, &contract), tab_of(tab)),
            To::Draft(id) => paper(self, 2, crate::house::docs::At::Draft(id)),
            To::Offer(id) => paper(self, 2, crate::house::docs::At::Offer(id)),
            To::Updates { why, address } => paper(self, 1, crate::house::docs::At::Updates(format!("{why} {address}").trim().to_string())),
            To::Sent(tx) => {
                self.go_page_now(Some(Page::Queue));
                if let Some(q) = self.desk.sh.queue.as_mut() {
                    (q.open, q.said, q.ask) = (Some(tx), None, None);
                }
            }
            To::Flow { on_network_page: true, .. } | To::Network => section(self, crate::nav::Section::Network),
            To::Flow { id, .. } => {
                self.purse().lit = Some(id);
                self.go_page_now(Some(Page::Wallet));
            }
            To::Keys => section(self, crate::nav::Section::Keys),
        }
        Ok(n.kind.word().to_string())
    }

    pub(crate) fn note_handled(&mut self, key: &str) {
        let h = self.home_held();
        let marks = &mut h.local.get_or_insert_with(|| Local { backed_up: true, ..Local::default() }).marks;
        match marks.iter_mut().find(|m| m.key == key) {
            Some(m) => m.handled = true,
            None => marks.push(Mark { key: key.to_string(), handled: true, rung: false }),
        }
        h.made = None;
        if notes::consent_of(key).is_some() {
            self.keys_watch_now();
        }
    }

    pub(crate) fn sums_word(&self, s: &Sums) -> Vec<String> {
        let mut by: Vec<(String, Option<u8>, U256)> = Vec::new();
        for x in &s.by {
            let (name, decimals) = self.coin_read(x.chain, &x.token);
            match by.iter_mut().find(|(n, d, _)| *n == name && *d == decimals) {
                Some((.., a)) => *a = miknah_standard::ladder::plus(a, &x.amount),
                None => by.push((name, decimals, x.amount)),
            }
        }
        if by.is_empty() {
            return vec![format!("0 {SETTLED_IN}")];
        }
        by.into_iter().map(|(name, d, a)| in_full(&name, d, &a)).collect()
    }

    fn coin_read(&self, chain: u64, token: &str) -> (String, Option<u8>) {
        let (name, listed) = miknah_cli::book::coin(chain, token, &self.desk.data);
        (name, listed.or_else(|| self.desk.held.purse.wallet().and_then(|w| w.decimals(chain, token))))
    }

    fn money_said(&self, chain: u64, token: &str, amount: &U256) -> String {
        let (name, decimals) = self.coin_read(chain, token);
        in_full(&name, decimals, amount)
    }

    pub(crate) fn asks_chains(&self) -> bool {
        self.house_in_flight(Kind::Contracts) || self.house_in_flight(Kind::Sync)
    }

    pub(crate) fn read_whole(&self, told: bool) -> Whole {
        let waits = if self.asks_chains() { Whole::Reading } else { Whole::NotYet };
        let Some(t) = self.table() else { return waits };
        if !t.read.reading.is_empty() || told && !t.told.reading.is_empty() || t.rows.iter().any(|r| matches!(r.at, Stood::Reading)) {
            return waits;
        }
        let mut away: Vec<u64> = t.read.unread.iter().map(|(c, _)| *c).collect();
        away.extend(t.rows.iter().filter(|r| matches!(r.at, Stood::Unread(_))).map(|r| r.chain));
        away.extend(t.told.unread.iter().filter(|_| told).map(|(c, _)| *c));
        let mut once = BTreeSet::new();
        away.retain(|c| once.insert(*c));
        if away.is_empty() { Whole::Yes } else { Whole::Away(away) }
    }

    pub(crate) fn wallet_whole(&self) -> Whole {
        match self.desk.held.purse.wallet() {
            None if self.asks_chains() || self.house_in_flight(Kind::Wallet) => Whole::Reading,
            None => Whole::NotYet,
            Some(w) => Some(w.chains.iter().filter(|x| x.got.is_err()).map(|x| x.chain).collect::<Vec<_>>()).filter(|c| !c.is_empty()).map_or(Whole::Yes, Whole::Away),
        }
    }

    pub(crate) fn notes_whole(&self) -> Whole {
        let h = &self.desk.held;
        let watched = h.keys.watch.is_some() && h.keys.me.eq_ignore_ascii_case(&self.desk.addr);
        if h.home.local.is_none() || !watched {
            return if self.asks_chains() || self.house_in_flight(Kind::Watch) { Whole::Reading } else { Whole::NotYet };
        }
        self.read_whole(true)
    }

    pub(crate) fn home_now(&self) -> u64 {
        self.table().and_then(|t| t.latest()).unwrap_or_else(|| self.desk.now())
    }

    pub(crate) fn income(&self) -> Sums {
        let from = miknah_contracts::when::month_start(self.home_now());
        let Some(t) = self.table() else { return Sums::default() };
        let rows = t.rows.iter().filter_map(|r| Some((r, past_of(t, r)?)));
        let kept: Vec<_> = rows.collect();
        cards::income(kept.iter().map(|(r, p)| (r.chain, r.token.as_str(), p.as_ref())), from)
    }

    pub(crate) fn due_this_month(&self) -> Sums {
        let until = miknah_contracts::when::month_end(self.home_now());
        let Some(t) = self.table() else { return Sums::default() };
        cards::due(t.rows.iter().filter_map(|r| if let Stood::Stands(s) = &r.at { Some((r.chain, r.token.as_str(), &s.deal, s.read.live(&s.live))) } else { None }), until)
    }

    pub(crate) fn escrowed(&self) -> Sums {
        let Some(t) = self.table() else { return Sums::default() };
        let me = crate::house::deals::party(self.desk.seat()).number();
        cards::held(t.rows.iter().filter(|r| !r.done()).filter_map(|r| if let Stood::Stands(s) = &r.at { Some((r.chain, r.token.as_str(), &s.deal, &s.live)) } else { None }), me)
    }

    pub(crate) fn events(&self) -> Vec<Event> {
        let Some(t) = self.table() else { return Vec::new() };
        let kept: Vec<_> = t.rows.iter().filter_map(|r| Some((r, past_of(t, r)?))).collect();
        cards::acts(kept.iter().map(|(r, p)| (r.chain, r.instance.as_str(), r.title.as_deref().unwrap_or_default(), p.as_ref())))
    }

    fn rings(&mut self, due: &[Note]) {
        if !cfg!(feature = "real-notify") && matches!(crate::notifier::notifier(std::path::Path::new(&self.desk.data)), crate::notifier::Notifier::Quiet) {
            return;
        }
        let me = self.desk.addr.to_ascii_lowercase();
        let title = t(Key::NavAlerts);
        let lines: Vec<Ring> = due.iter().filter(|n| !self.desk.held.home.rung.contains(&n.key)).map(|n| {
            let line = self.note_line(n);
            Ring { key: n.key.clone(), id: format!("{me}:{}", n.key), title: title.clone(), body: line.text }
        }).collect();
        self.ring_all(lines);
    }

    fn mail_rings(&mut self) {
        let Some(local) = &self.desk.held.home.local else { return };
        let Some(mail) = self.desk.held.post.mail().filter(|m| m.set.as_ref().is_some_and(|s| s.on)) else { return };
        let rung = |k: &str| local.marks.iter().any(|m| m.rung && m.key == k);
        let mut lines = Vec::new();
        for x in mail.talks.iter().filter(|x| x.thread.unread > 0 && !x.thread.muted && !x.thread.last.me) {
            let (h, l) = (&x.thread, &x.thread.last);
            let key = format!("msg:{}:{}:{}:{}", h.chain, h.instance.to_ascii_lowercase(), h.line, l.seq);
            if rung(&key) {
                continue;
            }
            let who = Some(crate::house::post::words::seat_word(&l.seat)).filter(|w| !w.is_empty()).unwrap_or_else(|| self.name_of(&l.from));
            let said = l.say().replace('\n', " ");
            let title = if x.title.is_empty() { miknah_cli::book::number_of(h.chain, &h.instance) } else { x.title.clone() };
            lines.push(Ring { id: key.clone(), key, title: format!("{title} \u{b7} {}", crate::house::post::words::line_word(&h.line)), body: crate::fill!(Key::MsgBrief; who, said) });
        }
        self.ring_all(lines);
    }

    pub(crate) fn ring_all(&mut self, lines: Vec<Ring>) {
        let h = self.home_held();
        for r in lines {
            if h.rung.insert(r.key.clone()) {
                h.ringing.push(r);
            }
        }
    }

    fn ring_turn(&mut self) {
        if self.covered() || self.desk.held.home.ringing.is_empty() || self.house_in_flight(Kind::Remind) {
            return;
        }
        let Ok(session) = self.desk.session.fork() else { return };
        let all = std::mem::take(&mut self.home_held().ringing);
        let to = crate::notifier::notifier(std::path::Path::new(&self.desk.data));
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let back = all.clone();
        let started = self.house_spawn(Kind::Remind, Site::Page, false, move || {
            let went: Vec<(String, Option<String>)> = all.iter().map(|r| (r.key.clone(), crate::notifier::notify(&to, &r.id, &r.title, &r.body).err())).collect();
            let keys: Vec<String> = went.iter().filter(|(_, e)| e.is_none()).map(|(k, _)| k.clone()).filter(|k| !k.is_empty()).collect();
            if let Ok(c) = crate::house::refresh::ctx_of(session, &data, &me, seat, now) {
                let _ = cli::rung(&c, &keys);
            }
            Landed::Rang(me, went)
        });
        if !started {
            self.home_held().ringing = back;
        }
    }

    pub(crate) fn slow_turn(&mut self) {
        let now = miknah_watch::clock::beat() / 1_000;
        if self.identities.is_none() {
            return;
        }
        if self.home_held().slow_at.is_some_and(|t| now.saturating_sub(t) < SLOW_SECS) {
            return;
        }
        self.home_held().slow_at = Some(now);
        self.papers_read();
        if self.desk.seat() == Seat::Serving {
            self.cands_read(false);
        }
        self.others_read();
    }

    fn others_read(&mut self) {
        let on = crate::house::ours::others_on(&self.desk.data);
        let me = self.desk.addr.clone();
        let Some(reg) = self.identities.as_ref().filter(|_| on) else {
            self.home_held().others.clear();
            return;
        };
        let role = miknah_vault::vault::role_of(self.desk.seat().store());
        let wanted: Vec<(String, String, String)> = reg.rows.iter().filter_map(|r| {
            let key = r.current(role)?.hex();
            (!key.eq_ignore_ascii_case(&me)).then(|| (r.id.clone(), crate::house::notice::applied::id_name_of(&r.label, r.address(role)), key))
        }).collect();
        if wanted.is_empty() {
            self.home_held().others.clear();
            return;
        }
        let mut asked = Vec::new();
        for x in wanted {
            let Ok(session) = self.desk.session.fork() else { return };
            asked.push((x, session));
        }
        let (data, seat, now) = (self.desk.data.clone(), self.desk.seat(), self.desk.pace_now());
        self.house_spawn(Kind::Others, Site::Page, false, move || {
            let count = |key: &str, session| -> Option<usize> {
                let c = crate::house::refresh::ctx_of(session, &data, key, seat, now).ok()?;
                let (open, _) = cli::open_now(&c, &miknah_cli::shared::Flags::none()).ok()?;
                Some(notes::to_handle(&open))
            };
            Landed::Others(me, asked.into_iter().filter_map(|((id, name, key), session)| Some(Other { id, name, count: count(&key, session)? })).filter(|o| o.count > 0).collect())
        });
    }
}

fn in_full(name: &str, decimals: Option<u8>, amount: &U256) -> String {
    crate::house::coin::amount(&amount.to_dec(), decimals, name)
}

fn past_of(t: &Table, r: &miknah_contracts::table::Row) -> Option<Arc<miknah_contracts::ended::Past>> {
    match &r.at {
        Stood::Ended(e) => Some(e.past.clone()),
        Stood::Stands(_) => t.more.get(&(r.chain, r.instance.to_ascii_lowercase())).map(|m| m.past.clone()),
        _ => None,
    }
}

pub(crate) fn rang(sh: &mut Shell, me: &str, went: Vec<(String, Option<String>)>) {
    if !crate::house::docs::mine(sh, me) {
        return;
    }
    let bad: Vec<String> = went.iter().filter_map(|(_, e)| e.clone()).collect();
    let h = sh.home_held();
    let tell = h.unsent_tell(went.iter().filter(|(_, e)| e.is_some()).map(|(k, _)| k.clone()).collect());
    for (k, e) in went {
        if e.is_none() {
            h.unrung.remove(&k);
            if let Some(l) = &mut h.local {
                match l.marks.iter_mut().find(|m| m.key == k) {
                    Some(m) => m.rung = true,
                    None => l.marks.push(Mark { key: k, handled: false, rung: true }),
                }
            }
        } else {
            h.unrung.insert(k);
        }
    }
    if let Some(first) = bad.first().filter(|_| tell) {
        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(Key::NtNotSent), next: String::new(), detail: Some(first.clone()) });
    }
}

impl Held {
    pub fn unsent_tell(&mut self, unsent: Vec<String>) -> bool {
        if unsent.is_empty() {
            self.unsent.clear();
            return false;
        }
        let known = self.unsent.len();
        self.unsent.extend(unsent);
        self.unsent.len() > known
    }

    pub fn again(&mut self) {
        for k in std::mem::take(&mut self.unrung) {
            self.rung.remove(&k);
        }
    }

    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        vec![("notes", Out::A(self.open.iter().map(Note::row).collect())), ("others", Out::A(self.others.iter().map(|o| Out::O(vec![("count", Out::N(o.count as u64)), ("id", Out::S(o.id.clone())), ("name", Out::S(o.name.clone()))])).collect()))]
    }
}

#[cfg(test)]
mod remind_told_tests {
    use super::Held;

    #[test]
    fn a_batch_of_reminders_that_did_not_go_out_is_told_once_until_it_changes() {
        let mut h = Held::default();
        let k = |all: &[&str]| all.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        assert!(h.unsent_tell(k(&["n1", "n2"])), "the first failure is told");
        assert!(!h.unsent_tell(k(&["n2", "n1"])), "victim: one who is told the same thing each minute his window stands open");
        assert!(h.unsent_tell(k(&["n1", "n2", "n3"])), "a new reminder in the failed batch is a change");
        assert!(!h.unsent_tell(Vec::new()), "a batch that went out says nothing");
        assert!(h.unsent_tell(k(&["n1", "n2", "n3"])), "after one went out, the next failure is told again");
    }
}
