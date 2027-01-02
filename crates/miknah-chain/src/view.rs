use std::cell::RefCell;

use zikaron_anchor::action;
use zikaron_anchor::endpoints::distinct_places;
use zikaron_anchor::node;
use zikaron_anchor::rpc;
use zikaron_anchor::trouble::{Trouble, Why};
use zikaron_core::json::Value;

use miknah_literals::json::{In, Out};

use crate::form::{in_of, list, row, text};
use crate::nodes::Net;
use crate::said::{node_refusal, of_trouble, refused_by_two, revert_of, Fault, Refused, Revert, R};
use crate::seam::{self, quantity, NodeAt};

pub mod book;

pub const ENOUGH: usize = 2;

pub(crate) fn needed(places: usize) -> usize {
    places.min(ENOUGH)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agreement {
    Agreed,
    Single,
}

impl Agreement {
    pub const fn word(self) -> &'static str {
        match self {
            Agreement::Agreed => "agreed",
            Agreement::Single => "single",
        }
    }

    pub const fn of(places: usize) -> Agreement {
        Agreement::told(places < ENOUGH)
    }

    pub const fn told(alone: bool) -> Agreement {
        if alone { Agreement::Single } else { Agreement::Agreed }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub value: In,
    pub agreement: Agreement,
    pub endpoints: usize,
    pub left: Vec<(NodeAt, String)>,
}

impl Reading {
    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        let mut m = vec![("agreement", Out::S(self.agreement.word().to_string())), ("endpoints", Out::N(self.endpoints as u64))];
        if !self.left.is_empty() {
            let one = |(e, why): &(NodeAt, String)| Out::O(vec![("endpoint", Out::S(e.said())), ("why", Out::S(why.clone()))]);
            m.push(("left", Out::A(self.left.iter().map(one).collect())));
        }
        m
    }

    pub(crate) fn of(value: In, endpoints: usize) -> Reading {
        Reading { value, agreement: Agreement::of(endpoints), endpoints, left: Vec::new() }
    }

    pub(crate) fn as_text(&self) -> R<String> {
        self.value.as_str().map(str::to_string).ok_or_else(|| Fault::Endpoint(format!("该答一段文本:{:?}", self.value)))
    }

    pub fn single(&self) -> bool {
        self.agreement == Agreement::Single
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Read<T> {
    pub value: T,
    pub agreement: Agreement,
    pub endpoints: usize,
}

fn left_of(w: &Why) -> (NodeAt, String) {
    let node = match w {
        Why::Node { node, .. } | Why::Unreadable { node } | Why::Differs { node } | Why::WrongChainNode { node, .. } => node.as_str(),
        _ => "",
    };
    (NodeAt::new(node), zikaron_anchor::trouble::said(w))
}

pub(crate) fn reading_of(r: node::Reading) -> Reading {
    Reading { value: in_of(&r.value), agreement: Agreement::told(r.single_source), endpoints: r.sources, left: r.unanswered.iter().chain(&r.differed).map(left_of).collect() }
}

fn refused(t: &Trouble) -> Fault {
    match refused_by_two(t) {
        Refused::Agreed { raw } => node_refusal(&raw),
        Refused::Alone { raw } => Fault::Unread(format!("single {}", node_refusal(&raw).detail())),
        Refused::Not => of_trouble(t),
    }
}

pub(crate) fn pinned(net: &Net, method: &'static str, params: Value) -> R<Reading> {
    crate::seam();
    if let Some(known) = book::answer(net.chain(), method, &params) {
        return known;
    }
    from_nodes(net, method, &params)
}

pub(crate) fn from_nodes(net: &Net, method: &str, params: &Value) -> R<Reading> {
    let eps = net.serving()?;
    let got = match method {
        seam::M_CALL => node::ask_call(&eps, method, params).map_err(|(t, _)| refused(&t)),
        _ => node::ask(&eps, method, params).map_err(|t| of_trouble(&t)),
    };
    got.map(reading_of)
}

fn no_page_goes_out(what: &str) -> R<()> {
    match book::current() {
        Some(_) => Err(Fault::Unread(format!("只看读数册的时候不上网:{what} 没有发出"))),
        None => Ok(()),
    }
}

pub(crate) fn off_the_book(what: &str) -> R<()> {
    no_page_goes_out(what)
}

pub fn height(net: &Net) -> R<(u64, Reading)> {
    crate::seam();
    if let Some(known) = book::head(net.chain()) {
        return known;
    }
    let (block, places) = node::head_block(&net.serving()?, net.chain()).map_err(|t| of_trouble(&t))?;
    Ok((block, Reading::of(In::Str(quantity(block)), places)))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Now {
    pub block: u64,
    pub timestamp: u64,
}

pub fn now(net: &Net, at: u64) -> R<(Now, Reading)> {
    let r = pinned_block(net, at)?;
    let field = |k: &str| r.value.get(k).and_then(In::as_str).ok_or_else(|| Fault::Unread(format!("第 {at} 块还没有,或没有 {k} 这一栏"))).and_then(seam::read_quantity);
    let now = Now { block: field("number")?, timestamp: field("timestamp")? };
    if now.block != at {
        return Err(Fault::Endpoint(format!("问的是第 {at} 块,答的是第 {} 块", now.block)));
    }
    Ok((now, r))
}

pub(crate) fn pinned_block(net: &Net, at: u64) -> R<Reading> {
    pinned(net, seam::M_GET_BLOCK, list(vec![text(quantity(at)), Value::Bool(false)]))
}

pub fn base_fee(net: &Net) -> Option<u64> {
    let (at, _) = height(net).ok()?;
    let r = pinned_block(net, at).ok()?;
    r.value.get("baseFeePerGas").and_then(In::as_str).and_then(|x| seam::read_quantity(x).ok())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub action: bool,
    pub stamp: bool,
}

pub fn window(end: u64, now: u64) -> Window {
    Window { action: now <= end, stamp: now > end }
}


pub fn chain_guard(net: &Net, expect: u64) -> R<(u64, Reading)> {
    no_page_goes_out(seam::M_CHAIN_ID)?;
    let eps = net.serving()?;
    if net.chain() != expect {
        return Err(Fault::WrongChain(format!("节点表是第 {} 条链的,要的是第 {expect} 条", net.chain())));
    }
    let places = crate::endpoints::distinct_places(eps.iter().map(|e| e.url.for_transport()));
    Ok((expect, Reading::of(In::Str(quantity(expect)), places)))
}

pub fn balance(net: &Net, addr: &str, at: u64) -> R<(String, Reading)> {
    seam::need_address(addr)?;
    let r = pinned(net, seam::M_GET_BALANCE, list(vec![text(addr), text(quantity(at))]))?;
    Ok((seam::read_big_decimal(&r.as_text()?)?, r))
}

pub fn code(net: &Net, addr: &str, at: u64) -> R<(Vec<u8>, Reading)> {
    seam::need_address(addr)?;
    let r = pinned(net, seam::M_GET_CODE, list(vec![text(addr), text(quantity(at))]))?;
    let hex = r.as_text()?;
    let bytes = miknah::hexfmt::decode(&hex).ok_or_else(|| Fault::Endpoint(format!("运行码不是 0x 加偶数位十六进制:{hex:.80}")))?;
    if bytes.is_empty() && r.single() {
        return Err(Fault::Unread(format!("single 只有一处节点说 {addr} 没有代码")));
    }
    Ok((bytes, r))
}

pub(crate) fn call_params(from: Option<&str>, to: &str, data: &str, at: u64) -> R<Value> {
    let mut cells = vec![("data", text(data))];
    if let Some(from) = from {
        seam::need_address(from)?;
        cells.push(("from", text(from)));
    }
    seam::need_address(to)?;
    seam::need_hex_bytes("calldata", data)?;
    cells.push(("to", text(to)));
    Ok(list(vec![row(cells), text(quantity(at))]))
}

pub fn call(net: &Net, to: &str, data: &str, at: u64) -> R<(String, Reading)> {
    let r = pinned(net, seam::M_CALL, call_params(None, to, data, at)?)?;
    Ok((r.as_text()?, r))
}

pub fn call_from(net: &Net, from: &str, to: &str, data: &str, at: u64) -> R<(String, Reading)> {
    let r = pinned(net, seam::M_CALL, call_params(Some(from), to, data, at)?)?;
    Ok((r.as_text()?, r))
}

pub fn preview(net: &Net, from: &str, to: &str, data: &str, at: u64) -> R<Result<Vec<u8>, Revert>> {
    no_page_goes_out(seam::M_CALL)?;
    let params = call_params(Some(from), to, data, at)?;
    match node::ask_call(&net.serving()?, seam::M_CALL, &params) {
        Ok(r) => {
            let hex = reading_of(r).as_text()?;
            miknah::hexfmt::decode(&hex).map(Ok).ok_or_else(|| Fault::Endpoint(format!("预演的答不是十六进制:{hex:.80}")))
        }
        Err((t, _)) => match agreed_refusal(&t) {
            Some(why) => Ok(Err(why)),
            None => Err(if matches!(refused_by_two(&t), Refused::Agreed { .. }) { of_trouble(&t) } else { refused(&t) }),
        },
    }
}

pub(crate) fn agreed_refusal(t: &Trouble) -> Option<Revert> {
    match refused_by_two(t) {
        Refused::Agreed { raw } => revert_of(&raw),
        _ => None,
    }
}

type Asks = Vec<(&'static str, Value)>;

thread_local! {
    static GATHER: RefCell<Option<Asks>> = const { RefCell::new(None) };
}

pub fn holds_ahead(_net: &Net) -> bool {
    action::current().is_some() && book::current().is_none()
}

fn known_at_enough(net: &Net, (method, params): &(&'static str, Value)) -> bool {
    let known: Vec<String> = net.urls().iter().filter(|u| action::held_ahead(u.for_transport(), method, params)).map(|u| u.for_transport().to_string()).collect();
    distinct_places(known.iter().map(String::as_str)) >= needed(net.places())
}

pub(crate) fn ask_ahead(net: &Net, asks: Asks) -> bool {
    if asks.is_empty() || !holds_ahead(net) {
        return false;
    }
    if GATHER.with(|g| g.borrow().is_some()) {
        GATHER.with(|g| g.borrow_mut().iter_mut().for_each(|held| held.extend(asks.iter().cloned())));
        return true;
    }
    let mut each: Asks = Vec::new();
    for a in asks {
        if !each.contains(&a) && !known_at_enough(net, &a) {
            each.push(a);
        }
    }
    if each.is_empty() {
        return true;
    }
    node::ask_ahead(net.eps(), net.chain(), &|_: &mut dyn rpc::Endpoint, _, _| each.clone());
    true
}

pub fn together<X>(net: &Net, work: impl FnOnce() -> X) -> X {
    if GATHER.with(|g| g.borrow().is_some()) {
        return work();
    }
    struct Clear;
    impl Drop for Clear {
        fn drop(&mut self) {
            GATHER.with(|g| *g.borrow_mut() = None);
        }
    }
    GATHER.with(|g| *g.borrow_mut() = Some(Vec::new()));
    let clear = Clear;
    let x = work();
    let asks = GATHER.with(|g| g.borrow_mut().take()).unwrap_or_default();
    drop(clear);
    ask_ahead(net, asks);
    x
}

fn at_block(who: &str, at: u64) -> Value {
    list(vec![text(who), text(quantity(at))])
}

pub fn ahead_codes(net: &Net, addrs: &[String], at: u64) {
    ahead_reads(net, addrs, &[], &[], at);
}

pub fn ahead_codes_by(net: &Net, wants: &[(String, u64)]) {
    ask_ahead(net, wants.iter().map(|(a, b)| (seam::M_GET_CODE, at_block(a, *b))).collect());
}

pub fn ahead_balances(net: &Net, addrs: &[String], at: u64) {
    ahead_reads(net, &[], addrs, &[], at);
}

pub fn ahead_calls(net: &Net, from: Option<&str>, calls: &[(String, String)], at: u64) {
    ask_ahead(net, calls.iter().filter_map(|(to, data)| Some((seam::M_CALL, call_params(from, to, data, at).ok()?))).collect());
}

pub fn ahead_reads(net: &Net, codes: &[String], balances: &[String], calls: &[(String, String)], at: u64) {
    let codes = codes.iter().map(|a| (seam::M_GET_CODE, at_block(a, at)));
    let balances = balances.iter().map(|a| (seam::M_GET_BALANCE, at_block(a, at)));
    let calls = calls.iter().filter_map(|(to, data)| Some((seam::M_CALL, call_params(None, to, data, at).ok()?)));
    ask_ahead(net, codes.chain(balances).chain(calls).collect());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_second_belongs_to_the_action() {
        assert_eq!(window(100, 99), Window { action: true, stamp: false });
        assert_eq!(window(100, 100), Window { action: true, stamp: false });
        assert_eq!(window(100, 101), Window { action: false, stamp: true });
    }

    #[test]
    fn the_two_answers_are_never_both_true_and_never_both_false() {
        for now in 0..5u64 {
            let w = window(2, now);
            assert_ne!(w.action, w.stamp);
        }
    }
}
