use std::cell::RefCell;
use std::time::Duration;

use zikaron_anchor::node;
use zikaron_anchor::send as plain;
use zikaron_anchor::trouble::{Code, Trouble, Why};
use zikaron_core::json::Value;
use zikaron_send::one::{self, Call, Stopped, Through};
use zikaron_send::sent;

use miknah_literals::constants::{PUSH_ROOM_GAS, ROUTE_ROOM_GAS, TX_GAS_MAX};

use crate::act::Home;
use crate::fate::{self, Fate};
use crate::floor;
use crate::form::{list, row, text, topic};
use crate::nodes::Net;
use crate::said::{of_trouble, Fault, R};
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
    Some(plain::plain_limit_for(estimated).saturating_add(room).min(TX_GAS_MAX))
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

pub fn price(net: &Net, from: &[u8; 20], a: &Deed, at: u64) -> R<Priced> {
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
    let estimated = plain::estimate_plain_gas(|| Ok(at), |params| node::ask_call(&eps, seam::M_ESTIMATE_GAS, params).map(|r| r.value), call, |(_, about): &(Trouble, bool)| !about).map_err(|no| match no {
        NoGas::Network((t, _)) | NoGas::Refused((t, _)) => of_trouble(&t),
        NoGas::NotText(v) => Fault::Endpoint(format!("{} {v:?}", seam::M_ESTIMATE_GAS)),
        NoGas::Unreadable(h) => Fault::Endpoint(format!("{} {h}", seam::M_ESTIMATE_GAS)),
        NoGas::OverCap(n) => Fault::Execution(format!("gas-too-low 估算 {n} 超过单笔上限 {TX_GAS_MAX}")),
    })?;
    let limit = limit_of(estimated, a.pushes, a.route).ok_or_else(|| Fault::Execution(format!("gas-too-low 估算 {estimated} 超过单笔上限 {TX_GAS_MAX}")))?;
    let fees = Fees { gas_limit: limit, ..node::fees(&eps, net.chain()).0 };
    let data = data_fee_at(net, &eps, &fees, a, at)?;
    let fees = fees.with_data(data);
    Ok(Priced { estimated, limit, fees, need_wei: fees.cap_wei().saturating_add(a.value) })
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
    if !before.is_empty() {
        let told = fate::fate(net, &desk.from, &before)?;
        if in_doubt(&told, net.places()) {
            let said: Vec<String> = told.iter().map(|(n, f)| format!("{} {f:?}", n.said())).collect();
            return Err(Fault::Unread(format!("uncertain 先前一笔的去向未能确认:{}", said.join(";"))));
        }
    }
    let call = Call { chain: net.chain(), to: a.to, value: a.value, data: a.data.clone(), again: a.again };
    let noted: RefCell<Option<String>> = RefCell::new(None);
    let keep = |tx: &str| {
        *noted.borrow_mut() = Some(tx.to_string());
        note(tx)
    };
    match one::send_noted(Through::Folder, home.machine(), &net.urls(), &call, signer, p.fees, wait, &keep) {
        Ok(fell) => Ok(desk.landed(&fell, done)),
        Err(Stopped::Unnoted(why)) => {
            let tx = noted.borrow().clone().unwrap_or_default();
            desk.unnoted(tx, why, done)
        }
        Err(Stopped::Send(Trouble { code: Code::NotIncluded, why: Why::Text(tx), .. })) => Ok(Outcome::Out { tx }),
        Err(Stopped::Send(t)) => Err(of_trouble(&t)),
    }
}

pub fn raising(net: &Net, old: &Fees) -> R<Fees> {
    Ok(Fees::replacing(*old, node::fees(&net.serving()?, net.chain()).0))
}

pub fn replace(home: &Home, net: &Net, signer: &dyn PlainSigner, a: &Deed, old: &Fees, nonce: u64, note: &dyn Fn(&str) -> R<()>) -> R<String> {
    let desk = Desk::of(home, net, signer, a)?;
    let before: Vec<(u64, [u8; 32])> = desk.sent()?.into_iter().filter(|(n, _)| *n == nonce).collect();
    if before.is_empty() {
        return Err(Fault::Usage(format!("本机没有序号 {nonce} 的这一笔")));
    }
    if let Some(Fate::Included { tx, .. } | Fate::Reverted { tx, .. }) = fate::settle_fate(net, &desk.from, &before)? {
        return Err(Fault::Execution(format!("nonce-used 这一笔已上链:{tx}")));
    }
    let seal = desk.seal()?;
    let bad = |e: String| Fault::Usage(format!("已发笔的记录:{e}"));
    let held = sent::raw_at(&desk.dir, &seal, nonce).map_err(bad)?;
    let value = held.as_deref().and_then(value_of_raw).unwrap_or(a.value);
    let fees = raising(net, old)?;
    let (raw, hash) = signer.sign_plain(net.chain(), a.to, value, &a.data, fees, nonce).map_err(|t| Fault::Usage(format!("没有签成:{t:?}")))?;
    sent::land(&desk.dir, &seal, nonce, &hash, Some(&raw)).map_err(bad)?;
    note(&topic(&hash))?;
    let mut last: Option<Fault> = None;
    for u in net.urls() {
        let Some(mut ep) = node::endpoint_at(u.for_transport()) else { continue };
        match plain::submit(ep.as_mut(), &raw, &hash) {
            Ok(()) => return Ok(topic(&hash)),
            Err(e) if crate::said::already_held(&e) => return Ok(topic(&hash)),
            Err(e) => last = Some(of_trouble(&node::said_trouble(u.for_transport(), &e))),
        }
    }
    Err(last.unwrap_or_else(|| Fault::Transport("没有节点收下这一笔".into())))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Counted {
    pub node: crate::seam::NodeAt,
    pub used: u64,
    pub pending: u64,
}

pub fn counted(net: &Net, from: &[u8; 20]) -> R<Vec<(crate::seam::NodeAt, R<Counted>)>> {
    crate::seam();
    let who = text(topic(from));
    let nodes = net.opened()?;
    let names: Vec<crate::seam::NodeAt> = nodes.iter().map(|(url, _)| crate::seam::NodeAt::new(url.as_str())).collect();
    let read = move |mut ep: Box<dyn zikaron_anchor::rpc::Endpoint + Send>| -> R<(u64, u64)> {
        let mut one = |tag: &str| {
            let v = zikaron_anchor::patience::ask(ep.as_mut(), seam::M_TX_COUNT, &list(vec![who.clone(), text(tag)])).map_err(|t| Fault::Unread(format!("{} {t:?}", seam::M_TX_COUNT)))?;
            zikaron_anchor::tx::hex_qty(&v).ok_or_else(|| Fault::Unread(format!("{} {v:?}", seam::M_TX_COUNT)))
        };
        Ok((one("latest")?, one("pending")?))
    };
    let got = crate::act::side_by_side(nodes.into_iter().map(|(_, ep)| ep).collect(), read);
    Ok(names.into_iter().zip(got).map(|(n, r)| (n.clone(), r.map(|(used, pending)| Counted { node: n, used, pending }))).collect())
}

pub fn over_told(rows: &[Counted], held: &[u64]) -> Vec<crate::seam::NodeAt> {
    let mut left: Vec<&Counted> = rows.iter().collect();
    let mut out = Vec::new();
    while let Some(top) = left.iter().max_by_key(|c| c.pending).copied() {
        let others: Vec<&Counted> = left.iter().filter(|c| c.node != top.node).copied().collect();
        let Some(next) = others.iter().map(|c| c.pending).max() else { break };
        if (next..top.pending).all(|n| held.contains(&n)) {
            break;
        }
        out.push(top.node.clone());
        left = others;
    }
    out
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_node_that_alone_tells_of_more_is_left_out_unless_this_machine_sent_them() {
        let c = |node: &str, used: u64, pending: u64| Counted { node: node.into(), used, pending };
        let rows = [c("http://127.0.0.1:1", 4, 4), c("http://127.0.0.1:2", 4, 6), c("http://127.0.0.1:3", 4, 4)];
        assert_eq!(over_told(&rows, &[]), vec!["http://127.0.0.1:2".into()], "victim: one whose every later send waits behind a number nobody used");
        assert_eq!(over_told(&rows, &[4]), vec!["http://127.0.0.1:2".into()], "one of the two is this machine's, the other is nobody's");
        assert!(over_told(&rows, &[4, 5]).is_empty(), "both were sent from here and one node has them already");
        let told_twice = [c("http://127.0.0.1:1", 4, 4), c("http://127.0.0.1:2", 4, 6), c("http://127.0.0.1:3", 4, 6)];
        assert!(over_told(&told_twice, &[]).is_empty(), "a second place says the same");
        assert!(over_told(&rows[..1], &[]).is_empty(), "one node in the list: its word stands");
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
