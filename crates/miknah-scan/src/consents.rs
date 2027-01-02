use miknah_chain::logs::consented;
use miknah_chain::Net;
use miknah_literals::json::In;
use miknah_standard::consent::Paper;
use miknah_standard::order::hex_of;
use miknah_standard::{event, sol};
use miknah_store::consents::Consents;

use crate::fault::{Fault, R};
use crate::log::Log;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consented {
    pub key: String,
    pub digest: [u8; 32],
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
    pub paper: Option<(String, Paper)>,
}

fn read(rows: &[In]) -> R<Vec<Consented>> {
    let mut out = Vec::new();
    for row in rows {
        let l = Log::read(row)?;
        let e = event::decode(&l.topics, &l.data)?;
        if e.name != sol::CONSENTED_EV.name {
            continue;
        }
        out.push(Consented { key: miknah_standard::order::who(e.at(0)?)?, digest: e.at(1)?.word()?, block: l.block, log_index: l.log_index, tx: l.tx, paper: None });
    }
    Ok(out)
}

pub struct OwnPaper {
    pub contract: String,
    pub paper: Paper,
    pub digest: [u8; 32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Strange,
    Clear,
    Unread,
}

#[derive(Debug)]
pub struct Watched {
    pub chain: u64,
    pub rows: Vec<Consented>,
    pub strange: Vec<Consented>,
    pub read: Result<(), Fault>,
    pub verdict: Verdict,
}

fn known(held: &Consents, chain: u64, digest: &[u8; 32]) -> bool {
    held.find(chain, &hex_of(digest)).is_some_and(|c| c.own || c.acknowledged)
}

pub fn judged(chain: u64, got: miknah_chain::R<Vec<In>>, held: &Consents, papers: &[OwnPaper]) -> R<Watched> {
    let (logs, read_whole) = match got {
        Ok(rows) => (rows, Ok(())),
        Err(f) => (Vec::new(), Err(Fault::from(f))),
    };
    let mut rows = read(&logs)?;
    rows.sort_by_key(|c| (c.block, c.log_index));
    rows.dedup_by(|a, b| (&a.tx, a.log_index) == (&b.tx, b.log_index));
    for c in &mut rows {
        c.paper = papers.iter().find(|p| p.digest == c.digest).map(|p| (p.contract.clone(), p.paper.clone()));
    }
    let strange: Vec<Consented> = rows.iter().filter(|c| !known(held, chain, &c.digest)).cloned().collect();
    let verdict = match (strange.is_empty(), &read_whole) {
        (false, _) => Verdict::Strange,
        (true, Ok(())) => Verdict::Clear,
        (true, Err(_)) => Verdict::Unread,
    };
    Ok(Watched { chain, rows, strange, read: read_whole, verdict })
}

pub fn watch(net: &Net, keys: &[String], held: &Consents, papers: &[OwnPaper], from: u64, at: u64) -> R<Watched> {
    crate::mark::mark(crate::mark::FEATURE);
    let keys = crate::scan::record_keys(net, keys, at)?;
    judged(net.chain(), consented(net, &keys, from, at), held, papers)
}
