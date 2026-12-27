use miknah_chain::read::{both, logs_asked_ahead, logs_asked_whole, records_from, side_by_side, LogAsk};
use miknah_chain::seam::Upto;
use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_literals::json::In;
use miknah_roster::adapter::{self, Doc, Logs, Publication, Status};
use miknah_scan::log::Log;
use miknah_standard::order::hex_of;
use miknah_standard::sol;

use crate::fault::Absent;

#[derive(Clone, Copy)]
pub struct Read<'a> {
    pub net: &'a Net,
    pub kin: &'a [Net],
    pub at: u64,
    pub now: u64,
}

pub fn logs_of(net: &Net, at: u64, addrs: &[String]) -> Result<Logs, Absent> {
    let mut out = Logs::default();
    let mut book = Logs::default();
    let mut asked: Vec<String> = Vec::new();
    let mut layer: Vec<String> = Vec::new();
    for a in addrs.iter().map(|a| a.to_ascii_lowercase()) {
        if !layer.contains(&a) {
            layer.push(a);
        }
    }
    while !layer.is_empty() {
        let lines: Vec<String> = layer.iter().filter(|a| !lined(&book, a)).cloned().collect();
        let (one, two, who) = (net.clone(), net.clone(), layer.clone());
        let (fresh, rows) = both(move || miknah_scan::succession::lines(&one, &lines, at).map_err(Absent::from), move || rows_of(&two, at, &who));
        join(&mut book, fresh?);
        let before = out.publications.len();
        read(&rows?, &layer, &mut out)?;
        let moved = moved_on(&book, &layer);
        asked.append(&mut layer);
        let named = out.publications[before..].iter().flat_map(|p| match adapter::decode(p) {
            Ok(Doc::Roster(r)) => r.judges.clone(),
            _ => Vec::new(),
        });
        for a in named.chain(moved).map(|a| a.to_ascii_lowercase()).collect::<Vec<String>>() {
            if !asked.contains(&a) && !layer.contains(&a) {
                layer.push(a);
            }
        }
    }
    out.declarations = book.declarations;
    out.accessions = book.accessions;
    Ok(out)
}

fn lined(book: &Logs, a: &str) -> bool {
    book.accessions.iter().any(|x| [&x.emitter, &x.holder, &x.root].iter().any(|k| k.eq_ignore_ascii_case(a)))
}

fn join(book: &mut Logs, more: Logs) {
    for d in more.declarations {
        if !book.declarations.iter().any(|x| (x.block_number, x.log_index) == (d.block_number, d.log_index)) {
            book.declarations.push(d);
        }
    }
    for a in more.accessions {
        if !book.accessions.iter().any(|x| (x.block_number, x.log_index) == (a.block_number, a.log_index)) {
            book.accessions.push(a);
        }
    }
    book.declarations.sort_by_key(|x| (x.block_number, x.log_index));
    book.accessions.sort_by_key(|x| (x.block_number, x.log_index));
}

fn moved_on(book: &Logs, from: &[String]) -> Vec<String> {
    let of = |a: &str| from.iter().any(|f| f.eq_ignore_ascii_case(a));
    let declared = book.declarations.iter().filter(|d| of(&d.emitter)).map(|d| d.to.clone());
    let acceded = book.accessions.iter().filter(|x| of(&x.holder) || of(&x.root)).map(|x| x.emitter.clone());
    declared.chain(acceded).collect()
}

fn rows_of(net: &Net, at: u64, who: &[String]) -> Result<Vec<In>, Absent> {
    let reg = k7::judge_registry();
    let from = records_from(k7::registry_floor(net.chain(), reg), at);
    let events = vec![hex_of(&sol::PUBLISHED.topic0()), hex_of(&sol::STATUS_CHANGED.topic0())];
    let named = who.iter().map(|a| miknah_scan::log::address_topic(a)).collect::<Result<Vec<String>, _>>().map_err(|e| Absent::Unverified(e.detail()))?;
    let asks: Vec<LogAsk> = named.into_iter().map(|n| LogAsk::named(Some(reg), vec![events.clone(), vec![n]], 1, from, Upto::Block(at))).collect();
    logs_asked_ahead(net, &asks);
    let own = net.clone();
    let mut rows = Vec::new();
    for got in side_by_side(asks, move |a| logs_asked_whole(&own, &a)) {
        rows.extend(got?.0);
    }
    Ok(rows)
}

fn read(rows: &[In], part: &[String], out: &mut Logs) -> Result<(), Absent> {
    let (published, status) = (hex_of(&sol::PUBLISHED.topic0()), hex_of(&sol::STATUS_CHANGED.topic0()));
    let bad = |e: miknah_standard::fault::Fault| Absent::Unverified(format!("{}:{}", e.name(), e.detail()));
    for row in rows {
        let l = Log::read(row)?;
        let t0 = l.topics.first().map(|x| hex_of(x)).unwrap_or_default();
        if t0 != published && t0 != status {
            continue;
        }
        let emitter = l.topic_address(1)?.to_ascii_lowercase();
        if !part.contains(&emitter) {
            continue;
        }
        let v = miknah_standard::event::decode(&l.topics, &l.data).map_err(bad)?;
        if t0 == published {
            let word = v.at(1).and_then(|x| x.word()).map_err(bad)?;
            let document = v.at(2).and_then(|x| x.bytes()).map_err(bad)?;
            out.publications.push(Publication { emitter, block_number: l.block, log_index: l.log_index, document: document.to_vec(), word: hex_of(&word) });
        } else {
            out.statuses.push(Status { emitter, block_number: l.block, log_index: l.log_index, active: v.at(1).and_then(|x| x.boolean()).map_err(bad)? });
        }
    }
    Ok(())
}

pub fn stamp(net: &Net, block: u64) -> Option<u64> {
    miknah_scan::scan::block_stamp(net, block).ok()
}
