use miknah_chain::{block, proof, view, Net};
use miknah_cli::answer::s;
use miknah_cli::fault::{Fault, Rows, R};
use miknah_cli::shared::Flags;
use miknah_ethbridge::steps::{self as ws, Judged, E_FLOW_USDT0};
use miknah_ethbridge::withdraw::{self as wd, Proves};
use miknah_ethbridge::{abi, deposit};
use miknah_literals::constants as k7;
use miknah_literals::ethbridge as eb;
use miknah_literals::json::{In, Out};
use miknah_standard::order::{addr_of, b32_of, bytes_of, hex_of};
use miknah_store::settings::Flow;
use miknah_terms::u256::U256;

use crate::flows::{self as fl, Row, State};
use crate::purse::{asked, chain_now, down, has_code, height, native, of_chain, over, said, told, Purse, Said};

const PROOF: &str = wd::E_FLOW_PROOF_UNREAD;

pub struct Pv {
    pub l1: Result<Net, Said>,
    pub l2: Net,
}

type Paths = (Vec<Vec<u8>>, Vec<Vec<u8>>);

fn unread(e: impl std::fmt::Display) -> Said {
    (PROOF.to_string(), e.to_string())
}

fn paths(v: Option<&In>) -> Vec<Vec<u8>> {
    v.and_then(In::as_arr).unwrap_or_default().iter().filter_map(|x| x.as_str().and_then(|h| bytes_of("证明", h).ok())).collect()
}

impl Pv {
    fn one(&self) -> Result<(&Net, u64), Said> {
        let net = self.l1.as_ref().map_err(Clone::clone)?;
        Ok((net, height(net).map_err(|e| said(&e))?))
    }

    fn proved(&self, net: &Net, addr: &str, slot: &str, n: u64) -> Result<Paths, Said> {
        let (v, _) = proof::storage_proof(net, addr, slot, n).map_err(|f| unread(f.detail()))?;
        let storage = v.get("storageProof").and_then(In::as_arr).and_then(|a| a.first()).map(|x| paths(x.get("proof"))).unwrap_or_default();
        let account = paths(v.get("accountProof"));
        if account.is_empty() { Err(unread("没有账户证明")) } else { Ok((account, storage)) }
    }
}

impl Proves for Pv {
    fn l1_call(&self, at: &str, data: &[u8]) -> Result<Vec<u8>, Said> {
        let (net, n) = self.one()?;
        let (raw, _) = view::call(net, at, &hex_of(data), n).map_err(of_chain)?;
        bytes_of("答", &raw).map_err(|e| (e.name().to_string(), e.detail()))
    }

    fn l1_answer(&self, at: &str, data: &[u8]) -> Result<Option<Vec<u8>>, Said> {
        let (net, n) = self.one()?;
        match miknah_standard::chain::call_raw(net, at, data, n) {
            Ok(b) => Ok(Some(b.value)),
            Err(e) if miknah_standard::chain::reverted(&e) => Ok(None),
            Err(e) => Err((e.name().to_string(), e.detail())),
        }
    }

    fn l1_now(&self) -> Result<u64, Said> {
        chain_now(self.one()?.0).map_err(|e| said(&e))
    }

    fn l2_head(&self) -> Result<u64, Said> {
        height(&self.l2).map_err(|e| unread(e.detail()))
    }

    fn l2_header(&self, n: u64) -> Result<(Vec<(String, String)>, [u8; 32]), Said> {
        let b = block::block_whole(&self.l2, n).map_err(|f| unread(f.detail()))?;
        let hash = b.get("hash").and_then(In::as_str).and_then(|h| b32_of("块哈希", h).ok()).ok_or_else(|| unread(format!("第 {n} 块没有哈希")))?;
        let fields = miknah_chain::ahead::HEADER_FIELDS.iter().filter_map(|k| b.get(k).and_then(In::as_str).map(|v| ((*k).to_string(), v.to_string()))).collect();
        Ok((fields, hash))
    }

    fn l2_proof(&self, node: usize, addr: &str, slot: &[u8; 32], n: u64) -> Option<(String, Result<Paths, Said>)> {
        let one = self.l2.each().into_iter().nth(node)?;
        let name = one.nodes().first().map(|x| x.said()).unwrap_or_default();
        Some((name, self.proved(&one, addr, &hex_of(slot), n)))
    }

    fn l1_cost(&self, gas: u64) -> Result<u128, Said> {
        Ok(miknah_chain::send::suggested_fees(self.one()?.0).map_err(of_chain)?.at_gas(gas))
    }

    fn l1_balance(&self, who: &str) -> Result<u128, Said> {
        let x = native(self.one()?.0, who).map_err(|e| said(&e))?;
        Ok(x.to_dec().parse().unwrap_or(u128::MAX))
    }

    fn l1_code(&self, who: &str) -> Result<bool, Said> {
        has_code(self.one()?.0, who).map_err(|e| said(&e))
    }

    fn l1_limit(&self, from: &str, call: &abi::Call) -> Result<Result<u64, String>, Said> {
        let (net, n) = self.one()?;
        let form = |e: miknah_standard::fault::Fault| (e.name().to_string(), e.detail());
        let deed = miknah_standard::money::Call { to: call.to.clone(), data: call.data.clone() }.deed(0, miknah_chain::send::Again::Another).map_err(form)?;
        match miknah_chain::send::price(net, &addr_of("发送者", from).map_err(form)?, &deed, n) {
            Ok(p) => Ok(Ok(p.limit)),
            Err(e) if miknah_chain::said::reverted_word(e.name(), &e.detail()) => Ok(Err(e.detail())),
            Err(e) => Err(of_chain(e)),
        }
    }
}

pub fn usdt0_on(coin: &str, from: u64) -> bool {
    from == eb::OP_WITHDRAW.from && coin.eq_ignore_ascii_case(k7::OP_USDT0)
}

pub fn lane(coin: Option<&str>, from: u64, to: u64) -> Option<eb::WithdrawLane> {
    eb::withdraw_lane(from, to).filter(|l| coin.is_none_or(|c| l.takes(c) || usdt0_on(c, from)))
}

fn state_of(x: ws::State) -> State {
    match x {
        ws::State::Signing => State::Signing,
        ws::State::Sent => State::Sent,
        ws::State::Failed => State::Failed,
        ws::State::AwaitGame => State::AwaitGame,
        ws::State::Provable => State::Provable,
        ws::State::Reprove => State::Reprove,
        ws::State::Proven => State::Proven,
        ws::State::ClaimSent => State::ClaimSent,
        ws::State::Finalizable => State::Finalizable,
    }
}

impl Purse<'_> {
    fn pv(&self, from: u64, to: u64) -> Result<Pv, Said> {
        Ok(Pv { l1: self.net(to), l2: self.net(from)? })
    }

    pub(crate) fn over(&self, f: &Flow) -> Result<bool, Said> {
        let Some(l) = eb::withdraw_lane(f.from, f.to) else { return Ok(true) };
        let Some(w) = ws::withdrawal_of(f) else { return Ok(false) };
        let p = self.pv(f.from, f.to)?;
        let facts = wd::facts(&p, &l)?;
        Ok(matches!(wd::stage(&p, &l, &facts, &w.hash(), &f.key)?, wd::Stage::Finalized))
    }

    pub(crate) fn judge_withdraw(&self, mut f: Flow) -> Option<Row> {
        let row = |f: Flow, state: State, unread: Option<Said>| {
            let explorer = f.steps.iter().rev().find(|x| !x.tx.is_empty()).and_then(|x| k7::explorer_tx(x.chain, &x.tx));
            Some(Row { flow: f, state, explorer, unread, resume: false, lost: None })
        };
        let p = match self.pv(f.from, f.to) {
            Ok(p) => p,
            Err(e) => {
                let state = if ws::unsent(&f) { State::Signing } else { State::Sent };
                return row(f, state, Some(e));
            }
        };
        match ws::judge(&p, self, self, self.c.now, &mut f) {
            Judged::NoLane => row(f, State::Unknown, Some((fl::E_FLOW_UNKNOWN.to_string(), "这一版的通道表里没有这条提回的通道".into()))),
            Judged::Gone => None,
            Judged::At(x, unread) => row(f, state_of(x), unread),
        }
    }

    pub fn withdraw(&self, from: u64, to: u64, coin: Option<&str>, f: &Flags) -> R<Rows> {
        let no = || down(crate::cross::E_FLOW_NO_LANE, crate::cross::NO_LANE_SAY);
        if coin.is_some_and(|c| usdt0_on(c, from)) {
            return Err(down(E_FLOW_USDT0, "USD₮0 不经 OP 官方桥回主网"));
        }
        let l = lane(coin, from, to).ok_or_else(no)?;
        let run = self.run(from)?;
        let want = self.wanted(from, coin, f)?;
        if f.sends() {
            if let Some(m) = self.sent_before(&run, &fl::Asks { what: WITHDRAW, token: coin.unwrap_or_default(), get: None, to, want: want.as_ref() })? {
                return Ok([vec![("action", s("withdraw")), ("fromChain", Out::N(from)), ("toChain", Out::N(to))], m].concat());
            }
        }
        let p = Pv { l1: Ok(self.need(to)?), l2: run.net.clone() };
        let checked = ws::check(&p, &l, &run.who, coin.is_some()).map_err(told)?;
        let mut m: Rows = vec![("action", s("withdraw")), ("claimAfter", Out::N(checked.claim_after)), ("fromChain", Out::N(from)), ("l1Have", s(checked.have.to_string())), ("l1Need", s(checked.need.to_string())), ("toChain", Out::N(to))];
        let form = |e: String| down("E_FLOW_UNREAD", e);
        let (call, amount, kind) = match coin {
            None => {
                let call = wd::initiate_call(&l, &run.who, eb::WITHDRAW_MIN_GAS).map_err(form)?;
                let x = crate::send::eth_out(&run, f, &crate::send::call_of(call.clone()))?;
                m.extend(x.rows(f));
                (call, x.want, k7::FLOW_ETH_WITHDRAW)
            }
            Some(c) => {
                let x = crate::send::coin_out(self.c, &run, c, f)?;
                m.extend(x.rows(f));
                (wd::token_call(&l, c, &x.want.to_be(), eb::WITHDRAW_MIN_GAS).map_err(form)?, x.want, k7::FLOW_TOKEN_WITHDRAW)
            }
        };
        let value = if coin.is_none() { amount } else { U256::ZERO };
        let id = fl::id_of(&run.who, self.c.now, &amount.to_dec());
        let mut flow = eb::withdraw(&id, kind, from, to, &run.who, coin.unwrap_or(k7::FLOW_COIN_NATIVE), &amount.to_dec(), self.c.now);
        flow.put(fl::KEEP_ALL, if want.is_none() { "true" } else { "" });
        self.first_leg(&run, f, m, &crate::send::call_of(call), &value, flow, eb::STEP_INITIATE, WITHDRAW)
    }

    pub fn withdraw_next(&self, r: &Row, f: &Flags) -> R<Rows> {
        let (step, what) = match r.state {
            State::Provable | State::Reprove => (eb::STEP_PROVE, PROVE),
            State::Finalizable => (eb::STEP_FINALIZE, FINALIZE),
            State::AwaitGame => return Err(crate::cross::waits(crate::cross::E_FLOW_NOT_YET, "还没有判定覆盖到这一笔提回,出了即可证明".into(), r)),
            State::Proven => return Err(crate::cross::waits(crate::cross::E_FLOW_NOT_YET, format!("已证明,{} 之后可领取", r.flow.next_at.unwrap_or_default()), r)),
            _ => return Err(crate::cross::waits(crate::cross::E_FLOW_NOTHING_NEXT, format!("这一笔提回现在是 {},没有要人做的一步", r.state.word()), r)),
        };
        let mut flow = r.flow.clone();
        let (run, signer) = self.as_key(flow.to, &flow.key)?;
        let p = Pv { l1: Ok(run.net.clone()), l2: self.need(flow.from)? };
        let at = if step == eb::STEP_FINALIZE { ws::State::Finalizable } else { ws::State::Provable };
        let next = ws::next(&p, self, &mut flow, at, &run.who).map_err(|(n, d)| if n == ws::E_FLOW_NOT_YET { crate::cross::waits(crate::cross::E_FLOW_NOT_YET, d, r) } else { told((n, d)) })?;
        let call = crate::send::call_of(next.call);
        let deed = call.deed(0, miknah_chain::send::Again::Another)?;
        let mut m: Rows = vec![("action", s(what)), ("step", s(step))];
        m.extend(crate::cross::whole_rows(r));
        let lack = self.covers(&run, &deed, &mut m)?;
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("tx", miknah_cli::send::called(&call.to, &call.data)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        self.tops_up(flow.to, &flow.key, lack)?;
        ws::opened(self, &flow.id, step);
        let leg = fl::Leg { flow: &flow.id, step, what, token: fl::coin_of(&flow).unwrap_or_default(), amount: &flow.amount, waited: self.c.flags.wait()?, through: None };
        let one = self.leg(&run, &signer, &deed, &leg)?;
        m.extend(one.rows());
        m.extend([("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn first_leg(&self, run: &miknah_cli::send::Sending<'_>, f: &Flags, mut m: Rows, call: &miknah_standard::money::Call, value: &U256, flow: Flow, step: &str, what: &str) -> R<Rows> {
        let whole = !value.is_zero() && flow.kept(fl::KEEP_ALL) == Some("true");
        let again = if whole { miknah_chain::send::Again::Rest } else { miknah_chain::send::Again::Another };
        let deed = call.deed(miknah_standard::money::wei(value)?, again)?;
        if !f.sends() {
            m.extend([("fee", s(run.afford(&deed, &[])?.to_string())), ("sent", Out::B(false)), ("tx", crate::send::called(call, value)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        crate::send::beside(run, &deed)?;
        run.afford(&deed, &[])?;
        let signer = self.c.signer(run.net.chain(), miknah_vault::sign::Purpose::Send)?;
        let (id, coin, amount) = (flow.id.clone(), fl::coin_of(&flow).unwrap_or_default().to_string(), flow.amount.clone());
        let _signing = fl::signing_until_return(&id);
        let sender = First { purse: self, run, signer: &signer, deed: &deed, leg: fl::Leg { flow: &id, step, what, token: &coin, amount: &amount, waited: self.c.flags.wait()?, through: None } };
        let bare = abi::Call { to: call.to.clone(), data: call.data.clone() };
        let one = match deposit::send_step(self, &sender, flow, step, &bare, &value.to_dec()) {
            Ok(one) => one,
            Err(deposit::Failed::Unsaved(e)) => return Err(told(e)),
            Err(deposit::Failed::Send(e)) => return Err(e.with(vec![("flow", s(&id))])),
        };
        if let Some(left) = run.left_with(&one.tx).filter(|_| whole) {
            m.iter_mut().filter(|(k, _)| *k == "amount").for_each(|(_, v)| *v = s(left.to_string()));
        }
        m.extend(one.rows());
        m.extend([("flow", s(&id)), ("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }
}

pub const WITHDRAW: &str = "walletWithdraw";
pub const PROVE: &str = "walletProve";
pub const FINALIZE: &str = "walletFinalize";

struct First<'a, 'b> {
    purse: &'a Purse<'b>,
    run: &'a miknah_cli::send::Sending<'b>,
    signer: &'a miknah_vault::sign::Signer,
    deed: &'a miknah_chain::send::Deed,
    leg: fl::Leg<'a>,
}

impl miknah_ethbridge::host::Sender for First<'_, '_> {
    type Sent = miknah_cli::send::One;
    type Fail = Fault;

    fn send(&self, _call: &abi::Call, _value: &str, _note: &dyn Fn(&str) -> Result<(), String>) -> Result<Self::Sent, Fault> {
        self.purse.leg(self.run, self.signer, self.deed, &self.leg)
    }

    fn tx_of(&self, sent: &Self::Sent) -> String {
        sent.tx.clone()
    }
}

pub fn enough(want: &U256, have: &U256, say: &dyn Fn(&U256) -> String) -> R<()> {
    if want.is_zero() {
        return Err(down("E_P7_AMOUNT", "金额要大于零"));
    }
    if over(want, have) { Err(down("E_P7_OVER", format!("超过可用余额:可用 {},要转 {}", say(have), say(want)))) } else { Ok(()) }
}

pub fn balance(net: &Net, token: &str, who: &str) -> R<U256> {
    Ok(asked(net)?.balance(token, who)?)
}
