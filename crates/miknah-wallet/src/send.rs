use miknah_chain::send::{Again, Deed};
use miknah_cli::answer::s;
use miknah_cli::book::sum_said;
use miknah_cli::fault::{Fault, Rows, R};
use miknah_cli::home::Ctx;
use miknah_cli::send::{field, open_sends, short_of_gas, Errand, Sending};
use miknah_cli::shared::Flags;
use miknah_ethbridge::deposit;
use miknah_literals::constants as k7;
use miknah_literals::ethbridge as eb;
use miknah_literals::json::Out;
use miknah_standard::money::{self, wei, Call};
use miknah_standard::order::{addr_of, hex_of};
use miknah_terms::u256::U256;

use crate::flows as fl;
use crate::purse::{down, has_code, height, native, over, told, Purse};
use crate::withdraw::enough;

pub const SEND: &str = "walletSend";
pub const DEPOSIT: &str = "walletDeposit";

pub const E_AGAIN: &str = "E_P7_AGAIN";
pub const E_NO_ETH: &str = "E_P7_NO_ETH";
pub const E_NO_TOKEN: &str = "E_P7_NO_TOKEN";
pub const E_SELF: &str = "E_P7_SELF";
pub const E_PENDING: &str = "E_P7_PENDING";
pub const E_FLOW_IN_FLIGHT: &str = "E_FLOW_IN_FLIGHT";
pub const E_FLOW_NO_BRIDGE: &str = "E_FLOW_NO_BRIDGE";

pub fn call_of(c: miknah_ethbridge::abi::Call) -> Call {
    Call { to: c.to, data: c.data }
}

pub fn called(call: &Call, value: &U256) -> Out {
    Out::O(vec![("data", s(call.hex())), ("to", s(&call.to)), ("value", s(value.to_dec()))])
}

fn units(f: &Flags, amount: &U256, decimals: Option<u8>) -> Rows {
    match decimals.filter(|_| f.on("--units-text")) {
        Some(d) => vec![("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(&amount.to_dec(), d, false)))],
        None => Vec::new(),
    }
}

pub struct EthOut {
    pub have: U256,
    pub want: U256,
    pub avail: U256,
    pub all: bool,
}

impl EthOut {
    pub fn again(&self) -> Again {
        if self.all { Again::Rest } else { Again::Another }
    }

    pub fn rows(&self, f: &Flags) -> Rows {
        let mut m = units(f, &self.want, Some(k7::NATIVE_DECIMALS));
        m.extend([("amount", s(self.want.to_dec())), ("available", s(self.avail.to_dec())), ("balance", s(self.have.to_dec())), ("feeKept", s(self.have.overflowing_sub(&self.avail).0.to_dec())), ("token", s(""))]);
        m
    }
}

pub(crate) fn typed(f: &Flags, decimals: impl FnOnce() -> R<u8>) -> R<Option<U256>> {
    let v = f.amount(decimals)?;
    if v.is_some_and(|v| v.is_zero()) { Err(down("E_P7_AMOUNT", "金额要大于零")) } else { Ok(v) }
}

pub fn of_wei(x: u128) -> U256 {
    U256::from_dec(&x.to_string()).unwrap_or(U256::MAX)
}

pub fn eth_out(run: &Sending<'_>, f: &Flags, call: &Call) -> R<EthOut> {
    let have = native(&run.net, &run.who)?;
    let want = typed(f, || Ok(k7::NATIVE_DECIMALS))?;
    if let Some(w) = &want {
        enough(w, &have, &|x| k7::ether(&x.to_dec()))?;
    }
    if have.is_zero() {
        return Err(down(E_NO_ETH, "这把钥上没有 ETH"));
    }
    let deed = call.deed(want.map_or(Ok(0), |w| wei(&w))?, Again::Rest)?;
    let (from, at) = (addr_of("发送者", &run.who)?, height(&run.net)?);
    let p = if want.is_some() { miknah_chain::send::price(&run.net, &from, &deed, at)? } else { miknah_chain::send::rest_of(&run.net, &from, &deed, 0, at)?.1 };
    let (have_wei, fee) = (wei(&have)?, p.fees.cap_wei());
    let room = if call.data.is_empty() { 0 } else { p.fees.with_data(0).cap_wei() / 4 };
    let kept = p.fees.emptying().cap_wei().saturating_add(room);
    let avail = of_wei(have_wei.saturating_sub(kept));
    match want {
        Some(w) if over(&w, &of_wei(have_wei.saturating_sub(fee))) => Err(short_of_gas(run.net.chain(), &run.who, have_wei, wei(&w)?.saturating_add(fee))),
        Some(w) => Ok(EthOut { have, want: w, avail, all: false }),
        None if avail.is_zero() => Err(down(E_NO_ETH, "留足手续费之后没有可转的 ETH")),
        None => Ok(EthOut { have, want: avail, avail, all: true }),
    }
}

pub struct CoinOut {
    pub token: String,
    pub have: U256,
    pub want: U256,
    pub decimals: Option<u8>,
}

impl CoinOut {
    pub fn rows(&self, f: &Flags) -> Rows {
        let mut m = units(f, &self.want, self.decimals);
        m.extend([("amount", s(self.want.to_dec())), ("available", s(self.have.to_dec())), ("balance", s(self.have.to_dec())), ("token", s(&self.token))]);
        m
    }
}

pub fn coin_out(c: &Ctx, run: &Sending<'_>, token: &str, f: &Flags) -> R<CoinOut> {
    let token = token.to_ascii_lowercase();
    let chain = run.net.chain();
    if !has_code(&run.net, &token)? {
        return Err(Fault::down("A1", miknah_vault::tokens::R_NO_CODE, token));
    }
    let have = crate::withdraw::balance(&run.net, &token, &run.who)?;
    let want = typed(f, || c.decimals(chain, &token))?;
    if have.is_zero() {
        return Err(down(E_NO_TOKEN, "该代币没有可转出的余额"));
    }
    let want = want.unwrap_or(have);
    enough(&want, &have, &|x| sum_said(c, chain, &token, x))?;
    let decimals = if f.on("--units-text") { c.decimals(chain, &token).ok() } else { None };
    Ok(CoinOut { token, have, want, decimals })
}

pub fn vouched(c: &Ctx, to: &str) -> bool {
    let ours = |a: &str| miknah_vault::records::seat_of(a).is_ok_and(|(row, role)| row.current(role).is_some_and(|k| k.hex().eq_ignore_ascii_case(a)));
    ours(to) || miknah_cli::labels::entries(c).unwrap_or_default().iter().any(|e| e.address.eq_ignore_ascii_case(to))
}

fn twice(c: &Ctx, f: &Flags, to: &str) -> R<()> {
    match f.one("--to-again") {
        Some(x) if !x.trim().eq_ignore_ascii_case(to) => Err(down(E_AGAIN, "两次填写的地址不一致")),
        None if c.party == miknah_terms::derive::Party::Serving && !vouched(c, to) => Err(down(E_AGAIN, "地址簿里没有这个地址,要 --to-again 再填一遍")),
        _ => Ok(()),
    }
}

pub(crate) fn beside(run: &Sending<'_>, deed: &Deed) -> R<()> {
    let to = hex_of(&deed.to);
    let same = |r: &miknah_store::record::Record, k: &str, v: &str| field(r, k).is_some_and(|x| x.eq_ignore_ascii_case(v));
    let me = run.c.who()?;
    let whole = |r: &miknah_store::record::Record| deed.again == Again::Rest && miknah_cli::send::whole(r);
    let other = |r: &miknah_store::record::Record| same(r, "to", &to) && same(r, "data", &hex_of(&deed.data)) && !same(r, "value", &deed.value.to_string()) && !whole(r) && miknah_cli::send::sent_by(r, &run.who).eq_ignore_ascii_case(&run.who);
    for r in open_sends(run.c, &me, run.net.chain())?.iter().filter(|r| other(r)) {
        if miknah_cli::direct::fared(run.c, &run.net, &me, r)?.word == miknah_cli::send::SUBMITTED {
            return Err(down(E_PENDING, format!("0x{} 转给同一地址,还没有上链", r.id)));
        }
    }
    Ok(())
}

pub(crate) fn left_before(run: &Sending<'_>, deed: &Deed, what: &str, mut m: Rows) -> R<Option<Out>> {
    let Some(one) = run.left_before(deed, what)? else { return Ok(None) };
    m.extend(one.rows());
    m.extend([("already", Out::B(true)), ("sent", Out::B(true)), ("txs", run.c.txs())]);
    Ok(Some(miknah_cli::answer::ok(m)))
}

pub(crate) fn short(e: &Fault) -> bool {
    miknah_cli::send::no_fee(e)
}

fn asked(c: &Ctx, f: &Flags, to: &str, chain: u64) -> R<Option<(Deed, String, U256)>> {
    let token = f.one("--token").map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty());
    let want = typed(f, || token.as_ref().map_or(Ok(k7::NATIVE_DECIMALS), |t| c.decimals(chain, t)))?;
    Ok(match (&token, want) {
        (Some(t), Some(w)) => Some((money::transfer(t, to, &w)?.deed(0, Again::Another)?, t.clone(), w)),
        (Some(_), None) => None,
        (None, w) => {
            let again = if w.is_some() { Again::Another } else { Again::Rest };
            let w = w.unwrap_or(U256::ZERO);
            Some((Call { to: to.to_string(), data: Vec::new() }.deed(wei(&w)?, again)?, String::new(), w))
        }
    })
}

pub fn send(c: &Ctx, f: &Flags) -> R<Out> {
    crate::mark::mark(crate::mark::WALLET);
    let chain = c.chain()?;
    let to = hex_of(&addr_of("转入地址", f.need("--to")?.trim())?);
    twice(c, f, &to)?;
    let run = Sending::on(c, chain)?;
    if to.eq_ignore_ascii_case(&run.who) {
        return Err(down(E_SELF, "转入地址就是这把钥自己"));
    }
    let mut m: Rows = vec![("action", s("send")), ("chainId", Out::N(chain)), ("to", s(&to))];
    if let Some((deed, token, want)) = asked(c, f, &to, chain)?.filter(|_| f.sends()) {
        let head: Rows = vec![("action", s("send")), ("amount", s(want.to_dec())), ("chainId", Out::N(chain)), ("to", s(&to)), ("token", s(token))];
        if let Some(out) = left_before(&run, &deed, SEND, head)? {
            return Ok(out);
        }
    }
    let (mut deed, token, mut amount) = match f.one("--token").filter(|t| !t.trim().is_empty()) {
        Some(t) => {
            let x = coin_out(c, &run, t, f)?;
            m.extend(x.rows(f));
            (money::transfer(&x.token, &to, &x.want)?.deed(0, Again::Another)?, x.token, x.want)
        }
        None => {
            let call = Call { to: to.clone(), data: Vec::new() };
            let x = eth_out(&run, f, &call)?;
            m.extend(x.rows(f));
            let deed = call.deed(wei(&x.want)?, x.again())?;
            beside(&run, &deed)?;
            (deed, String::new(), x.want)
        }
    };
    let rest = deed.again == Again::Rest;
    m.push(("fee", s(if rest { m.iter().find(|(k, _)| *k == "feeKept").map(|(_, v)| v.clone()).map_or(String::new(), |v| if let Out::S(x) = v { x } else { String::new() }) } else { run.afford(&deed, &[])?.to_string() })));
    if !f.sends() {
        m.extend([("sent", Out::B(false)), ("tx", Out::O(vec![("data", s(hex_of(&deed.data))), ("to", s(hex_of(&deed.to))), ("value", s(deed.value.to_string()))])), ("why", s(miknah_cli::send::NOT_ASKED))]);
        return Ok(miknah_cli::answer::ok(m));
    }
    let quiet = |_: &str| {};
    let mut tries = 0;
    let one = loop {
        let mut priced = None;
        if rest {
            let fee = miknah_chain::send::suggested_fees(&run.net)?.at_gas(miknah_chain::send::SEND_GAS);
            let Some(left) = run.rest(&deed, fee / 10 * tries)? else { return Err(down(E_NO_ETH, "留足手续费之后没有可转的 ETH")) };
            (deed, priced, amount) = (left.deed.clone(), Some(left.priced), of_wei(left.deed.value));
            m.iter_mut().filter(|(k, _)| *k == "amount").for_each(|(_, v)| *v = s(amount.to_dec()));
        }
        let more = [("amount", amount.to_dec()), ("payee", to.clone()), ("token", token.clone())].map(|(k, v)| (k.to_string(), v));
        match run.errand_at(&deed, priced, &Errand { back: Some(&quiet), ..Errand::plain(SEND, &more, c.flags.wait()?) }) {
            Err(e) if rest && tries < 2 && short(&e) => tries += 1,
            got => break got?,
        }
    };
    if let Some(left) = run.left_with(&one.tx).filter(|_| rest) {
        m.iter_mut().filter(|(k, _)| *k == "amount").for_each(|(_, v)| *v = s(left.to_string()));
    }
    m.extend(one.rows());
    m.extend([("sent", Out::B(true)), ("txs", c.txs())]);
    Ok(miknah_cli::answer::ok(m))
}

impl Purse<'_> {
    pub fn deposit(&self, from: u64, to: u64, f: &Flags) -> R<Rows> {
        let l = eb::lane(from, to).ok_or_else(|| down(crate::cross::E_FLOW_NO_LANE, crate::cross::NO_LANE_SAY))?;
        let run = self.run(from)?;
        let want = self.wanted(from, None, f)?;
        if f.sends() {
            if let Some(m) = self.sent_before(&run, &crate::flows::Asks { what: DEPOSIT, token: "", get: None, to, want: want.as_ref() })? {
                return Ok([vec![("action", s("deposit")), ("fromChain", Out::N(from)), ("toChain", Out::N(to))], m].concat());
            }
        }
        if deposit::in_flight(&self.flows().map_err(told)?, from, to) {
            return Err(down(E_FLOW_IN_FLIGHT, "上一笔存入还没有到账,到账后再存"));
        }
        let bridge = l.bridge.send;
        if !has_code(&run.net, bridge)? {
            return Err(down(E_FLOW_NO_BRIDGE, format!("第 {from} 条链的 {bridge} 上没有代码,这条链上没有官方桥")));
        }
        let call = call_of(deposit::call_for(l.bridge.kind, bridge).map_err(|e| down("E_FLOW_UNREAD", e))?);
        let x = eth_out(&run, f, &call)?;
        let mut m: Rows = vec![("action", s("deposit")), ("expectSecs", Out::N(l.expect_secs)), ("fromChain", Out::N(from)), ("toChain", Out::N(to))];
        m.extend(x.rows(f));
        let id = fl::id_of(&run.who, self.c.now, &x.want.to_dec());
        let mut flow = eb::deposit(&id, from, to, &run.who, &x.want.to_dec(), self.c.now);
        flow.put(crate::flows::KEEP_ALL, if want.is_none() { "true" } else { "" });
        self.first_leg(&run, f, m, &call, &x.want, flow, eb::STEP_DEPOSIT, DEPOSIT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_units_said_are_the_units_sent() {
        let f = Flags::read(&["--units-text".into(), "true".into()]).expect("flags");
        let m = units(&f, &U256::from_u64(1_500_000), Some(6));
        assert_eq!(miknah_literals::json::write(&Out::O(m)), br#"{"amountDecimals":6,"amountText":"1.5"}"#.to_vec());
    }
}
