use miknah_contracts::ended::Past;
use miknah_contracts::record::Line;
use miknah_standard::chain::Live;
use miknah_standard::ladder::{self, plus};
use miknah_standard::order::Deal;
use miknah_term::pay;
use miknah_terms::u256::U256;

use crate::mark::{mark, FEATURE};

pub const LISTED: usize = 6;
pub const ACTS: usize = 10;
pub const FOUND: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sum {
    pub chain: u64,
    pub token: String,
    pub amount: U256,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sums {
    pub by: Vec<Sum>,
    pub count: u64,
}

impl Sums {
    pub fn add(&mut self, chain: u64, token: &str, amount: &U256) {
        if amount.is_zero() {
            return;
        }
        match self.by.iter_mut().find(|s| s.chain == chain && s.token.eq_ignore_ascii_case(token)) {
            Some(s) => s.amount = plus(&s.amount, amount),
            None => self.by.push(Sum { chain, token: token.to_ascii_lowercase(), amount: *amount }),
        }
    }
}

pub fn due_within(d: &Deal, l: &Live, until: u64) -> Vec<pay::Row> {
    let mut out = Vec::new();
    let s = &l.status;
    let Some(first) = pay::next(d, l).map(|r| r.n).or_else(|| (s.phase == 2).then(|| miknah_standard::periods::next_payable(d, l))) else { return out };
    let until = u128::from(until);
    let within = |n: &u64| !(s.last_set && *n > s.last_period) && ladder::starts(d, l, *n) < until && ladder::due_at(d, l, *n) < until;
    for n in (first..).take_while(within) {
        if !(s.no_judge && ladder::past_due(d, l, n)) {
            out.push(pay::row(d, l, n));
        }
    }
    out
}

pub fn due<'a>(rows: impl Iterator<Item = (u64, &'a str, &'a Deal, Live)>, until: u64) -> Sums {
    mark(FEATURE);
    let mut out = Sums::default();
    for (chain, token, d, l) in rows {
        for r in due_within(d, &l, until).iter() {
            out.add(chain, token, &r.total);
            out.count += 1;
        }
    }
    out
}

pub fn income<'a>(rows: impl Iterator<Item = (u64, &'a str, &'a Past)>, from: u64) -> Sums {
    let mut out = Sums::default();
    for (chain, token, past) in rows {
        for (_, amount) in past.paid.iter().filter(|(at, _)| *at >= from) {
            out.add(chain, token, amount);
            out.count += 1;
        }
    }
    out
}

pub fn held<'a>(rows: impl Iterator<Item = (u64, &'a str, &'a Deal, &'a Live)>, me: u64) -> Sums {
    let mut out = Sums::default();
    for (chain, token, d, l) in rows {
        out.add(chain, token, &ladder::held_of(d, l, me));
        out.count += 1;
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Act {
    pub chain: u64,
    pub contract: String,
    pub title: String,
    pub line: Line,
}

pub fn acts<'a>(rows: impl Iterator<Item = (u64, &'a str, &'a str, &'a Past)>) -> Vec<Act> {
    let mut out: Vec<Act> = rows.flat_map(|(chain, contract, title, past)| past.lines.iter().filter(|l| l.tx.is_some()).map(move |line| Act { chain, contract: contract.to_string(), title: title.to_string(), line: line.clone() })).collect();
    out.sort_by_key(|a| (std::cmp::Reverse(a.line.at.unwrap_or(u64::MAX)), std::cmp::Reverse(a.line.block.unwrap_or(u64::MAX))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{deal, live, BEGAN, DAY};

    fn starts(_: &Deal) -> u64 {
        BEGAN
    }

    #[test]
    fn a_month_counts_every_period_that_falls_due_in_it_and_stops_at_the_last_one() {
        let d = deal(|o| (o.period, o.due_offset) = (10 * DAY, 0));
        let l = live(&d, starts(&d) + DAY);
        let numbers = |l: &Live, until: u64| due_within(&d, l, until).iter().map(|r| r.n).collect::<Vec<_>>();
        assert_eq!(numbers(&l, BEGAN + 31 * DAY), [0, 1, 2], "victim: one who sets aside one period's money in a month with three");
        assert_eq!(numbers(&l, BEGAN + 30 * DAY), [0, 1], "one that falls due as the next month begins is the next month's");
        let mut last = l.clone();
        (last.status.last_set, last.status.last_period) = (true, 1);
        assert_eq!(numbers(&last, BEGAN + 31 * DAY), [0, 1], "victim: one who sets money aside for a period that will never come");
        let mut paid = l.clone();
        paid.status.settled = 2;
        assert_eq!(numbers(&paid, BEGAN + 31 * DAY), [2]);
        let mut over = l;
        over.status.phase = 3;
        assert!(numbers(&over, BEGAN + 31 * DAY).is_empty());
    }

    #[test]
    fn sums_of_two_coins_are_never_added_together() {
        let mut s = Sums::default();
        for (token, x) in [("0xAA", 3), ("0xaa", 4), ("0xbb", 5), ("0xbb", 0)] {
            s.add(1, token, &U256::from_u64(x));
        }
        let by: Vec<(String, String)> = s.by.iter().map(|x| (x.token.clone(), x.amount.to_dec())).collect();
        assert_eq!(by, [("0xaa".into(), "7".into()), ("0xbb".into(), "5".into())]);
    }

    #[test]
    fn what_came_in_before_the_month_began_is_not_this_months() {
        let past = Past { paid: vec![(99, U256::from_u64(1)), (100, U256::from_u64(2)), (150, U256::from_u64(3))], ..Past::default() };
        let s = income([(1, "0xaa", &past)].into_iter(), 100);
        assert_eq!((s.count, s.by[0].amount.to_dec()), (2, "5".to_string()));
    }
}
