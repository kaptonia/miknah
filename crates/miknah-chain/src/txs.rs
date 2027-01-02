use zikaron_anchor::endpoints::{ask_each, distinct_places, every, place_of, until_enough};
use zikaron_anchor::scan::tx_proved;
use zikaron_anchor::settled::nodes_of;
use zikaron_anchor::tx::{self, qty_u64, Tx};
use zikaron_anchor::wire::{project, write, W};
use zikaron_anchor::{ahead, patience, rpc};

use miknah_literals::json::In;

use crate::form::{hash32, in_of_wire, list, text, topic};
use crate::nodes::Net;
use crate::said::{of_refusal, Fault, R};
use crate::seam;
use crate::view::{ask_ahead, book, holds_ahead, needed, off_the_book, pinned, Agreement, Reading, ENOUGH};

pub fn transaction(net: &Net, hash: &str) -> R<(In, Reading)> {
    hash32(hash)?;
    let r = pinned(net, seam::M_GET_TX, list(vec![text(hash)]))?;
    Ok((r.value.clone(), r))
}

pub fn proved(net: &Net, hash: &str) -> R<Option<Tx>> {
    crate::seam();
    off_the_book(seam::M_GET_TX)?;
    let (want, chain) = (hash32(hash)?, net.chain());
    let places = net.places();
    let whole = |t: &Option<Tx>| t.as_ref().is_some_and(|t| !t.raw.is_empty());
    let got = until_enough(
        net.opened()?,
        move |(url, mut ep)| (url, Some(tx_proved(ep.as_mut(), chain, &want))),
        || (String::new(), None),
        move |seen: &[Option<(String, Option<Result<Option<Tx>, zikaron_anchor::scan::Refusal>>)>]| seen.iter().flatten().any(|(_, t)| matches!(t, Some(Ok(t)) if whole(t))),
        |(_, t)| matches!(t, Some(Ok(_))),
    );
    let mut failed: Option<Fault> = None;
    let mut told: Vec<(String, Option<Tx>)> = Vec::new();
    for (url, t) in got.into_iter().flatten() {
        match t {
            Some(Ok(t)) if whole(&t) => return Ok(t),
            Some(Ok(t)) => told.push((url, t)),
            Some(Err(r)) => failed = Some(of_refusal(&r)),
            None => {}
        }
    }
    let Some((_, first)) = told.first().cloned() else { return Err(failed.unwrap_or_else(|| Fault::Unread(format!("{hash} 没有一台答得出")))) };
    let alike = distinct_places(told.iter().filter(|(_, t)| t.as_ref().map(|t| (t.hash, t.block_number)) == first.as_ref().map(|t| (t.hash, t.block_number))).map(|(u, _)| u.as_str()));
    if alike < needed(places) {
        return Err(Fault::Unread(format!("single {hash} 没有两处答得一样")));
    }
    Ok(first)
}

pub fn proven_transaction(net: &Net, hash: &[u8; 32]) -> Option<In> {
    crate::seam();
    if book::current().is_some() {
        return None;
    }
    let want = *hash;
    let params = list(vec![text(topic(hash))]);
    let proves = move |ep: &mut dyn rpc::Endpoint| {
        let w = patience::ask(ep, seam::M_GET_TX, &params).ok()?;
        tx::read(&w).ok().filter(|t| t.hash == want && !t.raw.is_empty()).map(|_| w)
    };
    let got = until_enough(net.opened().ok()?, move |(_, mut ep)| proves(ep.as_mut()), || None, |seen: &[Option<Option<W>>]| seen.iter().flatten().any(Option::is_some), Option::is_some);
    got.into_iter().flatten().flatten().next().map(|w| in_of_wire(&w))
}

pub fn ahead_anchors(net: &Net, wants: &[ahead::Want]) {
    if wants.is_empty() || !holds_ahead(net) {
        return;
    }
    let Ok(nodes) = net.opened() else { return };
    let places: Vec<String> = nodes.iter().map(|(u, _)| place_of(u)).collect();
    let (chain, wants, places) = (net.chain(), wants.to_vec(), nodes_of(places.iter().map(String::as_str)));
    until_enough(nodes, move |(u, mut ep)| ahead::read_ahead(ep.as_mut(), chain, &wants, ahead::Share::of(&place_of(&u), Some(&places))), || (), every, |_: &()| false);
}

pub fn proved_time(chain: u64, block_hash: &[u8; 32], number: u64) -> Option<u64> {
    let _at = ahead::reading_at(Some(*block_hash));
    book::current().is_none().then(|| ahead::time_at(chain, number)).flatten()
}

pub fn proved_code(chain: u64, block_hash: &[u8; 32], who: &[u8; 20], number: u64) -> Option<bool> {
    let _at = ahead::reading_at(Some(*block_hash));
    book::current().is_none().then(|| ahead::code_at(chain, who, number)).flatten()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Receipt {
    pub tx_hash: String,
    pub block: u64,
    pub status: u64,
    pub gas_used: u64,
    pub price: Option<String>,
    pub l1_fee: Option<String>,
    pub contract: String,
    pub index: Option<u64>,
    pub logs: Vec<In>,
    pub agreement: Agreement,
}

const FACTS: [&str; 3] = ["blockNumber", "gasUsed", "status"];

const LOG_FACTS: [&str; 4] = ["address", "data", "logIndex", "topics"];

fn logs_of(w: &W) -> Vec<W> {
    match w.member("logs").map(|l| &l.body) {
        Some(zikaron_anchor::wire::Body::Arr(a)) => a.clone(),
        _ => Vec::new(),
    }
}

fn compared(w: &W) -> String {
    let logs: Vec<String> = logs_of(w).iter().map(|l| write(&project(l, &LOG_FACTS))).collect();
    format!("{} {}", write(&project(w, &FACTS)), logs.join(" ")).to_ascii_lowercase()
}

fn read_receipt(w: &W, hash: &str, agreement: Agreement) -> R<Receipt> {
    let need = |k: &str| qty_u64(w, k).ok_or_else(|| Fault::Endpoint(format!("回执上没有 {k}")));
    let wei = |k: &str| w.member(k).and_then(|x| x.as_str()).and_then(|x| seam::read_big_decimal(x).ok());
    Ok(Receipt {
        tx_hash: hash.to_string(),
        block: need("blockNumber")?,
        status: need("status")?,
        gas_used: need("gasUsed")?,
        price: wei("effectiveGasPrice"),
        l1_fee: wei("l1Fee"),
        contract: w.member("contractAddress").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
        index: qty_u64(w, "transactionIndex"),
        logs: logs_of(w).iter().map(in_of_wire).collect(),
        agreement,
    })
}

pub fn receipt(net: &Net, hash: &str) -> R<Option<Receipt>> {
    crate::seam();
    off_the_book(seam::M_GET_RECEIPT)?;
    hash32(hash)?;
    let two = |answers: &[(String, &W)], like: &W| distinct_places(answers.iter().filter(|(_, w)| compared(w) == compared(like)).map(|(u, _)| u.as_str())) >= ENOUGH;
    let got = ask_each(net.opened()?, seam::M_GET_RECEIPT, &list(vec![text(hash)]), |seen| {
        let came: Vec<(String, &W)> = seen.iter().filter_map(|(u, a)| Some((u.clone(), a.as_ref()?.as_ref().ok()?))).collect();
        came.iter().any(|(_, w)| !w.is_null() && two(&came, w))
    });
    let came: Vec<(String, &W)> = got.iter().filter_map(|(u, a)| Some((u.clone(), a.as_ref()?.as_ref().ok()?))).collect();
    let found: Vec<&(String, &W)> = came.iter().filter(|(_, w)| !w.is_null()).collect();
    if let Some((_, w)) = found.iter().find(|(_, w)| two(&came, w)) {
        return read_receipt(w, hash, Agreement::Agreed).map(Some);
    }
    match found.as_slice() {
        [] if came.is_empty() => Err(Fault::Unread(format!("{hash} 的回执没有一台答得出"))),
        [] if distinct_places(came.iter().map(|(u, _)| u.as_str())) >= needed(net.places()) => Ok(None),
        [] => Err(Fault::Unread(format!("single 只有一处节点说 {hash} 没有回执"))),
        many if distinct_places(many.iter().map(|(u, _)| u.as_str())) < ENOUGH => read_receipt(many[0].1, hash, Agreement::told(true)).map(Some),
        many => Err(Fault::Disagree(format!("{hash} 的回执各台不一致:{}", many.iter().map(|(u, _)| crate::deploy::said(u)).collect::<Vec<_>>().join("、")))),
    }
}

pub fn ahead_transactions(net: &Net, hashes: &[String]) {
    ask_ahead(net, hashes.iter().map(|h| (seam::M_GET_TX, list(vec![text(h.as_str())]))).collect());
}

pub fn ahead_receipts(net: &Net, hashes: &[String]) {
    ask_ahead(net, hashes.iter().map(|h| (seam::M_GET_RECEIPT, list(vec![text(h.as_str())]))).collect());
}
