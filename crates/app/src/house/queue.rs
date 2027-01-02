use miknah_cli::door::Request;
use miknah_cli::home::Ctx;
use miknah_cli::send::{field, sent_by, INCLUDED, LOST, REVERTED, SUBMITTED, VOID};
use miknah_literals::json::Out;
use miknah_store::record::Record;

use crate::house::action::Action as Step;
use crate::house::i18n::{self, Key};
use crate::house::parts::Said;
use crate::house::shell::Seat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Waiting,
    Lost,
    Reverted,
    Unrecorded,
    Landed,
    Voided,
}

impl State {
    pub const fn name(self) -> &'static str {
        match self {
            State::Waiting => "waiting",
            State::Lost => "lost",
            State::Reverted => "reverted",
            State::Unrecorded => "unrecorded",
            State::Landed => "landed",
            State::Voided => "voided",
        }
    }

    pub const fn pill(self) -> Key {
        match self {
            State::Waiting => Key::QueueWaiting,
            State::Lost => Key::LostHead,
            State::Reverted => Key::QueueDidNothing,
            State::Unrecorded => Key::QueueUnrecorded,
            State::Landed => Key::MsgEvOnChain,
            State::Voided => Key::QueueVoided,
        }
    }

    pub const fn listed(self) -> bool {
        !matches!(self, State::Landed | State::Voided)
    }

    fn of_word(word: &str) -> State {
        match word {
            INCLUDED => State::Landed,
            REVERTED => State::Reverted,
            VOID => State::Voided,
            LOST => State::Lost,
            _ => State::Waiting,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub tx: String,
    pub what: String,
    pub contract: Option<String>,
    pub period: Option<u64>,
    pub title: Option<String>,
    pub to: String,
    pub from: String,
    pub nonce: Option<u64>,
    pub chain: u64,
    pub block: Option<u64>,
    pub state: State,
    pub judged: bool,
    pub replaced: bool,
}

impl Row {
    pub fn of(r: &Record, me: &str) -> Option<Row> {
        Some(Row {
            tx: format!("0x{}", r.id.trim_start_matches("0x")),
            what: field(r, "what").unwrap_or_default().to_string(),
            contract: field(r, "contract").filter(|c| !c.is_empty()).map(str::to_string),
            period: field(r, "period").and_then(|n| n.parse().ok()),
            title: None,
            to: field(r, "to").unwrap_or_default().to_string(),
            from: sent_by(r, me).to_string(),
            nonce: field(r, "nonce").and_then(|n| n.parse().ok()),
            chain: field(r, "chain").and_then(|n| n.parse().ok())?,
            block: field(r, "block").and_then(|n| n.parse().ok()),
            state: State::of_word(field(r, "state").unwrap_or(SUBMITTED)),
            judged: false,
            replaced: field(r, miknah_cli::send::REPLACED).is_some(),
        })
    }

    pub fn after(self, was: &[Row]) -> Row {
        let known = was.iter().find(|w| w.judged && w.tx == self.tx).filter(|_| !self.judged && self.state == State::Waiting);
        match known {
            Some(w) => Row { state: w.state, block: w.block, judged: true, ..self },
            None => self,
        }
    }

    pub fn listed(&self) -> bool {
        self.state.listed() && !(self.replaced && matches!(self.state, State::Waiting | State::Lost))
    }

    pub fn out(&self) -> Out {
        let mut m = vec![("chain", Out::N(self.chain)), ("state", Out::S(self.state.name().to_string())), ("to", Out::S(self.to.clone())), ("tx", Out::S(self.tx.clone())), ("what", Out::S(self.what.clone()))];
        m.extend(self.contract.as_ref().map(|c| ("contract", Out::S(c.clone()))));
        m.extend(self.nonce.map(|n| ("nonce", Out::N(n))));
        m.extend(self.block.map(|n| ("block", Out::N(n))));
        Out::O(m)
    }
}

const WORDS: [(&str, Key, Key); 40] = [
    ("approve", Key::WlKindApprove, Key::DoingApprove),
    ("consent", Key::ActConsent, Key::DoingConsent),
    ("acceptFunding", Key::ActAcceptFunding, Key::DoingAcceptFunding),
    ("deploy", Key::ActActivate, Key::DoingActivate),
    ("init", Key::ActActivate, Key::DoingActivate),
    ("redraw", Key::ActDraw, Key::DoingDraw),
    ("pay", Key::ActPay, Key::DoingPay),
    ("credit", Key::ActCredit, Key::DoingCredit),
    ("register", Key::ActRegister, Key::DoingRegister),
    ("claimOnce", Key::ActClaimOnce, Key::DoingCredit),
    ("fileClaim", Key::ActFileClaim, Key::DoingFileClaim),
    ("respondPay", Key::ActRespondPay, Key::DoingRespondPay),
    ("contest", Key::ActContest, Key::DoingContest),
    ("followUp", Key::ActFollowUp, Key::DoingFollowUp),
    ("settle", Key::ActSettle, Key::DoingSettle),
    ("release", Key::ActRelease, Key::DoingRelease),
    ("terminate", Key::ActTerminate, Key::DoingTerminate),
    ("advance", Key::BoActAdvance, Key::DoingAdvance),
    ("advanceClaim", Key::BoActAdvance, Key::DoingAdvance),
    ("commit", Key::OrdersEvidenceKey, Key::DoingCommit),
    ("sweep", Key::FlowClaim, Key::DoingWithdraw),
    ("declare", Key::ActDeclare, Key::DoingDeclare),
    ("accede", Key::ActAccede, Key::DoingAccede),
    ("handGas", Key::ActHandGas, Key::DoingHandGas),
    ("handCoin", Key::ActHandCoin, Key::DoingHandCoin),
    ("handRest", Key::ActHandCoin, Key::DoingHandCoin),
    ("formerGas", Key::ActHandGas, Key::DoingHandGas),
    ("walletSend", Key::WlSend, Key::DoingWalletSend),
    ("walletWrap", Key::WlKindWrap, Key::DoingWalletSend),
    ("walletUnwrap", Key::WlKindUnwrap, Key::DoingWalletSend),
    ("walletSwap", Key::WlSwap, Key::DoingWalletSend),
    ("walletApprove", Key::WlKindApprove, Key::DoingWalletSend),
    ("walletReset", Key::XLegReset, Key::DoingWalletSend),
    ("walletRevoke", Key::WlRevoke, Key::DoingWalletSend),
    ("walletDeposit", Key::WlKindDeposit, Key::DoingWalletSend),
    ("walletBurn", Key::XLegBurn, Key::DoingWalletSend),
    ("walletClaim", Key::FlowClaim, Key::DoingWalletSend),
    ("walletProve", Key::WlKindProve, Key::DoingWalletSend),
    ("walletFinalize", Key::WlKindFinalize, Key::DoingWalletSend),
    ("walletWithdraw", Key::WlKindWithdraw, Key::DoingWalletSend),
];

pub fn act_key(what: &str) -> Key {
    WORDS.iter().find(|(w, ..)| *w == what).map_or(Key::SendTx, |(_, k, _)| *k)
}

pub fn doing_key(what: &str) -> Key {
    WORDS.iter().find(|(w, ..)| *w == what).map_or(Key::DoingSendAny, |(_, _, k)| *k)
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub rows: Option<Result<Vec<Row>, Said>>,
    pub open: Option<String>,
    pub said: Option<Said>,
    pub ask: Option<Ask>,
    pub fee: Option<Result<String, Said>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Raise,
    Void,
}

impl View {
    pub fn list(&self) -> &[Row] {
        self.rows.as_ref().and_then(|r| r.as_ref().ok()).map_or(&[], Vec::as_slice)
    }

    pub fn find(&self, tx: &str) -> Option<&Row> {
        self.list().iter().find(|r| r.tx.eq_ignore_ascii_case(tx))
    }

    pub fn shown(&self) -> Option<&Row> {
        self.open.as_deref().and_then(|tx| self.find(tx))
    }

    pub fn waiting(&self) -> Vec<&Row> {
        self.list().iter().filter(|r| r.state == State::Waiting).collect()
    }

    pub fn out(&self) -> Out {
        let mut m = vec![("open", self.open.clone().map_or(Out::Null, Out::S))];
        match &self.rows {
            Some(Ok(r)) => m.push(("rows", Out::A(r.iter().filter(|r| r.state.listed()).map(Row::out).collect()))),
            Some(Err(s)) => m.push(("unread", s.out())),
            None => {}
        }
        m.extend(self.said.as_ref().map(|s| ("said", s.out())));
        m.extend(self.ask.map(|a| ("ask", Out::S(if a == Ask::Raise { "raise" } else { "void" }.to_string()))));
        Out::O(m)
    }
}

pub fn kept(c: &Ctx, me: &str) -> Result<Vec<Row>, Said> {
    let all = miknah_cli::send::receipts(c, me).map_err(|f| Said::bad(f.token(), f.detail()))?;
    let mut rows: Vec<(u64, Row)> = all.iter().filter(|r| field(r, miknah_cli::send::HANDLED).is_none()).filter_map(|r| Some((r.updated, Row::of(r, me)?))).collect();
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let mut rows: Vec<Row> = rows.into_iter().map(|(_, r)| r).filter(|r| r.state.listed()).collect();
    if rows.iter().any(|r| r.contract.is_some()) {
        let named: Vec<(u64, String, String)> = miknah_cli::book::all_kept(c).unwrap_or_default().iter().map(|k| (k.chain, k.instance.to_lowercase(), miknah_cli::contracts::title_of(k))).collect();
        for r in &mut rows {
            let at = r.contract.as_deref().unwrap_or_default().to_lowercase();
            r.title = named.iter().find(|(c, i, t)| *c == r.chain && *i == at && !t.is_empty()).map(|(.., t)| t.clone());
        }
    }
    Ok(rows)
}

pub fn act_name(r: &Row) -> String {
    act_named(&r.what, r.period)
}

pub fn act_named(what: &str, period: Option<u64>) -> String {
    match period.filter(|_| what == miknah_standard::gate::Name::Pay.word()) {
        Some(n) => crate::fill!(Key::ActPayPeriod; (n + 1).to_string()),
        None => i18n::t(act_key(what)),
    }
}

pub fn fee_words(body: &str) -> Result<String, Said> {
    if let Some(s) = crate::house::refusal::of_answer(crate::lang::lang(), body) {
        return Err(s);
    }
    let v = miknah_literals::json::read(body.as_bytes()).ok();
    let wei = |k: &str| v.as_ref().and_then(|v| v.get("fees")).and_then(|f| f.get(k)).and_then(|x| x.as_str()).map(eth);
    match (wei("wasMost"), wei("most")) {
        (Some(was), Some(now)) => Ok(crate::fill!(Key::QueueFeeFromTo; was, now)),
        _ => Err(Said::bad(miknah_cli::deskops::underway::OUTCOME_LOST, String::new())),
    }
}

pub fn eth(wei: &str) -> String {
    let tip = crate::house::coin::figure_tip(crate::lang::lang(), wei, Some(u64::from(miknah_literals::constants::NATIVE_DECIMALS)));
    format!("{} {}", tip.shown, miknah_literals::constants::NATIVE_SYMBOL)
}

pub struct Asked<'a> {
    pub data: &'a str,
    pub seat: Seat,
    pub me: &'a str,
    pub now: u64,
}

impl Asked<'_> {
    pub fn raise_fee(&self, tx: &str) -> Request {
        self.request("direct-resend", &[("tx", tx), ("raise", "true")])
    }

    pub fn request(&self, verb: &str, args: &[(&str, &str)]) -> Request {
        let mut all = vec![("address".to_string(), self.me.to_string()), ("now".to_string(), self.now.to_string())];
        all.extend(args.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Request { verb: format!("{}-{verb}", self.seat.name()), home: self.data.to_string(), args: all }
    }
}

pub fn verb_of(step: Step) -> Option<(&'static str, Vec<(&'static str, &'static str)>)> {
    Some(match step {
        Step::QueueCheck => ("direct-check", Vec::new()),
        Step::QueueVoid => ("direct-give-up", Vec::new()),
        Step::QueueHandled => ("direct-handled", Vec::new()),
        Step::QueueResend => ("direct-resend", vec![("send", "true")]),
        Step::QueueRaise => ("direct-resend", vec![("raise", "true"), ("send", "true")]),
        _ => return None,
    })
}

pub fn done(step: Step, state: Option<&str>, name: &str) -> Said {
    match (step, state) {
        (Step::QueueVoid, _) => Said::ok(crate::fill!(Key::QueueVoidedSaid; name)),
        (Step::QueueHandled, _) => Said::ok(crate::fill!(Key::QueueHandledSaid; name)),
        (Step::QueueRaise, _) => Said::ok(i18n::t(Key::QueueRaisedSaid)),
        (Step::QueueResend, _) => Said::ok(crate::fill!(Key::QueueResentSaid; name)),
        (_, Some(INCLUDED)) => Said::ok(i18n::t(Key::QueueRecordedSaid)),
        (_, Some(w)) => Said::note(i18n::t(State::of_word(w).pill())),
        (_, None) => Said::note(i18n::t(Key::QueueWaiting)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_act_the_law_names_has_its_own_word_in_the_window() {
        for n in miknah_standard::gate::Name::ALL {
            assert_ne!(act_key(n.word()), Key::SendTx, "victim: one who reads of an unnamed transaction and cannot tell a payment from a claim: {}", n.word());
        }
        for what in ["formerGas", "walletSend", "walletSwap", "walletBurn", "walletClaim", "walletProve", "walletFinalize"] {
            assert_ne!(act_key(what), Key::SendTx, "victim: one whose claim waits and who reads of an unnamed transaction: {what}");
        }
        assert_eq!((act_key("something-new"), doing_key("something-new")), (Key::SendTx, Key::DoingSendAny));
    }

    #[test]
    fn each_step_of_the_page_is_a_verb_of_the_command_line() {
        let a = Asked { data: "/d", seat: Seat::Paying, me: "0x00000000000000000000000000000000000000a1", now: 7 };
        for s in [Step::QueueCheck, Step::QueueVoid, Step::QueueResend, Step::QueueRaise, Step::QueueHandled] {
            let (verb, args) = verb_of(s).expect("a verb");
            let q = a.request(verb, &[&[("tx", "0x00000000000000000000000000000000000000000000000000000000000000aa")], args.as_slice()].concat());
            assert!(miknah_cli::deskwire::read_request(&q).is_ok(), "victim: one whose resend in the window goes a way of its own and answers otherwise than the command line: {q:?} {:?}", miknah_cli::deskwire::read_request(&q).err());
        }
        assert_eq!(verb_of(Step::Refresh), None);
    }

    #[test]
    fn what_a_node_said_of_a_transaction_stands_until_a_node_says_otherwise() {
        let r = |state, judged| Row { tx: "0x01".into(), what: "pay".into(), contract: None, period: None, title: None, to: String::new(), from: String::new(), nonce: None, chain: 1, block: None, state, judged, replaced: false };
        assert_eq!(r(State::Waiting, false).after(&[r(State::Lost, true)]).state, State::Lost, "victim: one whose lost payment is said to be waiting again when he opens the page, and who waits for good");
        assert_eq!(r(State::Waiting, true).after(&[r(State::Lost, true)]).state, State::Waiting, "read again and held");
        assert_eq!(r(State::Reverted, false).after(&[r(State::Waiting, true)]).state, State::Reverted, "what the record says is over is over");
    }

    #[test]
    fn a_send_replaced_by_a_dearer_one_leaves_the_list_unless_it_is_the_one_that_landed() {
        let r = |state, replaced| Row { tx: "0x01".into(), what: "pay".into(), contract: None, period: None, title: None, to: String::new(), from: String::new(), nonce: Some(3), chain: 1, block: None, state, judged: true, replaced };
        assert!(!r(State::Waiting, true).listed() && !r(State::Lost, true).listed(), "victim: one who raises a fee and sees his one payment twice, the older said to be lost and offered for sending again");
        assert!(r(State::Waiting, false).listed() && r(State::Reverted, true).listed() && r(State::Unrecorded, true).listed());
    }

    #[test]
    fn what_is_over_leaves_the_list_and_what_did_nothing_stays() {
        assert!([State::Waiting, State::Lost, State::Reverted, State::Unrecorded].iter().all(|s| s.listed()));
        assert!(!State::Landed.listed() && !State::Voided.listed());
        assert_eq!(State::of_word(SUBMITTED), State::Waiting);
    }
}
