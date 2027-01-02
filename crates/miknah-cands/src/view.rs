use miknah_chain::read::side_by_side;
use miknah_chain::Net;
use miknah_store::record::Candidate;

use crate::fault::Absent;
use crate::guild::{self, GuildView};
use crate::judge::{self, JudgeView};
use crate::quote::Row;
use crate::registry::{logs_of, Read};
use crate::state::{self, Got, State};
use crate::table::{self, Side};

#[derive(Clone, Debug)]
pub enum Detail {
    Judge(Box<JudgeView>),
    Guild(Box<GuildView>),
}

impl Detail {
    pub fn quotes(&self) -> &[Row] {
        match self {
            Detail::Judge(j) => &j.quotes,
            Detail::Guild(g) => &g.quotes,
        }
    }

    pub fn amanah(&self) -> &str {
        match self {
            Detail::Judge(j) => &j.amanah,
            Detail::Guild(g) => g.amanah(),
        }
    }

    pub fn current(&self) -> &str {
        match self {
            Detail::Judge(j) => &j.address,
            Detail::Guild(g) => &g.address,
        }
    }

    pub fn unread(&self) -> Option<String> {
        match self {
            Detail::Judge(j) => j.unread(),
            Detail::Guild(_) => None,
        }
    }

    pub fn quote_in(&self, token: &str) -> Option<&Row> {
        self.quotes().iter().find(|r| r.token.eq_ignore_ascii_case(token))
    }
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub row: Candidate,
    pub flaw: Option<String>,
    pub on: Vec<(u64, Got)>,
}

fn rank(got: &Got) -> u8 {
    match got {
        Ok(_) => 4,
        Err(Absent::Retired | Absent::Succeeded { .. }) => 3,
        Err(Absent::Malformed(_) | Absent::Unverified(_)) => 2,
        Err(Absent::Unreachable(_)) => 1,
        Err(Absent::NoDocument) => 0,
    }
}

impl Seen {
    pub fn best(&self) -> Option<&(u64, Got)> {
        self.on.iter().rev().max_by_key(|(_, got)| (rank(got), standing_rank(got)))
    }

    pub fn here(&self, chain: u64) -> Option<&Got> {
        self.on.iter().find(|(c, _)| *c == chain).map(|(_, got)| got)
    }

    pub fn state(&self, signed: &[Signed]) -> State {
        match self.best() {
            None if self.flaw.is_some() => State::Malformed,
            None => State::Unread,
            Some((_, got)) => state::state(self.flaw.is_some(), got, !self.owing(signed).is_empty()),
        }
    }

    pub fn choosable(&self) -> Option<bool> {
        if self.on.iter().any(|(_, got)| state::standing(self.flaw.is_some(), got) == State::Selectable) {
            return Some(true);
        }
        let unread = self.flaw.is_none() && self.best().is_none_or(|(_, got)| state::unread(got).is_some());
        if unread { None } else { Some(false) }
    }

    pub fn quotes(&self) -> impl Iterator<Item = &Row> {
        self.on.iter().filter_map(|(_, got)| got.as_ref().ok()).flat_map(|d| d.quotes())
    }

    pub fn owing(&self, signed: &[Signed]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in signed.iter().filter(|s| s.address.eq_ignore_ascii_case(&self.row.address)) {
            let Some(Ok(d)) = self.here(s.chain) else { continue };
            if !d.amanah().is_empty() && moved(d, s) && !out.contains(&s.offer) {
                out.push(s.offer.clone());
            }
        }
        out
    }
}

fn standing_rank(got: &Got) -> bool {
    state::standing(false, got) == State::Selectable
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub offer: String,
    pub address: String,
    pub chain: u64,
    pub token: String,
    pub amanah: String,
    pub quote: String,
}

fn moved(now: &Detail, s: &Signed) -> bool {
    !now.amanah().eq_ignore_ascii_case(&s.amanah) || now.quote_in(&s.token).is_none_or(|q| !q.spelling.eq_ignore_ascii_case(&s.quote))
}

fn read_one(w: &Read<'_>, logs: &miknah_roster::adapter::Logs, side: Side, address: &str) -> Got {
    match side {
        Side::Judge => judge::open(w, logs, address).map(|j| Detail::Judge(Box::new(j))),
        Side::Guild => guild::open(w, logs, address).map(|g| Detail::Guild(Box::new(g))),
    }
}

pub fn head(net: &Net) -> Result<(u64, u64), Absent> {
    let at = miknah_chain::view::height(net)?.0;
    Ok((at, miknah_chain::view::now(net, at)?.0.timestamp))
}

pub fn on_chain(net: &Net, kin: &[Net], who: &[(Side, String)]) -> Vec<Got> {
    let ready = head(net).and_then(|(at, now)| logs_of(net, at, &who.iter().map(|(_, a)| a.clone()).collect::<Vec<_>>()).map(|l| (at, now, l)));
    match ready {
        Err(a) => who.iter().map(|_| Err(a.clone())).collect(),
        Ok((at, now, logs)) => {
            let (net, kin) = (net.clone(), kin.to_vec());
            side_by_side(who.to_vec(), move |(side, address)| read_one(&Read { net: &net, kin: &kin, at, now }, &logs, side, &address))
        }
    }
}

pub type Reach = (u64, Result<Net, String>);

fn kin_of(chain: u64, nets: &[Reach]) -> Vec<Net> {
    nets.iter().filter(|(c, _)| *c != chain).filter_map(|(_, n)| n.as_ref().ok().cloned()).collect()
}

pub fn read(nets: &[Reach], on: &[u64], rows: Vec<table::Row>) -> Vec<Seen> {
    let who: Vec<(Side, String)> = rows.iter().filter_map(|r| Side::of(&r.row.kind).map(|s| (s, r.row.address.clone()))).collect();
    let mut out: Vec<Seen> = rows.into_iter().map(|r| Seen { row: r.row, flaw: r.flaw, on: Vec::new() }).collect();
    if who.is_empty() {
        return out;
    }
    let jobs: Vec<(u64, Result<Net, String>, Vec<Net>)> = nets.iter().filter(|(c, _)| on.contains(c)).map(|(c, n)| (*c, n.clone(), kin_of(*c, nets))).collect();
    let asked = who.clone();
    let got = side_by_side(jobs, move |(chain, net, kin)| match net {
        Ok(net) => (chain, on_chain(&net, &kin, &asked)),
        Err(why) => (chain, asked.iter().map(|_| Err(Absent::Unreachable(why.clone()))).collect()),
    });
    for (chain, each) in got {
        for ((_, address), one) in who.iter().zip(each) {
            for s in out.iter_mut().filter(|s| s.row.address == *address && s.here(chain).is_none()).take(1) {
                s.on.push((chain, one.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::{Covenant, GuildView};

    fn row(address: &str) -> Candidate {
        Candidate { kind: "guild".into(), address: address.into(), label: "x".into(), added_at: 0, seen: String::new(), from: None, chain: None }
    }

    fn guild(word: &str, spelling: &str) -> Got {
        let quotes = vec![Row { chain: 1, token: "0xc0".into(), spelling: spelling.into(), quote: Err(String::new()), paced: false }];
        Ok(Detail::Guild(Box::new(GuildView { pointer: String::new(), address: "0xa1".into(), published: None, name: None, home: None, note_md: None, beyond: vec![], members: vec![], covenant: Some(Covenant { version: None, sha256: word.into(), text: Ok(String::new()) }), quotes, panel: None })))
    }

    #[test]
    fn a_candidate_is_told_by_the_chain_that_says_most_and_a_chain_that_is_down_is_not_covered_by_one_without_it() {
        let away = || Err(Absent::Unreachable("down".into()));
        let of = |on: Vec<(u64, Got)>| Seen { row: row("0xa1"), flaw: None, on };
        assert_eq!(of(vec![(1, Err(Absent::NoDocument)), (10, guild("0xaa", "0x00"))]).best().map(|b| b.0), Some(10), "victim: one whose guild sits only on the second chain");
        assert!(matches!(of(vec![(1, Err(Absent::NoDocument)), (10, away())]).best(), Some((10, Err(Absent::Unreachable(_))))));
        assert_eq!(of(vec![]).state(&[]), State::Unread);
        assert_eq!(of(vec![(1, guild("0xaa", "0x00")), (10, guild("0xaa", "0x00"))]).best().map(|b| b.0), Some(1), "the first of two that say the same");
    }

    #[test]
    fn an_offer_owes_a_new_signature_when_the_covenant_or_its_own_quote_moved_and_says_nothing_of_a_chain_not_read() {
        let s = |chain: u64, amanah: &str, quote: &str, token: &str| Signed { offer: format!("{chain}{amanah}{quote}{token}"), address: "0xA1".into(), chain, token: token.into(), amanah: amanah.into(), quote: quote.into() };
        let seen = Seen { row: row("0xa1"), flaw: None, on: vec![(1, guild("0xaa", "0x00")), (10, Err(Absent::Unreachable("down".into())))] };
        assert!(seen.owing(&[s(1, "0xAA", "0x00", "0xC0"), s(10, "0xbb", "0x01", "0xc0"), s(5, "0xbb", "0x01", "0xc0")]).is_empty());
        assert_eq!(seen.owing(&[s(1, "0xbb", "0x00", "0xc0"), s(1, "0xaa", "0x01", "0xc0"), s(1, "0xaa", "0x00", "0xd0")]).len(), 3, "a covenant, a quote, and a quote taken down");
    }
}
