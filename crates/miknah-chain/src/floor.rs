use zikaron_anchor::action;
use zikaron_anchor::node;
use zikaron_core::json::Value;

use miknah_literals::constants::READ_FLOOR_SECS;

use crate::act::Home;
use crate::nodes::Net;
use crate::said::{of_trouble, R};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Floor {
    pub chain: u64,
    pub block: u64,
    pub at: u64,
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn live(f: &Floor, now: u64) -> bool {
    f.at <= now && now - f.at <= READ_FLOOR_SECS
}

fn feed(net: &Net, block: u64) {
    for e in net.eps() {
        action::landed(e.url.for_transport(), block);
    }
}

pub fn landed_here(home: &Home, net: &Net, block: u64) {
    home.put_floor(Floor { chain: net.chain(), block, at: now_secs() });
    feed(net, block);
    action::new_head();
}

pub fn seed(home: &Home, net: &Net) {
    let now = now_secs();
    for f in home.floors().iter().filter(|f| f.chain == net.chain() && live(f, now)) {
        feed(net, f.block);
    }
}

pub fn told_tx(net: &Net, tx: &str) -> R<Option<u64>> {
    crate::form::hash32(tx)?;
    let q = Value::Arr(vec![Value::Str(tx.to_ascii_lowercase())]);
    let found = zikaron_anchor::endpoints::ask_each(net.opened()?, "eth_getTransactionReceipt", &q, |seen| seen.iter().any(|(_, a)| matches!(a, Some(Ok(w)) if !w.is_null())));
    let block = found.iter().filter_map(|(_, a)| a.as_ref()?.as_ref().ok()).find_map(|w| crate::tx::qty_u64(w, "blockNumber"));
    match block {
        Some(b) if told_block(net, b)? => Ok(Some(b)),
        _ => Ok(None),
    }
}

pub fn told_block(net: &Net, block: u64) -> R<bool> {
    let (head, _) = node::head_block(&net.serving()?, net.chain()).map_err(|t| of_trouble(&t))?;
    if block > head.saturating_add(lag(net)) {
        return Ok(false);
    }
    feed(net, block);
    action::new_head();
    Ok(true)
}

pub fn lag(net: &Net) -> u64 {
    miknah_literals::constants::head_lag(Some(net.block_ms()))
}
