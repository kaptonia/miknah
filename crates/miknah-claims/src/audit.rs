use miknah_chain::Net;
use miknah_scan::ledger::{windows, Ledger};

use crate::recipient::{self, Key, No};

#[derive(Clone, Debug)]
pub struct Audit {
    pub label: String,
    pub entries: u64,
    pub discarded: u64,
    pub unchecked: u64,
    pub reached: Vec<(u64, u64)>,
    pub unread: Vec<u64>,
    pub key: Key,
}

pub fn of(l: &Ledger) -> Audit {
    let mut reached: Vec<(u64, u64)> = Vec::new();
    for w in windows(&l.basis).unwrap_or_default() {
        match reached.iter_mut().find(|(c, _)| *c == w.chain_id) {
            Some(r) => r.1 = r.1.max(w.to),
            None => reached.push((w.chain_id, w.to)),
        }
    }
    let unread: Vec<u64> = l.unadded.iter().chain(&l.unread).copied().collect();
    reached.retain(|(c, _)| !unread.contains(c));
    let key = if l.unread.is_empty() { recipient::in_ledger(l) } else { Err((No::Unread, format!("unread:{}", l.unread[0]))) };
    Audit { label: l.label(), entries: l.entries.len() as u64, discarded: l.discarded.len() as u64, unchecked: (l.unchecked.len() + l.unproved.len()) as u64, reached, unread, key }
}

pub fn read(net: &Net, kin: &[Net], at: u64, judge: &str) -> Result<Audit, (No, String)> {
    recipient::whole(net, kin, at, judge).map(|l| of(&l))
}
