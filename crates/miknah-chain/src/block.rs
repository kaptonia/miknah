use zikaron_anchor::endpoints::{distinct_places, until_enough};
use zikaron_anchor::settled::same_logs;
use zikaron_anchor::tx::{self, Tx};
use zikaron_anchor::wire::{project, write, Body, W};
use zikaron_anchor::{ahead, patience, proofs, rpc, trie};
use zikaron_core::json::Value;

use miknah_literals::json::In;

use crate::form::{hash32, in_of_wire, list, text};
use crate::nodes::Net;
use crate::said::{Fault, R};
use crate::seam;
use crate::view::{ask_ahead, off_the_book, pinned, pinned_block, Reading};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderForm {
    Quantity,
    Data,
}

pub const HEADER_MEMBERS: [(&str, HeaderForm); 23] = [
    ("parentHash", HeaderForm::Data),
    ("sha3Uncles", HeaderForm::Data),
    ("miner", HeaderForm::Data),
    ("stateRoot", HeaderForm::Data),
    ("transactionsRoot", HeaderForm::Data),
    ("receiptsRoot", HeaderForm::Data),
    ("logsBloom", HeaderForm::Data),
    ("difficulty", HeaderForm::Quantity),
    ("number", HeaderForm::Quantity),
    ("gasLimit", HeaderForm::Quantity),
    ("gasUsed", HeaderForm::Quantity),
    ("timestamp", HeaderForm::Quantity),
    ("extraData", HeaderForm::Data),
    ("mixHash", HeaderForm::Data),
    ("nonce", HeaderForm::Data),
    ("baseFeePerGas", HeaderForm::Quantity),
    ("withdrawalsRoot", HeaderForm::Data),
    ("blobGasUsed", HeaderForm::Quantity),
    ("excessBlobGas", HeaderForm::Quantity),
    ("parentBeaconBlockRoot", HeaderForm::Data),
    ("requestsHash", HeaderForm::Data),
    ("blockAccessListHash", HeaderForm::Data),
    ("slotNumber", HeaderForm::Quantity),
];

pub const HEADER_ALWAYS: usize = 15;

pub const BESIDE_HEADER: [&str; 6] = ["hash", "size", "transactions", "uncles", "withdrawals", "totalDifficulty"];

pub fn block_by_number(net: &Net, n: u64) -> R<(In, Reading)> {
    let r = pinned_block(net, n)?;
    Ok((r.value.clone(), r))
}

pub fn block_by_hash(net: &Net, hash: &str) -> R<(In, Reading)> {
    hash32(hash)?;
    let r = pinned(net, seam::M_GET_BLOCK_BY_HASH, list(vec![text(hash), Value::Bool(false)]))?;
    Ok((r.value.clone(), r))
}

pub fn ahead_blocks(net: &Net, numbers: &[u64]) {
    ask_ahead(net, numbers.iter().map(|n| (seam::M_GET_BLOCK, list(vec![text(seam::quantity(*n)), Value::Bool(false)]))).collect());
}

fn rows_of(w: Option<&W>) -> Option<Vec<W>> {
    match w.map(|w| &w.body) {
        Some(Body::Arr(a)) => Some(a.clone()),
        _ => None,
    }
}

fn root_is(block: &W, member: &str, leaves: &[Vec<u8>]) -> bool {
    block.member(member).and_then(|r| r.as_str()).is_some_and(|r| r.eq_ignore_ascii_case(&crate::form::topic(&trie::root_of(leaves))))
}

struct Given {
    rows: Vec<W>,
    leaves: Option<Vec<Vec<u8>>>,
    read: Vec<Tx>,
}

type Take = fn(&mut dyn rpc::Endpoint, &[u8; 32]) -> Result<Given, String>;

fn header(ep: &mut dyn rpc::Endpoint, hash: &[u8; 32], whole: bool) -> Result<W, String> {
    let b = patience::ask(ep, seam::M_GET_BLOCK_BY_HASH, &list(vec![text(crate::form::topic(hash)), Value::Bool(whole)])).map_err(|t| format!("{t:?}"))?;
    ahead::header_of(&b, hash).map_err(|g| format!("块头与它的哈希不合:{g:?}"))?;
    Ok(b)
}

fn transactions(ep: &mut dyn rpc::Endpoint, hash: &[u8; 32]) -> Result<Given, String> {
    let b = header(ep, hash, true)?;
    let rows = rows_of(b.member("transactions")).ok_or("块上没有交易一列")?;
    let read: Vec<Tx> = rows.iter().filter_map(|t| tx::read(t).ok()).collect();
    let leaves: Vec<Vec<u8>> = read.iter().map(|t| t.raw.clone()).collect();
    let proven = leaves.len() == rows.len() && leaves.iter().all(|l| !l.is_empty()) && root_is(&b, "transactionsRoot", &leaves);
    Ok(Given { rows, leaves: proven.then_some(leaves), read })
}

fn receipts(ep: &mut dyn rpc::Endpoint, hash: &[u8; 32]) -> Result<Given, String> {
    let b = header(ep, hash, false)?;
    let got = patience::ask(ep, seam::M_GET_BLOCK_RECEIPTS, &list(vec![text(crate::form::topic(hash))])).map_err(|t| format!("{t:?}"))?;
    let rows = rows_of(Some(&got)).ok_or("整块回执不是一列")?;
    let leaves: Vec<Vec<u8>> = rows.iter().filter_map(proofs::receipt_bytes).collect();
    let proven = leaves.len() == rows.len() && root_is(&b, "receiptsRoot", &leaves);
    Ok(Given { rows, leaves: proven.then_some(leaves), read: Vec::new() })
}

fn asked(net: &Net, hash: &str, what: &'static str, take: Take) -> R<Vec<(String, Result<Given, String>)>> {
    crate::seam();
    off_the_book(what)?;
    let want = hash32(hash)?;
    let proven = |g: &Result<Given, String>| g.as_ref().is_ok_and(|g| g.leaves.is_some());
    let got = until_enough(
        net.opened()?,
        move |(url, mut ep)| (url, take(ep.as_mut(), &want)),
        || (String::new(), Err("没等到".to_string())),
        move |seen: &[Option<(String, Result<Given, String>)>]| seen.iter().flatten().any(|(_, g)| proven(g)),
        |(_, g)| g.is_ok(),
    );
    Ok(got.into_iter().flatten().collect())
}

fn taken(got: Vec<(String, Result<Given, String>)>, hash: &str, alike: impl Fn(&[W], &[W]) -> bool) -> R<Given> {
    if let Some(i) = got.iter().position(|(_, g)| g.as_ref().is_ok_and(|g| g.leaves.is_some())) {
        return got.into_iter().nth(i).and_then(|(_, g)| g.ok()).ok_or_else(|| Fault::Unread(hash.to_string()));
    }
    let said: Vec<String> = got.iter().filter_map(|(u, g)| Some(format!("{} {}", zikaron_net::sayable(u), g.as_ref().err()?))).collect();
    let given: Vec<(String, Given)> = got.into_iter().filter_map(|(u, g)| Some((u, g.ok()?))).collect();
    for i in 0..given.len() {
        let same = given.iter().filter(|(_, g)| alike(&g.rows, &given[i].1.rows)).map(|(u, _)| u.as_str());
        if distinct_places(same) >= crate::view::ENOUGH {
            return given.into_iter().nth(i).map(|(_, g)| g).ok_or_else(|| Fault::Unread(hash.to_string()));
        }
    }
    Err(Fault::Unread(format!("{hash} 对不上块头的树根,也没有两处答得一样:{}", said.join(";"))))
}

const TX_ALIKE: [&str; 5] = ["from", "hash", "input", "to", "value"];

pub fn block_transactions_whole(net: &Net, block_hash: &str) -> R<Vec<In>> {
    let same = |a: &[W], b: &[W]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| write(&project(x, &TX_ALIKE)).eq_ignore_ascii_case(&write(&project(y, &TX_ALIKE))));
    Ok(taken(asked(net, block_hash, seam::M_GET_BLOCK_BY_HASH, transactions)?, block_hash, same)?.rows.iter().map(in_of_wire).collect())
}

pub fn block_transactions_proven(net: &Net, block_hash: &str) -> R<Vec<Tx>> {
    Ok(taken(asked(net, block_hash, seam::M_GET_BLOCK_BY_HASH, transactions)?, block_hash, |_, _| false)?.read)
}

pub fn block_receipts_proven(net: &Net, block_hash: &str) -> R<Vec<In>> {
    let logs = |rows: &[W]| -> Vec<W> { rows.iter().flat_map(|r| rows_of(r.member("logs")).unwrap_or_default()).collect() };
    let facts = |rows: &[W]| -> String { rows.iter().map(|r| write(&project(r, &["gasUsed", "status", "transactionHash"]))).collect::<Vec<_>>().join(" ").to_ascii_lowercase() };
    let same = |a: &[W], b: &[W]| facts(a) == facts(b) && same_logs(&logs(a), &logs(b));
    Ok(taken(asked(net, block_hash, seam::M_GET_BLOCK_RECEIPTS, receipts)?, block_hash, same)?.rows.iter().map(in_of_wire).collect())
}

pub fn block_whole(net: &Net, n: u64) -> R<In> {
    let (b, _) = block_by_number(net, n)?;
    let hash = b.get("hash").and_then(In::as_str).ok_or_else(|| Fault::Unread(format!("第 {n} 块还没有")))?;
    off_the_book(seam::M_GET_BLOCK_BY_HASH)?;
    let want = hash32(hash)?;
    let whole = |g: &Result<W, String>| g.is_ok();
    let got = until_enough(net.opened()?, move |(_, mut ep)| header(ep.as_mut(), &want, false), || Err("没等到".to_string()), move |seen: &[Option<Result<W, String>>]| seen.iter().flatten().any(whole), whole);
    let mut said = Vec::new();
    for g in got.into_iter().flatten() {
        match g {
            Ok(w) => return Ok(in_of_wire(&w)),
            Err(why) => said.push(why),
        }
    }
    Err(Fault::Unread(format!("第 {n} 块的块头没有一台给得出:{}", said.join(";"))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_table_is_the_reading_layers_own() {
        let names: Vec<&str> = HEADER_MEMBERS.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ahead::HEADER_FIELDS);
        for (n, f) in HEADER_MEMBERS {
            assert_eq!(f == HeaderForm::Quantity, ahead::HEADER_SCALARS.contains(&n), "{n}");
        }
    }
}
