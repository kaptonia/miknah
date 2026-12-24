use miknah_chain::seam::Upto;
use miknah_chain::Net;
use miknah_galeed::book::{Accession, Declaration, Logs};
use miknah_literals::constants as k7;
use miknah_standard::order::hex_of;
use miknah_standard::sol;

use crate::fault::R;
use crate::log::Log;

pub fn lines(net: &Net, keys: &[String], at: u64) -> R<Logs> {
    let mut asked: Vec<String> = Vec::new();
    for k in keys {
        let k = k.trim().to_ascii_lowercase();
        if !k.is_empty() && !asked.contains(&k) {
            asked.push(k);
        }
    }
    if asked.is_empty() {
        return Ok(Logs::default());
    }
    let roots = roots_of(net, &asked, at)?;
    let (d0, a0) = (hex_of(&sol::BOOK_DECLARED.topic0()), hex_of(&sol::BOOK_ACCEDED.topic0()));
    let mut out = Logs::default();
    let on_root = roots.iter().map(|r| crate::log::address_topic(r)).collect::<R<Vec<String>>>()?;
    for l in read_named(net, at, &on_root, |part| vec![vec![a0.clone()], Vec::new(), Vec::new(), part], 3)? {
        if l.topics.len() == 4 && hex_of(&l.topics[0]) == a0 {
            out.accessions.push(Accession { emitter: l.topic_address(2)?, block_number: l.block, log_index: l.log_index, holder: l.topic_address(1)?, root: l.topic_address(3)? });
        }
    }
    let mut line: Vec<String> = asked.clone();
    for k in roots.iter().cloned().chain(out.accessions.iter().flat_map(|x| [x.emitter.to_ascii_lowercase(), x.holder.to_ascii_lowercase()])) {
        if !line.contains(&k) {
            line.push(k);
        }
    }
    let on_line = line.iter().map(|k| crate::log::address_topic(k)).collect::<R<Vec<String>>>()?;
    for l in read_named(net, at, &on_line, |part| vec![vec![d0.clone()], part], 1)? {
        if l.topics.len() == 3 && hex_of(&l.topics[0]) == d0 {
            out.declarations.push(Declaration { emitter: l.topic_address(1)?, block_number: l.block, log_index: l.log_index, to: l.topic_address(2)? });
        }
    }
    out.accessions.sort_by_key(|x| (x.block_number, x.log_index));
    out.accessions.dedup_by_key(|x| (x.block_number, x.log_index));
    out.declarations.sort_by_key(|x| (x.block_number, x.log_index));
    out.declarations.dedup_by_key(|x| (x.block_number, x.log_index));
    Ok(out)
}

fn read_named(net: &Net, to: u64, subjects: &[String], topics: impl Fn(Vec<String>) -> Vec<Vec<String>>, at: usize) -> R<Vec<Log>> {
    let from = book_from(net.chain());
    let asks: Vec<miknah_chain::read::LogAsk> = subjects.iter().map(|s| miknah_chain::read::LogAsk::named(Some(k7::SUCCESSION_BOOK), topics(vec![s.clone()]), at, from, Upto::Block(to))).collect();
    miknah_chain::read::logs_asked_ahead(net, &asks);
    let own = net.clone();
    let mut out = Vec::new();
    for got in miknah_chain::read::side_by_side(asks, move |a| miknah_chain::read::logs_asked(&own, &a)) {
        let (rows, _) = got?;
        for row in &rows {
            let l = Log::read(row)?;
            if l.address.eq_ignore_ascii_case(k7::SUCCESSION_BOOK) {
                out.push(l);
            }
        }
    }
    Ok(out)
}

pub fn book_from(chain: u64) -> u64 {
    k7::Facts::known(chain).floor
}

pub fn root_of(net: &Net, key: &str, at: u64) -> R<String> {
    Ok(roots_of(net, &[key.to_ascii_lowercase()], at)?.remove(0))
}

fn roots_of(net: &Net, keys: &[String], at: u64) -> R<Vec<String>> {
    let calls: Vec<(String, String)> = keys
        .iter()
        .map(|k| Ok((k7::SUCCESSION_BOOK.to_string(), hex_of(&miknah_standard::call::succession_root(k)?))))
        .collect::<Result<_, miknah_standard::fault::Fault>>()?;
    miknah_chain::read::ahead_calls(net, None, &calls, at);
    let mut roots: Vec<String> = Vec::new();
    for (k, (to, data)) in keys.iter().zip(&calls) {
        let (word, _) = miknah_chain::read::call(net, to, data, at)?;
        let w = word.trim_start_matches("0x");
        let r = if w.len() >= 64 && w[..24].bytes().all(|b| b == b'0') && w[24..64].bytes().any(|b| b != b'0') { format!("0x{}", w[24..64].to_ascii_lowercase()) } else { k.clone() };
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    Ok(roots)
}

pub fn current_at(book: &Logs, a: &str, at: (u64, u64)) -> String {
    miknah_galeed::book::current_at(book, a, at).to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_at_follows_the_record_by_position() {
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b1", "0x00000000000000000000000000000000000000c1");
        let book = Logs {
            publications: vec![],
            statuses: vec![],
            declarations: vec![Declaration { emitter: a.into(), block_number: 10, log_index: 0, to: b.into() }],
            accessions: vec![Accession { emitter: b.into(), block_number: 11, log_index: 0, holder: a.into(), root: a.into() }],
        };
        assert_eq!(current_at(&book, a, (11, 0)), a, "接任那一条之前仍是冻结钥");
        assert_eq!(current_at(&book, a, (11, 1)), b, "接任之后是新钥");
        assert_eq!(current_at(&book, c, (99, 0)), c, "没换过的钥即它自己");
    }
}
