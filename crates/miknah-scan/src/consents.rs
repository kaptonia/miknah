use miknah_chain::logs::{consented_from, TwoWays};
use miknah_chain::{Home, Net};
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    Index,
    Nodes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Strange,
    Clear,
    Unsettled { missing: Vec<Way>, through: Option<u64> },
}

#[derive(Debug)]
pub struct Watched {
    pub chain: u64,
    pub rows: Vec<Consented>,
    pub strange: Vec<Consented>,
    pub index: Result<(), Fault>,
    pub nodes: Result<(), Fault>,
    pub read_whole: [bool; 2],
    pub through: u64,
    pub verdict: Verdict,
}

fn merged(ways: &TwoWays) -> R<Vec<Consented>> {
    let mut out: Vec<Consented> = Vec::new();
    for way in [&ways.index, &ways.nodes].into_iter().flatten() {
        for c in read(way)? {
            if !out.iter().any(|x| (&x.tx, x.log_index) == (&c.tx, c.log_index)) {
                out.push(c);
            }
        }
    }
    out.sort_by_key(|c| (c.block, c.log_index));
    Ok(out)
}

fn known(held: &Consents, chain: u64, digest: &[u8; 32]) -> bool {
    held.find(chain, &hex_of(digest)).is_some_and(|c| c.own || c.acknowledged)
}

pub fn judged(chain: u64, ways: &TwoWays, held: &Consents, papers: &[OwnPaper], to: u64) -> R<Watched> {
    let mut rows = merged(ways)?;
    for c in &mut rows {
        c.paper = papers.iter().find(|p| p.digest == c.digest).map(|p| (p.contract.clone(), p.paper.clone()));
    }
    let strange: Vec<Consented> = rows.iter().filter(|c| !known(held, chain, &c.digest)).cloned().collect();
    let said = |r: &miknah_chain::R<Vec<In>>| r.as_ref().map(|_| ()).map_err(|f| Fault::from(f.clone()));
    let read_whole = [ways.index.is_ok(), ways.nodes.is_ok() && ways.nodes_through >= to];
    let missing: Vec<Way> = [Way::Index, Way::Nodes].into_iter().zip(read_whole).filter(|(_, read)| !read).map(|(way, _)| way).collect();
    let verdict = if !strange.is_empty() {
        Verdict::Strange
    } else if missing.is_empty() {
        Verdict::Clear
    } else {
        Verdict::Unsettled { missing, through: ways.nodes.is_ok().then_some(ways.nodes_through) }
    };
    Ok(Watched { chain, rows, strange, index: said(&ways.index), nodes: said(&ways.nodes), read_whole, through: ways.nodes_through, verdict })
}

pub fn watch(home: &Home, net: &Net, keys: &[String], held: &Consents, papers: &[OwnPaper], from: u64, at: u64) -> R<Watched> {
    crate::mark::mark(crate::mark::FEATURE);
    let keys = crate::scan::record_keys(net, keys, at)?;
    judged(net.chain(), &consented_from(home, net, &keys, from, at), held, papers, at)
}

pub fn checked_through(net: &Net, w: &Watched) -> R<Option<u64>> {
    match &w.verdict {
        Verdict::Unsettled { through: Some(b), .. } if *b > 0 => crate::scan::block_stamp(net, *b).map(Some),
        _ => Ok(None),
    }
}
