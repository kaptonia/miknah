use miknah_chain::send::Again;
use miknah_cli::answer::s;
use miknah_cli::fault::{Fault, Rows, R};
use miknah_cli::shared::Flags;
use miknah_ethbridge::abi;
use miknah_literals::constants as k7;
use miknah_literals::json::{In, Out};
use miknah_standard::money::{self, Call};
use miknah_standard::order::{bytes_of, hex_of};
use miknah_standard::cctp;
use miknah_store::settings::Flow;
use miknah_terms::u256::U256;

use crate::flows::{self as fl, Row, State};
use crate::purse::{asked, down, height, native, over, told, Purse};
use crate::send::called;

pub const E_FLOW_NO_LANE: &str = "E_FLOW_NO_LANE";
pub const E_FLOW_NOT_YET: &str = "E_FLOW_NOT_YET";
pub const E_FLOW_NO_FLOW: &str = "E_FLOW_NO_FLOW";
pub const E_FLOW_NOTHING_NEXT: &str = "E_FLOW_NOTHING_NEXT";
pub const E_FLOW_NOT_HELD: &str = "E_FLOW_NOT_HELD";
pub const NO_LANE_SAY: &str = "这两条链之间没有这枚币的跨链通道";

pub const APPROVE: &str = "walletApprove";
pub const RESET: &str = "walletReset";
pub const BURN: &str = "walletBurn";
pub const CLAIM: &str = "walletClaim";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub lane: k7::Lane,
    pub kind: &'static str,
    pub spender: &'static str,
    pub last: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Home,
    Circle,
    Bridge,
}

pub fn way(coin: Option<&str>, from: u64, to: u64) -> Option<Way> {
    if crate::withdraw::lane(coin, from, to).is_some() {
        return Some(Way::Home);
    }
    if coin.is_none() {
        return miknah_ethbridge::table::lane(from, to).map(|_| Way::Bridge);
    }
    match k7::lane(coin, from, to)?.way {
        k7::Way::Withdraw => None,
        k7::Way::Cctp => Some(Way::Circle),
        k7::Way::Bridge(_) => Some(Way::Bridge),
    }
}

pub fn route_of(coin: Option<&str>, from: u64, to: u64) -> R<Route> {
    let no = || down(E_FLOW_NO_LANE, NO_LANE_SAY);
    let l = k7::lane(coin, from, to).ok_or_else(no)?;
    match l.way {
        k7::Way::Withdraw => Err(no()),
        k7::Way::Cctp => Ok(Route { lane: l, kind: k7::FLOW_CCTP, spender: k7::protocol(from, k7::Protocol::CctpMessenger).ok_or_else(no)?, last: fl::STEP_BURN }),
        k7::Way::Bridge(b) => Ok(Route { lane: l, kind: if coin.is_some() { k7::FLOW_TOKEN_DEPOSIT } else { k7::FLOW_ETH_DEPOSIT }, spender: b.send, last: fl::STEP_DEPOSIT }),
    }
}

impl Route {
    fn call(&self, me: &str, amount: &U256) -> R<Call> {
        let coin = self.lane.coin.unwrap_or_default();
        Ok(match self.lane.way {
            k7::Way::Cctp => {
                let to = k7::cctp_at(self.lane.to).ok_or_else(|| down(E_FLOW_NO_LANE, NO_LANE_SAY))?;
                cctp::deposit_for_burn(self.spender, &amount.to_be(), to.domain, me, coin, k7::CCTP_MIN_FINALITY)?
            }
            _ => crate::send::call_of(abi::bridge_erc20(self.spender, coin, self.lane.get.unwrap_or_default(), &amount.to_be(), k7::DEPOSIT_MIN_GAS).map_err(|e| down("E_FLOW_UNREAD", e))?),
        })
    }

    fn cap(&self) -> u64 {
        if self.kind == k7::FLOW_CCTP { k7::BURN_GAS } else { k7::TOKEN_DEPOSIT_GAS }
    }

    fn what(&self) -> &'static str {
        if self.kind == k7::FLOW_CCTP { BURN } else { crate::send::DEPOSIT }
    }
}

pub fn row_rows(r: &Row) -> Rows {
    vec![("flow", s(&r.flow.id)), ("nextAt", r.flow.next_at.map_or(Out::Null, Out::N)), ("state", s(r.state.word()))]
}

pub fn whole_rows(r: &Row) -> Rows {
    let mut m = row_rows(r);
    m.extend([("amount", s(&r.flow.amount)), ("fromChain", Out::N(r.flow.from)), ("toChain", Out::N(r.flow.to)), ("token", s(fl::coin_of(&r.flow).unwrap_or_default()))]);
    m
}

pub fn waits(token: &str, why: String, r: &Row) -> Fault {
    down(token, why).with(row_rows(r))
}

pub struct Step {
    pub name: &'static str,
    pub what: &'static str,
    pub call: Call,
    pub value: U256,
    pub cap: u64,
}

pub fn calls(steps: &[Step]) -> Out {
    Out::A(steps.iter().map(|x| Out::O(vec![("data", s(x.call.hex())), ("kind", s(x.name)), ("to", s(&x.call.to)), ("value", s(x.value.to_dec()))])).collect())
}

pub fn approvals(chain: u64, coin: &str, spender: &str, current: &U256, amount: &U256) -> R<Vec<Step>> {
    let mut out = Vec::new();
    if current == amount {
        return Ok(out);
    }
    if !current.is_zero() {
        out.push(Step { name: fl::STEP_RESET, what: RESET, call: money::approve(chain, coin, spender, &U256::ZERO)?, value: U256::ZERO, cap: k7::SWAP_APPROVE_GAS });
    }
    out.push(Step { name: fl::STEP_APPROVE, what: APPROVE, call: money::approve(chain, coin, spender, amount)?, value: U256::ZERO, cap: k7::SWAP_APPROVE_GAS });
    Ok(out)
}

pub fn half_said(kind: &str) -> &'static str {
    match k7::FlowKind::of(kind) {
        Some(k7::FlowKind::Swap | k7::FlowKind::Gasless) => "授权已上链,兑换未完成;可继续兑换或撤销授权",
        Some(k7::FlowKind::Cctp) => "授权已上链,销毁未完成;可继续跨链或撤销授权",
        _ => "授权已上链,存入未完成;可继续存入或撤销授权",
    }
}

impl Purse<'_> {
    pub fn series(&self, chain: u64, id: &str, coin: &str, amount: &str, steps: &[Step], through: Option<&miknah_chain::Net>) -> R<()> {
        let run = self.run(chain)?;
        let signer = self.c.signer(chain, miknah_vault::sign::Purpose::Send)?;
        let waited = fl::waits_landed(self.c)?;
        for (i, x) in steps.iter().enumerate() {
            let last = i + 1 == steps.len();
            let leg = fl::Leg { flow: id, step: x.name, what: x.what, token: coin, amount: if x.name == fl::STEP_RESET { "0" } else { amount }, waited: if last { self.c.flags.wait()? } else { waited }, through: through.filter(|_| last) };
            self.leg(&run, &signer, &x.call.deed(money::wei(&x.value)?, Again::Another)?, &leg).map_err(|e| self.stopped(id, e))?;
        }
        Ok(())
    }

    pub fn stopped(&self, id: &str, e: Fault) -> Fault {
        let f = self.flows().ok().and_then(|l| l.into_iter().find(|f| f.id == id));
        match f {
            Some(f) if miknah_ethbridge::steps::unsent(&f) => {
                let _ = self.done(id);
                e
            }
            Some(_) => match self.row(id) {
                Ok(Some(r)) => {
                    if r.state == State::Approved {
                        self.c.note(half_said(&r.flow.kind).to_string());
                    }
                    e.with(row_rows(&r))
                }
                _ => e,
            },
            None => e,
        }
    }

    pub fn bridge(&self, from: u64, to: u64, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let coin = f.one("--token").map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty());
        if way(coin.as_deref(), from, to) == Some(Way::Home) {
            return self.withdraw(from, to, coin.as_deref(), f);
        }
        let Some(coin) = coin else { return self.deposit(from, to, f) };
        let r = route_of(Some(&coin), from, to)?;
        let run = self.run(from)?;
        let want = self.wanted(from, Some(&coin), f)?;
        if f.sends() {
            if let Some(m) = self.sent_before(&run, &fl::Asks { what: r.what(), token: &coin, get: None, to, want: want.as_ref() })? {
                return Ok([vec![("action", s("bridge")), ("fromChain", Out::N(from)), ("kind", s(r.kind)), ("toChain", Out::N(to))], m].concat());
            }
        }
        let x = crate::send::coin_out(self.c, &run, &coin, f)?;
        if self.flows().map_err(told)?.iter().any(|f| fl::segment_open(f, from, &coin, r.spender)) {
            return Err(down(crate::send::E_FLOW_IN_FLIGHT, "这枚币的上一笔跨链还没有完成,请先继续或撤销授权"));
        }
        let current = money::allowance(&run.net, height(&run.net)?, &coin, &run.who, r.spender)?;
        let mut steps = approvals(from, &coin, r.spender, &current, &x.want)?;
        steps.push(Step { name: r.last, what: r.what(), call: r.call(&run.who, &x.want)?, value: U256::ZERO, cap: r.cap() });
        let caps: Vec<u64> = steps.iter().skip(1).map(|x| x.cap).collect();
        let fee = run.afford(&steps[0].call.deed(0, Again::Another)?, &caps)?;
        let mut m: Rows = vec![("action", s("bridge")), ("expectSecs", Out::N(r.lane.expect_secs)), ("fee", s(fee.to_string())), ("feeSource", s(miknah_cli::fees::source(!caps.is_empty()))), ("fromChain", Out::N(from)), ("get", s(r.lane.get.unwrap_or_default().to_ascii_lowercase())), ("kind", s(r.kind)), ("legs", Out::N(steps.len() as u64)), ("spender", s(r.spender.to_ascii_lowercase())), ("toChain", Out::N(to))];
        m.extend(x.rows(f));
        if r.kind == k7::FLOW_CCTP {
            let there = |net: &miknah_chain::Net| -> R<(u128, U256)> { Ok((miknah_chain::send::suggested_fees(net)?.at_gas(k7::CLAIM_GAS.saturating_add(crate::swap::more_on(net, &self.me).saturating_mul(2))), native(net, &self.me)?)) };
            m.extend(self.need(to).and_then(|net| there(&net)).ok().map(|(need, have)| ("claimFee", Out::O(vec![("have", s(have.to_dec())), ("need", s(need.to_string())), ("source", s(miknah_cli::fees::source(true)))]))));
        }
        if !f.sends() {
            m.extend([("calls", calls(&steps)), ("sent", Out::B(false)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let id = fl::id_of(&run.who, self.c.now, &x.want.to_dec());
        let names: Vec<&str> = steps[..steps.len() - 1].iter().map(|x| x.name).collect();
        let _signing = fl::signing_until_return(&id);
        let mut flow = fl::cross_flow(&id, r.kind, from, to, &run.who, &coin, &x.want.to_dec(), r.spender, &names, self.c.now);
        flow.put(fl::KEEP_ALL, if want.is_none() { "true" } else { "" });
        self.begin(flow).map_err(told)?;
        self.series(from, &id, &coin, &x.want.to_dec(), &steps, None)?;
        m.extend([("flow", s(&id)), ("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    pub fn next(&self, id: &str, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let Some(row) = self.row(id).map_err(told)? else {
            return Err(down(E_FLOW_NO_FLOW, format!("没有在途记录 {id},可能已到账或已清除")));
        };
        match k7::FlowKind::of(&row.flow.kind) {
            Some(k7::FlowKind::Gasless) => return self.order_again(&row, f),
            Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => return self.withdraw_next(&row, f),
            Some(k7::FlowKind::Swap) if row.state == State::Approved => return Err(waits(E_FLOW_NOTHING_NEXT, "兑换要照当下的价再发一次,请用 wallet-swap 继续,或用 wallet-allowance-revoke 撤销授权".into(), &row)),
            Some(_) => {}
            None => return Err(waits(fl::E_FLOW_UNKNOWN, row.unread.as_ref().map(|(_, d)| d.clone()).unwrap_or_default(), &row)),
        }
        match row.state {
            State::Claimable | State::ClaimFailed => self.claim(&row, f),
            State::Approved if row.resume => self.last(&row, f),
            State::AwaitProof | State::ProofLate => Err(waits(E_FLOW_NOT_YET, "证明还没有生成,生成后即可领取".into(), &row)),
            State::AttestDown => Err(waits(fl::E_FLOW_ATTEST_DOWN, format!("没有取到证明:{}", row.unread.as_ref().map(|(_, d)| d.as_str()).unwrap_or_default()), &row)),
            _ => Err(waits(E_FLOW_NOTHING_NEXT, format!("这一条现在是 {},没有要人做的一步", row.state.word()), &row)),
        }
    }

    fn last(&self, row: &Row, f: &Flags) -> R<Rows> {
        let flow = &row.flow;
        let r = route_of(fl::coin_of(flow), flow.from, flow.to)?;
        let run = self.run(flow.from)?;
        if !run.who.eq_ignore_ascii_case(&flow.key) {
            return Err(waits(E_FLOW_NOT_HELD, format!("授权在旧钥 {} 名下,请撤销授权,再由现行钥重新发起", flow.key), row));
        }
        let amount = U256::from_dec(&flow.amount).ok_or_else(|| down(fl::E_FLOW_UNREAD, format!("记录里的数额读不成:{}", flow.amount)))?;
        let step = Step { name: r.last, what: r.what(), call: r.call(&run.who, &amount)?, value: U256::ZERO, cap: r.cap() };
        let mut m: Rows = vec![("action", s("bridgeNext")), ("fee", s(run.afford(&step.call.deed(0, Again::Another)?, &[])?.to_string())), ("step", s(r.last))];
        m.extend(whole_rows(row));
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("tx", called(&step.call, &U256::ZERO)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let _signing = fl::signing_until_return(&flow.id);
        self.series(flow.from, &flow.id, &flow.coin, &flow.amount, &[step], None)?;
        m.extend([("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    fn lapsed(&self, net: &miknah_chain::Net, message: &[u8]) -> bool {
        let Ok(m) = cctp::message_of(message) else { return false };
        let ends = U256::from_be(&m.expiration);
        if ends.is_zero() {
            return false;
        }
        let Ok(at) = height(net) else { return false };
        let at = if k7::cctp_at(net.chain()).is_some_and(|c| c.l1_blocks) {
            let l1 = miknah_chain::block::block_whole(net, at).ok().and_then(|b| b.get("l1BlockNumber").and_then(In::as_str).and_then(|x| miknah_chain::seam::read_quantity(x).ok()));
            match l1 {
                Some(n) => n,
                None => return false,
            }
        } else {
            at
        };
        !over(&ends, &U256::from_u64(at))
    }

    fn fresh_proof(&self, flow: &Flow, nonce: &str, row: &Row) -> R<(Vec<u8>, Vec<u8>)> {
        let host = k7::attest_host(flow.from).unwrap_or_default();
        miknah_chain::attest::reattest(&host, nonce).map_err(|why| waits(fl::E_FLOW_ATTEST_DOWN, format!("证明已过期,没有取到新的:{why}"), row))?;
        let burn = fl::step(flow, fl::STEP_BURN).map(|x| x.tx.clone()).unwrap_or_default();
        let domain = flow.kept(fl::KEEP_SRC).and_then(|x| x.parse::<u32>().ok()).unwrap_or_default();
        let miknah_chain::attest::Attested::Ready(list) = miknah_chain::attest::fetch(&host, domain, &burn) else {
            return Err(waits(E_FLOW_NOT_YET, "证明已过期,新的还没有生成".into(), row));
        };
        let x = list.into_iter().find(|x| fl::accept(flow, x).is_ok()).ok_or_else(|| waits(fl::E_FLOW_ATTEST_DOWN, "证明服务新答的消息与记录不合".into(), row))?;
        let (m, a) = (hex_of(&x.message), hex_of(&x.attestation));
        let _ = self.change(&flow.id, |y| [(fl::KEEP_MESSAGE, &m), (fl::KEEP_ATTESTATION, &a)].into_iter().for_each(|(k, v)| y.put(k, v)));
        Ok((x.message, x.attestation))
    }

    fn claim(&self, row: &Row, f: &Flags) -> R<Rows> {
        let flow = &row.flow;
        let run = self.run(flow.to)?;
        let nonce = flow.kept(fl::KEEP_NONCE).unwrap_or_default().to_string();
        let mut m: Rows = vec![("action", s("claim")), ("step", s(fl::STEP_CLAIM))];
        m.extend(whole_rows(row));
        if fl::used_on(&run.net, &nonce).map_err(told)? {
            if f.sends() {
                self.done(&flow.id).map_err(Fault::Io)?;
            }
            m.extend([("arrived", Out::B(true)), ("sent", Out::B(false)), ("why", s("这一笔已经领过,记录已清除"))]);
            return Ok(m);
        }
        let at = k7::protocol(flow.to, k7::Protocol::CctpTransmitter).ok_or_else(|| down(E_FLOW_NO_LANE, NO_LANE_SAY))?;
        let kept = |k: &str| bytes_of("证明", flow.kept(k).unwrap_or_default());
        let (mut message, mut attestation) = (kept(fl::KEEP_MESSAGE)?, kept(fl::KEEP_ATTESTATION)?);
        if self.lapsed(&run.net, &message) {
            (message, attestation) = self.fresh_proof(flow, &nonce, row)?;
        }
        let call = cctp::receive_message(at, &message, &attestation)?;
        let deed = call.deed(0, Again::Another)?;
        m.push(("fee", s(run.afford(&deed, &[])?.to_string())));
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("tx", called(&call, &U256::ZERO)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let _ = self.change(&flow.id, |x| {
            if let Some(st) = x.steps.iter_mut().find(|st| st.step == fl::STEP_CLAIM) {
                (st.state, st.tx) = (String::new(), String::new());
            }
        });
        let signer = self.c.signer(flow.to, miknah_vault::sign::Purpose::Send)?;
        let get = flow.kept(fl::KEEP_GET).unwrap_or_default();
        let leg = fl::Leg { flow: &flow.id, step: fl::STEP_CLAIM, what: CLAIM, token: get, amount: &flow.amount, waited: self.c.flags.wait()?, through: None };
        let one = match self.leg(&run, &signer, &deed, &leg) {
            Ok(one) => one,
            Err(e) => {
                if fl::used_on(&run.net, &nonce) == Ok(true) {
                    let _ = self.done(&flow.id);
                }
                return Err(e);
            }
        };
        if one.block.is_some() {
            let _ = self.done(&flow.id);
        }
        m.extend(one.rows());
        m.extend([("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    pub fn free(&self, chain: u64, token: &str, who: &str) -> R<U256> {
        Ok(asked(&self.need(chain)?)?.balance(token, who)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USDC: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
    const USDT: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";

    #[test]
    fn a_usdc_address_is_routed_by_burn_and_never_as_eth() {
        let r = route_of(Some(USDC), 1, 10).expect("a lane");
        assert_eq!((r.kind, r.last), (k7::FLOW_CCTP, fl::STEP_BURN), "victim: one who gives a USDC address and has ETH moved instead");
        assert_eq!(route_of(None, 1, 10).map(|r| r.kind).ok(), Some(k7::FLOW_ETH_DEPOSIT));
        let usdt = route_of(Some(USDT), 1, 10).expect("a lane");
        assert_eq!((usdt.kind, usdt.spender), (k7::FLOW_TOKEN_DEPOSIT, "0x99C9fc46f92E8a1c0deC1b1747d010903E884bE1"));
        assert!(route_of(Some(k7::OP_OLD_USDT), 10, 1).is_err(), "back to mainnet is a withdrawal, never a deposit route");
        assert!(route_of(Some("0x6b175474e89094c44da98b954eedeac495271d0f"), 1, 10).is_err());
    }

    #[test]
    fn an_allowance_that_stands_at_another_amount_is_taken_to_zero_first_and_an_equal_one_is_not_sent_again() {
        let n = U256::from_u64;
        let names = |now: u64, want: u64| approvals(1, USDT, k7::spenders(1)[0], &n(now), &n(want)).expect("steps").iter().map(|x| x.name).collect::<Vec<_>>();
        assert_eq!(names(5, 5), Vec::<&str>::new());
        assert_eq!(names(0, 5), [fl::STEP_APPROVE]);
        assert_eq!(names(3, 5), [fl::STEP_RESET, fl::STEP_APPROVE], "victim: a USDT holder whose new approval is refused while the old one stands");
    }

    #[test]
    fn a_proof_is_taken_only_when_it_answers_the_record() {
        let me = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";
        let f = fl::cross_flow("x1", k7::FLOW_CCTP, 1, 10, me, USDC, "5000000", "0x28b5a0e9c621a5badaa536219b3a228c8168cf5d", &[], 7);
        let msg = |src: u32, to: &str, amount: u64| {
            [&1u32.to_be_bytes()[..], &src.to_be_bytes(), &2u32.to_be_bytes(), &[9u8; 32], &[0u8; 96], &[0u8; 8], &1u32.to_be_bytes(), &cctp::padded(USDC).unwrap(), &cctp::padded(to).unwrap(), &U256::from_u64(amount).to_be(), &[0u8; 128]].concat()
        };
        let signed = |m: Vec<u8>, v: i64| miknah_chain::attest::Signed { message: m, attestation: vec![1; 65], version: v };
        assert_eq!(fl::accept(&f, &signed(msg(0, me, 5_000_000), 2)), Ok(()));
        assert!(fl::accept(&f, &signed(msg(0, me, 5_000_000), 1)).is_err(), "a first-version answer is refused");
        assert!(fl::accept(&f, &signed(msg(3, me, 5_000_000), 2)).is_err(), "another source domain");
        assert!(fl::accept(&f, &signed(msg(0, "0x0000000000000000000000000000000000000001", 5_000_000), 2)).is_err(), "victim: one whose claim mints to someone else");
        assert!(fl::accept(&f, &signed(msg(0, me, 4), 2)).is_err(), "another amount");
    }
}
