use std::time::Duration;

use miknah_chain::multi::{self, Ask};
use miknah_chain::send::{self, Deed, Fell, Outcome, PlainSigner, Priced};
use miknah_chain::{logs, txs, view, Home, Net};
use miknah_literals::constants as k7;
use miknah_literals::json::In;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::call;
use crate::chain::{Asked, Standing};
use crate::event;
use crate::fault::{Fault, Refusal, R};
use crate::gate::{Act, Name};
use crate::order::{addr_of, bytes_of, hex_of, Deal, Init};
use crate::precheck::{check, Checked};
use crate::sol;

pub const SAY_NOTHING_DUE: &str = "尚无到期事项";
pub const SAY_NOTHING_SWEPT: &str = "没有推出去";
pub const SAY_ALREADY_CONSENTED: &str = "这份同意已登记";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rehearsal {
    Passes,
    Refused(Refusal),
    Skipped(Party),
}

pub fn rehearse(net: &Net, d: &Deal, i: &Init, at: u64) -> R<Rehearsal> {
    let asked = Asked { net, at };
    let sides = [(Party::Serving, &d.offer().serving_key, d.offer_digest(), &i.serving), (Party::Paying, &d.terms.paying_key, d.contract_digest(), &i.paying)];
    for (p, key, digest, slot) in sides {
        if slot.is_empty() && !asked.consented(key, &digest)? {
            return Ok(Rehearsal::Skipped(p));
        }
    }
    let asks = opening(&asked, d, i)?;
    Ok(verdict(multi::read_as_one(net, &asks, at)?.value))
}

pub fn rehearse_by(net: &Net, d: &Deal, i: &Init, who: &str, at: u64) -> R<Rehearsal> {
    match rehearse(net, d, i, at)? {
        Rehearsal::Skipped(p) => {
            let asks = opening(&Asked { net, at }, d, i)?;
            Ok(multi::read_as_one_by(net, who, &asks, at).map_or(Rehearsal::Skipped(p), verdict))
        }
        said => Ok(said),
    }
}

fn opening(asked: &Asked<'_>, d: &Deal, i: &Init) -> R<Vec<Ask>> {
    let mut asks = vec![Ask { to: d.instance.clone(), data: Act::Init(Box::new(i.clone())).data(d)? }];
    if asked.standing(&d.instance)? == Standing::Absent {
        asks.insert(0, Ask { to: k7::PUBLIC_DEPLOYER.to_string(), data: call::deploy(&d.id) });
    }
    Ok(asks)
}

fn verdict(mut got: multi::Answers) -> Rehearsal {
    match got.pop() {
        Some(Ok(_)) => Rehearsal::Passes,
        Some(Err(bytes)) => Rehearsal::Refused(Refusal::of(&miknah_chain::said::revert_in(&bytes), Some(Name::Init))),
        _ => Rehearsal::Passes,
    }
}

#[derive(Clone, Debug)]
pub struct Ready {
    pub at: u64,
    pub checked: Checked,
    pub deed: Deed,
    pub priced: Option<Priced>,
}

pub fn preview(net: &Net, act: Name, from: &str, to: &str, data: &[u8], at: u64) -> R<Vec<u8>> {
    match view::preview(net, from, to, &hex_of(data), at)? {
        Ok(b) => Ok(b),
        Err(r) => Err(refused(&r, act)),
    }
}

fn refused(why: &miknah_chain::said::Revert, act: Name) -> Fault {
    let r = Refusal::of(why, Some(act));
    Fault::refused(r.name, r.arg, Some(act), "预演")
}

pub fn ready(net: &Net, d: &Deal, act: &Act, from: &str, at: u64) -> R<Ready> {
    let checked = check(net, d, act, from, at)?;
    let deed = Deed { to: addr_of("收件", &act.to(d))?, value: 0, data: act.data(d)?, again: act.name().again(), pushes: checked.pushes, route: checked.route };
    if checked.idle {
        return Ok(Ready { at, checked, deed, priced: None });
    }
    let priced = match send::price_or(net, &addr_of("发送者", from)?, &deed, at) {
        Ok(Ok(p)) => p,
        Ok(Err(why)) => return Err(refused(&why, act.name())),
        Err(e) => {
            preview(net, act.name(), from, &act.to(d), &deed.data, at)?;
            return Err(e.into());
        }
    };
    let (held, _) = view::balance(net, from, at)?;
    let held = U256::from_dec(&held).unwrap_or(U256::ZERO);
    let need = U256::from_dec(&priced.need_wei.to_string()).unwrap_or(U256::MAX);
    if held.cmp_u(&need) == core::cmp::Ordering::Less {
        return Err(Fault::fee_short(net.chain(), from, &held.to_dec(), &need.to_dec(), Some(act.name())));
    }
    Ok(Ready { at, checked, deed, priced: Some(priced) })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub emitter: String,
    pub log: event::Log,
}

pub fn events_of(d: &Deal, logs: &[In]) -> R<Vec<Seen>> {
    let text = |l: &In, k: &str| l.get(k).and_then(In::as_str).map(str::to_string).ok_or_else(|| Fault::Form(format!("日志上没有 {k}")));
    let mut out = Vec::new();
    let own = [d.instance.to_ascii_lowercase(), k7::LOGIC.to_ascii_lowercase()];
    for l in logs {
        let emitter = text(l, "address")?.to_ascii_lowercase();
        if !own.contains(&emitter) {
            continue;
        }
        let topics = l.get("topics").and_then(In::as_arr).unwrap_or(&[]).iter().map(|t| crate::order::b32_of("主题", t.as_str().unwrap_or_default())).collect::<R<Vec<_>>>()?;
        if topics.first().and_then(sol::event_by_topic).is_none() {
            continue;
        }
        out.push(Seen { emitter, log: event::decode(&topics, &bytes_of("日志的数据", &text(l, "data")?)?)? });
    }
    Ok(out)
}

pub fn did(d: &Deal, act: &Act, seen: &[Seen]) -> bool {
    let logic = k7::LOGIC.to_ascii_lowercase();
    let own = |name: &str| seen.iter().filter(|s| s.emitter == d.instance && s.log.name == name).collect::<Vec<_>>();
    let number = |s: &Seen, i: usize| s.log.args.get(i).and_then(|v| v.small().ok());
    let numbered = |name: &str, i: usize, n: u64| own(name).iter().any(|s| number(s, i) == Some(n));
    let ended = |claim: u64, outcomes: &[u64]| own("ClaimEnded").iter().any(|s| number(s, 0) == Some(claim) && number(s, 1).is_some_and(|o| outcomes.contains(&o)));
    let any = |names: &[&str]| names.iter().any(|n| !own(n).is_empty());
    match act {
        Act::Consent { digest, .. } => seen.iter().any(|s| s.emitter == logic && s.log.name == "Consented" && s.log.args.get(1).and_then(|v| v.word().ok()) == Some(*digest)),
        Act::AcceptFunding { .. } => seen.iter().any(|s| s.emitter == logic && s.log.name == "FundBound"),
        Act::Deploy => true,
        Act::Init(_) => own("Opened").iter().any(|s| s.log.args.first().and_then(|v| v.word().ok()) == Some(d.id)),
        Act::Redraw { .. } => any(&["Seated", "DrawArmed", "NoJudge", "Closed"]),
        Act::Pay { period } | Act::Credit { period } => numbered("PeriodPaid", 0, *period),
        Act::Register { amendment, .. } => own("Registered").iter().any(|s| number(s, 0) == Some(amendment.seq) && s.log.args.get(1).and_then(|v| v.word().ok()) == Some(amendment.hash)),
        Act::ClaimOnce { index } => numbered("OnceCredited", 0, *index),
        Act::FileClaim { filings } => own("ClaimFiled").len() == filings.len(),
        Act::RespondPay { claim, .. } => ended(*claim, &[1]),
        Act::Contest { claim, .. } => numbered("ClaimContested", 0, *claim) || ended(*claim, &[6]),
        Act::FollowUp { claim, .. } => numbered("ClaimFollowedUp", 0, *claim) || ended(*claim, &[6]),
        Act::Settle { claim, .. } => ended(*claim, &[4]),
        Act::AdvanceClaim { claim } => ended(*claim, &[2, 5, 6]),
        Act::Advance { .. } => any(&["JudgeLeft", "ClaimEnded", "DrawArmed", "Closed"]),
        Act::Terminate { .. } => any(&["Noticed"]),
        Act::Release { .. } => own("Closed").iter().any(|s| matches!(number(s, 0), Some(0 | 1))),
        Act::Sweep { .. } => any(&["Swept", "OverduePaid"]),
        Act::Commit { manifest } => own("Committed").iter().any(|s| s.log.args.get(2).and_then(|v| v.word().ok()) == Some(*manifest)),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Idle { says: &'static str },
    Landed { tx: String, block: u64, gas_used: Option<u64>, seen: Vec<Seen>, unread: Option<String> },
    Quiet { tx: String, block: u64, says: &'static str },
    Reverted { tx: String, block: u64 },
    Out { tx: String },
    Unsent { tx: String, why: String },
    Unnoted { tx: String, why: String },
}

fn idle_says(act: &Act) -> &'static str {
    match act {
        Act::Sweep { .. } => SAY_NOTHING_SWEPT,
        Act::Consent { .. } => SAY_ALREADY_CONSENTED,
        _ => SAY_NOTHING_DUE,
    }
}

pub struct Sender<'a> {
    pub home: &'a Home,
    pub net: &'a Net,
    pub signer: &'a dyn PlainSigner,
    pub wait: Duration,
    pub note: &'a dyn Fn(&str) -> miknah_chain::R<()>,
    pub done: &'a dyn Fn(&Fell) -> miknah_chain::R<()>,
}

pub fn send_ready(s: &Sender<'_>, d: &Deal, act: &Act, r: &Ready) -> R<Done> {
    let Some(priced) = &r.priced else { return Ok(Done::Idle { says: idle_says(act) }) };
    Ok(match send::send(s.home, s.net, s.signer, &r.deed, priced, s.wait, s.note, s.done)? {
        Outcome::Out { tx } => Done::Out { tx },
        Outcome::Unsent { tx, why } => Done::Unsent { tx, why: why.detail() },
        Outcome::LandedUnnoted { tx, why } => Done::Unnoted { tx, why: why.detail() },
        Outcome::Landed { tx, block, status: 1 } => landed(s.net, d, act, tx, block)?,
        Outcome::Landed { tx, block, .. } => Done::Reverted { tx, block },
    })
}

pub fn landed(net: &Net, d: &Deal, act: &Act, tx: String, block: u64) -> R<Done> {
    let receipt = match txs::receipt(net, &tx) {
        Ok(Some(r)) => Ok(r),
        Ok(None) => Err(format!("{tx} 已落在第 {block} 块,而回执还读不到")),
        Err(f) => Err(f.detail()),
    };
    let (gas_used, unread) = match &receipt {
        Ok(r) => (Some(r.gas_used), None),
        Err(why) => (None, Some(why.clone())),
    };
    let logs = match receipt {
        Ok(r) => r.logs,
        Err(_) => match logs::of_transaction(net, &[d.instance.clone(), k7::LOGIC.to_string()], &tx, block) {
            Ok(logs) => logs,
            Err(_) => return Ok(Done::Landed { tx, block, gas_used, seen: Vec::new(), unread }),
        },
    };
    let seen = events_of(d, &logs)?;
    if !did(d, act, &seen) {
        return Ok(Done::Quiet { tx, block, says: idle_says(act) });
    }
    Ok(Done::Landed { tx, block, gas_used, seen, unread })
}

pub fn send(s: &Sender<'_>, d: &Deal, act: &Act) -> R<Done> {
    let from = s.signer.from().map(|a| hex_of(&a)).ok_or_else(|| Fault::Form("签名的一方给不出地址".into()))?;
    let (at, _) = view::height(s.net)?;
    let r = ready(s.net, d, act, &from, at)?;
    send_ready(s, d, act, &r)
}
