use miknah_chain::{txs, view, Net};
use miknah_cli::answer::s;
use miknah_cli::fault::{Rows, R};
use miknah_cli::home::Ctx;
use miknah_cli::send::{field, receipts, sent_by, HANDLED, INCLUDED, REPLACED, SUBMITTED};
use miknah_cli::shared::Flags;
use miknah_literals::constants as k7;
use miknah_literals::json::{In, Out};
use miknah_standard::order::hex_of;
use miknah_store::record::{Kind, Record};
use miknah_store::settings::Flow;
use miknah_terms::derive::keccak;
use miknah_terms::u256::U256;

use crate::purse::{down, Purse};

pub const GASLESS: &str = "walletGasless";
pub const E_WALLET_NO_TX: &str = "E_WALLET_NO_TX";
const FILLED_AT_ONCE: usize = 24;
const PARTIAL_SECS: u64 = 86_400;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tx {
    pub hash: String,
    pub chain: u64,
    pub what: String,
    pub state: String,
    pub at: u64,
    pub block: Option<u64>,
    pub from: String,
    pub to: String,
    pub token: Option<String>,
    pub amount: Option<String>,
    pub contract: Option<String>,
    pub title: Option<String>,
    pub period: Option<u64>,
    pub fee: Option<String>,
    pub l1_fee: Option<String>,
    pub partial: bool,
    pub service_fee: Option<String>,
    pub bought: Option<String>,
}

fn of(r: &Record, me: &str, named: &[(String, String)]) -> Option<Tx> {
    let text = |k: &str| field(r, k).filter(|v| !v.is_empty()).map(str::to_string);
    let contract = text("contract");
    let value = text("value").filter(|v| v != "0");
    let title = contract.as_deref().and_then(|c| named.iter().find(|(k, _)| k.eq_ignore_ascii_case(c))).map(|(_, t)| t.clone()).filter(|t| !t.is_empty());
    let amount = text("amount").or_else(|| value.clone());
    Some(Tx {
        hash: format!("0x{}", r.id),
        chain: field(r, "chain")?.parse().ok()?,
        what: text("what").unwrap_or_default(),
        state: text("state").unwrap_or_else(|| SUBMITTED.to_string()),
        at: text("at").and_then(|x| x.parse().ok()).unwrap_or(r.created),
        block: text("block").and_then(|b| b.parse().ok()),
        from: sent_by(r, me).to_string(),
        to: text("payee").or_else(|| text("to")).unwrap_or_default(),
        token: text("token"),
        amount,
        contract,
        title,
        period: text("period").and_then(|n| n.parse().ok()),
        fee: text("fee"),
        l1_fee: text("l1Fee"),
        partial: field(r, "feePartial") == Some("true"),
        service_fee: text("serviceFee"),
        bought: text("bought"),
    })
}

impl Tx {
    pub fn row(&self) -> Out {
        let mut m: Rows = vec![("at", Out::N(self.at)), ("chainId", Out::N(self.chain)), ("from", s(&self.from)), ("hash", s(&self.hash)), ("kind", s(&self.what)), ("state", s(&self.state)), ("to", s(&self.to))];
        m.extend(self.block.map(|b| ("block", Out::N(b))));
        m.extend(self.period.map(|n| ("period", Out::N(n + 1))));
        for (k, v) in [("amount", &self.amount), ("bought", &self.bought), ("fee", &self.fee), ("l1Fee", &self.l1_fee), ("ref", &self.contract), ("serviceFee", &self.service_fee), ("title", &self.title), ("token", &self.token)] {
            m.extend(v.as_ref().map(|v| (k, s(v))));
        }
        m.extend(self.partial.then_some(("feePartial", Out::B(true))));
        m.extend(k7::explorer_tx(self.chain, &self.hash).map(|u| ("explorer", s(u))));
        Out::O(m)
    }
}

fn gone(r: &Record) -> bool {
    field(r, REPLACED).is_some() && field(r, "state") != Some(INCLUDED) || field(r, "state") == Some(miknah_cli::send::VOID)
}

pub fn list(c: &Ctx) -> R<Vec<Tx>> {
    crate::mark::mark(crate::mark::WALLET);
    let me = c.who()?;
    let named: Vec<(String, String)> = miknah_cli::book::all_kept(c)?.iter().map(|k| (miknah_cli::book::contract_record(k.chain, &k.instance), miknah_cli::contracts::title_of(k))).collect();
    let mut all: Vec<Tx> = receipts(c, &me)?.iter().filter(|r| !gone(r)).filter_map(|r| of(r, &me, &named)).collect();
    all.sort_by(|a, b| b.at.cmp(&a.at).then(b.block.cmp(&a.block)).then(b.hash.cmp(&a.hash)));
    Ok(all)
}

fn transferred(logs: &[In], mine: &[String]) -> Option<(String, U256)> {
    let topic = hex_of(&keccak(b"Transfer(address,address,uint256)"));
    let mut sums: Vec<(String, U256, U256)> = Vec::new();
    for l in logs {
        let text = |x: Option<&In>| x.and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
        let t = l.get("topics").and_then(In::as_arr).unwrap_or_default();
        if t.len() != 3 || text(t.first()) != topic {
            continue;
        }
        let who = |i: usize| format!("0x{}", text(t.get(i)).get(26..).unwrap_or_default());
        let Some(v) = <[u8; 32]>::try_from(miknah_standard::order::bytes_of("data", &text(l.get("data"))).unwrap_or_default()).ok().map(|w| U256::from_be(&w)) else { continue };
        let (out, came) = (mine.contains(&who(1)), mine.contains(&who(2)));
        if out == came {
            continue;
        }
        let token = text(l.get("address"));
        if !sums.iter().any(|(k, ..)| *k == token) {
            sums.push((token.clone(), U256::ZERO, U256::ZERO));
        }
        if let Some(x) = sums.iter_mut().find(|(k, ..)| *k == token) {
            let cell = if out { &mut x.1 } else { &mut x.2 };
            *cell = miknah_standard::ladder::plus(cell, &v);
        }
    }
    let less = miknah_standard::ladder::less;
    sums.into_iter().map(|(t, out, came)| (t, if came.cmp_u(&out).is_gt() { less(&came, &out) } else { less(&out, &came) })).find(|(_, x)| !x.is_zero())
}

fn facts(net: &Net, hash: &str, mine: &[String], known: bool) -> R<Option<Vec<(String, String)>>> {
    let Some(g) = txs::receipt(net, hash)? else { return Ok(None) };
    let price = g.price.as_deref().and_then(U256::from_dec).unwrap_or(U256::ZERO);
    let l1 = g.l1_fee.as_deref().and_then(U256::from_dec);
    let run = price.mul_wide(&U256::from_u64(g.gas_used)).narrow().unwrap_or(U256::MAX);
    let fee = l1.map_or(run, |x| miknah_standard::ladder::plus(&run, &x));
    let mut out = vec![("fee".to_string(), fee.to_dec())];
    if let Ok((t, _)) = view::now(net, g.block) {
        out.push(("at".into(), t.timestamp.to_string()));
    }
    match l1 {
        Some(x) => out.push(("l1Fee".into(), x.to_dec())),
        None if crate::purse::has_code(net, &hex_of(&miknah_chain::send::DATA_FEE_ORACLE))? => out.push(("feePartial".into(), "true".into())),
        None => {}
    }
    if let Some((token, amount)) = transferred(&g.logs, mine).filter(|_| !known) {
        out.extend([("token".into(), token), ("amount".into(), amount.to_dec())]);
    }
    Ok(Some(out))
}

pub fn fill(p: &Purse<'_>) -> R<usize> {
    if !p.writes {
        return Ok(0);
    }
    let mut mine = p.c.keys()?;
    mine.extend(p.c.ways().ok().and_then(|w| w.fund.set().map(str::to_ascii_lowercase)));
    let bare = |r: &&Record| {
        let over = matches!(field(r, "state"), Some(INCLUDED | miknah_cli::send::REVERTED));
        let partial = field(r, "feePartial") == Some("true") && p.c.now < r.created.saturating_add(PARTIAL_SECS) && field(r, "at").is_some_and(|_| p.c.now > r.updated.saturating_add(60));
        over && field(r, "what") != Some(GASLESS) && (field(r, "fee").is_none() || partial)
    };
    let mut n = 0;
    for r in receipts(p.c, &p.me)?.iter().filter(bare).take(FILLED_AT_ONCE) {
        let Some(net) = field(r, "chain").and_then(|c| c.parse().ok()).and_then(|c| p.net(c).ok()) else { continue };
        let Ok(Some(more)) = facts(&net, &format!("0x{}", r.id), &mine, field(r, "amount").is_some()) else { continue };
        p.c.write()?.change_fields(&p.me, Kind::TxReceipt, &r.id, p.c.now, |f| {
            f.retain(|(k, _)| k != "feePartial" && !more.iter().any(|(m, _)| m == k));
            f.extend(more);
        })?;
        n += 1;
    }
    Ok(n)
}

pub fn keep_order(p: &Purse<'_>, f: &Flow, tx: &str, solver: &str, now: u64) -> R<()> {
    let kept = |k: &str| f.kept(k).unwrap_or_default().to_string();
    let fields: Vec<(String, String)> = [
        ("amount", f.amount.clone()),
        ("at", now.to_string()),
        ("bought", kept(crate::gasless::KEEP_BOUGHT)),
        ("chain", f.from.to_string()),
        ("fee", "0".to_string()),
        ("flow", f.id.clone()),
        ("from", solver.to_string()),
        (HANDLED, "1".to_string()),
        ("payee", f.key.clone()),
        ("serviceFee", kept(crate::gasless::KEEP_SERVICE_FEE)),
        ("state", INCLUDED.to_string()),
        ("token", f.coin.clone()),
        ("what", GASLESS.to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    p.c.write()?.put(&p.me, Kind::TxReceipt, tx.trim_start_matches("0x"), &fields, &[], p.c.now)?;
    Ok(())
}

fn settle(c: &Ctx) -> R<()> {
    let me = c.who()?;
    for chain in crate::balance::chains(c)?.into_iter().map(|(x, _)| x) {
        let open = miknah_cli::send::open_sends(c, &me, chain)?;
        let Ok(net) = c.net(chain) else { continue };
        open.iter().for_each(|r| drop(miknah_cli::direct::fared(c, &net, &me, r)));
    }
    Ok(())
}

pub fn answer(c: &Ctx, f: &Flags) -> R<Out> {
    settle(c)?;
    let p = Purse::of(c)?;
    let _ = fill(&p);
    let all = list(c)?;
    let rows: Vec<&Tx> = match f.one("--tx") {
        Some(tx) => vec![all.iter().find(|t| t.hash.eq_ignore_ascii_case(tx.trim())).ok_or_else(|| down(E_WALLET_NO_TX, format!("本机没有记过这一笔:{tx}")))?],
        None => all.iter().filter(|t| c.asked_chain.is_none_or(|x| x == t.chain)).collect(),
    };
    Ok(miknah_cli::answer::ok(vec![("txs", Out::A(rows.into_iter().map(Tx::row).collect()))]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(token: &str, from: &str, to: &str, n: u64) -> In {
        let word = |a: &str| In::Str(format!("0x{:0>64}", a.trim_start_matches("0x")));
        In::Obj(vec![("address".into(), In::Str(token.into())), ("data".into(), In::Str(format!("0x{n:064x}"))), ("topics".into(), In::Arr(vec![In::Str(hex_of(&keccak(b"Transfer(address,address,uint256)"))), word(from), word(to)]))])
    }

    #[test]
    fn what_a_transaction_moved_is_what_left_this_side_less_what_came_back() {
        let (me, vault, k) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let mine = [me.to_string(), vault.to_string()];
        let of = |l: &[In]| transferred(l, &mine).map(|(t, x)| (t, x.to_dec()));
        assert_eq!(of(&[log("0xd4", me, k, 90), log("0xd4", k, vault, 20)]), Some(("0xd4".into(), "70".into())), "victim: one told he paid more than he did");
        assert_eq!(of(&[log("0xd4", me, vault, 90)]), None, "from one own address to another nothing left");
        assert_eq!(of(&[log("0xd4", k, me, 5)]), Some(("0xd4".into(), "5".into())));
    }
}
