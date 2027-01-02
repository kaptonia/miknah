use miknah_cli::door::Request;
use miknah_literals::json::{read, In, Out};
use miknah_vault::session::Session;

use crate::house::i18n::{self, Key};
use crate::house::parts::Said;
use crate::house::shell::Seat;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub label: String,
    pub value: String,
    pub mono: bool,
    pub moves: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub lines: Vec<Line>,
    pub refused: Option<Said>,
}

impl Shown {
    pub fn same(&self, now: &Shown) -> bool {
        let fixed = |s: &Shown| s.lines.iter().filter(|l| !l.moves).cloned().collect::<Vec<_>>();
        fixed(self) == fixed(now) && self.refused.is_none() == now.refused.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: u64,
    pub at: u64,
    pub read: u64,
    pub shown: Option<Shown>,
    pub was: Option<Shown>,
    pub asked: bool,
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

const STANDS_FOR: u64 = 120;

const READ_AGAIN: u64 = 30;

impl Card {
    pub fn fresh(now: u64) -> Card {
        Card { id: NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst), at: now, read: now, shown: None, was: None, asked: false }
    }

    pub fn ready(&self) -> bool {
        self.shown.as_ref().is_some_and(|s| s.refused.is_none())
    }

    pub fn read_due(&self) -> Option<u64> {
        match &self.shown {
            None => Some(0),
            Some(s) if s.refused.is_some() => Some(self.read.saturating_add(READ_AGAIN)),
            Some(_) => None,
        }
    }

    pub fn timed(&mut self, now: u64) -> u64 {
        if now.abs_diff(self.at) >= STANDS_FOR {
            self.at = now;
        }
        self.at
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Money(Key, &'static str),
    MoneyOf(Key, &'static str),
    When(Key, &'static str),
    Whole(Key, &'static str),
    Where(Key, &'static str),
    Party(Key, &'static str),
    Outcome(Key, &'static str),
    Count(Key, &'static str),
    Names(Key, &'static str),
    Files(Key),
    OwnEscrow,
    BothEscrow,
    Judge,
    Candidates,
    Payers,
    Terms,
    Periods,
    Claims,
    Ended,
    Net,
    Bound,
    Owed,
    First,
    Coin,
    Missing,
    Most,
    Seat,
    Txs,
    Resent,
    Release,
    Due,
    Notice,
    Other,
    Fee,
    Moves,
    Amount,
    Swap,
    Chains,
    Cost,
    Arrives,
}

struct Act {
    verb: &'static str,
    word: Key,
    rows: &'static [Of],
    warns: Option<Key>,
    nth: Option<(&'static str, Key)>,
}

const fn act(verb: &'static str, word: Key, rows: &'static [Of], warns: Option<Key>) -> Act {
    Act { verb, word, rows, warns, nth: None }
}

impl Act {
    const fn nth(self, flag: &'static str, word: Key) -> Act {
        Act { nth: Some((flag, word)), ..self }
    }
}

const ACTS: [Act; 42] = [
    act("vault-rotate", Key::IdRotate, &[Of::Where(Key::IdRotateNew, "keys.0.new"), Of::Count(Key::RoContracts, "contracts"), Of::Count(Key::RoOffers, "offers"), Of::Count(Key::RoVoid, "void"), Of::Most], Some(Key::CardRotateWarn)),
    act("offer-resign", Key::CardOfferResign, &[Of::Count(Key::UpToSign, "items"), Of::Count(Key::FlowTxs, "approvals")], Some(Key::UpStillOpen)),
    act("offer-sign", Key::CardOfferSign, &[Of::Payers, Of::Terms, Of::Candidates, Of::OwnEscrow, Of::When(Key::BoExpiry, "offers.0.expiry")], Some(Key::CardOfferSignWarn)),
    act("receipt-sign", Key::CardReceiptSign, &[Of::Judge, Of::OwnEscrow, Of::When(Key::BoExpiry, "expiry")], Some(Key::CardReceiptSignWarn)),
    act("contract-activate", Key::CardActivate, &[Of::Other, Of::Judge, Of::BothEscrow, Of::Terms, Of::Count(Key::FlowTxs, "calls"), Of::Fee], Some(Key::CardActivateWarn)),
    act("contract-credit", Key::CardCredit, &[Of::Whole(Key::CardPeriod, "period"), Of::Money(Key::CardDues, "dues"), Of::Money(Key::CardStandby, "standby"), Of::Money(Key::CardSpare, "spare")], None).nth("period", Key::CardCreditN),
    act("contract-claim-once", Key::ActClaimOnce, &[Of::Whole(Key::CardOnce, "index"), Of::Money(Key::CardAmount, "amount"), Of::Party(Key::CardTo, "to")], None),
    act("pay", Key::ActPay, &[Of::Periods, Of::Money(Key::CardTotal, "total"), Of::Where(Key::WlVault, "fund")], Some(Key::CardPayWarn)).nth("period", Key::ActPayPeriod),
    act("amend-sign", Key::CardAmendSign, &[Of::Money(Key::CardDues, "dues"), Of::Money(Key::OrdersKvBond, "deposit"), Of::Money(Key::CardBond, "bond"), Of::Net], Some(Key::CardAmendSignWarn)),
    act("amend-register", Key::ActRegister, &[Of::Money(Key::CardDues, "dues"), Of::Money(Key::OrdersKvBond, "deposit"), Of::Money(Key::CardBond, "bond"), Of::Net], Some(Key::CardAmendRegisterWarn)),
    act("claim-file", Key::ActFileClaim, &[Of::Claims, Of::Whole(Key::CardLast, "stops.lastPeriod")], Some(Key::CardClaimFileWarn)),
    act("claim-pay", Key::ActRespondPay, &[Of::Whole(Key::CardClaim, "claim"), Of::First, Of::Money(Key::CardAmount, "amount")], None).nth("claim", Key::CardClaimPayN),
    act("claim-contest", Key::CardClaimContest, &[Of::Whole(Key::CardClaim, "claim"), Of::Money(Key::OrdersKvLf, "lock"), Of::Money(Key::CardFromFund, "fromFund"), Of::When(Key::CardFollowBy, "followBy")], Some(Key::CardNoJudgeWarn)).nth("claim", Key::CardClaimContestN),
    act("claim-follow", Key::CardClaimFollow, &[Of::Whole(Key::CardClaim, "claim"), Of::Money(Key::OrdersKvLf, "lock"), Of::Money(Key::CardFromFund, "fromFund"), Of::When(Key::CardRuleBy, "ruleBy")], Some(Key::CardNoJudgeWarn)).nth("claim", Key::CardClaimFollowN),
    act("claim-advance", Key::CardClaimAdvance, &[Of::Whole(Key::CardClaim, "claim"), Of::Outcome(Key::CardOutcome, "outcome"), Of::Money(Key::CardExecuted, "executed")], Some(Key::CardWriteOffWarn)).nth("claim", Key::CardClaimAdvanceN),
    act("settle-offer", Key::CardSettleOffer, &[Of::Whole(Key::CardClaim, "claim"), Of::Money(Key::CardAmount, "amount"), Of::Money(Key::CardExecutable, "executable"), Of::When(Key::BoExpiry, "expiry")], Some(Key::CardSettleOfferWarn)),
    act("settle", Key::CardSettle, &[Of::Whole(Key::CardClaim, "claim"), Of::Money(Key::CardAmount, "amount"), Of::Money(Key::CardExecutable, "executable")], Some(Key::CardWriteOffWarn)),
    act("release-offer", Key::CardReleaseOffer, &[Of::Release], Some(Key::CardReleaseOfferWarn)),
    act("release", Key::ActRelease, &[Of::Due, Of::Release], Some(Key::CardReleaseWarn)),
    act("terminate", Key::ActTerminate, &[Of::Notice, Of::Whole(Key::CardLast, "last"), Of::When(Key::CardStops, "stops"), Of::When(Key::CardReleaseFrom, "releaseFrom")], Some(Key::CardTerminateWarn)),
    act("advance", Key::BoActAdvance, &[Of::Seat, Of::Outcome(Key::CardDid, "did"), Of::Ended, Of::Txs], None),
    act("redraw", Key::ActDraw, &[Of::Whole(Key::CardPanel, "panelSize"), Of::Whole(Key::CardDrawBlock, "drawBlock"), Of::Txs], None),
    act("sweep", Key::FlowClaim, &[Of::Owed, Of::Txs], None),
    act("commit", Key::OrdersEvidenceKey, &[Of::Names(Key::CardFiles, "files"), Of::Where(Key::CardManifest, "manifest"), Of::Where(Key::CardSealedTo, "judge")], Some(Key::CardCommitWarn)),
    act("fund-allow", Key::WlAdjust, &[Of::Where(Key::WlVault, "fund"), Of::Coin, Of::MoneyOf(Key::CardWasAmount, "was"), Of::MoneyOf(Key::CardNewAmount, "allowance"), Of::Bound], Some(Key::CardAllowWarn)),
    act("direct-resend", Key::CardResend, &[Of::Resent], None),
    act("message-evidence", Key::OrdersEvidenceKey, &[Of::Files(Key::CardFiles), Of::Where(Key::CardManifest, "manifest"), Of::Where(Key::CardSealedTo, "outbox.0.judge")], Some(Key::CardCommitWarn)),
    act("message-send", Key::MsgAgentVerb, &[], Some(Key::CardMsgSent)),
    act("message-send-file", Key::MsgAgentVerb, &[], Some(Key::CardMsgSent)),
    act("message-resend", Key::MsgAgentVerb, &[], Some(Key::CardMsgSent)),
    act("message-receiving", Key::CardMsgSwitch, &[], None),
    act("settings-messages", Key::MsgSetUpTitle, &[], Some(Key::CardMsgWarn)),
    act("wallet-send", Key::WlSend, &[Of::Amount, Of::Where(Key::CardPayTo, "to"), Of::Cost], Some(Key::CardSendWarn)),
    act("wallet-former-move", Key::CardFormerMove, &[Of::Where(Key::CardFormerFrom, "from"), Of::Moves, Of::Where(Key::CardPayTo, "address"), Of::Cost], None),
    act("wallet-swap", Key::WlSwap, &[Of::Swap, Of::Cost], None),
    act("wallet-swap-cancel", Key::CardSwapCancel, &[Of::Amount, Of::When(Key::BoExpiry, "validTo")], None),
    act("wallet-wrap", Key::WlKindWrap, &[Of::Amount, Of::Cost], None),
    act("wallet-unwrap", Key::WlKindUnwrap, &[Of::Amount, Of::Cost], None),
    act("wallet-allowance-revoke", Key::CardRevoke, &[Of::Amount, Of::Where(Key::CardTo, "spender"), Of::Cost], None),
    act("wallet-bridge", Key::XCross, &[Of::Chains, Of::Amount, Of::Count(Key::FlowTxs, "calls"), Of::Cost, Of::Arrives], None),
    act("wallet-bridge-next", Key::CardBridgeNext, &[Of::Chains, Of::Amount, Of::Cost], None),
    act("chain-add", Key::ChainDeployMissing, &[Of::Missing, Of::Count(Key::FlowTxs, "calls"), Of::Most], Some(Key::CardChainAddWarn)),
];

pub fn verbs() -> Vec<&'static str> {
    ACTS.iter().map(|a| a.verb).collect()
}

fn found(req: &Request) -> Option<(Seat, &'static Act)> {
    let (seat, verb) = miknah_cli::verbwire::split(&req.verb)?;
    Some((Seat::of(seat)?, ACTS.iter().find(|a| a.verb == verb)?))
}

pub fn action_line(req: &Request) -> String {
    let Some((_, a)) = found(req) else { return req.verb.clone() };
    match a.nth.and_then(|(flag, k)| Some((req.one(flag)?.trim(), k))) {
        Some((n, k)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => crate::fill!(k; n.to_string()),
        _ => i18n::t(a.word),
    }
}

pub(crate) fn listed(verb: &str, seat: Seat, v: &In, on: (u64, &str, &str), data: &str) -> Vec<Line> {
    let (chain, token, title) = on;
    let f = Facts { title: title.to_string(), chain, token: token.to_string(), ..Facts::default() };
    let mut lines = ACTS.iter().find(|a| a.verb == verb).map(|a| told(a, seat, v, &f, data)).unwrap_or_default();
    lines.retain(|l| l.label != i18n::t(Key::QueueColContract));
    lines
}

pub(crate) fn warned(verb: &str) -> Option<String> {
    ACTS.iter().find(|a| a.verb == verb).and_then(|a| a.warns).map(i18n::t)
}

pub fn warning(req: &Request) -> Option<String> {
    found(req).and_then(|(_, a)| a.warns).map(i18n::t)
}

#[derive(Default)]
struct Facts {
    title: String,
    chain: u64,
    token: String,
    fee: String,
    period: u64,
    notice: u64,
    other: String,
    fee_wei: String,
    seat_asked: bool,
    coin: Option<(String, u8)>,
}

fn at<'v>(v: &'v In, path: &str) -> Option<&'v In> {
    path.split('.').try_fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => v.as_arr().and_then(|a| a.get(i)),
        Err(_) => v.get(k),
    })
}

fn text(v: &In, path: &str) -> String {
    match at(v, path) {
        Some(In::Str(s)) => s.clone(),
        Some(In::Int(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn whole(v: &In, path: &str) -> Option<u64> {
    text(v, path).parse().ok()
}

fn rows<'v>(v: &'v In, path: &str) -> &'v [In] {
    at(v, path).and_then(In::as_arr).unwrap_or(&[])
}

struct Asks<'a> {
    seat: Seat,
    data: &'a str,
    who: &'a str,
    now: u64,
    session: &'a Session,
}

fn posts(verb: &str) -> bool {
    use miknah_cli::verbs_own::{Kind, BOOK};
    BOOK.iter().any(|r| r.verb == verb && r.kind == Kind::Post)
}

impl Asks<'_> {
    fn letter(&self, req: &Request, verb: &str) -> Result<Vec<Line>, Said> {
        use miknah_cli::post::ops;
        let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
        let line = |k: Key, value: String| Line { label: i18n::t(k), value, mono: false, moves: false };
        let on = req.one("on") == Some("true");
        if verb == "settings-messages" {
            return Ok(vec![line(Key::MsgNet, i18n::t(if on { Key::MsgSetUpTitle } else { Key::CardMsgOff }))]);
        }
        let c = self.ctx().ok_or_else(|| Said::bad("E_VAULT_LOCKED", ""))?;
        ops::no_company(&c).map_err(said)?;
        ops::need_on(&miknah_cli::post::host::Home::of(&c).map_err(said)?).map_err(said)?;
        let chain = req.one("chain").and_then(|x| x.parse().ok()).ok_or_else(|| Said::bad("E_ARGS", "chain"))?;
        let x = ops::Case::at(&c, chain, &req.one("contract").unwrap_or_default().to_ascii_lowercase()).map_err(said)?;
        let title = if x.facts.title.is_empty() { miknah_contracts::table::short(&x.facts.venue) } else { x.facts.title.clone() };
        let mut out = vec![line(Key::QueueColContract, title)];
        if verb == "message-receiving" {
            out.push(line(Key::CardMsgSwitch, i18n::t(if on { Key::MsgReopen } else { Key::MsgCloseKey })));
            return Ok(out);
        }
        let book = x.book().map_err(said)?;
        let stored = req.one("message").map(|id| book.entry(&id.to_ascii_lowercase()).cloned().ok_or_else(|| Said::bad("E_MSG_NO_MESSAGE", id))).transpose()?;
        let word = stored.as_ref().map_or_else(|| req.one("line").unwrap_or(miknah_cli::post::ALL), |e| miknah_cli::post::rows::line_word(&e.line));
        let on_line = x.line(word).map_err(said)?;
        let m = x.facts.members().map_err(|(n, d)| Said::bad(&n, d))?;
        let names = miknah_cli::labels::entries(&c).map_err(said)?;
        let who = |a: &str| Some(miknah_cli::post::rows::label(&names, a)).filter(|l| !l.is_empty()).unwrap_or_else(|| miknah_contracts::table::short(a));
        let to = m.parties.iter().chain(&m.judges).filter(|p| m.holds(&on_line, &p.address) && !p.address.eq_ignore_ascii_case(&x.me));
        let to: Vec<String> = to.map(|p| format!("{} \u{b7} {}", crate::house::post::words::seat_word(&miknah_casepost::post::role_word(&m, &p.address)), who(&p.address))).collect();
        out.push(line(Key::MsgOutWhich, crate::house::post::words::line_word(word)));
        out.push(line(Key::MsgAgentTo, to.join(&i18n::t(Key::ListJoin))));
        let hides = req.one("hidden") == Some("true");
        if hides {
            m.hideable(&on_line, &x.me).map_err(|r| Said::bad(r.name, r.detail))?;
        }
        if hides || stored.as_ref().is_some_and(|e| miknah_cli::post::hidden::pairs(&book, Some(&x.facts)).over(&e.letter.id_hex()).is_some()) {
            out.push(line(Key::PlCands, i18n::t(Key::HideMark)));
        }
        let words = stored.as_ref().map_or_else(|| req.one("text").unwrap_or_default().to_string(), |e| e.letter.content.clone());
        out.extend(Some(words).filter(|w| !w.is_empty()).map(|w| line(Key::MsgAgentText, w)));
        out.extend(req.one("file").map(|f| line(Key::BackupFileName, std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())));
        Ok(out)
    }

    fn body(&self, req: &Request) -> String {
        let Ok(session) = self.session.fork() else { return String::new() };
        miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session }).unwrap_or_default()
    }

    fn read(&self, verb: &str, args: &[(&str, &str)]) -> Option<In> {
        let q = crate::house::queue::Asked { data: self.data, seat: self.seat, me: self.who, now: self.now }.request(verb, args);
        read(self.body(&q).as_bytes()).ok()
    }

    fn ctx(&self) -> Option<miknah_cli::home::Ctx> {
        crate::house::refresh::ctx_of(self.session.fork().ok()?, self.data, self.who, self.seat, self.now).ok()
    }

    fn activation(&self, chain: u64, types: &[In]) -> String {
        let rungs = types.iter().map(|t| rows(t, "ladder").len() as u64).sum();
        self.ctx().and_then(|c| miknah_cli::fees::opening(&miknah_cli::send::Sending::on(&c, chain).ok()?, types.len() as u64, rungs)).unwrap_or_default()
    }

    fn facts(&self, req: &Request, v: &In) -> Facts {
        let paper = [("draft", "draft-show"), ("template", "template-show"), ("id", "offer-show")].into_iter().find_map(|(f, verb)| self.read(verb, &[("id", req.one(f)?)]));
        if let Some(p) = paper {
            let one = |k: &str| [format!("terms.{k}"), format!("template.{k}")].iter().map(|x| text(&p, x)).find(|x| !x.is_empty()).unwrap_or_default();
            let title = ["title", "theirs.text.title", "template.title", "theirs.text.template.title"].iter().map(|x| text(&p, x)).find(|x| !x.is_empty()).unwrap_or_default();
            let chain = one("chainId").parse().unwrap_or_default();
            let other = one(if self.seat == Seat::Serving { "payingKey" } else { "servingKey" });
            let fee_wei = if req.verb.ends_with("contract-activate") { self.activation(chain, rows(&p, "types")) } else { String::new() };
            return Facts { title, chain, token: one("token"), fee: one("fee"), period: one("period").parse().unwrap_or_default(), other, fee_wei, ..Facts::default() };
        }
        let (instance, chain) = (text(v, "instance"), whole(v, "chainId").or_else(|| whole(v, "fromChain")).unwrap_or_default());
        let held = self.ctx().and_then(|c| miknah_cli::book::all_kept(&c).ok()).unwrap_or_default();
        match held.iter().find(|k| k.chain == chain && k.instance.eq_ignore_ascii_case(&instance)) {
            Some(k) => {
                let t = k.deal.offer();
                Facts { title: miknah_cli::contracts::title_of(k), chain, token: t.token.clone(), fee: t.fee.to_dec(), period: t.period, notice: t.notice, ..Facts::default() }
            }
            None => Facts { chain, token: text(v, "token"), ..Facts::default() },
        }
    }
}

pub fn preview(req: &Request, data: &str, addr: &str, now: u64, session: Session) -> Shown {
    let mut asked = req.clone();
    asked.args.retain(|(k, _)| !matches!(k.as_str(), "send" | "wait" | "now"));
    asked.args.push(("now".into(), now.to_string()));
    if asked.one("address").is_none() {
        asked.args.push(("address".into(), addr.to_string()));
    }
    let who = asked.one("address").unwrap_or(addr).to_string();
    let Some((seat, a)) = found(req) else { return Shown { lines: Vec::new(), refused: Some(Said::bad("E_DOOR_UNREAD", req.verb.clone())) } };
    let asks = Asks { seat, data, who: &who, now, session: &session };
    if posts(a.verb) {
        return match asks.letter(req, a.verb) {
            Ok(lines) => Shown { lines, refused: None },
            Err(s) => Shown { lines: Vec::new(), refused: Some(s) },
        };
    }
    let body = asks.body(&asked);
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), &body);
    let Ok(v) = read(body.as_bytes()) else { return Shown { lines: Vec::new(), refused: Some(refused.unwrap_or_else(|| Said::bad(miknah_cli::deskops::underway::OUTCOME_LOST, String::new()))) } };
    let mut facts = if refused.is_some() { Facts::default() } else { asks.facts(req, &v) };
    facts.seat_asked = req.one("seat").is_some();
    let token = [text(&v, "token"), text(&v, "quote.from")].into_iter().find(|t| !native(t)).unwrap_or_else(|| facts.token.clone());
    if !token.is_empty() {
        facts.coin = asks.ctx().and_then(|c| c.decimals(facts.chain, &token).ok()).map(|d| (token, d));
    }
    let lines = if refused.is_some() { Vec::new() } else { told(a, seat, &v, &facts, data) };
    Shown { lines, refused }
}

struct Pen<'a> {
    out: Vec<Line>,
    f: &'a Facts,
    data: &'a str,
}

impl Pen<'_> {
    fn say(&mut self, k: Key, value: impl Into<String>) {
        let value = value.into();
        if !value.is_empty() {
            self.out.push(Line { label: i18n::t(k), value, mono: false, moves: false });
        }
    }

    fn mono(&mut self, k: Key, value: String) {
        if !value.is_empty() {
            self.out.push(Line { label: i18n::t(k), value, mono: true, moves: false });
        }
    }

    fn money(&self, raw: &str, token: &str) -> String {
        if raw.is_empty() {
            return String::new();
        }
        let (name, listed) = miknah_cli::book::coin(self.f.chain, token, self.data);
        let decimals = listed.or(self.f.coin.as_ref().filter(|(t, _)| t.eq_ignore_ascii_case(token)).map(|(_, d)| *d));
        crate::house::coin::amount(raw, decimals, &name)
    }

    fn any(&self, raw: &str, token: &str) -> String {
        if raw.is_empty() || !native(token) { self.money(raw, token) } else { crate::house::queue::eth(raw) }
    }

    fn sum(&self, raw: &str) -> String {
        self.money(raw, &self.f.token)
    }
}

fn time(secs: Option<u64>) -> String {
    secs.map(miknah_contracts::when::minute).unwrap_or_default()
}

fn party(word: &str) -> String {
    Seat::of(word).map_or_else(String::new, |s| i18n::t(if s == Seat::Serving { Key::IdSeatAuthor } else { Key::IdSeatGrantee }))
}

fn outcome(word: &str) -> String {
    let k = match word {
        "paid" => Key::OutcomePaid,
        "executed" => Key::OutcomeExecuted,
        "ruled" => Key::OrdersWordRuled,
        "settled" => Key::OrdersWordSettled,
        "lapsed" => Key::OutcomeLapsed,
        "noJudge" => Key::OutcomeNoJudge,
        "voided" => Key::OutcomeVoided,
        _ => return String::new(),
    };
    i18n::t(k)
}

fn told(a: &Act, seat: Seat, v: &In, f: &Facts, data: &str) -> Vec<Line> {
    let mut p = Pen { out: Vec::new(), f, data };
    let short = |x: &str| miknah_contracts::table::short(x);
    let named = if f.title.is_empty() { short(&text(v, "instance")) } else { f.title.clone() };
    p.say(Key::QueueColContract, named);
    if let Some(n) = whole(v, "seq") {
        p.say(Key::CardSeq, format!("#{n}"));
    }
    for r in a.rows.iter() {
        match *r {
            Of::Money(k, at) => p.say(k, p.sum(&text(v, at))),
            Of::MoneyOf(k, at) if miknah_cli::book::unlimited(&text(v, at)) => p.say(k, i18n::t(Key::WlUnlimited)),
            Of::MoneyOf(k, at) => p.say(k, p.money(&text(v, at), &text(v, "token"))),
            Of::When(k, at) => p.say(k, time(whole(v, at))),
            Of::Whole(k, at) => p.say(k, text(v, at)),
            Of::Where(k, at) => p.mono(k, text(v, at)),
            Of::Party(k, at) => p.say(k, party(&text(v, at))),
            Of::Outcome(k, at) => p.say(k, outcome(&text(v, at))),
            Of::Count(k, at) => p.say(k, rows(v, at).len().to_string()),
            Of::Names(k, at) => p.say(k, rows(v, at).iter().filter_map(In::as_str).collect::<Vec<_>>().join("\u{3001}")),
            Of::Files(k) => p.say(k, rows(v, "files").iter().map(|x| text(x, "name")).collect::<Vec<_>>().join("\u{3001}")),
            Of::OwnEscrow => {
                let all = if rows(v, "escrow").is_empty() { at(v, "escrow").into_iter().collect::<Vec<_>>() } else { rows(v, "escrow").iter().collect() };
                for e in all {
                    p.say(Key::CardOwnEscrow, p.sum(&text(e, seat.name())));
                }
            }
            Of::BothEscrow => {
                p.say(Key::CardServingEscrow, p.sum(&text(v, "escrow.serving")));
                p.say(Key::CardPayingEscrow, p.sum(&text(v, "escrow.paying")));
            }
            Of::Judge => p.mono(Key::PlCands, text(v, "escrow.address")),
            Of::Candidates => {
                for c in rows(v, "candidates") {
                    p.mono(Key::PlCands, text(c, "address"));
                }
            }
            Of::Payers => {
                let to: Vec<String> = rows(v, "offers").iter().map(|o| text(o, "paying")).collect();
                let open = to.iter().filter(|a| nobody(a)).count();
                for one in to.iter().filter(|a| !nobody(a)) {
                    p.mono(Key::IdSeatGrantee, one.clone());
                }
                if open > 0 {
                    p.say(Key::IdSeatGrantee, crate::fill!(Key::CardOpenOffers; open.to_string()));
                }
            }
            Of::Terms => {
                p.say(Key::CardDues, p.sum(&f.fee));
                if f.period > 0 {
                    p.say(Key::CardPeriodLong, crate::house::shown::lasts(f.period));
                }
            }
            Of::Periods => {
                for one in rows(v, "periods") {
                    let label = crate::fill!(Key::CardPeriodN; text(one, "period"));
                    let both = crate::fill!(Key::CardDuesAndStandby; p.sum(&text(one, "dues")), p.sum(&text(one, "standby")));
                    p.out.push(Line { label, value: both, mono: false, moves: false });
                }
            }
            Of::Claims => {
                for c in rows(v, "claims") {
                    p.say(Key::CardClaimType, text(c, "type"));
                    p.say(Key::CardRung, text(c, "rung"));
                    p.say(Key::CardDemand, p.sum(&text(c, "demand")));
                    p.say(Key::OrdersKvLf, p.sum(&text(c, "fee")));
                    p.say(Key::CardRespondBy, time(whole(c, "respondBy")));
                    p.say(Key::CardDefaultRung, text(c, "default"));
                }
            }
            Of::Ended => {
                for c in rows(v, "claims") {
                    let label = crate::fill!(Key::CardClaimN; text(c, "claim"));
                    let value = format!("{} · {}", outcome(&text(c, "outcome")), p.sum(&text(c, "executed")));
                    p.out.push(Line { label, value, mono: false, moves: false });
                }
            }
            Of::Net => {
                for (k, side) in [(Key::CardServingAdds, Seat::Serving), (Key::CardPayingAdds, Seat::Paying)] {
                    let raw = text(v, &format!("net.{}", side.name()));
                    match raw.strip_prefix('-') {
                        Some(back) => p.say(if side == Seat::Serving { Key::CardServingBack } else { Key::CardPayingBack }, p.sum(back)),
                        None => p.say(k, p.sum(&raw)),
                    }
                }
            }
            Of::Bound => {
                let n = rows(v, "inUse.contracts").len() + rows(v, "inUse.offers").len();
                p.say(Key::CardBound, crate::fill!(Key::CardBoundN; n.to_string()));
            }
            Of::Owed => {
                for i in rows(v, "items") {
                    p.mono(Key::CardTo, text(i, "who"));
                    p.say(Key::CardAmount, p.money(&text(i, "owed"), &text(i, "token")));
                }
            }
            Of::First => {
                let first: Vec<String> = rows(v, "periods").iter().filter_map(|n| if let In::Int(n) = n { Some(crate::fill!(Key::CardPeriodN; n.to_string())) } else { None }).collect();
                let sum = v.get("first").map(|x| p.sum(&text(x, "amount"))).filter(|x| !x.is_empty());
                p.say(Key::CardFirst, first.join(&i18n::t(Key::ListJoin)) + &sum.map(|x| format!(" \u{b7} {x}")).unwrap_or_default());
            }
            Of::Coin => {
                let token = text(v, "token");
                let label = miknah_cli::book::coin(p.f.chain, &token, p.data).0;
                let name = text(v, "tokenName");
                p.say(Key::CardCoin, if name.is_empty() || name == label { label } else { format!("{label} \u{b7} {name}") });
                p.mono(Key::CardCoinAt, token);
            }
            Of::Missing => {
                let lacks = rows(v, "missing").iter().filter_map(In::as_str).filter_map(crate::house::ours::contract_word).collect::<Vec<_>>();
                p.say(Key::ChainContracts, lacks.join(&i18n::t(Key::ListJoin)));
            }
            Of::Seat if f.seat_asked => p.say(Key::CardSeat, text(v, "seat")),
            Of::Seat => {}
            Of::Txs => p.say(Key::FlowTxs, whole(v, "networkFee.count").filter(|n| *n > 1).map(|n| crate::fill!(Key::OsTxsN; n.to_string())).unwrap_or_default()),
            Of::Most => p.say(Key::WlFee, Some(text(v, "most")).filter(|w| !w.is_empty()).map(|w| crate::fill!(Key::CardAbout; crate::house::queue::eth(&w))).unwrap_or_default()),
            Of::Resent => {
                p.mono(Key::WlHash, text(v, "was"));
                let wei = |k: &str| Some(text(v, k)).filter(|x| !x.is_empty()).map(|x| crate::house::queue::eth(&x));
                if let (Some(a), Some(b)) = (wei("fees.wasMost"), wei("fees.most")) {
                    p.say(Key::WlFee, crate::fill!(Key::QueueFeeFromTo; a, b));
                }
            }
            Of::Due => p.say(Key::CardWhen, i18n::t(if matches!(at(v, "due"), Some(In::Bool(true))) { Key::CardDue } else { Key::CardEarly })),
            Of::Notice if f.notice > 0 => p.say(Key::CardNotice, crate::house::shown::lasts(f.notice)),
            Of::Notice => {}
            Of::Other => p.mono(Key::CardOther, Some(f.other.clone()).filter(|a| !nobody(a)).unwrap_or_default()),
            Of::Fee if !f.fee_wei.is_empty() => {
                let value = crate::fill!(Key::CardAbout; crate::house::queue::eth(&f.fee_wei));
                p.out.push(Line { label: i18n::t(Key::WlFee), value, mono: false, moves: true });
            }
            Of::Fee => {}
            Of::Moves => {
                for one in rows(v, "moves") {
                    p.say(Key::CardAmount, p.any(&text(one, "amount"), &text(one, "token")));
                }
            }
            Of::Amount => {
                let token = text(v, "token");
                let raw = Some(text(v, "amount")).filter(|x| !x.is_empty()).unwrap_or_else(|| text(v, "allowance"));
                p.say(Key::CardAmount, p.any(&raw, &token));
                p.mono(Key::CardCoinAt, Some(token).filter(|t| !native(t)).unwrap_or_default());
            }
            Of::Swap => {
                let (pay, get) = (text(v, "quote.from"), text(v, "quote.to"));
                p.say(Key::SaYouPay, p.any(&text(v, "quote.amount"), &pay));
                p.say(Key::WlMinGet, p.any(&text(v, "minimum"), &get));
                if text(v, "quote.route") == "gasless" {
                    p.say(Key::GlServiceFee, p.any(&text(v, "quote.serviceFee"), &pay));
                    p.say(Key::BoExpiry, time(whole(v, "quote.validTo")));
                } else {
                    p.say(Key::WlSlip, whole(v, "quote.slippageBps").map(|b| format!("{}.{:02}%", b / 100, b % 100)).unwrap_or_default());
                    p.say(Key::WlDeadline, time(whole(v, "deadline")));
                }
            }
            Of::Chains => {
                for (k, at) in [(Key::FlowFrom, "fromChain"), (Key::FlowTo, "toChain")] {
                    p.say(k, whole(v, at).map(|c| crate::house::coin::chain_name(c, None)).unwrap_or_default());
                }
            }
            Of::Cost => p.say(Key::WlFee, Some(text(v, "fee")).filter(|w| !w.is_empty()).map(|w| crate::fill!(Key::CardAbout; crate::house::queue::eth(&w))).unwrap_or_default()),
            Of::Arrives => p.say(Key::FlowArrive, whole(v, "expectSecs").map(|n| crate::fill!(Key::CardAbout; crate::house::shown::lasts(n))).unwrap_or_default()),
            Of::Release => {
                p.say(Key::CardServingGets, p.sum(&text(v, "serving")));
                p.say(Key::CardPayingGets, p.sum(&text(v, "paying")));
                let n = rows(v, "abandons").len();
                if n > 0 {
                    p.say(Key::CardAbandons, n.to_string());
                }
            }
        }
    }
    p.out
}

fn native(token: &str) -> bool {
    token.is_empty() || token == miknah_literals::constants::FLOW_COIN_NATIVE
}

fn nobody(address: &str) -> bool {
    address.trim_start_matches("0x").bytes().all(|b| b == b'0')
}

pub fn out(req: &Request, card: Option<&Card>) -> Out {
    let shown = |s: &Shown| {
        let mut m = vec![("lines", Out::A(s.lines.iter().map(|l| Out::O(vec![("label", Out::S(l.label.clone())), ("value", Out::S(l.value.clone()))])).collect()))];
        m.extend(s.refused.as_ref().map(|r| ("refused", r.out())));
        Out::O(m)
    };
    let mut m = vec![("action", Out::S(action_line(req))), ("verb", Out::S(req.verb.clone()))];
    m.extend(card.and_then(|c| c.shown.as_ref()).map(|s| ("shown", shown(s))));
    m.extend(card.and_then(|c| c.was.as_ref()).map(|s| ("was", shown(s))));
    m.extend(warning(req).map(|w| ("warns", Out::S(w))));
    Out::O(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::i18n::Lang;
    use miknah_cli::verbs_own::{Kind, BOOK};

    #[test]
    fn every_verb_that_signs_or_sends_has_its_own_row_and_no_other_has() {
        let mut have = verbs();
        have.sort_unstable();
        let mut want: Vec<&str> = BOOK.iter().filter(|r| matches!(r.kind, Kind::Sign | Kind::Send | Kind::Post)).map(|r| r.verb).collect();
        want.sort_unstable();
        want.dedup();
        assert_eq!(have, want, "victim: one asked to approve a command by its bare name, who cannot tell a release from a payment");
    }

    fn said(verb: &str, body: &str, lang: Lang) -> Vec<Line> {
        miknah_vault::testing::fresh();
        crate::lang::set(lang);
        let a = ACTS.iter().find(|a| a.verb == verb).expect("a row");
        let f = Facts { title: "软件维护".into(), chain: 1, token: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".into(), fee: "100000000".into(), period: 2_592_000, ..Facts::default() };
        told(a, Seat::Paying, &read(body.as_bytes()).expect("json"), &f, "")
    }

    #[test]
    fn a_card_says_what_is_paid_first_how_many_are_drawn_from_who_opens_the_evidence_and_which_coin_it_is() {
        let of = |verb: &str, body: &str| said(verb, body, Lang::Zh).into_iter().skip(1).map(|l| (l.label, l.value)).collect::<Vec<_>>();
        let has = |l: &[(String, String)], k: &str, v: &str| assert!(l.iter().any(|(a, b)| a == k && b == v), "victim: one who approves without having seen {k} {v}: {l:?}");
        has(&of("claim-pay", r#"{"claim":1,"ok":true,"periods":[2,3]}"#), "先付", "第 2 期、第 3 期");
        let drawn = of("redraw", r#"{"drawBlock":812,"ok":true,"panelSize":7}"#);
        has(&drawn, "名册人数", "7");
        has(&drawn, "起算块", "812");
        has(&of("commit", r#"{"files":["a.txt"],"judge":"0x586ebabef8ef3361d7c666470cf39e96fd5a2a09","manifest":"0x01","ok":true}"#), "封给判官", "0x586ebabef8ef3361d7c666470cf39e96fd5a2a09");
        let coin = of("fund-allow", r#"{"allowance":"5","fund":"0x01","ok":true,"token":"0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48","tokenName":"USD Coin","was":"0"}"#);
        let most = of("fund-allow", &format!(r#"{{"allowance":"{}","fund":"0x01","ok":true,"token":"0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48","was":"0"}}"#, miknah_literals::units::UINT256_MAX));
        has(&most, "新额度", "不限额");
        has(&coin, "代币", "USDC \u{b7} USD Coin");
        has(&coin, "代币合约", "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48");
    }

    #[test]
    fn a_payment_shows_each_period_the_total_and_the_fund_in_the_coins_own_units() {
        let body = r#"{"fund":"0x586ebabef8ef3361d7c666470cf39e96fd5a2a09","ok":true,"periods":[{"dues":"100000000","period":1,"standby":"1000000"},{"dues":"100000000","period":2,"standby":"1000000"}],"total":"202000000"}"#;
        let l = said("pay", body, Lang::Zh);
        assert_eq!(l.len(), 5, "{l:?}");
        assert!(l[1].value.contains("100") && l[3].value.contains("202 USDC"), "victim: one who approves a payment whose sum he reads in wei: {l:?}");
        assert!(l[4].mono);
    }

    #[test]
    fn what_a_step_takes_back_is_told_from_what_it_adds() {
        let l = said("amend-sign", r#"{"bond":"0","deposit":"0","dues":"1","net":{"paying":"-5000000","serving":"3000000"},"seq":2}"#, Lang::Zh);
        let find = |k: Key| l.iter().find(|x| x.label == i18n::t(k)).map(|x| x.value.clone());
        assert_eq!((find(Key::CardSeq).as_deref(), find(Key::CardPayingBack).as_deref(), find(Key::CardServingAdds).as_deref()), (Some("#2"), Some("5 USDC"), Some("3 USDC")));
    }

    #[test]
    fn a_card_kept_longer_than_two_minutes_is_figured_at_the_time_it_is_approved() {
        let mut c = Card::fresh(100);
        assert_eq!((c.timed(219), c.timed(220)), (100, 220));
        assert!(!c.ready(), "nothing is approved before its figures are read");
        c.shown = Some(Shown { lines: Vec::new(), refused: Some(Said::bad("E_FUND_SHORT", "")) });
        assert!(!c.ready(), "victim: one who approves what the contract will refuse");
        assert_eq!(c.read_due(), Some(130), "victim: one whose node was away for a moment and who could only decline");
        c.shown = Some(Shown { lines: Vec::new(), refused: None });
        assert_eq!((c.ready(), c.read_due()), (true, None));
    }
}
