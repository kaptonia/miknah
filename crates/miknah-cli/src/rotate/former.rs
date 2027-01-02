use miknah_chain::send::{Again, Deed};
use miknah_literals::json::Out;
use miknah_standard::order::addr_of;
use miknah_terms::u256::U256;

use super::list::{self, native};
use super::moving::{wei, Moved, Mover, State, REFUSED};
use crate::answer::{ok, s, undone};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::Sending;
use crate::shared::Flags;

pub const E_FORMER_REFUSED: &str = "E_FORMER_REFUSED";
pub const E_FORMER_NOTHING: &str = "E_FORMER_NOTHING";
const E_NO_IDENTITY: &str = "E_VAULT_NO_IDENTITY";

struct Plan {
    from: String,
    coins: Vec<(String, U256, bool)>,
    eth: U256,
    lack: u128,
    fee: u128,
    fixed: bool,
}

fn plan(c: &Ctx, m: &Mover<'_>, only: Option<&str>) -> R<Plan> {
    let asked = m.at()?;
    let mut coins = Vec::new();
    let all = only.map_or_else(|| list::coins_of(c, m.chain), |t| vec![t.to_string()]);
    for t in all {
        let amount = m.held(&t)?;
        if !amount.is_zero() {
            let takes = list::pushes(&asked, m.old, &t, m.new, &amount)?;
            coins.push((t, amount, takes));
        }
    }
    let go: Vec<String> = coins.iter().filter(|(_, _, takes)| *takes).map(|(t, _, _)| t.clone()).collect();
    let need = m.costs(&go)?;
    let (need, fixed) = (need.wei.saturating_mul(5) / 4, need.fixed);
    let eth = native(m.net(), m.old, asked.at)?;
    let lack = need.saturating_sub(wei(&eth));
    Ok(Plan { from: m.old.to_string(), coins, eth: if only.is_some() { U256::ZERO } else { eth }, lack, fee: need, fixed })
}

fn told(p: &Plan, m: &Mover<'_>) -> Vec<Out> {
    let row = |token: Option<&String>, amount: &U256, state: State| super::moved_row(&Moved { seat: m.seat, chain: m.chain, token: token.cloned(), amount: amount.to_dec(), fee: String::new(), state, stays: Vec::new(), fixed: false });
    let mut out: Vec<Out> = p.coins.iter().map(|(t, a, takes)| row(Some(t), a, if *takes { State::Ready } else { State::Refused })).collect();
    out.extend((!p.eth.is_zero()).then(|| row(None, &p.eth, State::Ready)));
    out
}

pub fn gift(old: &str, wei: u128) -> R<Deed> {
    Ok(Deed { to: addr_of("旧钥", old)?, value: wei, data: Vec::new(), again: Again::Another, pushes: 0, route: false })
}

pub fn tops_up(c: &Ctx, chain: u64, old: &str, wei: u128) -> R<()> {
    Sending::on(c, chain)?.landed(&gift(old, wei)?, "formerGas", &[]).map(drop)
}

pub fn run(c: &Ctx, f: &Flags) -> R<Out> {
    let (chain, me) = (c.chain()?, c.who()?);
    let from = f.need("--former")?.to_ascii_lowercase();
    if from == me || !c.keys()?.contains(&from) {
        return Err(Fault::down("H2", E_NO_IDENTITY, format!("{from} 不是本席的旧钥")));
    }
    if !c.who_on(chain)?.eq_ignore_ascii_case(&me) {
        return Err(Fault::named(super::E_OPEN, format!("第 {chain} 条链上的换钥还没有做完")));
    }
    let token = f.one("--token").map(str::to_ascii_lowercase);
    let m = Mover::on(c, c.seat, &from, &me, chain)?;
    let p = plan(c, &m, token.as_deref())?;
    if p.coins.is_empty() && (token.is_some() || wei(&p.eth) == 0) {
        return Err(Fault::named(E_FORMER_NOTHING, format!("{from} 在第 {chain} 条链上没有可转的余额")));
    }
    let mut rows = vec![("action", s("formerMove")), ("address", s(&me)), ("chainId", Out::N(chain)), ("from", s(&p.from)), ("paid", s(p.lack.to_string()))];
    if !c.flags.sends() {
        rows.extend([("fee", s(p.fee.to_string())), ("feeSource", s(crate::fees::source(p.fixed))), ("moves", Out::A(told(&p, &m))), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(rows));
    }
    let (mut out, mut stops) = (Vec::new(), Vec::new());
    if p.lack > 0 {
        tops_up(c, chain, &from, p.lack)?;
    }
    let stays = match &token {
        Some(t) => {
            if let Err(e) = m.coin(t, &mut out) {
                stops.push((t.clone(), e));
            }
            Vec::new()
        }
        None => {
            let (stays, stopped) = m.coins(false, &mut out);
            stops.extend(stopped.map(|e| ("coins".to_string(), e)));
            stays
        }
    };
    if token.is_none() {
        if let Err(e) = m.rest(&stays, &mut out) {
            stops.push(("ETH".to_string(), e));
        }
    }
    let refused = out.iter().filter(|x| x.state == State::Refused).filter_map(|x| x.token.clone());
    stops.extend(refused.map(|t| (t.clone(), Fault::named(E_FORMER_REFUSED, format!("{t} {REFUSED}")))));
    rows.extend([("moves", Out::A(out.iter().map(super::moved_row).collect())), ("sent", Out::B(!c.sent.borrow().is_empty())), ("txs", c.txs())]);
    Ok(if stops.is_empty() { ok(rows) } else { undone(&stops, rows) })
}
