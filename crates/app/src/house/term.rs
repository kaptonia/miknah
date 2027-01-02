use std::sync::Arc;

use miknah_cli::standing::{Dues, Landed as Fell, Standing};
use miknah_draft::change::{self, Change};
use miknah_literals::json::{read, In, Out};
use miknah_standard::chain::Live;
use miknah_standard::ladder;
use miknah_standard::order::Deal;
use miknah_standard::periods::{Period, Word};
use miknah_terms::derive::Party;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::bychain;
use crate::house::desk::Site;
use crate::house::docs::{mine, note, Args};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{number, rows, text};
use crate::house::parts::{Page, Said, Tone};
use crate::house::shell::{Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET_PAY: &str = "pay";
pub const SHEET_NOTICE: &str = "terminate";
pub const SHEET_DRAW: &str = "draw";
pub const SHEET_DUE: &str = "due";
pub const SHEET_RELEASE: &str = "release";
pub const SHEET_REGISTER: &str = "amend-register";
pub const SHEET_RESPOND: &str = "respond";
pub const SHEET_FOLLOW: &str = "follow";
pub const SHEET_SETTLE: &str = "settle";
pub const SHEET_ACCEPT: &str = "settle-view";

pub const E_MOVED: &str = miknah_term::seen::E_MOVED;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Of {
    pub chain: u64,
    pub contract: String,
}

impl Default for Of {
    fn default() -> Of {
        Of::new(0, "")
    }
}

impl Of {
    pub fn new(chain: u64, contract: &str) -> Of {
        Of { chain, contract: contract.to_ascii_lowercase() }
    }

    pub fn args(&self) -> Args {
        vec![("contract", self.contract.clone()), ("chain", self.chain.to_string())]
    }

    fn word(&self) -> String {
        format!("{}:{}", self.chain, self.contract)
    }

    fn read(s: &str) -> Option<Of> {
        let (chain, contract) = s.split_once(':')?;
        Some(Of::new(chain.parse().ok()?, contract))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Periods,
    Amendments,
    Claims,
    Judge,
    Records,
    Fees,
    Messages,
}

impl Tab {
    pub const ALL: [Tab; 8] = [Tab::Overview, Tab::Periods, Tab::Amendments, Tab::Claims, Tab::Judge, Tab::Records, Tab::Fees, Tab::Messages];

    pub const fn word(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Periods => "periods",
            Tab::Amendments => "amendments",
            Tab::Claims => "claims",
            Tab::Judge => "judge",
            Tab::Records => "records",
            Tab::Fees => "fees",
            Tab::Messages => "messages",
        }
    }

    pub fn of(word: &str) -> Tab {
        Tab::ALL.into_iter().find(|t| t.word() == word).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Contract(Of),
    Bench(Of),
    Terms(Of),
    Period(Of, u64),
    Amend(Of, u64),
    Draft(Of),
    File(Of),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Proof {
    pub dossier: Option<bool>,
    pub files: Vec<String>,
}

impl Proof {
    pub fn with(&self, due: bool) -> bool {
        self.dossier.unwrap_or(due)
    }

    pub fn args(&self, due: bool) -> Args {
        let mut out: Args = self.with(due).then(|| ("dossier", "true".to_string())).into_iter().collect();
        out.extend(self.files.iter().map(|f| ("file", f.clone())));
        out
    }

    pub fn take(&mut self, more: impl IntoIterator<Item = String>) {
        for p in more {
            if !self.files.contains(&p) {
                self.files.push(p);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filing {
    pub picks: Vec<miknah_claims::file::Pick>,
    pub proof: Proof,
}

impl At {
    pub fn of(&self) -> &Of {
        match self {
            At::Contract(k) | At::Bench(k) | At::Terms(k) | At::Period(k, _) | At::Amend(k, _) | At::Draft(k) | At::File(k) => k,
        }
    }

    pub const fn word(&self) -> &'static str {
        match self {
            At::Contract(_) => "contract",
            At::Bench(_) => "bench",
            At::Terms(_) => "terms",
            At::Period(..) => "period",
            At::Amend(..) => "amend",
            At::Draft(_) => "amend-new",
            At::File(_) => "file",
        }
    }

    pub fn id(&self) -> String {
        match self {
            At::Period(k, n) | At::Amend(k, n) => format!("{}:{n}", k.word()),
            At::Contract(k) | At::Bench(k) | At::Terms(k) | At::Draft(k) | At::File(k) => k.word(),
        }
    }

    pub fn read(kind: &str, id: &str) -> Option<At> {
        let numbered = || id.rsplit_once(':').and_then(|(k, n)| Some((Of::read(k)?, n.parse().ok()?)));
        Some(match kind {
            "contract" => At::Contract(Of::read(id)?),
            "bench" => At::Bench(Of::read(id)?),
            "terms" => At::Terms(Of::read(id)?),
            "period" => numbered().map(|(k, n)| At::Period(k, n))?,
            "amend" => numbered().map(|(k, n)| At::Amend(k, n))?,
            "amend-new" => At::Draft(Of::read(id)?),
            "file" => At::File(Of::read(id)?),
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Due {
    Advance,
    Redraw,
    Claim(u64),
    Once(u64),
    Credit(u64),
    Sweep(String),
}

impl Due {
    pub const fn verb(&self) -> &'static str {
        match self {
            Due::Advance => "advance",
            Due::Redraw => "redraw",
            Due::Claim(_) => "claim-advance",
            Due::Once(_) => "contract-claim-once",
            Due::Credit(_) => "contract-credit",
            Due::Sweep(_) => "sweep",
        }
    }

    pub const fn step(&self) -> Step {
        match self {
            Due::Advance => Step::Advance,
            Due::Redraw => Step::Redraw,
            Due::Claim(_) => Step::ClaimAdvance,
            Due::Once(_) => Step::ClaimOnce,
            Due::Credit(_) => Step::Credit,
            Due::Sweep(_) => Step::Sweep,
        }
    }

    pub fn args(&self, of: &Of) -> Args {
        let mut args = of.args();
        args.extend(match self {
            Due::Advance | Due::Redraw => None,
            Due::Claim(n) => Some(("claim", (n + 1).to_string())),
            Due::Once(n) => Some(("index", (n + 1).to_string())),
            Due::Credit(n) => Some(("period", (n + 1).to_string())),
            Due::Sweep(who) => Some(("who", who.clone())),
        });
        args
    }
}

#[derive(Clone, Debug)]
pub enum Sheet {
    Pay(Of),
    Notice(Of),
    Due { of: Of, due: Due },
    Release { of: Of, theirs: Option<String> },
    ReleaseText { text: String, title: String },
    AmendSigned { of: Of, seq: u64, title: String },
    Register { of: Of, seq: u64 },
    Event { of: Of, line: Box<miknah_contracts::record::Line> },
    Respond { of: Of, claim: u64 },
    Follow { of: Of, claim: u64 },
    Settle { of: Of, claim: u64 },
    SettleText { text: String, title: String },
    Accept { of: Of, text: String },
    Type { of: Of, at: usize },
}

#[derive(Clone)]
pub struct Held {
    pub me: String,
    pub page: Option<Page>,
    pub at: Vec<At>,
    pub tab: Tab,
    pub bench_tab: usize,
    pub looks: Vec<(Of, Result<Arc<Standing>, Said>)>,
    pub again: crate::house::docs::Asked,
    pub dues: Option<Result<Arc<Dues>, Said>>,
    pub dues_owed: bool,
    pub dues_drawn: Option<Arc<Dues>>,
    pub acted: Vec<(Of, u64)>,
    pub seg: usize,
    pub form: Option<(Of, Change, Change)>,
    pub file: Option<(Of, Filing)>,
    pub sheet: Option<Sheet>,
    pub over: Option<Of>,
    pub wish: Option<Of>,
    pub settled_in: Option<String>,
    pub party: Party,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "term::Held({:?})", self.at)
    }
}

const KEPT: usize = 4;

impl Default for Held {
    fn default() -> Held {
        Held::new()
    }
}

impl Held {
    pub fn new() -> Held {
        Held { me: String::new(), page: None, at: Vec::new(), tab: Tab::Overview, bench_tab: 0, looks: Vec::new(), again: Default::default(), dues: None, dues_owed: false, dues_drawn: None, acted: Vec::new(), seg: 0, form: None, file: None, sheet: None, over: None, wish: None, settled_in: None, party: Party::Paying }
    }

    pub fn since(&self, x: &miknah_cli::standing::Due) -> bool {
        self.acted.iter().any(|(k, beat)| *k == Of::new(x.chain, &x.instance) && *beat >= x.beat)
    }

    pub fn look(&self, k: &Of) -> Option<&Result<Arc<Standing>, Said>> {
        self.looks.iter().find(|(x, _)| x == k).map(|(_, r)| r)
    }

    pub fn stands(&self, k: &Of) -> Option<Arc<Standing>> {
        self.look(k).and_then(|r| r.as_ref().ok()).cloned()
    }

    fn keep(&mut self, k: Of, got: Result<Arc<Standing>, Said>) {
        let was = self.looks.iter().position(|(x, _)| *x == k);
        match (was, &got) {
            (Some(i), Err(_)) if self.looks[i].1.is_ok() => return,
            (Some(i), _) => drop(self.looks.remove(i)),
            _ => {}
        }
        self.looks.push((k, got));
        if self.looks.len() > KEPT {
            drop(self.looks.remove(0));
        }
    }
}

pub fn coin(s: &Standing, data: &str) -> (String, Option<u8>) {
    crate::house::papers::coin_of(s.chain, &s.deal.offer().token, data)
}

pub fn period(s: &Standing, n: u64) -> Option<(Period, Option<Fell>)> {
    let kept = s.periods.iter().find(|(p, _)| p.n == n).cloned();
    let st = &s.live.status;
    kept.or_else(|| (st.phase == 2 && !(st.last_set && n > st.last_period)).then(|| (ahead(&s.deal, &s.live, n), None)))
}

fn ahead(d: &Deal, l: &Live, n: u64) -> Period {
    let whole = |x: u128| u64::try_from(x).unwrap_or(u64::MAX);
    let dues = ladder::dues_of(d, l, n, n);
    Period { n, word: Word::Future, starts: whole(ladder::starts(d, l, n)), due_at: whole(ladder::due_at(d, l, n)), dues, standby: Some(ladder::standby(d, l, &dues)), by: None, short: None }
}

pub fn word_at(d: &Deal, l: &Live, p: &Period) -> Word {
    if p.n < l.status.settled || l.status.phase == 3 { p.word } else { miknah_standard::periods::stands(d, l, p.n) }
}

pub fn due_word(overdue: bool) -> Word {
    if overdue { Word::Overdue } else { Word::Open }
}

impl Held {
    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        let s = |x: &str| Out::S(x.to_string());
        let mut m = Vec::new();
        if let Some(Ok(d)) = &self.dues {
            let one = |x: &miknah_cli::standing::Due| Out::O(vec![("contract", s(&x.instance)), ("period", Out::N(x.row.n + 1)), ("state", s(due_word(x.overdue).word())), ("waits", Out::B(x.waits))]);
            m.push(("dues", Out::A(d.open.iter().map(one).collect())));
        }
        if let Some(at) = self.at.last() {
            let word = self.stands(at.of()).and_then(|x| match at {
                At::Contract(_) | At::Bench(_) | At::Terms(_) => Some(x.word_now(self.party).0.word()),
                At::Period(_, n) => period(&x, *n).map(|(p, _)| p.word.word()),
                At::Amend(_, seq) => x.links.iter().find(|l| l.seq == *seq).map(|l| l.stage.word()),
                At::Draft(_) | At::File(_) => Some("draft"),
            });
            m.push(("term", Out::O(vec![("form", s(at.word())), ("id", s(&at.id())), ("state", word.map_or(Out::Null, s))])));
        }
        m
    }
}

impl Shell {
    pub(crate) fn term(&mut self) -> &mut Held {
        if self.desk.held.term.me != self.desk.addr {
            self.desk.held.term = Held { me: self.desk.addr.clone(), party: crate::house::deals::party(self.desk.seat()), ..Held::new() };
        }
        &mut self.desk.held.term
    }

    pub(crate) fn term_look(&mut self, k: &Of) -> bool {
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let (k, word) = (k.clone(), k.word());
        let started = self.house_spawn(Kind::Term, Site::Page, false, move || {
            let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| miknah_cli::standing::read(&c, k.chain, &k.contract).map_err(said)).map(Arc::new);
            Landed::Term(me, k, got)
        });
        if started {
            self.term().again.sent(&word);
        }
        started
    }

    pub(crate) fn term_look_again(&mut self, k: &Of) {
        let word = k.word();
        if self.term().again.key() == word && self.term().again.wants(&word) {
            self.term_look(k);
        }
    }

    pub(crate) fn dues_read(&mut self) -> bool {
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        if me.is_empty() || seat != crate::house::shell::Seat::Paying {
            return false;
        }
        let started = self.house_spawn(Kind::Dues, Site::Page, false, move || {
            let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let part = bychain::parts(|d| Landed::Dues(me.clone(), d));
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| miknah_cli::standing::dues_by(&c, part).map_err(said)).map(Arc::new);
            Landed::Dues(me, got)
        });
        self.term().dues_owed = !started;
        started
    }

    pub(crate) fn term_go(&mut self, at: At) {
        let page = self.desk.sh.page();
        let k = at.of().clone();
        let h = self.term();
        if !matches!((&h.form, &at), (Some((x, ..)), At::Draft(y)) if x == y) {
            h.form = None;
        }
        if !matches!((&h.file, &at), (Some((x, _)), At::File(y)) if x == y) {
            h.file = None;
        }
        if h.page != page || h.at.first().is_some_and(|a| *a.of() != k) {
            h.at.clear();
        }
        if let Some(i) = h.at.iter().position(|a| *a == at) {
            h.at.truncate(i);
        } else if !matches!(h.at.last(), None | Some(At::Contract(_) | At::Terms(_))) || matches!(at, At::Contract(_)) {
            h.at.pop();
        }
        if matches!(at, At::Bench(_)) {
            h.bench_tab = 0;
        }
        h.at.push(at);
        h.page = page;
        self.term_look(&k);
    }

    pub(crate) fn term_back(&mut self, all: bool) {
        let h = self.term();
        h.at.pop();
        if all {
            h.at.clear();
        }
        h.form = None;
        h.file = None;
    }

    pub(crate) fn term_sheet(&mut self, s: Sheet) {
        let k = match &s {
            Sheet::Pay(k) | Sheet::Notice(k) | Sheet::Due { of: k, .. } | Sheet::Release { of: k, .. } | Sheet::AmendSigned { of: k, .. } | Sheet::Register { of: k, .. } | Sheet::Respond { of: k, .. } | Sheet::Follow { of: k, .. } | Sheet::Settle { of: k, .. } | Sheet::Accept { of: k, .. } => Some(k.clone()),
            Sheet::Event { .. } | Sheet::Type { .. } => None,
            Sheet::ReleaseText { .. } | Sheet::SettleText { .. } => None,
        };
        self.plan_forget();
        self.term().sheet = Some(s);
        if let Some(k) = k {
            self.term_look(&k);
        }
    }

    pub(crate) fn term_turn(&mut self, also: Option<Of>) {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return;
        }
        if self.desk.sh.page() == Some(Page::Dues) {
            self.dues_read();
        }
        self.contracts_read();
        let h = self.term();
        let shown = h.at.last().map(|a| a.of().clone());
        let over = h.over.clone();
        self.plan_again();
        if let Some(k) = over.or(also).or(shown) {
            self.term_look(&k);
        }
    }

    fn amend_propose(&mut self, a: &Act, k: &Of, draft: miknah_cli::door::Request) -> crate::house::act::Said {
        let seq = self.desk.held.term.stands(k).map(|s| s.live.head.seq + 1).ok_or_else(|| t(Key::AmNoContract))?;
        let mut args = k.args();
        args.push(("seq", seq.to_string()));
        self.propose_after(Some(draft), crate::house::company::Wait { act: a.clone(), verb: "amend-sign".into(), all: vec![args], sheet: None, chain: Some(k.chain) }, false)
    }

    pub(crate) fn amend_make(&mut self, a: &Act, k: &Of, cells: Vec<String>) -> crate::house::act::Said {
        if let Some(why) = self.write_why(Write::Local) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        let mut args = k.args();
        args.extend(cells.into_iter().map(|c| ("set", c)));
        let draft = self.asks("amend-draft", &args);
        if self.acts_for(Some(k.chain)) && self.desk.held.term.stands(k).is_some_and(|s| s.company) {
            return self.amend_propose(a, k, draft);
        }
        let sign: Vec<(u64, miknah_cli::door::Request)> = self.desk.held.term.stands(k).map(|s| s.live.head.seq + 1).into_iter().map(|seq| (seq, seq)).map(|(seq, n)| {
            let mut args = k.args();
            args.extend([("seq", n.to_string()), ("send", "true".to_string())]);
            (seq, self.asks("amend-sign", &args))
        }).collect();
        let (Ok(one), Ok(two)) = (self.desk.session.fork(), self.desk.session.fork()) else { return Err(t(Key::PinLockedTitle)) };
        let Some((seq, sign)) = sign.into_iter().next() else { return Err(t(Key::AmNoContract)) };
        let (me, act) = (self.desk.addr.clone(), a.clone());
        let started = self.house_spawn(Kind::Deal, Site::Page, true, move || {
            let run = |req, session| miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            let drafted = run(&draft, one);
            let as_shown = read(drafted.as_bytes()).is_ok_and(|v| number(&v, "seq") == seq);
            let body = if crate::house::papers::answer(&drafted).is_err() {
                drafted
            } else if as_shown {
                run(&sign, two)
            } else {
                r#"{"detail":"","ok":false,"reason":"E_AMENDMENT_STALE"}"#.to_string()
            };
            Landed::Deal(me, act, body)
        });
        Ok(if started { "起草并签" } else { "忙" }.into())
    }
}

pub(crate) fn looked(sh: &mut Shell, me: &str, k: Of, got: Result<Arc<Standing>, Said>) {
    if !mine(sh, me) {
        return;
    }
    let data = sh.desk.data.clone();
    let h = sh.term();
    if let (true, Ok(s)) = (matches!(h.at.last(), Some(At::Draft(x)) if *x == k), &got) {
        let fresh = Change::of(&s.sheet, coin(s, &data).1);
        h.form = Some(match h.form.take() {
            Some((x, typed, base)) if x == k => (x, typed.over(&base, &fresh), fresh),
            _ => (k.clone(), fresh.clone(), fresh),
        });
    }
    if h.again.key() == k.word() {
        h.again.came(got.as_ref().is_err_and(Said::unread));
    }
    let wished = h.wish.take_if(|w| *w == k).is_some();
    let found = wished && got.is_ok();
    h.keep(k, got);
    if found {
        note(sh, t(Key::KlOpened), String::new());
    }
}

pub(crate) fn dues_in(sh: &mut Shell, me: &str, got: Result<Arc<Dues>, Said>) {
    if !mine(sh, me) {
        return;
    }
    let more = got.as_ref().is_ok_and(|d| !d.read.reading.is_empty());
    let h = sh.term();
    let got = bychain::over(&h.dues, got);
    bychain::keep(&mut h.dues, got);
    if !more && std::mem::take(&mut h.dues_owed) {
        sh.dues_read();
    }
}

pub fn is_term(s: Step) -> bool {
    matches!(s, Step::Pay | Step::Credit | Step::ClaimOnce | Step::AmendMake | Step::AmendSign | Step::AmendSave | Step::AmendRegister | Step::ClaimFile | Step::ClaimPay | Step::ClaimContest | Step::ClaimFollow | Step::ClaimAdvance | Step::SettleSign | Step::SettleTake | Step::Terminate | Step::ReleaseSign | Step::Release | Step::Sweep | Step::Advance | Step::Redraw)
}

pub fn replaced_word(lead: Key, seq: u64, signed: [bool; 2], me: Party) -> Option<String> {
    let [mine, theirs] = if me == Party::Serving { signed } else { [signed[1], signed[0]] };
    let was = match (mine, theirs) {
        (false, false) => return None,
        (true, false) => Key::AmWasMine,
        (false, true) => Key::AmWasTheirs,
        (true, true) => Key::AmWasBoth,
    };
    Some(crate::fill!(lead; seq.to_string(), t(was)))
}

pub fn replaced_in(v: &In, me: Party) -> Option<String> {
    let signed = |p: Party| v.get("replaced").is_some_and(|r| rows(r, "signed").iter().any(|x| x.as_str() == Some(p.name())));
    replaced_word(Key::AmReplacedBy, number(v, "seq"), [signed(Party::Serving), signed(Party::Paying)], me)
}

fn figure(raw: &str, s: Option<&Standing>, data: &str) -> String {
    let coin = s.map(|s| coin(s, data)).unwrap_or_default();
    crate::house::coin::amount(raw, coin.1, &coin.0)
}

pub(crate) fn dealt(sh: &mut Shell, a: &Act, body: &str) {
    let k = Of::new(a.opt("chain").and_then(|c| c.parse().ok()).unwrap_or_default(), a.opt("contract").unwrap_or_default());
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    if sh.went_out(Kind::Deal) {
        let acted = &mut sh.term().acted;
        acted.retain(|(x, _)| *x != k);
        acted.push((k.clone(), miknah_watch::clock::beat()));
    }
    if let Some(s) = refused {
        if s.name == miknah_cli::stop::E_SEND_STOPPED {
            sh.stopped_said(&s);
            return;
        }
        sh.plan_again();
        if claimed_and_not_proved(a, body) {
            claims_shown(sh, &k);
            sh.desk.held.done += 1;
            sh.desk.sh.toast(Toast { head: t(Key::SuPartly), next: crate::house::docs::refused_line(&s), ..Toast::refused(&s) });
        } else if matches!(a.step, Step::Pay | Step::ClaimPay | Step::ClaimContest | Step::ClaimFollow | Step::SettleSign | Step::SettleTake | Step::Terminate | Step::Release | Step::ReleaseSign | Step::AmendRegister) {
            if s.name != E_MOVED {
                sh.desk.held.said = Some(s);
            }
        } else {
            let owed = read(body.as_bytes()).ok().map(|v| text(&v, "owed")).filter(|x| !x.is_empty() && s.name == miknah_cli::bench::E_SWEEP_REFUSED);
            let next = owed.map(|x| crate::fill!(Key::TmStillOwed; figure(&x, sh.desk.held.term.stands(&k).as_deref(), &sh.desk.data)));
            sh.desk.sh.toast(Toast { next: next.unwrap_or_default(), ..Toast::refused(&s) });
        }
        sh.term_turn(Some(k));
        return;
    }
    let v = read(body.as_bytes()).unwrap_or(In::Null);
    done(sh, a, &k, &v);
    sh.term_turn(Some(k));
}

fn claimed_and_not_proved(a: &Act, body: &str) -> bool {
    let on_chain = |v: In| (v.get("claim").is_some() || v.get("claims").is_some()) && rows(&v, "txs").iter().any(|x| matches!(text(x, "what").as_str(), "fileClaim" | "contest" | "followUp"));
    matches!(a.step, Step::ClaimFile | Step::ClaimContest | Step::ClaimFollow) && read(body.as_bytes()).is_ok_and(on_chain)
}

pub(crate) fn claims_shown(sh: &mut Shell, k: &Of) {
    let h = sh.term();
    if matches!(h.at.last(), Some(At::File(x)) if x == k) {
        h.at.pop();
        h.file = None;
    }
    h.tab = Tab::Claims;
}

pub fn outcome_word(n: u64) -> Key {
    match n {
        1 => Key::OutcomePaid,
        2 => Key::OutcomeExecuted,
        3 => Key::OrdersWordRuled,
        4 => Key::OrdersWordSettled,
        5 => Key::OutcomeLapsed,
        _ => Key::OutcomeNoJudge,
    }
}

fn outcome_of(v: &In) -> Option<Key> {
    let word = text(v, "outcome");
    (1..=6).find(|n| miknah_cli::claims::outcome(*n) == word).map(outcome_word)
}

fn done(sh: &mut Shell, a: &Act, k: &Of, v: &In) {
    let stands = sh.desk.held.term.stands(k);
    let data = sh.desk.data.clone();
    let title = stands.as_ref().map(|s| s.title.clone()).unwrap_or_default();
    let seq = || a.opt("seq").and_then(|n| n.parse().ok()).unwrap_or_else(|| number(v, "seq"));
    sh.desk.held.done += 1;
    let head = match a.step {
        Step::Pay => crate::fill!(Key::DuPaidN; a.opt("period").unwrap_or_default().to_string()),
        Step::Credit => crate::fill!(Key::TmCredited; number(v, "period").to_string()),
        Step::ClaimOnce => {
            let sum = figure(&text(v, "amount"), stands.as_deref(), &data);
            match text(v, "to").as_str() {
                _ if !text(v, "owed").is_empty() => crate::fill!(Key::TmOnceOwed; sum),
                "serving" => crate::fill!(Key::TmOnceServing; sum),
                _ => crate::fill!(Key::TmOncePaying; sum),
            }
        }
        Step::ClaimFile => {
            claims_shown(sh, k);
            t(Key::SfDone)
        }
        Step::ClaimPay => t(Key::SaPaid),
        Step::ClaimContest | Step::ClaimFollow if v.get("default").is_some() => t(Key::SaEnded),
        Step::ClaimContest => t(Key::SaContested),
        Step::ClaimFollow => t(Key::SaFollowed),
        Step::ClaimAdvance => match outcome_of(v) {
            Some(w) => crate::fill!(Key::SuEndedN; number(v, "claim").to_string(), t(w)),
            None => t(Key::Done),
        },
        Step::SettleSign => {
            sh.term().sheet = Some(Sheet::SettleText { text: text(v, "text"), title });
            t(Key::StSigned)
        }
        Step::SettleTake => t(Key::StDone),
        Step::Advance | Step::Redraw => {
            match drew_of(v) {
                None if text(v, "did") == "noJudge" => rows(v, "claims").iter().find_map(|c| Some(crate::fill!(Key::SuEndedN; number(c, "claim").to_string(), t(outcome_of(c)?)))).unwrap_or_else(|| t(Key::BeSpent)),
                None if text(v, "did") != "voided" => t(Key::Done),
                what => {
                    crate::house::deals::told(sh, what.or(Some(miknah_watch::seat::Drew::Voided)));
                    return;
                }
            }
        }
        Step::AmendMake => {
            let at = At::Amend(k.clone(), seq());
            let h = sh.term();
            h.at.pop();
            h.at.push(at);
            h.form = None;
            h.sheet = Some(Sheet::AmendSigned { of: k.clone(), seq: seq(), title });
            crate::fill!(Key::AmSignedN; seq().to_string())
        }
        Step::AmendSign => {
            sh.term().sheet = Some(Sheet::Register { of: k.clone(), seq: seq() });
            crate::fill!(Key::AmReadyN; seq().to_string())
        }
        Step::AmendSave => {
            note(sh, t(Key::AmFileSaved), text(v, "file"));
            return;
        }
        Step::AmendRegister => crate::fill!(Key::AmDoneN; seq().to_string()),
        Step::Terminate => t(Key::NoDone),
        Step::ReleaseSign => {
            sh.term().sheet = Some(Sheet::ReleaseText { text: text(v, "text"), title });
            t(Key::ReSigned)
        }
        Step::Release => match Some(text(v, "owed")).filter(|o| !o.is_empty()) {
            Some(o) => crate::fill!(Key::ReOwed; figure(&o, stands.as_deref(), &data)),
            None => t(Key::ReDone),
        },
        Step::Sweep => {
            let sum = rows(v, "items").iter().filter_map(|i| miknah_terms::u256::U256::from_dec(&text(i, "swept"))).fold(miknah_terms::u256::U256::ZERO, |x, y| ladder::plus(&x, &y));
            crate::fill!(Key::PhoneBoSweepSaid; figure(&sum.to_dec(), stands.as_deref(), &data))
        }
        _ => return,
    };
    note(sh, head, String::new());
}

fn drew_of(v: &In) -> Option<miknah_watch::seat::Drew> {
    use miknah_watch::seat::Drew;
    let on = |k: &str| v.get(k) == Some(&In::Bool(true));
    let judge = Some(text(v, "drawn")).filter(|j| !j.is_empty());
    judge.map(Drew::Judge).or_else(|| [("voided", Drew::Voided), ("noJudge", Drew::NoJudge), ("armed", Drew::Armed)].into_iter().find(|(k, _)| on(k)).map(|(_, d)| d))
}

pub fn cells_of(c: &Change, s: &Standing, data: &str, now: u64) -> Result<Vec<String>, change::Cell> {
    c.sheet(coin(s, data).1, now).map(|x| change::cells(&x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payment_read_before_one_acted_on_its_contract_is_not_offered_until_it_is_read_again() {
        let none = miknah_terms::u256::U256::ZERO;
        let row = miknah_term::pay::Row { n: 0, due: 0, dues: none, standby: none, total: none };
        let due = |beat: u64| miknah_cli::standing::Due { chain: 5, instance: "0xAA".into(), title: String::new(), token: String::new(), serving: String::new(), row, overdue: false, waits: false, beat };
        let h = Held { acted: vec![(Of::new(5, "0xaa"), 40)], ..Held::new() };
        assert!(h.since(&due(39)) && h.since(&due(40)), "victim: one who pays the same period twice while a slow chain is still read");
        assert!(!h.since(&due(41)) && !Held::new().since(&due(39)));
    }

    #[test]
    fn a_place_of_a_contract_is_named_and_found_again_by_its_name() {
        let k = Of::new(31_337, "0xAB00000000000000000000000000000000000001");
        for at in [At::Contract(k.clone()), At::Bench(k.clone()), At::Terms(k.clone()), At::Period(k.clone(), 2), At::Amend(k.clone(), 1), At::Draft(k.clone()), At::File(k.clone())] {
            assert_eq!(At::read(at.word(), &at.id()), Some(at));
        }
        assert_eq!(At::read("period", &k.word()), None, "a period with no number is no place");
        assert_eq!(At::read("elsewhere", &k.word()), None);
    }

    #[test]
    fn a_read_that_fails_leaves_what_was_read_before() {
        let mut h = Held::default();
        let k = |n: u8| Of::new(1, &format!("0x{n:040x}"));
        for n in 0..6 {
            h.keep(k(n), Err(Said::bad("E_CHAIN_UNREAD", "")));
        }
        assert_eq!((h.looks.len(), h.look(&k(0)).is_none(), h.look(&k(5)).is_some()), (KEPT, true, true));
    }
}
