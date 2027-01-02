use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_standard::state::{state, Turn, Word};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;
use miknah_watch::clock::{self, Read};

use crate::ended::End;
use crate::mark::{mark, FEATURE};
pub use miknah_literals::units::short;

#[derive(Clone, Debug)]
pub struct Stands {
    pub deal: Deal,
    pub live: Live,
    pub read: Read,
}

#[derive(Clone, Debug)]
pub enum At {
    Stands(Box<Stands>),
    Ended(End),
    Pending,
    Reading,
    Unread(String),
}

pub type Place = (u8, usize, usize);

#[derive(Clone, Debug)]
pub struct Row {
    pub chain: u64,
    pub instance: String,
    pub contract_id: String,
    pub title: Option<String>,
    pub other: String,
    pub token: String,
    pub dues: Option<U256>,
    pub period: u64,
    pub at: At,
    pub place: Place,
}

pub fn reserve(rows: &[Row], me: Party, chain: u64, fund: &str, token: &str) -> Option<U256> {
    let mut sum = U256::ZERO;
    for r in rows.iter().filter(|r| r.chain == chain) {
        match &r.at {
            At::Stands(s) if s.deal.offer().token.eq_ignore_ascii_case(token) && miknah_standard::consent::fund_now(&s.deal, &s.live, me).eq_ignore_ascii_case(fund) => {
                sum = miknah_standard::ladder::plus(&sum, &miknah_standard::ladder::respond_reserve(&s.deal, &s.read.live(&s.live), me.number()));
            }
            At::Stands(_) | At::Ended(_) | At::Pending => {}
            At::Reading | At::Unread(_) => return None,
        }
    }
    Some(sum)
}

pub fn is_done(w: Word) -> bool {
    matches!(w, Word::Released | Word::Voided)
}

pub fn judged(s: &Stands, me: Party) -> (Live, Word, Turn) {
    let live = s.read.live(&s.live);
    let (word, turn) = state(&s.deal, &live, me);
    (live, word, turn)
}

impl Row {
    pub fn word(&self, me: Party) -> Option<Word> {
        mark(FEATURE);
        match &self.at {
            At::Stands(s) => Some(judged(s, me).1),
            At::Ended(e) => Some(e.word()),
            At::Pending | At::Reading | At::Unread(_) => None,
        }
    }

    pub fn deadline(&self) -> Option<u64> {
        match &self.at {
            At::Stands(s) => deadline(&s.deal, &s.read.live(&s.live), s.read.block_ms),
            _ => None,
        }
    }

    pub fn done(&self) -> bool {
        match &self.at {
            At::Stands(s) => s.live.status.phase == 3,
            At::Ended(_) => true,
            At::Pending | At::Reading | At::Unread(_) => false,
        }
    }

    pub fn draws(&self) -> bool {
        matches!(&self.at, At::Stands(s) if miknah_watch::draw::watched(s.deal.by_guild(), &s.live.status))
    }
}

pub fn deadline(d: &Deal, l: &Live, block_ms: u64) -> Option<u64> {
    clock::deadline(d, l, block_ms)
}

pub fn on_tab(done: bool, tab: Option<&str>) -> bool {
    match tab {
        Some("done") => done,
        Some("active") => !done,
        _ => true,
    }
}

pub fn hit(q: &str, said: &[&str]) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty() || said.iter().any(|s| s.to_lowercase().contains(&q))
}

pub fn other_of<'a>(serving: &'a str, paying: &'a str, me: Party) -> &'a str {
    match me {
        Party::Serving => paying,
        Party::Paying => serving,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contract_that_never_opened_holds_nothing_back_and_one_not_read_leaves_the_sum_unsaid() {
        let row = |at: At| Row { chain: 1, instance: "0x1".into(), contract_id: String::new(), title: None, other: String::new(), token: String::new(), dues: None, period: 0, at, place: (0, 0, 0) };
        let sum = |all: &[Row]| reserve(all, Party::Paying, 1, "0xf", "0xt");
        assert_eq!(sum(&[row(At::Pending)]), Some(U256::ZERO), "victim: one with a contract that never opened, who is not shown what his other ones need to answer a claim");
        assert_eq!([sum(&[row(At::Reading)]), sum(&[row(At::Unread(String::new()))])], [None, None]);
    }

    #[test]
    fn a_search_reads_every_word_given_without_case_and_a_tab_keeps_its_own() {
        assert!(hit(" OP ", &["机房托管", "OP · 0x12"]) && hit("", &[]) && !hit("0x99", &["OP · 0x12"]));
        assert_eq!([on_tab(true, Some("done")), on_tab(true, Some("active")), on_tab(false, Some("active")), on_tab(true, None)], [true, false, true, true]);
    }
}
