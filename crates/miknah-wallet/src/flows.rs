use std::collections::BTreeSet;
use std::sync::Mutex;

use miknah_chain::logs::LogAsk;
use miknah_chain::seam::Upto;
use miknah_chain::{txs, view, Net};
use miknah_cli::answer::{maybe, s};
use miknah_cli::fault::{Fault, Rows, R};
use miknah_cli::send::{field, open_sends, receipts, stands_for, Errand, One, Sending};
use miknah_ethbridge::find::{self, key_topic, known_tx, word_of};
use miknah_ethbridge::host::{Book, Chains, Decimal, Log, Reads, Receipt, Seen};
use miknah_ethbridge::{abi, judge as bridge, steps as back};
use miknah_literals::constants as k7;
use miknah_literals::ethbridge as eb;
use miknah_literals::json::{In, Out};
use miknah_standard::order::{b32_of, bytes_of, hex_of};
use miknah_standard::{cctp, money};
use miknah_store::settings::{Flow, FlowClaim, FlowStep};
use miknah_terms::u256::U256;

use crate::purse::{asked, height, of_chain, of_standard, said, Purse, Said};

pub use eb::{step, step_landed, step_mut, step_sent, FAILED, LANDED, SENT, SIGNING, STEP_ARRIVE, STEP_DEPOSIT};
pub use find::id_of;

pub const STEP_RESET: &str = "reset";
pub const STEP_APPROVE: &str = "approve";
pub const STEP_SWAP: &str = "swap";
pub const STEP_BURN: &str = "burn";
pub const STEP_CLAIM: &str = k7::FLOW_STEP_CLAIM;
pub const KEEP_GET: &str = "get";
pub const KEEP_SPENDER: &str = "spender";
pub const KEEP_ALL: &str = "all";
pub const KEEP_FEE: &str = "fee";
pub const KEEP_SRC: &str = "srcDomain";
pub const KEEP_DST: &str = "dstDomain";
pub const KEEP_NONCE: &str = "nonce";
pub const KEEP_MESSAGE: &str = k7::FLOW_KEEP_MESSAGE;
pub const KEEP_ATTESTATION: &str = k7::FLOW_KEEP_ATTESTATION;

pub const E_FLOW_UNSAVED: &str = "E_FLOW_UNSAVED";
pub const E_FLOW_UNREAD: &str = bridge::E_FLOW_UNREAD;
pub const E_FLOW_ATTEST_DOWN: &str = "E_FLOW_ATTEST_DOWN";
pub const E_FLOW_FIND_OTHER: &str = "E_FLOW_FIND_OTHER";
pub const E_FLOW_FIND_KIND: &str = "E_FLOW_FIND_KIND";
pub const E_FLOW_FIND_PENDING: &str = "E_FLOW_FIND_PENDING";
pub const E_FLOW_UNKNOWN: &str = "E_FLOW_UNKNOWN";

pub fn last_leg(kind: &str) -> &'static str {
    match k7::FlowKind::of(kind) {
        Some(k7::FlowKind::Swap) => STEP_SWAP,
        Some(k7::FlowKind::Cctp) => STEP_BURN,
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit) => STEP_DEPOSIT,
        Some(k7::FlowKind::Gasless) => crate::gasless::STEP_ORDER,
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => eb::STEP_INITIATE,
        None => "",
    }
}

pub fn coin_of(f: &Flow) -> Option<&str> {
    (f.coin != k7::FLOW_COIN_NATIVE && !f.coin.is_empty()).then_some(f.coin.as_str())
}

pub fn fell_through(r: &Row) -> bool {
    r.flow.kind == k7::FLOW_SWAP && r.state == State::Failed
}

pub fn segment_open(f: &Flow, chain: u64, coin: &str, spender: &str) -> bool {
    !f.handed && f.from == chain && f.coin.eq_ignore_ascii_case(coin) && f.kept(KEEP_SPENDER).is_some_and(|x| x.eq_ignore_ascii_case(spender)) && step(f, last_leg(&f.kind)).is_none_or(|s| s.tx.is_empty() || s.state == FAILED)
}

static SIGNED_HERE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn signing(id: &str, on: bool) {
    let mut all = SIGNED_HERE.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        all.insert(id.to_string());
    } else {
        all.remove(id);
    }
}

pub fn signing_here(id: &str) -> bool {
    SIGNED_HERE.lock().unwrap_or_else(|e| e.into_inner()).contains(id)
}

pub(crate) struct Asks<'a> {
    pub what: &'a str,
    pub token: &'a str,
    pub get: Option<&'a str>,
    pub to: u64,
    pub want: Option<&'a U256>,
}

pub struct Signing(String);

impl Drop for Signing {
    fn drop(&mut self) {
        signing(&self.0, false);
    }
}

pub fn signing_until_return(id: &str) -> Signing {
    signing(id, true);
    Signing(id.to_string())
}

impl Purse<'_> {
    pub fn flows(&self) -> Result<Vec<Flow>, Said> {
        match miknah_vault::store::read_identity(&self.c.data, &self.me) {
            Ok(t) => Ok(t.live_flows().cloned().collect()),
            Err(miknah_store::fault::Fault::Missing(_)) => Ok(Vec::new()),
            Err(e) => Err((E_FLOW_UNREAD.to_string(), format!("{}:{}", e.name(), e.detail()))),
        }
    }

    pub fn begin(&self, f: Flow) -> Result<(), Said> {
        miknah_vault::store::change_identity(&self.c.data, &self.me, |t| t.flows.push(f)).map_err(|e| (E_FLOW_UNSAVED.to_string(), format!("在途记录没有落成,一笔也没发:{}:{}", e.name(), e.detail())))
    }

    pub fn change(&self, id: &str, f: impl FnOnce(&mut Flow)) -> Result<(), String> {
        if !self.writes {
            return Err("只读".into());
        }
        let mut held = false;
        miknah_vault::store::change_identity(&self.c.data, &self.me, |t| {
            if let Some(x) = t.flows.iter_mut().find(|x| x.id == id) {
                f(x);
                held = true;
            }
        })
        .map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
        if held { Ok(()) } else { Err(format!("{E_FLOW_UNSAVED}:在途记录 {id} 已不在")) }
    }

    pub fn done(&self, id: &str) -> Result<(), String> {
        if !self.writes {
            return Err("只读".into());
        }
        miknah_vault::store::change_identity(&self.c.data, &self.me, |t| t.flows.retain(|x| x.id != id)).map_err(|e| format!("{}:{}", e.name(), e.detail()))
    }

    fn done_unsent(&self, id: &str) -> bool {
        if signing_here(id) || !self.writes {
            return false;
        }
        let mut gone = false;
        let _ = miknah_vault::store::change_identity(&self.c.data, &self.me, |t| {
            let before = t.flows.len();
            t.flows.retain(|x| x.id != id || !back::unsent(x));
            gone = t.flows.len() < before;
        });
        gone
    }

    fn add_found(&self, name: &str, tx: &str, f: Flow) -> Result<(), Said> {
        miknah_vault::store::change_identity(&self.c.data, &self.me, |t| {
            if !t.flows.iter().any(|x| step(x, name).is_some_and(|s| s.tx.eq_ignore_ascii_case(tx))) {
                t.flows.push(f);
            }
        })
        .map_err(|e| (E_FLOW_UNSAVED.to_string(), format!("{}:{}", e.name(), e.detail())))
    }

    pub(crate) fn sent_before(&self, run: &Sending<'_>, q: &Asks<'_>) -> R<Option<Vec<(&'static str, miknah_literals::json::Out)>>> {
        use miknah_cli::answer::s;
        use miknah_literals::json::Out;
        let me = self.c.who()?;
        let same = |r: &miknah_store::record::Record| {
            let is = |k: &str, v: &str| field(r, k).unwrap_or_default().eq_ignore_ascii_case(v);
            let sum = q.want.map_or_else(|| is("all", "true"), |w| is("amount", &w.to_dec()));
            is("what", q.what) && is("token", q.token) && is("toChain", &q.to.to_string()) && q.get.is_none_or(|g| is("get", g)) && sum && miknah_cli::send::sent_by(r, &me).eq_ignore_ascii_case(&run.who)
        };
        for r in open_sends(self.c, &me, run.net.chain())?.iter().filter(|r| same(r)) {
            let Some(one) = run.told_again(r, &[miknah_cli::send::INCLUDED, miknah_cli::send::SUBMITTED])? else { continue };
            let id = field(r, "flow").unwrap_or_default().to_string();
            let _ = self.row(&id);
            let mut m = vec![("already", Out::B(true)), ("amount", s(field(r, "amount").unwrap_or_default())), ("flow", s(id)), ("sent", Out::B(true)), ("token", s(q.token))];
            m.extend(one.rows());
            m.push(("txs", self.c.txs()));
            return Ok(Some(m));
        }
        Ok(None)
    }

    pub fn leg(&self, run: &Sending<'_>, signer: &miknah_vault::sign::Signer, deed: &miknah_chain::send::Deed, l: &Leg<'_>) -> R<One> {
        let of = self.flows().ok().and_then(|all| all.into_iter().find(|x| x.id == l.flow)).unwrap_or_default();
        let (to, get, all) = (of.to.to_string(), of.kept(KEEP_GET).unwrap_or_default(), of.kept(KEEP_ALL).unwrap_or_default());
        let more = [("amount", l.amount), ("flow", l.flow), ("step", l.step), ("token", l.token), ("toChain", &to), ("get", get), ("all", all)].map(|(k, v)| (k.to_string(), v.to_string()));
        let note = |tx: &str| { self.change(l.flow, |x| {
            step_sent(x, l.step, tx);
            if let Some(left) = run.left_with(tx).filter(|_| deed.again == miknah_chain::send::Again::Rest) {
                x.amount = left.to_string();
            }
        }).map_err(|why| Fault::Io(format!("在途簿没有记下这一笔:{why}"))) };
        let back = |tx: &str| {
            let _ = self.change(l.flow, |x| {
                if let Some(st) = x.steps.iter_mut().find(|st| st.step == l.step && st.tx.eq_ignore_ascii_case(tx)) {
                    (st.tx, st.state) = (String::new(), String::new());
                }
            });
        };
        let got = run.errand_by(signer, deed, &Errand { what: l.what, more: &more, waited: l.waited, through: l.through, note: Some(&note), back: Some(&back) });
        match &got {
            Ok(one) if one.block.is_some() => drop(self.change(l.flow, |x| step_landed(x, l.step, true))),
            Err(e) if e.name() == "E_V_REVERTED" => drop(self.change(l.flow, |x| step_landed(x, l.step, false))),
            _ => {}
        }
        got
    }
}

pub struct Leg<'l> {
    pub flow: &'l str,
    pub step: &'l str,
    pub what: &'l str,
    pub token: &'l str,
    pub amount: &'l str,
    pub waited: u64,
    pub through: Option<&'l Net>,
}

pub fn waits_landed(c: &miknah_cli::home::Ctx) -> R<u64> {
    Ok(match c.flags.wait()? {
        0 => miknah_cli::shared::WAIT,
        n => n,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Signing,
    Sent,
    Arriving,
    Late,
    Failed,
    Approved,
    AwaitProof,
    ProofLate,
    Claimable,
    AttestDown,
    ClaimSent,
    ClaimFailed,
    Unfinished,
    Lost,
    Unknown,
    Unsubmitted,
    Open,
    Unconfirmed,
    Filled,
    Expired,
    CancelAsked,
    AwaitGame,
    Provable,
    Proven,
    Reprove,
    Finalizable,
}

impl State {
    pub const ALL: [State; 26] = [
        State::Signing,
        State::Sent,
        State::Arriving,
        State::Late,
        State::Failed,
        State::Approved,
        State::AwaitProof,
        State::ProofLate,
        State::Claimable,
        State::AttestDown,
        State::ClaimSent,
        State::ClaimFailed,
        State::Unfinished,
        State::Lost,
        State::Unknown,
        State::Unsubmitted,
        State::Open,
        State::Unconfirmed,
        State::Filled,
        State::Expired,
        State::CancelAsked,
        State::AwaitGame,
        State::Provable,
        State::Proven,
        State::Reprove,
        State::Finalizable,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            State::Signing => "signing",
            State::Sent => "sent",
            State::Arriving => "arriving",
            State::Late => "late",
            State::Failed => "failed",
            State::Approved => "approved",
            State::AwaitProof => "await-proof",
            State::ProofLate => "proof-late",
            State::Claimable => "claimable",
            State::AttestDown => "attest-down",
            State::ClaimSent => "claim-sent",
            State::ClaimFailed => "claim-failed",
            State::Unfinished => "unfinished",
            State::Lost => "lost",
            State::Unknown => "unknown",
            State::Unsubmitted => "unsubmitted",
            State::Open => "open",
            State::Unconfirmed => "unconfirmed",
            State::Filled => "filled",
            State::Expired => "expired",
            State::CancelAsked => "cancel-asked",
            State::AwaitGame => "await-game",
            State::Provable => "provable",
            State::Proven => "proven",
            State::Reprove => "reprove",
            State::Finalizable => "finalizable",
        }
    }

    pub fn of(word: &str) -> Option<State> {
        State::ALL.into_iter().find(|s| s.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub flow: Flow,
    pub state: State,
    pub explorer: Option<String>,
    pub unread: Option<Said>,
    pub resume: bool,
    pub lost: Option<String>,
}

impl Row {
    fn at(flow: Flow, state: State, unread: Option<Said>) -> Row {
        let explorer = explorer_of(&flow);
        Row { flow, state, explorer, unread, resume: false, lost: None }
    }

    pub fn claim(&self) -> bool {
        matches!(self.state, State::Claimable | State::ClaimFailed | State::Provable | State::Reprove | State::Finalizable)
    }

    pub fn out(&self) -> Out {
        let f = &self.flow;
        let mut m: Rows = vec![
            ("amount", s(&f.amount)),
            ("began", Out::N(f.began)),
            ("claim", Out::B(self.claim())),
            ("coin", s(&f.coin)),
            ("explorer", maybe(self.explorer.clone())),
            ("from", Out::N(f.from)),
            ("hands", Out::B(f.hands || self.resume || self.claim() || self.state == State::Unsubmitted)),
            ("id", s(&f.id)),
            ("key", s(&f.key)),
            ("kind", s(&f.kind)),
            ("nextAt", f.next_at.map_or(Out::Null, Out::N)),
            ("resume", Out::B(self.resume)),
            ("state", s(self.state.word())),
            ("steps", Out::A(f.steps.iter().map(|x| Out::O(vec![("chain", Out::N(x.chain)), ("state", s(&x.state)), ("step", s(&x.step)), ("tx", s(&x.tx))])).collect())),
            ("to", Out::N(f.to)),
        ];
        m.extend(self.unread.as_ref().map(|(n, d)| ("unread", Out::O(vec![("detail", s(d)), ("name", s(n))]))));
        m.extend(self.lost.as_ref().map(|tx| ("lost", s(tx))));
        let mut kept = |name: &'static str, k: &str| m.extend(f.kept(k).filter(|v| !v.is_empty()).map(|v| (name, s(v))));
        kept("get", KEEP_GET);
        for (name, k) in [("bought", crate::gasless::KEEP_BOUGHT), ("least", crate::gasless::KEEP_LEAST), ("serviceFee", crate::gasless::KEEP_SERVICE_FEE), ("uid", crate::gasless::KEEP_UID), ("validTo", crate::gasless::KEEP_VALID_TO), ("game", eb::KEEP_GAME), ("provenAt", eb::KEEP_PROVEN_AT), ("withdrawalHash", eb::KEEP_HASH)] {
            kept(name, k);
        }
        if f.kind == k7::FLOW_CCTP {
            m.push(("attest", maybe(k7::attest_host(f.from))));
        }
        Out::O(m)
    }
}

fn explorer_of(f: &Flow) -> Option<String> {
    f.steps.iter().rev().find(|x| !x.tx.is_empty()).and_then(|x| k7::explorer_tx(if x.chain == 0 { f.from } else { x.chain }, &x.tx))
}

fn on_chain(f: &Flow, x: &FlowStep) -> u64 {
    if x.chain == 0 { f.from } else { x.chain }
}

fn quantity(v: Option<&In>) -> Option<u64> {
    v.and_then(In::as_str).and_then(|x| miknah_chain::seam::read_quantity(x).ok())
}

fn word32(v: Option<&In>) -> Option<[u8; 32]> {
    v.and_then(In::as_str).and_then(|x| b32_of("主题", x).ok())
}

fn topics_of(l: &In) -> Vec<[u8; 32]> {
    l.get("topics").and_then(In::as_arr).unwrap_or_default().iter().filter_map(|t| word32(Some(t))).collect()
}

fn data_of(l: &In) -> Vec<u8> {
    l.get("data").and_then(In::as_str).and_then(|x| bytes_of("data", x).ok()).unwrap_or_default()
}

fn tx_of(l: &In) -> String {
    l.get("transactionHash").and_then(In::as_str).unwrap_or_default().to_ascii_lowercase()
}

pub fn receipt(net: &Net, tx: &str) -> Result<Option<Receipt>, Said> {
    let Some(r) = txs::receipt(net, tx).map_err(of_chain)? else { return Ok(None) };
    let bad = |k: &str| (E_FLOW_UNREAD.to_string(), format!("{tx} 的收据上没有 {k}"));
    let one = |l: &In| -> Result<Log, Said> {
        Ok(Log {
            address: l.get("address").and_then(In::as_str).unwrap_or_default().to_ascii_lowercase(),
            topics: topics_of(l),
            data: data_of(l),
            index: quantity(l.get("logIndex")).ok_or_else(|| bad("logIndex"))?,
            block_hash: word32(l.get("blockHash")).ok_or_else(|| bad("blockHash"))?,
        })
    };
    Ok(Some(Receipt { status: r.status, block: r.block, logs: r.logs.iter().map(one).collect::<Result<_, _>>()? }))
}

fn logs(net: &Net, at: &str, topics: Vec<Vec<String>>, index: usize, from: u64, to: u64) -> Result<Vec<In>, Said> {
    miknah_chain::logs::logs_asked_whole(net, &LogAsk::named(Some(at), topics, index, from, Upto::Block(to))).map(|(l, _)| l).map_err(of_chain)
}

pub struct On(pub Net);

impl Reads for On {
    fn receipt(&self, tx: &str) -> Result<Option<Receipt>, Said> {
        receipt(&self.0, tx)
    }

    fn value(&self, tx: &str) -> Result<Option<[u8; 32]>, Said> {
        let (t, _) = txs::transaction(&self.0, tx).map_err(of_chain)?;
        let dec = t.get("value").and_then(In::as_str).and_then(|x| miknah_chain::seam::read_big_decimal(x).ok());
        Ok(dec.and_then(|d| U256::from_dec(&d)).map(|v| v.to_be()))
    }

    fn logs(&self, at: &str, topics: Vec<Vec<String>>, index: usize, from: u64, to: u64) -> Result<Vec<Seen>, Said> {
        Ok(logs(&self.0, at, topics, index, from, to)?.iter().map(|l| Seen { tx: tx_of(l), data: data_of(l) }).collect())
    }
}

impl Chains for Purse<'_> {
    type On = On;
    fn on(&self, chain: u64) -> Result<On, String> {
        self.net(chain).map(On).map_err(|(n, d)| format!("{n}:{d}"))
    }
}

pub struct Dec;

impl Decimal for Dec {
    fn decimal(&self, word: &[u8; 32]) -> String {
        U256::from_be(word).to_dec()
    }
}

impl Book for Purse<'_> {
    type X = In;
    fn flows(&self) -> Result<Vec<Flow>, Said> {
        Purse::flows(self)
    }
    fn begin(&self, f: Flow) -> Result<(), Said> {
        Purse::begin(self, f)
    }
    fn change(&self, id: &str, f: &mut dyn FnMut(&mut Flow)) -> Result<(), String> {
        Purse::change(self, id, f)
    }
    fn done(&self, id: &str) -> Result<(), String> {
        Purse::done(self, id)
    }
    fn found(&self, name: &str, tx: &str, f: Flow) -> Result<(), Said> {
        self.add_found(name, tx, f)
    }
}

impl back::Unsigned for Purse<'_> {
    fn signing_here(&self, id: &str) -> bool {
        signing_here(id)
    }

    fn pending(&self, chain: u64, from: &str) -> bool {
        let Ok(net) = self.net(chain) else { return true };
        let Ok(who) = miknah_standard::order::addr_of("发送者", from) else { return true };
        miknah_chain::send::sends_pending(&net, &who).unwrap_or(true)
    }
}

fn started(f: &Flow) -> bool {
    f.steps.iter().any(|x| !x.tx.is_empty() || x.state == LANDED)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Same,
    Zero,
    Other,
}

pub fn left_of(allowance: &U256, amount: &str) -> Left {
    match () {
        () if allowance.is_zero() => Left::Zero,
        () if U256::from_dec(amount) == Some(*allowance) => Left::Same,
        () => Left::Other,
    }
}

impl Purse<'_> {
    pub fn rows(&self) -> Result<Vec<Row>, Said> {
        crate::mark::mark(crate::mark::MOVES);
        Ok(self.flows()?.into_iter().filter_map(|f| self.judge(f)).collect())
    }

    pub fn row(&self, id: &str) -> Result<Option<Row>, Said> {
        Ok(self.flows()?.into_iter().find(|f| f.id == id).and_then(|f| self.judge(f)))
    }

    fn fared(&self, f: &mut Flow) -> Option<String> {
        let open: Vec<(String, String, u64)> = f.steps.iter().filter(|x| x.state == SENT && !x.tx.is_empty()).map(|x| (x.step.clone(), x.tx.clone(), on_chain(f, x))).collect();
        if open.is_empty() {
            return None;
        }
        let all = receipts(self.c, &self.me).unwrap_or_default();
        let mut lost = None;
        for (name, tx, chain) in open {
            let now = stands_for(&all, &self.me, &tx);
            let r = all.iter().find(|r| r.id == now.trim_start_matches("0x"));
            if now != tx {
                let left = r.filter(|r| miknah_cli::send::whole(r)).and_then(|r| field(r, "value"));
                let follow = |x: &mut Flow| {
                    step_sent(x, &name, &now);
                    x.amount = left.map_or_else(|| x.amount.clone(), str::to_string);
                };
                follow(f);
                let _ = self.change(&f.id, follow);
            }
            let Some(r) = r else { continue };
            let Ok(net) = self.net(chain) else { continue };
            match miknah_cli::direct::fared(self.c, &net, &self.me, r).map(|x| x.word) {
                Ok(miknah_cli::send::LOST) => lost = Some(now),
                Ok(miknah_cli::send::VOID) => {
                    step_landed(f, &name, false);
                    let _ = self.change(&f.id, |x| step_landed(x, &name, false));
                }
                _ => {}
            }
        }
        lost
    }

    fn read_sent(&self, f: &mut Flow, mut landed: impl FnMut(&mut Flow, &str, &Receipt)) -> Option<Said> {
        let open: Vec<(String, String, u64)> = f.steps.iter().filter(|x| x.state == SENT && !x.tx.is_empty()).map(|x| (x.step.clone(), x.tx.clone(), on_chain(f, x))).collect();
        let mut unread = None;
        for (name, tx, chain) in open {
            match self.net(chain).and_then(|net| receipt(&net, &tx)) {
                Ok(Some(g)) => {
                    step_landed(f, &name, g.status == 1);
                    landed(f, &name, &g);
                    let kept = f.clone();
                    let _ = self.change(&f.id, |y| {
                        if let (Some(x), Some(now)) = (y.steps.iter_mut().find(|x| x.step == name), step(&kept, &name)) {
                            *x = now.clone();
                        }
                        (y.keep, y.next_at, y.hands) = (kept.keep, kept.next_at, kept.hands);
                    });
                }
                Ok(None) => {}
                Err(e) => unread = Some(e),
            }
        }
        unread
    }

    fn sent_from_here(&self, f: &Flow) -> Option<Flow> {
        let all = receipts(self.c, &self.me).ok()?;
        let mut now = f.clone();
        for r in all.iter().filter(|r| field(r, "flow") == Some(f.id.as_str())) {
            if let Some(name) = field(r, "step") {
                step_sent(&mut now, name, &format!("0x{}", r.id));
            }
        }
        started(&now).then_some(now)
    }

    fn unsent(&self, f: Flow) -> Option<Flow> {
        let (mine, known): (Vec<Flow>, Vec<Flow>) = self.flows().unwrap_or_default().into_iter().partition(|x| x.id == f.id);
        let f = mine.into_iter().next()?;
        if !back::unsent(&f) || signing_here(&f.id) {
            return Some(f);
        }
        let fill = |x: Flow| {
            let _ = self.change(&x.id, |y| {
                if back::unsent(y) {
                    *y = x.clone();
                }
            });
            Some(x)
        };
        if let Some(x) = self.sent_from_here(&f) {
            return fill(x);
        }
        let head = self.net(f.steps.first().map_or(f.from, |x| on_chain(&f, x))).ok().and_then(|n| height(&n).ok());
        match back::settle(self, &Dec, self, &f, &known, head, self.c.now) {
            back::Settled::Wait => Some(f),
            back::Settled::Drop => (!self.done_unsent(&f.id)).then_some(f),
            back::Settled::Fill(x) => fill(x),
        }
    }

    fn judge(&self, f: Flow) -> Option<Row> {
        let Some(kind) = k7::FlowKind::of(&f.kind) else {
            let why = format!("这一条的种类 {:?} 由更新的版本写成,请更新本应用后再续", f.kind);
            return Some(Row::at(f, State::Unknown, Some((E_FLOW_UNKNOWN.to_string(), why))));
        };
        if kind == k7::FlowKind::Gasless {
            return self.judge_order(f);
        }
        let mut f = if back::unsent(&f) { self.unsent(f)? } else { f };
        let lost = self.fared(&mut f);
        let mut r = match kind {
            k7::FlowKind::Swap => self.judge_swap(f),
            k7::FlowKind::Cctp => self.judge_burn(f),
            k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit => self.judge_deposit(f),
            k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw => self.judge_withdraw(f),
            k7::FlowKind::Gasless => None,
        }?;
        if matches!(r.state, State::Sent | State::ClaimSent | State::Late) {
            if let Some(tx) = lost {
                (r.state, r.lost) = (State::Lost, Some(tx));
            }
        }
        Some(r)
    }

    fn approved(&self, f: Flow, unread: Option<Said>) -> Option<Row> {
        let row = |f: Flow, resume: bool, unread: Option<Said>| Some(Row { resume, ..Row::at(f, State::Approved, unread) });
        let Some(spender) = f.kept(KEEP_SPENDER).map(str::to_string) else { return row(f, false, unread) };
        let key = if f.key.is_empty() { self.me.clone() } else { f.key.clone() };
        let read = || -> Result<U256, Said> {
            let net = self.net(f.from)?;
            let at = height(&net).map_err(|e| said(&e))?;
            money::allowance(&net, at, &f.coin, &key, &spender).map_err(of_standard)
        };
        match read() {
            Ok(a) => match left_of(&a, &f.amount) {
                Left::Same => row(f, true, unread),
                Left::Zero => {
                    let _ = self.done(&f.id);
                    None
                }
                Left::Other => row(f, false, unread),
            },
            Err(e) => row(f, false, Some(e)),
        }
    }

    fn judge_swap(&self, mut f: Flow) -> Option<Row> {
        let unread = self.read_sent(&mut f, |_, _, _| {});
        let last = step(&f, STEP_SWAP).cloned().unwrap_or_default();
        if last.state == LANDED {
            let _ = self.done(&f.id);
            return None;
        }
        if f.steps.iter().any(|x| x.state == SENT) {
            return Some(Row::at(f, State::Sent, unread));
        }
        if (last.tx.is_empty() || last.state == FAILED) && f.steps.iter().any(|x| x.step != STEP_SWAP && x.state == LANDED) {
            return self.approved(f, unread);
        }
        let failed = f.steps.iter().any(|x| x.state == FAILED);
        Some(Row::at(f, if failed { State::Failed } else { State::Signing }, unread))
    }

    fn block_time(&self, net: &Net, n: u64) -> Option<u64> {
        view::now(net, n).ok().map(|(t, _)| t.timestamp)
    }

    fn judge_burn(&self, mut f: Flow) -> Option<Row> {
        let burned = |x: &mut Flow, g: &Receipt| {
            if x.next_at.is_none() {
                x.next_at = self.net(x.from).ok().and_then(|n| self.block_time(&n, g.block)).map(|t| t.saturating_add(k7::CLAIM_EXPECT_SECS));
            }
            x.hands = true;
        };
        let mut unread = self.read_sent(&mut f, |x, name, g| {
            if name == STEP_BURN && g.status == 1 {
                burned(x, g);
            }
        });
        let burn = step(&f, STEP_BURN).cloned().unwrap_or_default();
        if burn.state == LANDED && !burn.tx.is_empty() && !f.hands {
            match self.net(f.from).and_then(|net| receipt(&net, &burn.tx)) {
                Ok(Some(g)) if g.status == 1 => {
                    burned(&mut f, &g);
                    let at = f.next_at;
                    let _ = self.change(&f.id, |y| (y.next_at, y.hands) = (at, true));
                }
                Ok(_) => {}
                Err(e) => unread = Some(e),
            }
        }
        let claim = step(&f, STEP_CLAIM).cloned().unwrap_or_default();
        if claim.state == LANDED {
            let _ = self.done(&f.id);
            return None;
        }
        if !started(&f) {
            return Some(Row::at(f, State::Signing, unread));
        }
        if claim.state == FAILED && !claim.tx.is_empty() {
            if self.claimed(&f, f.kept(KEEP_NONCE).unwrap_or_default()) {
                let _ = self.done(&f.id);
                return None;
            }
            return Some(Row::at(f, State::ClaimFailed, unread));
        }
        if claim.state == SENT {
            return Some(Row::at(f, State::ClaimSent, unread));
        }
        if f.steps.iter().any(|x| x.state == SENT) {
            return Some(Row::at(f, State::Sent, unread));
        }
        if burn.state != LANDED {
            return if burn.tx.is_empty() || burn.state == FAILED { self.approved(f, unread) } else { Some(Row::at(f, State::Sent, unread)) };
        }
        if f.proof_kept() {
            if self.claimed(&f, f.kept(KEEP_NONCE).unwrap_or_default()) {
                let _ = self.done(&f.id);
                return None;
            }
            return Some(Row::at(f, State::Claimable, unread));
        }
        self.attested(f, &burn.tx, unread)
    }

    fn claimed(&self, f: &Flow, nonce: &str) -> bool {
        self.net(f.to).is_ok_and(|net| used_on(&net, nonce) == Ok(true))
    }

    fn attested(&self, mut f: Flow, burn: &str, unread: Option<Said>) -> Option<Row> {
        use miknah_chain::attest::Attested;
        let wait = if f.next_at.is_some_and(|t| self.c.now >= t) { State::ProofLate } else { State::AwaitProof };
        let domain = f.kept(KEEP_SRC).and_then(|x| x.parse::<u32>().ok()).unwrap_or_default();
        let Some(host) = k7::attest_host(f.from) else {
            let why = format!("第 {} 条链没有 USDC 跨链", f.from);
            return Some(Row::at(f, State::AttestDown, Some((E_FLOW_ATTEST_DOWN.to_string(), why))));
        };
        let down = |f: Flow, why: String| Some(Row::at(f, State::AttestDown, Some((E_FLOW_ATTEST_DOWN.to_string(), why))));
        match miknah_chain::attest::fetch(&host, domain, burn) {
            Attested::Ready(list) => {
                let mut why = String::new();
                for x in &list {
                    if let Err(w) = accept(&f, x) {
                        why = w;
                        continue;
                    }
                    let nonce = cctp::message_of(&x.message).map(|m| hex_of(&m.nonce)).unwrap_or_default();
                    if self.claimed(&f, &nonce) {
                        let _ = self.done(&f.id);
                        return None;
                    }
                    let (m, a) = (hex_of(&x.message), hex_of(&x.attestation));
                    let put = |y: &mut Flow| [(KEEP_MESSAGE, &m), (KEEP_ATTESTATION, &a), (KEEP_NONCE, &nonce)].into_iter().for_each(|(k, v)| y.put(k, v));
                    put(&mut f);
                    let _ = self.change(&f.id, put);
                    return Some(Row::at(f, State::Claimable, unread));
                }
                down(f, why)
            }
            Attested::NotSeen | Attested::Pending => Some(Row::at(f, wait, unread)),
            Attested::Busy => down(f, "证明服务答请求太多,五分钟内不再问".into()),
            Attested::Down(d) => down(f, d),
        }
    }

    fn judge_deposit(&self, mut f: Flow) -> Option<Row> {
        use bridge::{Arrive, Judged};
        let now = self.c.now;
        let arrived = |r: Row| {
            let explorer = step(&r.flow, STEP_ARRIVE).filter(|x| !x.tx.is_empty()).and_then(|x| k7::explorer_tx(r.flow.to, &x.tx));
            Some(Row { explorer: explorer.or(r.explorer.clone()), ..r })
        };
        let no_lane = |f: Flow| {
            let why = format!("这一版的通道表里没有 {} 到 {},请更新本应用后再续", f.from, f.to);
            Some(Row::at(f, State::Unknown, Some((E_FLOW_UNKNOWN.to_string(), why))))
        };
        if f.kind == k7::FLOW_ETH_DEPOSIT {
            return match bridge::judge(self, self, now, &mut f) {
                Judged::NoLane => no_lane(f),
                Judged::Gone => None,
                Judged::At(st, u) => arrived(Row::at(f, bridged(st), u)),
            };
        }
        let Some(l) = k7::lane(coin_of(&f), f.from, f.to) else { return no_lane(f) };
        let k7::Way::Bridge(b) = l.way else { return no_lane(f) };
        let way = bridge::way(b.kind, b.log, b.arrive, f.to);
        let late = now.saturating_sub(f.began) > l.expect_secs;
        let unread = self.read_sent(&mut f, |_, _, _| {});
        if f.steps.iter().any(|x| x.step != STEP_DEPOSIT && x.step != STEP_ARRIVE && x.state == SENT) {
            return Some(Row::at(f, State::Sent, unread));
        }
        let dep = step(&f, STEP_DEPOSIT).cloned().unwrap_or_default();
        if started(&f) && (dep.tx.is_empty() || dep.state == FAILED) {
            return self.approved(f, unread);
        }
        if dep.tx.is_empty() {
            return Some(Row::at(f, State::Signing, unread));
        }
        match bridge::arrive(self, self, &mut f, way, false, late) {
            Arrive::Gone => None,
            Arrive::DepositFailed => {
                step_landed(&mut f, STEP_DEPOSIT, false);
                let _ = self.change(&f.id, |x| step_landed(x, STEP_DEPOSIT, false));
                self.approved(f, None)
            }
            Arrive::At(st, u) => arrived(Row::at(f, bridged(st), u)),
        }
    }
}

fn bridged(x: bridge::State) -> State {
    match x {
        bridge::State::Signing => State::Signing,
        bridge::State::Sent => State::Sent,
        bridge::State::Late => State::Late,
        bridge::State::Arriving => State::Arriving,
        bridge::State::Unfinished => State::Unfinished,
        bridge::State::Failed => State::Failed,
    }
}

pub fn used_on(net: &Net, nonce: &str) -> Result<bool, Said> {
    let at = k7::protocol(net.chain(), k7::Protocol::CctpTransmitter).ok_or_else(|| (E_FLOW_UNREAD.to_string(), format!("第 {} 条链没有跨链的收款合约", net.chain())))?;
    let n = b32_of("nonce", nonce).map_err(of_standard)?;
    let asked = asked(net).map_err(|e| said(&e))?;
    let b = asked.one(at, cctp::used_nonces_ask(&n)).map_err(of_standard)?;
    cctp::used_of(&b).map_err(of_standard)
}

pub fn accept(f: &Flow, x: &miknah_chain::attest::Signed) -> Result<(), String> {
    if x.version != 2 {
        return Err(format!("证明的 cctpVersion 是 {},不是 2", x.version));
    }
    let m = cctp::message_of(&x.message).map_err(|e| e.detail())?;
    let want = |k: &str| f.kept(k).and_then(|v| v.parse::<u32>().ok());
    let same = |ours: bool, why: &str| if ours { Ok(()) } else { Err(why.to_string()) };
    same(Some(m.src) == want(KEEP_SRC) && Some(m.dst) == want(KEEP_DST), "消息的来去链与记录不合")?;
    same(hex_of(&m.recipient).eq_ignore_ascii_case(&f.key), "消息的收款人不是记录的钥")?;
    same(U256::from_be(&m.amount).to_dec() == f.amount, "消息的金额与记录不合")?;
    same(hex_of(&m.burn_token).eq_ignore_ascii_case(&f.coin), "消息里被销毁的币与记录不合")
}

fn blank(id: &str, kind: &str, from: u64, to: u64, me: &str, coin: &str, amount: &str, now: u64) -> Flow {
    Flow { id: id.to_string(), kind: kind.to_string(), from, to, coin: coin.to_ascii_lowercase(), amount: amount.to_string(), key: me.to_ascii_lowercase(), began: now, ..Flow::default() }
}

fn legs(names: &[(&str, u64)]) -> Vec<FlowStep> {
    names.iter().enumerate().map(|(i, (n, chain))| FlowStep { step: (*n).to_string(), chain: *chain, state: if i == 0 { SIGNING.into() } else { String::new() }, tx: String::new() }).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn swap_flow(id: &str, chain: u64, me: &str, pay: &str, get: &str, amount: &str, spender: &str, fee: u32, names: &[&str], now: u64) -> Flow {
    let mut f = blank(id, k7::FLOW_SWAP, chain, chain, me, pay, amount, now);
    f.steps = legs(&names.iter().map(|n| (*n, chain)).collect::<Vec<_>>());
    f.put(KEEP_FEE, &fee.to_string());
    f.put(KEEP_GET, &get.to_ascii_lowercase());
    f.put(KEEP_SPENDER, &spender.to_ascii_lowercase());
    f
}

pub fn swap_again(f: &mut Flow, get: &str, amount: &str, fee: u32, names: &[&str]) {
    f.amount = amount.to_string();
    f.put(KEEP_GET, &get.to_ascii_lowercase());
    f.put(KEEP_FEE, &fee.to_string());
    for n in names {
        let x = step_mut(f, n);
        if x.state != LANDED || *n == STEP_SWAP {
            (x.state, x.tx) = (String::new(), String::new());
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn cross_flow(id: &str, kind: &str, from: u64, to: u64, me: &str, coin: &str, amount: &str, spender: &str, names: &[&str], now: u64) -> Flow {
    let (last, end) = if kind == k7::FLOW_CCTP { (STEP_BURN, STEP_CLAIM) } else { (STEP_DEPOSIT, STEP_ARRIVE) };
    let mut f = blank(id, kind, from, to, me, coin, amount, now);
    f.steps = legs(&names.iter().map(|n| (*n, from)).chain([(last, from), (end, to)]).collect::<Vec<_>>());
    f.put(KEEP_GET, &k7::lane(Some(coin), from, to).and_then(|l| l.get).unwrap_or_default().to_ascii_lowercase());
    f.put(KEEP_SPENDER, &spender.to_ascii_lowercase());
    if kind == k7::FLOW_CCTP {
        let domain = |c: u64| k7::cctp_at(c).map(|x| x.domain).unwrap_or_default().to_string();
        f.put(KEEP_SRC, &domain(from));
        f.put(KEEP_DST, &domain(to));
    }
    f
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    pub chain: u64,
    pub kind: &'static str,
    pub to: u64,
    pub found: usize,
    pub added: usize,
}

impl Scanned {
    pub fn out(&self) -> Out {
        Out::O(vec![("added", Out::N(self.added as u64)), ("chainId", Out::N(self.chain)), ("found", Out::N(self.found as u64)), ("kind", s(self.kind)), ("toChain", Out::N(self.to))])
    }
}

fn topic_is(l: &Log, i: usize, who: &str) -> bool {
    b32_of("主题", &key_topic(who)).is_ok_and(|t| l.topics.get(i) == Some(&t))
}

fn log_of(l: &In) -> Log {
    Log { address: l.get("address").and_then(In::as_str).unwrap_or_default().to_ascii_lowercase(), topics: topics_of(l), data: data_of(l), index: 0, block_hash: [0; 32] }
}

pub fn deposited(at: &str, coin: &str, me: &str, l: &Log) -> Option<String> {
    let hit = l.address.eq_ignore_ascii_case(at) && l.topics.first() == Some(&abi::ERC20_DEPOSIT_INITIATED.topic0()) && topic_is(l, 1, coin) && topic_is(l, 3, me);
    hit.then(|| word_of(&l.data, 1).map(|w| Dec.decimal(&w)).unwrap_or_default())
}

pub fn burned(messenger: &str, coin: &str, me: &str, to: u64, l: &Log) -> Option<String> {
    if !(l.address.eq_ignore_ascii_case(messenger) && topic_is(l, 1, coin) && topic_is(l, 2, me)) {
        return None;
    }
    let b = cctp::burned_of(&l.topics, &l.data).ok()?;
    let ours = Some(b.domain) == k7::cctp_at(to).map(|x| x.domain) && Some(b.recipient) == cctp::padded(me).ok();
    ours.then(|| U256::from_be(&b.amount).to_dec())
}

fn eth_lane(l: &k7::Lane, b: k7::Bridge) -> eb::EthLane {
    eb::EthLane { from: l.from, to: l.to, bridge: b, expect_secs: l.expect_secs }
}

impl Purse<'_> {
    pub fn home(&self) -> Vec<u64> {
        miknah_vault::store::home_settings(&self.c.data, &self.me).ok().flatten().map(|h| miknah_vault::chains::all_chains(&h)).unwrap_or_default()
    }

    fn lanes(&self, from: u64) -> Vec<k7::Lane> {
        let mut out = Vec::new();
        for to in self.home() {
            let coins = std::iter::once(None).chain(k7::lane_coins(from).into_iter().map(Some));
            out.extend(coins.filter_map(|c| k7::lane(c, from, to)).filter(|l| l.way != k7::Way::Withdraw));
        }
        out
    }

    pub fn scan(&self) -> Result<Vec<Scanned>, Said> {
        crate::mark::mark(crate::mark::MOVES);
        let mut out = Vec::new();
        for from in self.home().into_iter() {
            let Some(span) = k7::flow_scan_blocks(from) else { continue };
            for l in self.lanes(from) {
                if let Some(x) = self.scan_lane(&l, span)? {
                    out.push(x);
                }
            }
            out.extend(self.scan_back(from, span)?);
        }
        Ok(out)
    }

    fn scan_lane(&self, l: &k7::Lane, span: u64) -> Result<Option<Scanned>, Said> {
        let (from, to, now) = (l.from, l.to, self.c.now);
        let key = self.c.who_on(from).map_err(|e| said(&e))?;
        let net = self.net(from)?;
        let head = height(&net).map_err(|e| said(&e))?;
        let start = head.saturating_sub(span);
        let known = self.flows()?;
        let (mut found, mut added) = (0, 0);
        let kind = match (l.way, l.coin) {
            (k7::Way::Bridge(b), _) if b.kind == k7::BridgeKind::Arb => return Ok(None),
            (k7::Way::Bridge(b), None) => {
                let (n, a) = find::scan_lane(&On(net), self, self, &Dec, &eth_lane(l, b), &key, start, head, &known, now)?;
                (found, added) = (n, a);
                k7::FLOW_ETH_DEPOSIT
            }
            (k7::Way::Bridge(b), Some(c)) => {
                let topics = vec![vec![hex_of(&abi::ERC20_DEPOSIT_INITIATED.topic0())], vec![key_topic(c)], vec![], vec![key_topic(&key)]];
                for lg in logs(&net, b.send, topics, 3, start, head)? {
                    let tx = tx_of(&lg);
                    let Some(amount) = deposited(b.send, c, &key, &log_of(&lg)).filter(|_| !tx.is_empty() && !known_tx(&known, STEP_DEPOSIT, &tx)) else { continue };
                    found += 1;
                    let mut f = cross_flow(&id_of(&key, now, &tx), k7::FLOW_TOKEN_DEPOSIT, from, to, &key, c, &amount, b.send, &[], now);
                    step_sent(&mut f, STEP_DEPOSIT, &tx);
                    if let Some(arrive) = self.flying(&net, &f, b)? {
                        step_mut(&mut f, STEP_ARRIVE).tx = arrive;
                        step_landed(&mut f, STEP_DEPOSIT, true);
                        self.add_found(STEP_DEPOSIT, &tx, f)?;
                        added += 1;
                    }
                }
                if self.allowed(&net, head, &key, c, b.send, &known, |amount| cross_flow(&id_of(&key, now, "allowance"), k7::FLOW_TOKEN_DEPOSIT, from, to, &key, c, amount, b.send, &[STEP_APPROVE], now))? {
                    (found, added) = (found + 1, added + 1);
                }
                k7::FLOW_TOKEN_DEPOSIT
            }
            (k7::Way::Cctp, Some(c)) => {
                let Some(messenger) = k7::protocol(from, k7::Protocol::CctpMessenger) else { return Ok(None) };
                let topics = vec![vec![hex_of(&cctp::DEPOSIT_FOR_BURN_EV.topic0())], vec![key_topic(c)], vec![key_topic(&key)]];
                for lg in logs(&net, messenger, topics, 2, start, head)? {
                    let tx = tx_of(&lg);
                    let Some(amount) = burned(messenger, c, &key, to, &log_of(&lg)).filter(|_| !tx.is_empty() && !known_tx(&known, STEP_BURN, &tx)) else { continue };
                    found += 1;
                    let mut f = cross_flow(&id_of(&key, now, &tx), k7::FLOW_CCTP, from, to, &key, c, &amount, messenger, &[], now);
                    step_sent(&mut f, STEP_BURN, &tx);
                    self.add_found(STEP_BURN, &tx, f)?;
                    added += 1;
                }
                k7::FLOW_CCTP
            }
            _ => return Ok(None),
        };
        Ok(Some(Scanned { chain: from, kind, to, found, added }))
    }

    #[allow(clippy::too_many_arguments)]
    fn allowed(&self, net: &Net, at: u64, key: &str, coin: &str, spender: &str, known: &[Flow], made: impl Fn(&str) -> Flow) -> Result<bool, Said> {
        if known.iter().any(|f| segment_open(f, net.chain(), coin, spender)) {
            return Ok(false);
        }
        let left = money::allowance(net, at, coin, key, spender).map_err(of_standard)?;
        if left.is_zero() {
            return Ok(false);
        }
        let mut f = made(&left.to_dec());
        step_landed(&mut f, STEP_APPROVE, true);
        Purse::begin(self, f)?;
        Ok(true)
    }

    fn scan_back(&self, from: u64, span: u64) -> Result<Vec<Scanned>, Said> {
        use miknah_ethbridge::withdraw as wd;
        let mut out = Vec::new();
        for to in eb::withdraw_targets(from).into_iter().filter(|t| self.home().contains(t)) {
            let Some(lane) = eb::withdraw_lane(from, to) else { continue };
            let key = self.c.who_on(from).map_err(|e| said(&e))?;
            let net = self.net(from)?;
            let head = height(&net).map_err(|e| said(&e))?;
            let start = head.saturating_sub(span);
            let known = self.flows()?;
            let me = key_topic(&key);
            let asks = [
                (k7::FLOW_ETH_WITHDRAW, lane.passer, vec![vec![hex_of(&wd::MESSAGE_PASSED.topic0())], vec![], vec![me.clone()], vec![me.clone()]], 2),
                (k7::FLOW_TOKEN_WITHDRAW, lane.l2_bridge, vec![vec![hex_of(&wd::WITHDRAWAL_INITIATED.topic0())], vec![], vec![], vec![me.clone()]], 3),
            ];
            for (kind, at, topics, index) in asks {
                let (mut found, mut added) = (0, 0);
                for lg in logs(&net, at, topics, index, start, head)? {
                    let tx = tx_of(&lg);
                    if tx.is_empty() || known_tx(&known, eb::STEP_INITIATE, &tx) {
                        continue;
                    }
                    let Some(got) = receipt(&net, &tx)?.filter(|g| g.status == 1) else { continue };
                    let Some(f) = back::found::<In>(&Dec, &key, from, to, &tx, &got, self.c.now).filter(|f| f.kind == kind) else { continue };
                    found += 1;
                    if self.over(&f)? {
                        continue;
                    }
                    self.add_found(eb::STEP_INITIATE, &tx, f)?;
                    added += 1;
                }
                out.push(Scanned { chain: from, kind, to, found, added });
            }
        }
        Ok(out)
    }

    fn flying(&self, net: &Net, f: &Flow, b: k7::Bridge) -> Result<Option<String>, Said> {
        bridge::still_in_flight(&On(net.clone()), self, bridge::way(b.kind, b.log, b.arrive, f.to), f.kind == k7::FLOW_ETH_DEPOSIT, f)
    }

    pub fn find(&self, chain: u64, tx: &str) -> Result<String, Said> {
        crate::mark::mark(crate::mark::MOVES);
        let tx = tx.trim().to_ascii_lowercase();
        let net = self.net(chain)?;
        let got = receipt(&net, &tx)?.ok_or_else(|| (E_FLOW_FIND_PENDING.to_string(), tx.clone()))?;
        let (t, _) = txs::transaction(&net, &tx).map_err(of_chain)?;
        let from = t.get("from").and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
        let key = self.c.who_on(chain).map_err(|e| said(&e))?;
        if from != key {
            return Err((E_FLOW_FIND_OTHER.to_string(), format!("{tx} · {from}")));
        }
        let no = || (E_FLOW_FIND_KIND.to_string(), tx.clone());
        if got.status != 1 {
            return Err(no());
        }
        if let Some(f) = self.flows()?.iter().find(|f| f.steps.iter().any(|x| x.tx.eq_ignore_ascii_case(&tx))) {
            return Ok(f.id.clone());
        }
        let now = self.c.now;
        for to in eb::withdraw_targets(chain) {
            if let Some(f) = back::found::<In>(&Dec, &key, chain, to, &tx, &got, now) {
                let id = f.id.clone();
                self.add_found(eb::STEP_INITIATE, &tx, f)?;
                return Ok(id);
            }
        }
        for l in self.lanes(chain) {
            let (f, name) = match (l.way, l.coin) {
                (k7::Way::Bridge(b), None) => match find::find_one(&On(net.clone()), &Dec, &eth_lane(&l, b), &got, &key, &tx, now)? {
                    Some(f) => (f, STEP_DEPOSIT),
                    None => continue,
                },
                (k7::Way::Bridge(b), Some(c)) => {
                    let Some(amount) = got.logs.iter().find_map(|x| deposited(b.send, c, &key, x)) else { continue };
                    let mut f = cross_flow(&id_of(&key, now, &tx), k7::FLOW_TOKEN_DEPOSIT, chain, l.to, &key, c, &amount, b.send, &[], now);
                    step_sent(&mut f, STEP_DEPOSIT, &tx);
                    if let Some(arrive) = self.flying(&net, &f, b)? {
                        step_mut(&mut f, STEP_ARRIVE).tx = arrive;
                    }
                    step_landed(&mut f, STEP_DEPOSIT, true);
                    (f, STEP_DEPOSIT)
                }
                (k7::Way::Cctp, Some(c)) => {
                    let Some(messenger) = k7::protocol(chain, k7::Protocol::CctpMessenger) else { continue };
                    let Some(amount) = got.logs.iter().find_map(|x| burned(messenger, c, &key, l.to, x)) else { continue };
                    let mut f = cross_flow(&id_of(&key, now, &tx), k7::FLOW_CCTP, chain, l.to, &key, c, &amount, messenger, &[], now);
                    step_sent(&mut f, STEP_BURN, &tx);
                    (f, STEP_BURN)
                }
                _ => continue,
            };
            let id = f.id.clone();
            self.add_found(name, &tx, f)?;
            return Ok(id);
        }
        Err(no())
    }
}
