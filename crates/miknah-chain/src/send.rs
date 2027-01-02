use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;

use zikaron_anchor::node;
use zikaron_anchor::nonce::{self, Own};
use zikaron_anchor::send as plain;
use zikaron_anchor::trouble::{Code, Trouble, Why};
use zikaron_core::json::Value;
use zikaron_send::one::{self, Call, Stopped, Through};
use zikaron_send::sent;

use miknah_literals::constants::{ether, PUSH_ROOM_GAS, ROUTE_ROOM_GAS, TX_GAS_MAX};

use crate::act::Home;
use crate::fate::{self, Fate};
use crate::floor;
use crate::form::{list, row, text, topic};
use crate::nodes::Net;
use crate::said::{of_trouble, Fault, Revert, R};
use crate::seam::{self, quantity};
use crate::view::{ask_ahead, from_nodes, off_the_book, Reading};

pub use zikaron_anchor::send::Again as Resigned;
pub use zikaron_anchor::send::*;
pub use zikaron_send::one::{as_sent, Again, Fell, PlainSigner};
pub use zikaron_send::sent::{raw_at, Seal};

pub const GAS_LIMIT: u64 = TX_GAS_MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deed {
    pub to: [u8; 20],
    pub value: u128,
    pub data: Vec<u8>,
    pub again: Again,
    pub pushes: u64,
    pub route: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Priced {
    pub estimated: u64,
    pub limit: u64,
    pub fees: Fees,
    pub need_wei: u128,
}

pub fn limit_of(estimated: u64, pushes: u64, route: bool) -> Option<u64> {
    if estimated > TX_GAS_MAX {
        return None;
    }
    let room = pushes.saturating_mul(PUSH_ROOM_GAS).saturating_add(if route { ROUTE_ROOM_GAS } else { 0 });
    Some(plain::limit_for(estimated).saturating_add(room).min(TX_GAS_MAX))
}

fn at_height(params: &Value, at: u64) -> Value {
    match params {
        Value::Arr(ps) => match ps.split_last() {
            Some((Value::Str(_), head)) if head.len() == 1 => list(vec![head[0].clone(), text(quantity(at))]),
            _ => params.clone(),
        },
        other => other.clone(),
    }
}

fn data_fee_at(net: &Net, eps: &[node::Endpoint], fees: &Fees, a: &Deed, at: u64) -> R<u128> {
    let draft = fees.draft(net.chain(), a.to, a.value, &a.data);
    let mut ask = |method: &str, params: &Value| {
        let params = at_height(params, at);
        let got = match method {
            seam::M_CALL => node::ask_call(eps, method, &params).map_err(|(t, _)| t),
            _ => node::ask(eps, method, &params),
        };
        got.map(|r| r.value)
    };
    let shape = |method: &str, v: &Value| Trouble::text(Code::ChainShape, format!("{method} {v:?}"));
    plain::data_fee(&draft, &mut ask, &shape).map_err(|t| of_trouble(&t))
}

fn over_cap(estimated: impl std::fmt::Display) -> Fault {
    Fault::Execution(format!("gas-too-low 估算 {estimated} {} {TX_GAS_MAX}", crate::said::SAID_OVER_CAP))
}

pub fn price(net: &Net, from: &[u8; 20], a: &Deed, at: u64) -> R<Priced> {
    match estimated(net, from, a, at)? {
        Ok(p) => Ok(p),
        Err(t) => Err(of_trouble(&t)),
    }
}

pub fn price_or(net: &Net, from: &[u8; 20], a: &Deed, at: u64) -> R<Result<Priced, Revert>> {
    match estimated(net, from, a, at)? {
        Ok(p) => Ok(Ok(p)),
        Err(t) => match crate::view::agreed_refusal(&t).filter(|r| !matches!(r, Revert::Silent)) {
            Some(why) => Ok(Err(why)),
            None => Err(of_trouble(&t)),
        },
    }
}

fn estimated(net: &Net, from: &[u8; 20], a: &Deed, at: u64) -> R<Result<Priced, Trouble>> {
    crate::seam();
    off_the_book(seam::M_ESTIMATE_GAS)?;
    let mut cells = vec![("data", text(topic(&a.data))), ("from", text(topic(from))), ("to", text(topic(&a.to)))];
    if a.value > 0 {
        cells.push(("value", text(format!("0x{:x}", a.value))));
    }
    let call = row(cells);
    ask_ahead(
        net,
        vec![
            (seam::M_ESTIMATE_GAS, list(vec![call.clone(), text(quantity(at))])),
            (seam::M_GET_BLOCK, list(vec![text(quantity(at)), Value::Bool(false)])),
            (seam::M_FEE_HISTORY, plain::tip_params(at)),
        ],
    );
    let eps = net.serving()?;
    let estimated = match plain::estimate_gas(|| Ok(at), |params| node::ask_call(&eps, seam::M_ESTIMATE_GAS, params).map(|r| r.value), call, |(_, about): &(Trouble, bool)| !about) {
        Ok(n) => n,
        Err(NoGas::Refused((t, _))) => return Ok(Err(t)),
        Err(NoGas::Network((t, _))) => return Err(of_trouble(&t)),
        Err(NoGas::NotText(v)) => return Err(Fault::Endpoint(format!("{} {v:?}", seam::M_ESTIMATE_GAS))),
        Err(NoGas::Unreadable(h)) => return Err(Fault::Endpoint(format!("{} {h}", seam::M_ESTIMATE_GAS))),
        Err(NoGas::OverCap(n)) => return Err(over_cap(n)),
    };
    let limit = limit_of(estimated, a.pushes, a.route).ok_or_else(|| over_cap(estimated))?;
    let fees = Fees { gas_limit: limit, ..node::fees(&eps, net.chain()).0 };
    let data = data_fee_at(net, &eps, &fees, a, at)?;
    let fees = fees.with_data(data);
    Ok(Ok(Priced { estimated, limit, fees, need_wei: fees.cap_wei().saturating_add(a.value) }))
}

const REST_ASKS: usize = 4;

pub fn rest_of(net: &Net, from: &[u8; 20], a: &Deed, keep: u128, at: u64) -> R<(u128, Priced)> {
    let have = wei_of(net, from, at)?.saturating_sub(keep);
    settled(have, |value| price(net, from, &Deed { value, ..a.clone() }, at))
}

fn settled(have: u128, mut price: impl FnMut(u128) -> R<Priced>) -> R<(u128, Priced)> {
    let mut p = price(have / 2)?;
    for _ in 0..REST_ASKS {
        let value = have.saturating_sub(p.fees.emptying().cap_wei());
        if value == 0 {
            return Ok((0, p));
        }
        let next = price(value)?;
        if next.fees.emptying().cap_wei() <= p.fees.emptying().cap_wei() {
            return Ok((value, next));
        }
        p = next;
    }
    Ok((have.saturating_sub(p.fees.emptying().cap_wei()), p))
}

static NEW_STATE: Mutex<Vec<(u64, u64)>> = Mutex::new(Vec::new());

const BURNT: [u8; 20] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xde, 0xad];

fn never_used(from: &[u8; 20]) -> [u8; 20] {
    from.map(|b| b ^ 0xa5)
}

pub fn new_state(net: &Net, from: &[u8; 20]) -> u64 {
    let held = |all: &[(u64, u64)]| all.iter().find(|(c, _)| *c == net.chain()).map(|(_, gas)| *gas);
    if let Some(gas) = held(&NEW_STATE.lock().unwrap_or_else(|e| e.into_inner())) {
        return gas;
    }
    let first = Deed { to: never_used(from), value: 1, data: Vec::new(), again: Again::Another, pushes: 0, route: false };
    let asked = |who: &[u8; 20]| crate::view::height(net).and_then(|(at, _)| price(net, who, &first, at));
    let Ok(p) = asked(from).or_else(|_| asked(&BURNT)) else { return 0 };
    let gas = p.estimated.saturating_sub(SEND_GAS);
    NEW_STATE.lock().unwrap_or_else(|e| e.into_inner()).push((net.chain(), gas));
    gas
}

pub const SEND_GAS: u64 = 21_000;

fn wei_of(net: &Net, who: &[u8; 20], at: u64) -> R<u128> {
    let raw = crate::view::balance(net, &topic(who), at)?.0;
    raw.parse().map_err(|_| Fault::Endpoint(format!("eth_getBalance {raw}")))
}

fn rest_now(net: &Net, from: &[u8; 20], a: &Deed, fees: Fees) -> R<(Fees, u128)> {
    let at = crate::view::height(net)?.0;
    let data = data_fee_at(net, &net.serving()?, &fees, a, at)?;
    let fees = fees.with_data(data);
    let have = wei_of(net, from, at)?;
    match have.checked_sub(fees.emptying().cap_wei()).filter(|v| *v > 0) {
        Some(value) => Ok((fees, value.min(a.value))),
        None => Err(Fault::Execution(format!("insufficient funds 余额 {} 不够加价后的手续费 {}", ether(&have.to_string()), ether(&fees.cap_wei().to_string())))),
    }
}

pub fn sends_pending(net: &Net, who: &[u8; 20]) -> R<bool> {
    let count = |tag: &str| -> R<u64> {
        let r = from_nodes(net, seam::M_TX_COUNT, &list(vec![text(topic(who)), text(tag)]))?;
        seam::read_quantity(&r.as_text()?)
    };
    Ok(count("pending")? > count("latest")?)
}

pub fn suggested_fees(net: &Net) -> R<Fees> {
    Ok(node::fees(&net.serving()?, net.chain()).0)
}

pub fn gas_price(net: &Net) -> R<(String, Reading)> {
    off_the_book(seam::M_GAS_PRICE)?;
    let r = from_nodes(net, seam::M_GAS_PRICE, &list(vec![]))?;
    Ok((seam::read_big_decimal(&r.as_text()?)?, r))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Landed { tx: String, block: u64, status: u64 },
    LandedUnnoted { tx: String, why: Fault },
    Out { tx: String },
    Unsent { tx: String, why: Fault },
}

struct Desk<'a> {
    home: &'a Home,
    net: &'a Net,
    signer: &'a dyn PlainSigner,
    from: [u8; 20],
    dir: std::path::PathBuf,
}

impl<'a> Desk<'a> {
    fn of(home: &'a Home, net: &'a Net, signer: &'a dyn PlainSigner, a: &Deed) -> R<Desk<'a>> {
        crate::seam();
        off_the_book(seam::M_SEND_RAW)?;
        let from = signer.from().ok_or_else(|| Fault::Usage("签名的一方给不出地址".into()))?;
        Ok(Desk { home, net, signer, from, dir: sent::place(home.machine(), net.chain(), &from, &a.to, &a.data) })
    }

    fn seal(&self) -> R<Seal> {
        self.signer.seal_at(&self.dir).ok_or_else(|| Fault::Usage("已发笔的记录没有钥可封".into()))
    }

    fn sent(&self) -> R<Vec<(u64, [u8; 32])>> {
        sent::read(&self.dir, &self.seal()?).map_err(|e| Fault::Usage(format!("已发笔的记录读不出:{e}")))
    }

    fn landed(&self, fell: &Fell, done: &dyn Fn(&Fell) -> R<()>) -> Outcome {
        floor::landed_here(self.home, self.net, fell.block);
        match done(fell) {
            Ok(()) => Outcome::Landed { tx: fell.tx.clone(), block: fell.block, status: fell.status },
            Err(why) => Outcome::LandedUnnoted { tx: fell.tx.clone(), why },
        }
    }

    fn unnoted(&self, tx: String, why: Fault, done: &dyn Fn(&Fell) -> R<()>) -> R<Outcome> {
        let of_it: Vec<(u64, [u8; 32])> = self.sent()?.into_iter().filter(|(_, h)| topic(h) == tx.to_ascii_lowercase()).collect();
        Ok(match fate::settle_fate(self.net, &self.from, &of_it)? {
            Some(Fate::Included { tx, block }) => self.landed(&Fell { tx, block, status: 1, gas_used: None }, done),
            Some(Fate::Reverted { tx, block }) => self.landed(&Fell { tx, block, status: 0, gas_used: None }, done),
            Some(Fate::Held { tx }) => Outcome::Out { tx },
            _ => Outcome::Unsent { tx, why },
        })
    }
}

fn in_doubt(told: &fate::Told, places: usize) -> bool {
    fate::settle(told, places).is_none() && told.iter().any(|(_, f)| matches!(f, Ok(Fate::Void)))
}

#[allow(clippy::too_many_arguments)]
pub fn send(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, p: &Priced, wait: Duration, note: &dyn Fn(&str) -> R<()>, done: &dyn Fn(&Fell) -> R<()>) -> R<Outcome> {
    let desk = Desk::of(home, net, signer, a)?;
    let before = desk.sent()?;
    let mut call = Call { chain: net.chain(), to: a.to, value: a.value, data: a.data.clone(), again: a.again };
    let mut fees = p.fees;
    if !before.is_empty() {
        let told = fate::fate(net, &desk.from, &before)?;
        if in_doubt(&told, net.places()) {
            let said: Vec<String> = told.iter().map(|(n, f)| format!("{} {f:?}", n.said())).collect();
            return Err(Fault::Unread(format!("uncertain 先前一笔的去向未能确认:{}", said.join(";"))));
        }
        if let (Again::Rest, Some(Fate::Unused { nonce })) = (a.again, fate::settle(&told, net.places())) {
            if before.iter().filter(|(n, _)| *n == nonce).count() > 1 {
                let raised = Fees { gas_limit: fees.gas_limit, ..raising(home, net, signer, a, nonce, &fees)? };
                (fees, call.value) = rest_now(net, &desk.from, a, raised)?;
                call.again = Again::Another;
            }
        }
    }
    let noted: RefCell<Option<String>> = RefCell::new(None);
    let keep = |tx: &str| {
        *noted.borrow_mut() = Some(tx.to_string());
        note(tx)
    };
    match one::send_noted(Through::Folder, home.machine(), &net.urls(), &call, signer, fees, wait, &keep) {
        Ok(fell) => Ok(desk.landed(&fell, done)),
        Err(Stopped::Unnoted(why)) => {
            let tx = noted.borrow().clone().unwrap_or_default();
            desk.unnoted(tx, why, done)
        }
        Err(Stopped::Send(Trouble { code: Code::NotIncluded, why: Why::Text(tx), .. })) => Ok(Outcome::Out { tx }),
        Err(Stopped::Send(t)) => Err(of_trouble(&t)),
    }
}

pub fn raising(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, nonce: u64, old: &Fees) -> R<Fees> {
    let from = signer.from().ok_or_else(|| Fault::Usage("签名的一方给不出地址".into()))?;
    let dir = sent::place(home.machine(), net.chain(), &from, &a.to, &a.data);
    let seal = signer.seal_at(&dir).ok_or_else(|| Fault::Usage("已发笔的记录没有钥可封".into()))?;
    let top = sent::highest_at(&dir, &seal, nonce).map_err(|e| Fault::Usage(format!("已发笔的记录:{e}")))?;
    Ok(Fees::replacing(top.map_or(*old, |t| old.higher(t)), node::fees(&net.serving()?, net.chain()).0))
}

pub fn replace(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, old: &Fees, nonce: u64, note: &dyn Fn(&str) -> R<()>) -> R<String> {
    let desk = Desk::of(home, net, signer, a)?;
    let before: Vec<(u64, [u8; 32])> = desk.sent()?.into_iter().filter(|(n, _)| *n == nonce).collect();
    if before.is_empty() {
        return Err(Fault::Usage(format!("本机没有序号 {nonce} 的这一笔")));
    }
    let in_the_way = match fate::settle_fate(net, &desk.from, &before)? {
        Some(Fate::Included { tx, .. } | Fate::Reverted { tx, .. }) => return Err(Fault::Execution(format!("nonce-used 这一笔已上链:{tx}"))),
        Some(Fate::Held { tx }) => tx,
        _ => before.last().map(|(_, h)| topic(h)).unwrap_or_default(),
    };
    let seal = desk.seal()?;
    let bad = |e: String| Fault::Usage(format!("已发笔的记录:{e}"));
    let held = sent::raw_at(&desk.dir, &seal, nonce).map_err(bad)?;
    let fees = raising(home, net, signer, a, nonce, old)?;
    let (fees, value) = match a.again {
        Again::Rest => rest_now(net, &desk.from, a, fees)?,
        _ => (fees, held.as_deref().and_then(value_of_raw).unwrap_or(a.value)),
    };
    let (raw, hash) = signer.sign_plain(net.chain(), a.to, value, &a.data, fees, nonce).map_err(|t| Fault::Usage(format!("没有签成:{t:?}")))?;
    sent::land(&desk.dir, &seal, nonce, &hash, Some(&raw)).map_err(bad)?;
    note(&topic(&hash))?;
    let mut last: Option<Fault> = None;
    for u in net.urls() {
        let Some(mut ep) = node::endpoint_at(u.for_transport()) else { continue };
        match plain::submit(ep.as_mut(), &raw, &hash) {
            Ok(()) => return Ok(topic(&hash)),
            Err(e) if crate::said::already_held(&e) => return Ok(topic(&hash)),
            Err(e) => {
                let t = node::said_trouble(u.for_transport(), &e);
                last = Some(of_trouble(&if t.code == Code::Underpriced { Trouble { why: Why::InTheWay { tx: in_the_way.clone(), why: Box::new(t.why) }, ..t } } else { t }));
            }
        }
    }
    Err(last.unwrap_or_else(|| Fault::Transport("没有节点收下这一笔".into())))
}

pub fn gap(net: &Net, from: &[u8; 20], sent: &[(u64, [u8; 32])], nonce: u64) -> R<()> {
    crate::seam();
    let own: Vec<Own> = sent.iter().map(|(nonce, tx)| Own { chain: Some(net.chain()), from: Some(*from), nonce: *nonce, tx: *tx }).collect();
    match nonce::gap(&net.serving()?, net.chain(), from, &own, nonce) {
        Some(g) => Err(of_trouble(&g.trouble())),
        None => Ok(()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signed {
    pub nonce: u64,
    pub fees: Fees,
    pub value: u128,
}

pub fn signed_as(home: &Home, chain: u64, signer: &dyn PlainSigner, a: &Deed, tx: &str) -> Option<Signed> {
    let dir = sent::place(home.machine(), chain, &signer.from()?, &a.to, &a.data);
    let rows = sent::read(&dir, &signer.seal_at(&dir)?).ok()?;
    let nonce = rows.iter().find(|(_, h)| topic(h).eq_ignore_ascii_case(tx)).map(|(n, _)| *n)?;
    let call = Call { chain, to: a.to, value: a.value, data: a.data.clone(), again: a.again };
    let (fees, value) = as_sent(home.machine(), &call, signer, tx)?;
    Some(Signed { nonce, fees, value })
}

pub fn void(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, nonce: u64) -> R<()> {
    let desk = Desk::of(home, net, signer, a)?;
    let before: Vec<_> = desk.sent()?.into_iter().filter(|(n, _)| *n == nonce).collect();
    sent::void(&desk.dir, &desk.seal()?, &before).map_err(|e| Fault::Usage(format!("已发笔的记录:{e}")))
}

pub fn took_back(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, nonce: u64) -> R<()> {
    let desk = Desk::of(home, net, signer, a)?;
    let there: Vec<_> = desk.sent()?.into_iter().filter(|(n, _)| *n == nonce).collect();
    if there.len() > 1 {
        return Ok(());
    }
    sent::void(&desk.dir, &desk.seal()?, &there).map_err(|e| Fault::Usage(format!("已发笔的记录:{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(estimated: u64, max_fee: u64) -> Priced {
        let limit = limit_of(estimated, 0, false).unwrap();
        let fees = Fees { max_fee, priority: 1, gas_limit: limit, from_chain: true, data: 0 };
        Priced { estimated, limit, fees, need_wei: 0 }
    }

    #[test]
    fn the_rest_is_what_is_left_after_the_fee_of_that_very_sending() {
        let dear_with_value = |v: u128| Ok(at(if v == 0 { 15_000 } else { 21_000 }, 10));
        let (value, p) = settled(1_000_000, dear_with_value).unwrap();
        assert_eq!((value, value + p.fees.cap_wei()), (1_000_000 - 315_000, 1_000_000), "victim: one whose last ETH never leaves because the fee was asked of a sending of nothing");
        let mut asked = 0;
        let jumps = |_: u128| {
            asked += 1;
            Ok(at(21_000, if asked < 2 { 1 } else { 25 }))
        };
        let (value, p) = settled(1_000_000, jumps).unwrap();
        assert_eq!(value + p.fees.cap_wei(), 1_000_000, "the fee rose between two readings");
        let mut n = 0;
        let climbs = |_: u128| {
            n += 1;
            Ok(at(21_000, n))
        };
        let (value, p) = settled(1_000_000, climbs).unwrap();
        assert!(value > 0 && value + p.fees.cap_wei() <= 1_000_000);
        let charged = |_: u128| Ok(Priced { fees: at(21_000, 10).fees.with_data(7_000), ..at(21_000, 10) });
        let (value, p) = settled(1_000_000, charged).unwrap();
        assert_eq!(value + p.fees.cap_wei(), 1_000_000 - 7_000, "victim: one who empties a balance on Base and whose sending hangs as soon as the L1 data charge rises");
        assert_eq!(settled(300_000, dear_with_value).unwrap().0, 0);
        assert_eq!(settled(0, dear_with_value).unwrap().0, 0);
    }

    #[test]
    fn the_limit_leaves_room_for_each_push_and_never_passes_the_cap() {
        assert_eq!(limit_of(100_001, 0, false), Some(150_002));
        assert_eq!(limit_of(100_000, 3, false), Some(150_000 + 3 * 1_015_873), "victim: one whose push fails for gas while the call goes through");
        assert_eq!(limit_of(100_000, 0, true), Some(150_000 + 1_035_873));
        assert_eq!(limit_of(16_777_216, 1, true), Some(16_777_216));
        assert_eq!(limit_of(16_777_217, 0, false), None, "a call no block takes is not sent");
        assert_eq!(limit_of(0, u64::MAX, true), Some(16_777_216));
    }
}
