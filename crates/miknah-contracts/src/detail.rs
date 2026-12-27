use miknah_standard::chain::Live;
use miknah_standard::consent;
use miknah_standard::order::Deal;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, FEATURE};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    ServingPayout,
    ServingFund,
    PayingFund,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub head: Head,
    pub address: String,
    pub follows: bool,
}

pub fn ends(d: &Deal, l: &Live) -> Vec<End> {
    mark(FEATURE);
    let (o, t) = (d.offer(), &d.terms);
    let row = |head, address: &str, given: &str, key: &str| End { head, address: address.to_string(), follows: given.eq_ignore_ascii_case(key) };
    vec![
        row(Head::ServingPayout, consent::payout_now(d, l), &o.serving_payout, &o.serving_key),
        row(Head::ServingFund, consent::fund_now(d, l, Party::Serving), &o.serving_fund, &o.serving_key),
        row(Head::PayingFund, consent::fund_now(d, l, Party::Paying), &t.paying_fund, &t.paying_key),
    ]
}

pub fn parties(d: &Deal, l: &Live, p: Party) -> Vec<String> {
    let mut out = vec![consent::key_of(d, p).to_ascii_lowercase()];
    let now = l.current(p).to_ascii_lowercase();
    if !out.contains(&now) {
        out.push(now);
    }
    out
}

pub fn standby_each(d: &Deal, l: &Live) -> U256 {
    miknah_standard::ladder::standby(d, l, &l.head.dues)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    pub who: String,
    pub amount: U256,
}
