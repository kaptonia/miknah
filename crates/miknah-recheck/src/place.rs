use miknah_chain::{trace, txs, Net};
use miknah_literals::constants as k7;
use miknah_scan::log::Log;
use miknah_standard::order::hex_of;
use miknah_standard::sol::{self, Fun};

use crate::fault::{Fault, R};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Began {
    At((u64, u64)),
    Untold(String),
}

pub struct Asked<'a> {
    pub tx: &'a str,
    pub to: &'a str,
    pub fun: &'a Fun,
}

pub fn began(net: &Net, a: &Asked<'_>) -> R<Began> {
    let got = txs::receipt(net, a.tx)?.ok_or_else(|| Fault::Form(format!("没有节点给得出 {} 的回执", a.tx)))?;
    let logs = got.logs.iter().map(Log::read).collect::<Result<Vec<_>, _>>()?;
    let first = logs.iter().map(|l| l.log_index).min().unwrap_or(0);
    let taken: Vec<u64> = logs.iter().filter(|l| l.address.eq_ignore_ascii_case(k7::SUCCESSION_BOOK) && l.topics.first() == Some(&sol::BOOK_ACCEDED.topic0())).map(|l| l.log_index).collect();
    let start = Began::At((got.block, first));
    if taken.is_empty() {
        return Ok(start);
    }
    let whole = crate::read::tx(net, a.tx)?;
    if whole.to.eq_ignore_ascii_case(a.to) && whole.input.starts_with(&a.fun.selector()) {
        return Ok(start);
    }
    let (call, accede) = (hex_of(&a.fun.selector()), hex_of(&sol::SUCCESSION_ACCEDE.selector()));
    let (steps, _) = trace::in_order(net, a.tx, &[(a.to, &call), (k7::SUCCESSION_BOOK, &accede)])?;
    let Some(steps) = steps else { return Ok(Began::Untold(format!("这一笔里有接任,而节点不支持调用追踪:缺 {} 的调用追踪", a.tx))) };
    let own = steps.iter().position(|s| s.which == 0);
    let Some(own) = own else { return Ok(Began::Untold(format!("{} 的调用追踪里找不到这一次 {}", a.tx, a.fun.name))) };
    if steps.iter().any(|s| s.which == 1 && s.under.contains(&own)) {
        return Ok(Began::Untold(format!("{} 里的接任发生在这一次 {} 之内,合约读钥的先后定不下来", a.tx, a.fun.name)));
    }
    let before = steps[..own].iter().filter(|s| s.which == 1).count();
    Ok(match before.checked_sub(1).and_then(|n| taken.get(n)) {
        Some(at) => Began::At((got.block, at + 1)),
        None => start,
    })
}
