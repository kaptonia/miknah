use std::sync::Arc;

use miknah_chain::send::Fees;
use miknah_literals::constants as k7;
use miknah_literals::ethbridge as eb;
use miknah_literals::json::{read, In};
use miknah_terms::u256::U256;
use miknah_wallet::balance::OnChain;
use miknah_wallet::flows::{self as fl, Row, State};
use miknah_wallet::gasless;
use miknah_wallet::tx::Tx;

use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::i18n::{self, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "wallet-card";
pub const ETH: &str = "";
const STALE_SECS: u64 = 20;
pub const TOKEN_GAS: u64 = 65_000;
pub const NATIVE_GAS: u64 = miknah_chain::send::SEND_GAS;

#[derive(Clone, Debug, Default)]
pub struct Wallet {
    pub chains: Vec<OnChain>,
    pub fees: Vec<(u64, Fees, u64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Ways {
    pub flows: Vec<Row>,
    pub txs: Vec<Tx>,
}

#[derive(Clone, Debug)]
pub struct Quoted {
    pub key: String,
    pub at: u64,
    pub got: Result<In, Said>,
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub wallet: Option<Result<Arc<Wallet>, Said>>,
    pub wallet_due: bool,
    pub ways: Option<Result<Arc<Ways>, Said>>,
    pub ways_due: bool,
    pub quoted: Option<Quoted>,
    pub lit: Option<String>,
}

impl Wallet {
    pub fn on(&self, chain: u64) -> Option<&OnChain> {
        self.chains.iter().find(|c| c.chain == chain)
    }

    pub fn have(&self, chain: u64, token: &str) -> Option<U256> {
        let r = self.on(chain)?.got.as_ref().ok()?;
        let raw = if token == ETH { &r.native } else { r.coins.iter().find(|c| c.token.eq_ignore_ascii_case(token))?.have.as_ref().ok()? };
        U256::from_dec(raw)
    }

    pub fn decimals(&self, chain: u64, token: &str) -> Option<u8> {
        if token == ETH {
            return Some(k7::NATIVE_DECIMALS);
        }
        self.on(chain)?.got.as_ref().ok()?.coins.iter().find(|c| c.token.eq_ignore_ascii_case(token))?.decimals
    }

    pub fn cents(&self, chain: u64, wei: u128) -> Option<u128> {
        let one = self.chains.iter().find(|x| x.chain == chain)?.got.as_ref().ok()?.eth_cents?.to_dec().parse::<u128>().ok()?;
        Some(wei.checked_mul(one)?.div_ceil(miknah_wallet::balance::ONE_ETH))
    }

    pub fn fee(&self, chain: u64, gas: u64) -> Option<u128> {
        self.fees.iter().find(|(c, _, _)| *c == chain).map(|(_, f, more)| f.at_gas(miknah_chain::send::limit_of(gas.saturating_add(*more), 0, false).unwrap_or(gas)))
    }
}

impl Held {
    pub fn wallet(&self) -> Option<&Arc<Wallet>> {
        self.wallet.as_ref()?.as_ref().ok()
    }

    pub fn flows(&self) -> &[Row] {
        self.ways.as_ref().and_then(|w| w.as_ref().ok()).map_or(&[], |w| &w.flows)
    }

    pub fn txs(&self) -> &[Tx] {
        self.ways.as_ref().and_then(|w| w.as_ref().ok()).map_or(&[], |w| &w.txs)
    }

    pub fn flow(&self, id: &str) -> Option<&Row> {
        self.flows().iter().find(|r| r.flow.id == id)
    }

    pub fn waits_for_you(&self) -> usize {
        self.flows().iter().filter(|r| r.claim() || r.resume || matches!(r.state, State::Unsubmitted | State::Lost)).count()
    }
}

pub const VERBS: [(Step, &str); 11] = [
    (Step::WlSend, "wallet-send"),
    (Step::WlFormerMove, "wallet-former-move"),
    (Step::WlSwap, "wallet-swap"),
    (Step::WlSwapCancel, "wallet-swap-cancel"),
    (Step::WlWrap, "wallet-wrap"),
    (Step::WlUnwrap, "wallet-unwrap"),
    (Step::WlRevoke, "wallet-allowance-revoke"),
    (Step::WlBridge, "wallet-bridge"),
    (Step::WlNext, "wallet-bridge-next"),
    (Step::WlFind, "wallet-flows"),
    (Step::WlSweep, "sweep"),
];

pub fn verb_of(step: Step) -> Option<&'static str> {
    VERBS.iter().find(|(s, _)| *s == step).map(|(_, v)| *v)
}

fn on_sheet(step: Step) -> bool {
    matches!(step, Step::WlSend | Step::WlSwap | Step::WlWrap | Step::WlUnwrap | Step::WlBridge | Step::WlFind)
}

pub fn text(v: &In, path: &str) -> String {
    let at = path.split('.').try_fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => v.as_arr().and_then(|a| a.get(i)),
        Err(_) => v.get(k),
    });
    match at {
        Some(In::Str(s)) => s.clone(),
        Some(In::Int(n)) => n.to_string(),
        _ => String::new(),
    }
}

type Args = Vec<(&'static str, String)>;

impl Shell {
    pub(crate) fn purse(&mut self) -> &mut Held {
        if !self.desk.held.purse.me.eq_ignore_ascii_case(&self.desk.addr) {
            self.desk.held.purse = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.purse
    }

    pub(crate) fn purse_forget(&mut self) {
        let p = self.purse();
        (p.wallet_due, p.ways_due) = (true, true);
    }

    fn purse_ctx(&self) -> Option<impl FnOnce() -> Result<miknah_cli::home::Ctx, Said> + Send + 'static> {
        let session = self.desk.session.fork().ok()?;
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        Some(move || crate::house::refresh::ctx_of(session, &data, &me, seat, now))
    }

    pub(crate) fn wallet_turn(&mut self) {
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        let p = self.purse();
        if (p.wallet.is_none() || p.wallet_due) && !self.house_in_flight(Kind::Wallet) {
            self.wallet_read();
        }
        self.ways_turn();
    }

    pub(crate) fn ways_turn(&mut self) {
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        let p = self.purse();
        if (p.ways.is_none() || p.ways_due) && !self.house_in_flight(Kind::Flows) {
            self.ways_read();
        }
    }

    fn wallet_read(&mut self) {
        let table = self.desk.held.deals.table.as_ref().and_then(|t| t.as_ref().ok()).filter(|t| t.whole()).cloned();
        let Some(ctx) = self.purse_ctx() else { return };
        let me = self.desk.addr.clone();
        let started = self.house_spawn(Kind::Wallet, Site::Page, false, move || {
            let of = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let read = || -> Result<Arc<Wallet>, Said> {
                let c = ctx()?;
                let held = match table {
                    Some(t) => miknah_wallet::balance::contracts_of(&t),
                    None => miknah_wallet::balance::contracts_of(&miknah_cli::standing::table(&c).map_err(of)?),
                };
                let chains = miknah_wallet::balance::read(&c, &held).map_err(of)?;
                let from = c.who().ok().and_then(|me| miknah_standard::order::addr_of("发送者", &me).ok());
                let fee = |chain: u64| {
                    let net = c.net(chain).ok()?;
                    let fees = miknah_chain::send::suggested_fees(&net).ok()?;
                    Some((chain, fees, from.map_or(0, |f| miknah_chain::send::new_state(&net, &f))))
                };
                let fees = chains.iter().filter(|x| x.got.is_ok()).filter_map(|x| fee(x.chain)).collect();
                Ok(Arc::new(Wallet { chains, fees }))
            };
            Landed::Wallet(me, read())
        });
        if started {
            self.purse().wallet_due = false;
        }
    }

    fn ways_read(&mut self) {
        let Some(ctx) = self.purse_ctx() else { return };
        let me = self.desk.addr.clone();
        let started = self.house_spawn(Kind::Flows, Site::Page, false, move || {
            let read = || -> Result<Arc<Ways>, Said> {
                let c = ctx()?;
                let of = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
                let p = miknah_wallet::purse::Purse::of(&c).map_err(of)?;
                let flows = p.rows().map_err(|(n, d)| Said::bad(&n, d))?;
                let _ = miknah_wallet::tx::fill(&p);
                Ok(Arc::new(Ways { flows, txs: miknah_wallet::tx::list(&c).map_err(of)? }))
            };
            Landed::Ways(me, read())
        });
        if started {
            self.purse().ways_due = false;
        }
    }

    pub(crate) fn quote(&mut self, verb: &'static str, args: &Args) -> Option<Quoted> {
        let key = format!("{verb} {}", args.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" "));
        let now = crate::house::desk::wall_now();
        let held = self.purse().quoted.clone().filter(|q| q.key == key);
        let fresh = held.as_ref().is_some_and(|q| now.saturating_sub(q.at) < STALE_SECS);
        if !fresh && !self.house_in_flight(Kind::Quote) && !self.sheet_acting() {
            let req = self.asks(verb, args);
            if let Ok(session) = self.desk.session.fork() {
                let (me, key) = (self.desk.addr.clone(), key.clone());
                self.house_spawn(Kind::Quote, Site::Sheet(SHEET), false, move || Landed::Quote(me, key, miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default()));
            }
        }
        held
    }

    pub(crate) fn purse_step(&mut self, step: Step, mut args: Args) -> crate::house::act::Said {
        let verb = verb_of(step).ok_or_else(|| step.name().to_string())?;
        let arg = |k: &str| args.iter().find(|(x, _)| *x == k).and_then(|(_, v)| v.parse::<u64>().ok());
        let site = arg("from-chain").or_else(|| arg("chain")).map_or(Write::Local, Write::Chain);
        if let Some(why) = self.write_why(site) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        if step != Step::WlFind && !args.iter().any(|(k, _)| *k == "send") {
            args.push(("send", "true".into()));
        }
        let session = self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
        let req = self.asks(verb, &args);
        self.desk.held.said = None;
        let me = self.desk.addr.clone();
        let place = if on_sheet(step) { Site::Sheet(SHEET) } else { Site::Page };
        let started = self.house_spawn(Kind::QueueAct, place, true, move || Landed::Purse(me, step, args, miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default()));
        Ok(if started { step.name() } else { "忙" }.to_string())
    }

    pub(crate) fn coin_word(&self, chain: u64, token: &str) -> String {
        if is_eth(token) { k7::NATIVE_SYMBOL.to_string() } else { miknah_cli::book::coin(chain, token, &self.desk.data).0 }
    }

    pub(crate) fn figure(&self, chain: u64, token: &str, raw: &str) -> String {
        if is_eth(token) {
            return crate::house::queue::eth(raw);
        }
        let known = miknah_cli::book::coin(chain, token, &self.desk.data);
        let decimals = known.1.or_else(|| self.desk.held.purse.wallet().and_then(|w| w.decimals(chain, token)));
        crate::house::coin::amount(raw, decimals, &known.0)
    }
}

pub fn is_eth(token: &str) -> bool {
    token.is_empty() || token == k7::FLOW_COIN_NATIVE
}

pub(crate) fn wallet_landed(sh: &mut Shell, me: &str, got: Result<Arc<Wallet>, Said>) {
    if !me.eq_ignore_ascii_case(&sh.desk.addr) {
        return;
    }
    sh.purse().wallet = Some(got);
    sh.desk.flush();
}

pub(crate) fn ways_landed(sh: &mut Shell, me: &str, got: Result<Arc<Ways>, Said>) {
    if !me.eq_ignore_ascii_case(&sh.desk.addr) {
        return;
    }
    let ended = |s: State| matches!(s, State::Filled | State::Expired);
    let over = got.as_ref().is_ok_and(|w| w.flows.iter().any(|r| ended(r.state)));
    let p = sh.purse();
    let gone = p.flows().len() > got.as_ref().map_or(usize::MAX, |w| w.flows.len());
    p.ways = Some(got);
    p.wallet_due |= gone || over;
    sh.desk.flush();
}

pub(crate) fn quote_landed(sh: &mut Shell, me: &str, key: String, body: &str) {
    if !me.eq_ignore_ascii_case(&sh.desk.addr) {
        return;
    }
    let got = answered(body);
    sh.purse().quoted = Some(Quoted { key, at: crate::house::desk::wall_now(), got });
}

fn answered(body: &str) -> Result<In, Said> {
    match crate::house::refusal::of_answer(crate::lang::lang(), body) {
        Some(s) => Err(s),
        None => read(body.as_bytes()).map_err(|_| Said::bad("E_OUTCOME_LOST", "")),
    }
}

fn stayed(sh: &Shell, args: &Args, body: &str) -> Option<(String, String)> {
    let v = read(body.as_bytes()).ok()?;
    let chain = args.iter().find(|(k, _)| *k == "chain")?.1.parse().ok()?;
    let all = |state: &str| -> Vec<String> { v.get("moves").and_then(In::as_arr).unwrap_or(&[]).iter().filter(|m| text(m, "state") == state).map(|m| sh.figure(chain, &text(m, "token"), &text(m, "amount"))).collect() };
    let (kept, moved) = (all("refused"), all("moved"));
    let join = i18n::t(Key::ListJoin);
    let next = if moved.is_empty() { String::new() } else { crate::fill!(Key::WlFormerCame; moved.join(&join)) };
    (!kept.is_empty()).then(|| (crate::fill!(Key::WlFormerStayed; kept.join(&join)), next))
}

fn did(sh: &Shell, step: Step, args: &Args, v: &In) -> Option<String> {
    let arg = |k: &str| args.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let chain = arg("chain").parse().unwrap_or_default();
    let last = v.get("txs").and_then(In::as_arr).and_then(<[In]>::last).map(|x| text(x, "tx")).filter(|x| !x.is_empty());
    let done = |k: Key| {
        let mut out = vec![i18n::t(k)];
        out.extend(last.clone().map(|x| miknah_contracts::table::short(&x)));
        Some(out.join(" \u{b7} "))
    };
    match step {
        Step::WlSend => Some([i18n::t(Key::WlSentSaid), sh.figure(chain, &text(v, "token"), &text(v, "amount"))].join(" \u{b7} ")),
        Step::WlFormerMove => {
            let n = v.get("moves").and_then(In::as_arr).map_or(0, |m| m.iter().filter(|x| text(x, "state") == "moved").count());
            Some(crate::fill!(Key::WlFormerMoved; n.to_string()))
        }
        Step::WlSwap if arg("gasless") == "true" => Some(i18n::t(Key::GlPlacedSaid)),
        Step::WlSwap => done(Key::WlSwappedSaid),
        Step::WlSwapCancel => Some(i18n::t(Key::GlCancelledSaid)),
        Step::WlWrap => done(Key::WlWrappedSaid),
        Step::WlUnwrap => done(Key::WlUnwrappedSaid),
        Step::WlRevoke => done(Key::WlRevokedSaid),
        Step::WlBridge => match text(v, "action").as_str() {
            "withdraw" => done(Key::WdStartedSaid),
            _ if text(v, "kind") == k7::FLOW_CCTP => done(Key::XBurnedSaid),
            _ => done(Key::FlowDepositedSaid),
        },
        Step::WlNext if text(v, "action") == "gasless" => Some(i18n::t(Key::GlPlacedSaid)),
        Step::WlNext => match text(v, "step").as_str() {
            eb::STEP_PROVE => done(Key::WdProvenSaid),
            fl::STEP_BURN => done(Key::XBurnedSaid),
            fl::STEP_DEPOSIT => done(Key::FlowDepositedSaid),
            _ if v.get("arrived").is_some() => Some(i18n::t(Key::XArrivedSaid)),
            _ => done(Key::WdClaimedSaid),
        },
        Step::WlFind => Some(i18n::t(Key::WlRecovered)),
        _ => None,
    }
}

pub(crate) fn landed(sh: &mut Shell, me: &str, step: Step, args: Args, body: &str) {
    let got = answered(body);
    sh.purse_forget();
    sh.purse().quoted = None;
    sh.funds_forget(false);
    match &got {
        Ok(v) if step == Step::WlFind => {
            let found = text(v, "found");
            sh.desk.held.done += 1;
            sh.purse().lit = Some(found);
        }
        Ok(_) => sh.desk.held.done += 1,
        Err(s) if s.name == miknah_cli::stop::E_SEND_STOPPED => sh.stopped_said(s),
        Err(s) if on_sheet(step) => sh.desk.held.said = Some(s.clone()),
        Err(s) => {
            let told = if step == Step::WlFormerMove { stayed(sh, &args, body) } else { None };
            sh.desk.sh.toast(told.map_or_else(|| Toast::refused(s), |(head, next)| Toast { head, next, ..Toast::refused(s) }));
        }
    }
    if let Some(head) = got.as_ref().ok().and_then(|v| did(sh, step, &args, v)) {
        sh.desk.sh.toast(Toast { tone: Tone::Note, head, next: String::new(), detail: None });
    }
    sh.chain_gas = Default::default();
    sh.desk.held.chains = None;
    if me.eq_ignore_ascii_case(&sh.desk.addr) {
        sh.queue_read();
        sh.ways_turn();
    }
    sh.desk.tr.push(step, miknah_wallet::mark::MOVES, got.map_or_else(|s| format!("{} · {}", s.name, s.detail), |_| "ok".into()));
    sh.desk.flush();
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Go {
    Do(Step, Args),
    Net,
    Swap(String),
    Look,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowKey {
    pub word: String,
    pub primary: bool,
    pub why: Option<String>,
    pub go: Go,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowView {
    pub id: String,
    pub head: String,
    pub sub: String,
    pub mark: crate::ethbridge::LineMark,
    pub keys: Vec<FlowKey>,
}

pub fn on_net(r: &Row) -> bool {
    matches!(k7::FlowKind::of(&r.flow.kind), Some(k7::FlowKind::EthDeposit | k7::FlowKind::EthWithdraw))
}

fn lost_tx(r: &Row) -> (u64, String) {
    let tx = r.lost.clone().unwrap_or_default();
    let on = r.flow.steps.iter().find(|s| s.tx.eq_ignore_ascii_case(&tx) && s.chain != 0).map_or(r.flow.from, |s| s.chain);
    (on, tx)
}

impl Shell {
    pub(crate) fn flow_amount(&self, r: &Row) -> String {
        self.figure(r.flow.from, &r.flow.coin, &r.flow.amount)
    }

    pub(crate) fn flow_head(&self, r: &Row) -> String {
        let f = &r.flow;
        let (coin, amount, to) = (self.coin_word(f.from, &f.coin), self.flow_amount(r), self.house_chain_named(f.to));
        match k7::FlowKind::of(&f.kind) {
            Some(k7::FlowKind::Swap) => crate::fill!(Key::WlFlowSwapHead; coin, self.coin_word(f.from, f.kept(fl::KEEP_GET).unwrap_or_default()), amount),
            Some(k7::FlowKind::Gasless) => crate::fill!(Key::GlHead; amount),
            Some(k7::FlowKind::Cctp | k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => crate::fill!(Key::FlowCrossHead; coin, to, amount),
            Some(k7::FlowKind::TokenDeposit) => crate::fill!(Key::FlowTokenHead; coin, to, amount),
            Some(k7::FlowKind::EthDeposit) => crate::fill!(Key::FlowDepositHead; amount, to),
            None => crate::fill!(Key::FlowUnknownHead; amount),
        }
    }

    pub(crate) fn flow_view(&self, r: &Row) -> FlowView {
        use crate::ethbridge::LineMark as M;
        let f = &r.flow;
        let t = |k: Key| i18n::t(k);
        let kind = k7::FlowKind::of(&f.kind);
        let busy = self.sending().then(|| t(Key::WlFlowWait));
        let gate = |chain: u64| self.write_why(Write::Chain(chain)).or_else(|| busy.clone());
        let flow = || vec![("flow", f.id.clone())];
        let (from, to) = (self.house_chain_named(f.from), self.house_chain_named(f.to));
        let key = |word: String, primary: bool, why: Option<String>, go: Go| FlowKey { word, primary, why, go };
        let next = |word: Key, why: Option<String>| key(t(word), true, why, Go::Do(Step::WlNext, flow()));
        let revoke = || key(t(Key::WlRevoke), false, gate(f.from), Go::Do(Step::WlRevoke, flow()));
        let until = f.kept(gasless::KEEP_VALID_TO).and_then(|x| x.parse::<u64>().ok()).map(miknah_contracts::when::minute).unwrap_or_default();
        let dry = self.desk.held.purse.wallet().and_then(|w| w.have(f.to, ETH)).is_some_and(|x| x.is_zero());
        let cancel = || key(t(Key::BoActCancel), false, busy.clone(), Go::Do(Step::WlSwapCancel, flow()));
        let mut keys = Vec::new();
        let (mut sub, mark) = match (r.state, &r.unread) {
            (State::AttestDown, _) => {
                keys.push(key(t(Key::FlowRetry), false, None, Go::Look));
                (t(Key::FlowAttestDown), M::Warn)
            }
            (State::Unsubmitted, _) => {
                keys.extend([next(Key::GlResubmit, busy.clone()), cancel()]);
                (t(Key::GlUnsubmitted), M::Warn)
            }
            (_, Some((n, d))) => (crate::house::refusal::line(crate::lang::lang(), n, d), M::Warn),
            (State::Signing, _) => (t(Key::FlowSigning), M::Busy),
            (State::Lost, _) => {
                let (chain, tx) = lost_tx(r);
                keys.push(key(t(Key::GoodsResend), true, gate(chain), Go::Do(Step::QueueResend, vec![("tx", tx.clone())])));
                keys.push(key(t(Key::OrdersVoidKey), false, gate(chain), Go::Do(Step::QueueVoid, vec![("tx", tx.clone())])));
                (crate::fill!(Key::LostSub; miknah_contracts::table::short(&tx)), M::Warn)
            }
            (State::Sent, _) if kind == Some(k7::FlowKind::Swap) => {
                let last = fl::step(f, fl::STEP_SWAP).is_some_and(|s| s.state == fl::SENT);
                (t(if last { Key::WlFlowSwapSent } else { Key::WlFlowApproveSent }), M::Busy)
            }
            (State::Sent, _) => (t(Key::OrdersSentAny), M::Busy),
            (State::Approved, _) => {
                let (word, on) = match kind {
                    Some(k7::FlowKind::Swap) => (Key::WlFlowApproved, Key::WlGoOn),
                    Some(k7::FlowKind::Cctp) => (Key::FlowApprovedCross, Key::FlowGoOnCross),
                    _ => (Key::FlowApprovedDep, Key::FlowGoOnDep),
                };
                if kind == Some(k7::FlowKind::Swap) {
                    keys.push(key(t(on), false, gate(f.from), Go::Swap(f.id.clone())));
                } else if r.resume {
                    keys.push(next(on, gate(f.from)));
                }
                keys.push(revoke());
                (crate::fill!(word; self.flow_amount(r)), M::Warn)
            }
            (State::Failed, _) if kind == Some(k7::FlowKind::Swap) => {
                keys.push(key(t(Key::WlGoOn), false, gate(f.from), Go::Swap(f.id.clone())));
                if !is_eth(&f.coin) {
                    keys.push(revoke());
                }
                (t(Key::WlFlowStepFailed), M::Warn)
            }
            (State::Failed, _) if matches!(kind, Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw)) => (crate::fill!(Key::WdFailed; from), M::Warn),
            (State::Failed, _) => (crate::fill!(Key::FlowFailed; to), M::Warn),
            (State::Arriving, _) if kind == Some(k7::FlowKind::TokenDeposit) => (crate::fill!(Key::FlowTokenArriving; to), M::Busy),
            (State::Arriving, _) => (t(if crate::ethbridge::arb(f.from, f.to) { Key::FlowSentArb } else { Key::FlowSentOp }), M::Busy),
            (State::Late, _) => (t(Key::FlowLate), M::Busy),
            (State::Unfinished, _) => (crate::fill!(Key::FlowUnfinished; to), M::Warn),
            (State::AwaitProof, _) => {
                keys.push(next(Key::FlowClaim, Some(t(Key::FlowAwaitWhy))));
                (t(Key::FlowAwait), M::Busy)
            }
            (State::ProofLate, _) => {
                keys.push(next(Key::FlowClaim, Some(t(Key::FlowProofLateWhy))));
                (t(Key::FlowProofLate), M::Busy)
            }
            (State::ClaimSent, _) if kind == Some(k7::FlowKind::Cctp) => {
                keys.push(next(Key::FlowClaim, Some(t(Key::FlowClaimingWhy))));
                (t(Key::FlowClaiming), M::Busy)
            }
            (State::ClaimSent, _) => (t(Key::OrdersSentAny), M::Busy),
            (State::Provable | State::Reprove, _) => {
                let word = if r.state == State::Reprove { Key::WdReproveKey } else { Key::WdProveKey };
                if dry {
                    keys.extend([next(word, Some(crate::fill!(Key::WdNoGasWhy; to))), key(t(Key::FlowToNet), false, None, Go::Net)]);
                    (crate::fill!(Key::WdNoGas; to), M::Warn)
                } else {
                    keys.push(next(word, gate(f.to)));
                    if r.state == State::Reprove { (t(Key::WdReprove), M::Warn) } else { (crate::fill!(Key::WdProvableOn; to), M::Ok) }
                }
            }
            (State::Claimable | State::ClaimFailed | State::Finalizable, _) if dry => {
                keys.extend([next(Key::FlowClaim, Some(crate::fill!(Key::FlowNoGasWhy; to))), key(t(Key::FlowToNet), false, None, Go::Net)]);
                (crate::fill!(Key::FlowNoGas; to), M::Warn)
            }
            (State::ClaimFailed, _) => {
                keys.push(next(Key::FlowClaim, gate(f.to)));
                (t(Key::FlowClaimBad), M::Warn)
            }
            (State::Claimable | State::Finalizable, _) => {
                keys.push(next(Key::FlowClaim, gate(f.to)));
                (crate::fill!(Key::FlowReady; to), M::Ok)
            }
            (State::AwaitGame, _) => {
                keys.push(next(Key::WdProveKey, Some(t(Key::WdAwaitWhy))));
                (t(Key::WdAwait), M::Busy)
            }
            (State::Proven, _) => {
                keys.push(next(Key::FlowClaim, Some(t(Key::WdProvenWhy))));
                (crate::fill!(Key::WdProven; f.next_at.map(miknah_contracts::when::minute).unwrap_or_default()), M::Busy)
            }
            (State::Open, _) => {
                keys.push(cancel());
                (crate::fill!(Key::GlOpen; until), M::Busy)
            }
            (State::Unconfirmed, _) => (t(Key::GlUnconfirmed), M::Busy),
            (State::Filled, _) => (crate::fill!(Key::GlFilled; crate::house::queue::eth(f.kept(gasless::KEEP_BOUGHT).unwrap_or("0"))), M::Ok),
            (State::Expired, _) => (t(Key::GlExpired), M::Warn),
            (State::CancelAsked, _) => (crate::fill!(Key::GlCancelled; until), M::Busy),
            (State::Unknown, None) => (t(Key::OrdersSentAny), M::Busy),
        };
        if kind == Some(k7::FlowKind::Cctp) && !f.key.is_empty() && !f.key.eq_ignore_ascii_case(&self.desk.addr) {
            sub = crate::fill!(Key::FlowOldKey; sub, miknah_contracts::table::short(&f.key));
        }
        FlowView { id: f.id.clone(), head: self.flow_head(r), sub, mark, keys }
    }
}

pub fn gasless_on(home: &[u64], chain: u64) -> Option<u64> {
    let offers = |c: u64| gasless::usdc_on(c).is_some() && home.contains(&c);
    if offers(chain) {
        return Some(chain);
    }
    (eb::lane(1, chain).is_some() && offers(1)).then_some(1)
}

pub fn kind_word(tx: &Tx) -> String {
    let k = match tx.what.as_str() {
        "walletBurn" => Key::WlKindDeposit,
        "walletGasless" => Key::WlKindGasless,
        "formerGas" | "handCoin" | "handRest" => Key::CardFormerMove,
        "pay" => return tx.period.map_or_else(|| i18n::t(Key::ActPay), |n| crate::fill!(Key::ActPayPeriod; (n + 1).to_string())),
        other => crate::house::queue::act_key(other),
    };
    i18n::t(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chain_without_a_gas_free_swap_is_sent_to_mainnet_only_where_eth_can_cross_back() {
        assert_eq!(gasless_on(&[1, 10], 1), Some(1));
        assert_eq!(gasless_on(&[1, 10], 10), Some(1), "victim: one short of a fee on OP and shown no way to get any");
        assert_eq!(gasless_on(&[10], 10), None);
        assert_eq!(gasless_on(&[31_337], 31_337), None);
    }

    #[test]
    fn every_step_of_the_wallet_is_a_verb_of_the_command_line() {
        for (step, verb) in VERBS {
            assert!(miknah_cli::verbs_own::BOOK.iter().any(|r| r.verb == verb), "{verb}");
            assert_eq!(verb_of(step), Some(verb));
        }
    }
}
