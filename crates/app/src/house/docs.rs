use std::collections::BTreeMap;
use std::sync::Arc;

use miknah_claims::outbox;
use miknah_cli::offers::{Kin, Looked};
use miknah_link::payload::Payload;
use miknah_literals::json::{read, In};
use miknah_store::record::Kind as Paper;
use miknah_terms::compose;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{answer, rows, text};
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Seat, Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET_SIGN: &str = "offer-send";
pub const SHEET_ACTIVATE: &str = "activate";
pub const SHEET_RECEIPT: &str = "receipt";
pub const SHEET_COMMIT: &str = "commit";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Draft(String),
    Offer(String),
    Sent(String),
    Batch,
    Imports,
    Updates(String),
}

impl At {
    pub fn id(&self) -> &str {
        match self {
            At::Draft(id) | At::Offer(id) | At::Sent(id) | At::Updates(id) => id,
            At::Batch | At::Imports => "",
        }
    }

    pub fn word(&self) -> &'static str {
        match self {
            At::Draft(_) => "draft",
            At::Offer(_) => "offer",
            At::Sent(_) => "sent",
            At::Batch => "batch",
            At::Imports => "imports",
            At::Updates(_) => "updates",
        }
    }

    pub fn of(kind: &str, id: &str) -> Option<At> {
        Some(match kind {
            "draft" => At::Draft(id.into()),
            "offer" => At::Offer(id.into()),
            "sent" => At::Sent(id.into()),
            "batch" => At::Batch,
            "imports" => At::Imports,
            "updates" => At::Updates(id.into()),
            _ => return None,
        })
    }

    const fn paper(&self) -> Paper {
        match self {
            At::Draft(_) => Paper::Draft,
            At::Offer(_) => Paper::OfferReceived,
            At::Sent(_) | At::Batch | At::Imports | At::Updates(_) => Paper::Offer,
        }
    }
}

#[derive(Clone)]
pub struct Doc {
    pub at: At,
    pub title: String,
    pub body: String,
    pub compliance: String,
    pub file: String,
    pub bytes: u64,
    pub came: u64,
    pub fields: Vec<(String, String)>,
    pub payload: Payload,
    pub kin: Kin,
    pub seen: Option<Arc<Looked>>,
}

impl Doc {
    pub fn field(&self, k: &str) -> Option<&str> {
        self.fields.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }

    fn read(c: &miknah_cli::home::Ctx, at: At) -> Result<Doc, Said> {
        use miknah_cli::{book, drafts, offers};
        let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
        let r = book::get(c, at.paper(), at.id()).map_err(said)?;
        let p = drafts::payload_of(c, &r).map_err(said)?;
        let cells = compose::cells_of(&p.payload.document).map_err(|f| Said::bad(f.token.name(), ""))?;
        let word = |k: &str| compose::text_in(&cells, k).unwrap_or_default().to_string();
        let title = word("title");
        let lang = crate::house::papers::tongue();
        let file = if matches!(at, At::Draft(_)) { miknah_file::names::draft(lang, &title, "") } else { miknah_file::names::offer(lang, &title, "", "") };
        let kin = if matches!(at, At::Draft(_)) { Kin::default() } else { offers::kin_of(c, &r, &p.payload).map_err(said)? };
        Ok(Doc { at, body: word("body"), compliance: word("compliance_md"), file, bytes: p.bytes.len() as u64, came: r.created, fields: r.fields.clone(), payload: p.payload, kin, seen: None, title })
    }
}

const AGAIN_MS: u64 = 5_000;
const AGAIN_MOST_MS: u64 = 60_000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asked {
    key: String,
    lost: Option<u64>,
    tries: u32,
}

impl Asked {
    pub fn key(&self) -> &str {
        &self.key
    }

    fn waits(&self) -> u64 {
        AGAIN_MS.saturating_mul(1 << self.tries.min(4)).min(AGAIN_MOST_MS)
    }

    fn wants_at(&self, key: &str, now: u64) -> bool {
        self.key != key || self.lost.is_some_and(|at| now.saturating_sub(at) >= self.waits())
    }

    pub fn wants(&self, key: &str) -> bool {
        self.wants_at(key, miknah_watch::clock::beat())
    }

    pub fn sent(&mut self, key: &str) {
        let tries = if self.key == key && self.lost.is_some() { self.tries + 1 } else { 0 };
        *self = Asked { key: key.to_string(), lost: None, tries };
    }

    pub fn came(&mut self, unread: bool) {
        self.lost = unread.then(miknah_watch::clock::beat);
        if !unread {
            self.tries = 0;
        }
    }

    pub fn clear(&mut self) {
        *self = Asked::default();
    }

    pub fn due(&self) -> Option<u64> {
        let gone = miknah_watch::clock::beat().saturating_sub(self.lost?);
        (gone < self.waits() + 2_000).then(|| self.waits().saturating_sub(gone).div_ceil(1_000))
    }
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub key: String,
    pub got: Result<In, Said>,
    pub purse: Option<(String, String)>,
}

fn figure(raw: &str, coin: &(String, Option<u8>)) -> String {
    crate::house::coin::amount(raw, coin.1, &coin.0)
}

#[derive(Clone, Debug, Default)]
pub struct Asking {
    key: String,
    pub asked: Asked,
    pub plan: Option<Plan>,
}

const PLANS_KEPT: usize = 4;

impl Plan {
    pub fn lack(&self, coin: &(String, Option<u8>), theirs: &str) -> Option<String> {
        let s = self.got.as_ref().err()?;
        Some(match &self.purse {
            Some((fund, _)) if !theirs.is_empty() && fund.eq_ignore_ascii_case(theirs) => t(Key::OsServingShort),
            Some((_, short)) if !short.is_empty() => crate::fill!(Key::OsShort; figure(short, coin)),
            Some(_) => t(Key::OsOutside),
            None => refused_line(s),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub id: String,
    pub title: String,
    pub until: u64,
    pub args: Vec<(String, String)>,
    pub made: Vec<String>,
    pub left: Vec<String>,
    pub why: Option<Said>,
    pub all: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Payer {
    pub key: String,
    pub fund: String,
    pub registered: bool,
}

#[derive(Clone, Debug)]
pub enum Sheet {
    Signed(String),
    Activated(Box<Activated>),
    RcptOut { text: String, title: String },
    Receipt { id: String, title: String, by: Payer },
    RcptView { instance: String, chain: u64, paying: String, title: String },
    ImportBad { name: String, bytes: u64, refused: miknah_file::refusal::Refusal },
    PasteText { text: String },
    Commit { chain: u64, contract: String, only: bool, claim: Option<usize> },
    EvOpen { chain: u64, contract: String, manifest: String },
    Delivery { chain: u64, contract: String, manifest: String },
    Seal { chain: u64, contract: String, manifest: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dossier {
    Kept { at: outbox::At, manifest: String },
    NotSent(Said),
}

impl Dossier {
    fn of(o: &In) -> Dossier {
        match outbox::At::heard(&text(o, "state"), &text(o, "why"), &text(o, "whyName")) {
            Some(at) => Dossier::Kept { at, manifest: text(o, "manifest") },
            None => Dossier::NotSent(Said::bad(&text(o, "why"), text(o, "detail"))),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Activated {
    pub title: String,
    pub instance: String,
    pub chain: u64,
    pub state: String,
    pub gives_pack: bool,
    pub dossier: Option<Dossier>,
    pub again: Vec<(String, String)>,
    pub receipt: String,
    pub undrawn: Option<String>,
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub at: Vec<At>,
    pub doc: Option<Doc>,
    pub lost: Option<Said>,
    pub cands: BTreeMap<String, Vec<String>>,
    pub pick: BTreeMap<String, u64>,
    pub plans: Vec<Asking>,
    pub look: Asked,
    pub batch: Batch,
    pub came: crate::house::came::Held,
    pub evidence: crate::house::evidence::Held,
    pub sheet: Option<Sheet>,
    pub fees: Vec<In>,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "docs::Held({:?})", self.at)
    }
}

pub type Args = Vec<(&'static str, String)>;

pub fn plan_key(verb: &str, args: &Args) -> String {
    std::iter::once(verb.to_string()).chain(args.iter().map(|(k, v)| format!("{k}={v}"))).collect::<Vec<_>>().join("\u{1f}")
}

pub fn cand_why(word: &str) -> String {
    use miknah_cands::fit::Why;
    use miknah_cands::state::State;
    if let Some(s) = State::of_word(word) {
        return t(crate::house::cands::state_word(s));
    }
    let known = Why::OWN.into_iter().find(|w| w.word() == word);
    t(match known {
        Some(Why::CovenantMoved) => Key::CwCovenant,
        Some(Why::QuoteMoved) => Key::CwQuote,
        Some(Why::QuoteWithdrawn) => Key::CwWithdrawn,
        Some(Why::QuoteNone) => Key::TpNoQuoteHere,
        Some(Why::JudgeParty) => Key::CwParty,
        Some(Why::GuildParty) => Key::HnGuildParty,
        Some(Why::FeedUnlisted) => Key::HnFeed,
        Some(Why::OverCap) => Key::CwCap,
        Some(Why::NoMember) => Key::CwMembers,
        Some(Why::NoDocument) => Key::ErrECANDSNODOCUMENT,
        _ => Key::SetNotRead,
    })
}

pub fn heavy_word(part: &str) -> Key {
    match part {
        "members" => Key::OsFewerMembers,
        "rungs" => Key::OsFewerRungs,
        _ => Key::OsFewerTypes,
    }
}

pub fn refused_line(s: &Said) -> String {
    let lang = crate::lang::lang();
    match s.name.as_str() {
        "E_OFFER_CAND_OUT" | "E_OFFER_NONE_CHOOSABLE" => s.detail.rsplit(':').next().map_or_else(|| crate::house::refusal::line(lang, &s.name, &s.detail), cand_why),
        "E_OFFER_GAS_OVER" => t(heavy_word(&s.detail)),
        _ => crate::house::refusal::line(lang, &s.name, &s.detail),
    }
}

impl Shell {
    pub(crate) fn docs(&mut self) -> &mut Held {
        if self.desk.held.docs.me != self.desk.addr {
            self.desk.held.docs = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.docs
    }

    fn ctx_parts(&self) -> Option<(miknah_vault::session::Session, String, String, Seat, u64)> {
        let session = self.desk.session.fork().ok()?;
        Some((session, self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now()))
    }

    pub(crate) fn doc_go(&mut self, at: At) -> bool {
        if self.desk.sh.page() != Some(crate::house::parts::Page::Papers) {
            self.go_page_now(Some(crate::house::parts::Page::Papers));
            self.term_back(true);
        }
        self.paper_leave();
        self.papers().open = None;
        let h = self.docs();
        if h.at.last() != Some(&at) {
            h.at.retain(|x| *x != at);
            h.at.push(at.clone());
        }
        if matches!(at, At::Batch | At::Imports | At::Updates(_)) {
            return true;
        }
        if h.doc.as_ref().is_none_or(|d| d.at != at) {
            h.doc = None;
            h.plans.clear();
            h.look.clear();
        }
        h.lost = None;
        self.doc_read(at)
    }

    pub(crate) fn doc_back(&mut self, all: bool) {
        let h = self.docs();
        h.at.pop();
        if all {
            h.at.clear();
        }
        (h.doc, h.lost) = (None, None);
        h.plans.clear();
        match h.at.last().cloned() {
            Some(at) => drop(self.doc_go(at)),
            None => drop(self.papers_read()),
        }
    }

    pub(crate) fn doc_unread(&mut self) {
        let h = self.docs();
        let at = h.at.last().filter(|a| !matches!(a, At::Batch | At::Imports | At::Updates(_)) && h.doc.is_none() && h.lost.is_none()).cloned();
        if let Some(at) = at {
            self.doc_read(at);
        }
    }

    fn doc_read(&mut self, at: At) -> bool {
        let Some((session, data, me, seat, now)) = self.ctx_parts() else { return false };
        self.house_spawn(Kind::Docs, Site::Page, false, move || {
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| Doc::read(&c, at.clone())).map(Box::new);
            Landed::Doc(me, at, got)
        })
    }

    pub(crate) fn doc_look(&mut self) -> bool {
        let Some(d) = self.docs().doc.clone().filter(|d| matches!(d.at, At::Offer(_) | At::Sent(_))) else { return false };
        let Some((session, data, me, seat, now)) = self.ctx_parts() else { return false };
        let id = d.at.id().to_string();
        let (k, at) = (id.clone(), d.at.clone());
        let started = self.house_spawn(Kind::Docs, Site::Page, false, move || {
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| {
                let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
                let (r, p) = miknah_cli::offers::one(&c, &id).map_err(said)?;
                Ok(miknah_cli::offers::looked(&c, &r, &p))
            });
            match got {
                Ok(l) => Landed::Looked(me, id, Arc::new(l)),
                Err(s) => Landed::Doc(me, at, Err(s)),
            }
        });
        if started {
            self.docs().look.sent(&k);
        }
        started
    }

    pub(crate) fn doc_look_again(&mut self, id: &str) {
        if self.docs().look.key() == id && self.docs().look.wants(id) {
            self.doc_look();
        }
    }

    pub(crate) fn plan(&mut self, verb: &'static str, args: &Args) -> bool {
        let key = plan_key(verb, args);
        if self.docs().plans.iter().any(|p| p.key == key && !p.asked.wants(&key)) {
            return false;
        }
        let Some((session, _, me, ..)) = self.ctx_parts() else { return false };
        let req = self.asks(verb, args);
        let k = key.clone();
        let started = self.house_spawn(Kind::Plan, Site::Page, false, move || {
            let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            Landed::Plan(me, k, body)
        });
        if started {
            let plans = &mut self.docs().plans;
            let mut one = plans.iter().position(|p| p.key == key).map(|i| plans.remove(i)).unwrap_or_default();
            one.asked.sent(&key);
            plans.push(Asking { key, ..one });
            let over = plans.len().saturating_sub(PLANS_KEPT);
            plans.drain(..over);
        }
        started
    }

    pub(crate) fn planned_for(&self, verb: &str, args: &Args) -> Option<&Plan> {
        let key = plan_key(verb, args);
        self.desk.held.docs.plans.iter().find(|p| p.key == key)?.plan.as_ref()
    }

    pub(crate) fn plan_again(&mut self) {
        self.docs().plans.iter_mut().for_each(|p| p.asked.clear());
    }

    pub(crate) fn plan_forget(&mut self) {
        self.docs().plans.clear();
    }

    pub(crate) fn deal(&mut self, act: Act, verb: &str, args: Args, sheet: Option<&'static str>, chain: Option<u64>) -> crate::house::act::Said {
        if let Some(why) = self.write_why(chain.map_or(Write::Local, Write::Chain)) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        if self.proposes(&act, verb, &args, chain) {
            return self.propose(act, verb, args, sheet, chain, false);
        }
        let (session, _, me, ..) = self.ctx_parts().ok_or_else(|| t(Key::PinLockedTitle))?;
        let req = self.asks(verb, &args);
        self.desk.held.said = None;
        let name = act.step.name();
        let started = self.house_spawn(Kind::Deal, sheet.map_or(Site::Page, Site::Sheet), true, move || {
            let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            Landed::Deal(me, act, body)
        });
        Ok(if started { name } else { "忙" }.to_string())
    }

    pub(crate) fn deal_stop(&self) -> Option<&Arc<miknah_cli::stop::Stop>> {
        self.desk.stops.iter().find(|(k, ..)| *k == Kind::Deal).map(|(_, _, s)| s).filter(|_| self.tasks.in_flight(Kind::Deal))
    }
}

pub(crate) fn note(sh: &mut Shell, head: String, next: String) {
    sh.desk.sh.toast(Toast { tone: Tone::Note, head, next, detail: None });
}

pub(crate) fn mine(sh: &Shell, me: &str) -> bool {
    me.eq_ignore_ascii_case(&sh.desk.addr)
}

pub(crate) fn read_in(sh: &mut Shell, me: &str, at: &At, got: Result<Box<Doc>, Said>) {
    if !mine(sh, me) || sh.docs().at.last() != Some(at) {
        return;
    }
    let h = sh.docs();
    match got {
        Ok(d) if h.at.last() == Some(&d.at) => {
            let seen = h.doc.take().filter(|x| x.at == d.at).and_then(|x| x.seen);
            h.doc = Some(Doc { seen, ..*d });
            sh.doc_look();
        }
        Ok(_) => {}
        Err(s) if h.doc.is_none() => h.lost = Some(s),
        Err(s) => sh.desk.sh.toast(Toast::refused(&s)),
    }
}

pub(crate) fn looked_in(sh: &mut Shell, me: &str, id: &str, got: Arc<Looked>) {
    if !mine(sh, me) {
        return;
    }
    let h = sh.docs();
    let Some(d) = h.doc.as_mut().filter(|d| d.at.id() == id) else { return };
    let lost = got.got.as_ref().err().is_some_and(|e| Said::bad(e.token(), "").unread()) || got.fits.iter().any(|f| matches!(f, miknah_cands::fit::Fit::Unread(_)));
    h.look.came(lost);
    if d.kin.contract.is_none() {
        d.kin.contract = got.contract.clone();
    }
    d.seen = Some(got);
    sh.plan_again();
}

pub(crate) fn planned(sh: &mut Shell, me: &str, key: &str, body: &str) {
    if mine(sh, me) && sh.docs().plans.iter().any(|p| p.key == key) {
        let got = answer(body);
        let h = sh.docs();
        let Some(one) = h.plans.iter_mut().find(|p| p.key == key) else { return };
        one.asked.came(got.as_ref().is_err_and(Said::unread));
        if let Ok(v) = &got {
            let fees = rows(v, "fees");
            if h.fees.is_empty() {
                h.fees = fees.to_vec();
            }
        }
        let v = read(body.as_bytes()).ok().filter(|_| got.as_ref().is_err_and(|s| matches!(s.name.as_str(), "E_FUND_SHORT" | "E_FUND_ALLOWANCE")));
        let purse = v.map(|v| (text(&v, "fund"), text(&v, "short")));
        one.plan = Some(Plan { key: key.to_string(), got, purse });
    }
}

pub fn signed_ids(v: &In) -> Vec<String> {
    rows(v, "offers").iter().map(|o| text(o, "id")).filter(|x| !x.is_empty()).collect()
}

pub(crate) fn dealt(sh: &mut Shell, me: &str, a: &Act, body: &str) {
    if !mine(sh, me) {
        return;
    }
    sh.funds_forget(false);
    if crate::house::term::is_term(a.step) {
        crate::house::term::dealt(sh, a, body);
        return;
    }
    let got = read(body.as_bytes()).ok();
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    sh.plan_again();
    if crate::house::keys::is_keys(a.step) {
        crate::house::keys::dealt(sh, a, body);
        return;
    }
    match a.step {
        Step::OfferSign => signed_in(sh, a, got.as_ref(), refused),
        Step::MsgEvidence => crate::house::post::evidence_in(sh, a, refused),
        Step::EvidenceSend | Step::EvidenceSeal => crate::house::evidence::sent_in(sh, a, got.as_ref(), refused),
        _ => match refused {
            Some(s) => refused_in(sh, a, s),
            None => done_in(sh, a, &got.unwrap_or(In::Null)),
        },
    }
    if a.step != Step::EvidenceSeal {
        sh.papers_read();
    }
}

fn refused_in(sh: &mut Shell, a: &Act, s: Said) {
    if s.name == miknah_cli::stop::E_SEND_STOPPED {
        sh.stopped_said(&s);
        return;
    }
    if matches!(a.step, Step::Activate | Step::ReceiptSign | Step::TextIn | Step::DocsSave | Step::ComplaintWrite) {
        sh.desk.held.said = Some(s);
        return;
    }
    sh.desk.sh.toast(Toast::refused(&s));
}

fn done_in(sh: &mut Shell, a: &Act, v: &In) {
    let title = sh.docs().doc.as_ref().map(|d| d.title.clone()).unwrap_or_default();
    match a.step {
        Step::OfferSave => {
            let files = rows(v, "files");
            let n = files.len();
            let head = if n > 1 { crate::fill!(Key::DrFileSaved; n.to_string()) } else { t(Key::OsFileSaved) };
            if let Some(Sheet::Signed(_)) = sh.docs().sheet {
                sh.docs().sheet = None;
            }
            sh.desk.held.done += 1;
            note(sh, head, files.first().map(|f| text(f, "file")).unwrap_or_default());
            if let Some(at) = sh.docs().at.last().cloned().filter(|x| matches!(x, At::Sent(_))) {
                sh.doc_read(at);
            }
        }
        Step::DocTemplate => note(sh, t(Key::OfSavedTpl), text(v, "title")),
        Step::ReceiptSign => {
            sh.desk.held.done += 1;
            sh.docs().sheet = Some(Sheet::RcptOut { text: text(v, "receiptText"), title });
            note(sh, t(Key::RcSigned), String::new());
        }
        Step::TextIn => {
            sh.desk.held.done += 1;
            let id = text(v, "id");
            let named = sh.docs().doc.as_ref().filter(|d| d.at.id() == id).map(|d| d.title.clone());
            let held = sh.papers().lists.sent.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| rows(v, "offers").iter().find(|o| text(o, "id") == id).map(|o| text(o, "title")));
            sh.docs().sheet = Some(Sheet::Receipt { title: named.or(held).unwrap_or_default(), id, by: Payer { key: text(v, "paying"), fund: text(v, "payingFund"), registered: text(v, "consent") == "consent" } });
        }
        Step::Activate => activated_in(sh, a, v, title),
        Step::PackSave => note(sh, t(Key::AcPackSaved), text(v, "file")),
        Step::DocsSave | Step::ComplaintWrite => crate::house::export::wrote(sh, a, v),
        _ => {}
    }
}

fn activated_in(sh: &mut Shell, a: &Act, v: &In, title: String) {
    let id = a.opt("id").unwrap_or_default().to_string();
    let gives_pack = sh.docs().doc.as_ref().is_some_and(|d| d.at == At::Offer(id.clone()) && !d.payload.terms.names_paying());
    let dossier = rows(v, "outbox").first().map(Dossier::of);
    let undrawn = v.get("redraw").map(|r| text(r, "why")).filter(|w| !w.is_empty());
    let title = if title.is_empty() { a.opt("title").unwrap_or_default().to_string() } else { title };
    sh.desk.held.done += 1;
    let pending = text(v, "state") == miknah_cli::book::PENDING;
    note(sh, t(if pending { Key::AcSent } else { Key::AcDone }), String::new());
    sh.docs().sheet = Some(Sheet::Activated(Box::new(Activated { title, instance: text(v, "instance"), chain: crate::house::papers::number(v, "chainId"), state: text(v, "state"), gives_pack, dossier, again: a.args.clone(), receipt: String::new(), undrawn })));
    sh.docs().pick.remove(&id);
    if let Some(at) = sh.docs().at.last().cloned().filter(|x| matches!(x, At::Offer(_) | At::Sent(_))) {
        sh.doc_read(at);
    }
}

fn signed_in(sh: &mut Shell, a: &Act, got: Option<&In>, refused: Option<Said>) {
    let ids = got.map(signed_ids).unwrap_or_default();
    let batch = got.map(|v| text(v, "batch")).unwrap_or_default();
    if ids.is_empty() {
        let Some(s) = refused else { return };
        if s.name == miknah_cli::stop::E_SEND_STOPPED && sh.docs().batch.all == 0 {
            sh.stopped_said(&s);
            return;
        }
        if sh.docs().batch.all > 0 && sh.docs().at.last() == Some(&At::Batch) {
            sh.docs().batch.why = Some(s);
            return;
        }
        if s.name == "E_OFFER_FEES_MOVED" {
            sh.plan_again();
        }
        sh.desk.held.said = Some(s);
        return;
    }
    sh.desk.held.done += 1;
    let many = sh.docs().batch.all > 1;
    let h = sh.docs();
    if many {
        let b = &mut h.batch;
        let n = ids.len().min(b.left.len());
        b.left.drain(..n);
        b.made.extend(ids);
        if !batch.is_empty() {
            b.id = batch;
        }
        b.why = refused;
        if b.left.is_empty() {
            let all = b.all;
            note(sh, crate::fill!(Key::BtSignedN; all.to_string()), String::new());
        }
        return;
    }
    if let Some(d) = a.opt("draft") {
        h.cands.remove(d);
    }
    h.sheet = Some(Sheet::Signed(ids[0].clone()));
    note(sh, t(Key::OsSigned), String::new());
    if let Some(at) = sh.docs().at.last().cloned().filter(|x| matches!(x, At::Draft(_))) {
        sh.doc_read(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_not_read_is_asked_again_later_and_ever_less_often() {
        let mut a = Asked::default();
        assert!(a.wants_at("x", 0));
        a.sent("x");
        assert!(!a.wants_at("x", u64::MAX) && a.wants_at("y", 0), "asked and not yet back");
        a.came(false);
        assert!(!a.wants_at("x", u64::MAX) && a.due().is_none(), "what was answered is not asked again");
        let mut waits = Vec::new();
        for _ in 0..6 {
            a.came(true);
            let at = a.lost.expect("lost");
            assert!(!a.wants_at("x", at + a.waits() - 1) && a.wants_at("x", at + a.waits()), "victim: one whose sheet stays dead until he closes it");
            waits.push(a.waits());
            a.sent("x");
        }
        assert_eq!(waits, [5_000, 10_000, 20_000, 40_000, 60_000, 60_000]);
        a.sent("y");
        a.came(true);
        assert_eq!(a.waits(), 5_000);
        assert!(Said::bad("E_CHAIN_ENDPOINT", "").unread() && !Said::bad("E_FUND_SHORT", "").unread());
    }
}
