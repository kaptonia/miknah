use miknah_standard::chain::Live;
use miknah_standard::gate::Act;
use miknah_standard::named;
use miknah_standard::order::Deal;
use miknah_standard::{ladder, periods};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, PERIODS};
use crate::seen::Figures;
use crate::Told;

const AHEAD: u64 = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub n: u64,
    pub due: u64,
    pub dues: U256,
    pub standby: U256,
    pub total: U256,
}

impl Row {
    pub fn figures(&self) -> Figures {
        Figures::of(vec![("period", self.n.to_string()), ("dues", self.dues.to_dec()), ("standby", self.standby.to_dec())])
    }
}

pub fn row(d: &Deal, l: &Live, n: u64) -> Row {
    mark(PERIODS);
    let dues = ladder::dues_of(d, l, n, n);
    let standby = ladder::standby(d, l, &dues);
    Row { n, due: u64::try_from(ladder::due_at(d, l, n)).unwrap_or(u64::MAX), dues, standby, total: ladder::plus(&dues, &standby) }
}

pub fn all_due(d: &Deal, l: &Live) -> Vec<u64> {
    let first = periods::next_payable(d, l);
    let begun = |n: &u64| periods::begun(d, l, *n);
    let out: Vec<u64> = (first..first.saturating_add(AHEAD)).take_while(begun).collect();
    out
}

pub fn next(d: &Deal, l: &Live) -> Option<Row> {
    let n = periods::next_payable(d, l);
    (l.status.phase == 2 && periods::begun(d, l, n)).then(|| row(d, l, n))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Each {
    pub dues: U256,
    pub then: Option<(u64, U256)>,
}

pub fn each(d: &Deal, l: &Live) -> Each {
    let steps = &l.items.steps;
    let last = if l.status.last_set { l.status.last_period } else { u64::MAX };
    let n = periods::next_payable(d, l).min(last);
    if steps.is_empty() || l.status.phase != 2 {
        return Each { dues: l.head.dues, then: None };
    }
    let later = steps.iter().find(|s| s.from > n && s.from <= last);
    Each { dues: ladder::dues_of(d, l, n, n), then: later.map(|s| (s.from, ladder::dues_of(d, l, s.from, s.from))) }
}

pub fn not_now(d: &Deal, l: &Live, n: u64) -> Told {
    named::period(d, l, n).unwrap_or_else(|| crate::told("E_PAY_NOT_BEGUN", format!("第 {} 期尚未开始", n + 1)))
}

pub fn asked(d: &Deal, l: &Live, given: Option<u64>) -> Result<Vec<u64>, Told> {
    match given {
        Some(n) => match named::period(d, l, n) {
            Some(t) => Err(t),
            None => Ok(vec![n]),
        },
        None => {
            let due = all_due(d, l);
            if due.is_empty() { Err(not_now(d, l, periods::next_payable(d, l))) } else { Ok(due) }
        }
    }
}

pub fn from_the_deposit(d: &Deal, l: &Live) -> Vec<(u64, Told)> {
    let through = ladder::landing(d, l, false).overdue;
    through.map(|o| (o.from..=o.through).map(|n| (n, not_now(d, l, n))).collect()).unwrap_or_default()
}

pub fn pay(n: u64) -> Act {
    Act::Pay { period: n }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stray {
    pub row: Row,
    pub spare: U256,
}

impl Stray {
    pub fn enough(&self) -> bool {
        self.spare.cmp_u(&self.row.total) != core::cmp::Ordering::Less
    }
}

pub fn credit(d: &Deal, l: &Live, n: u64) -> (Act, Stray) {
    let spare = l.spare();
    (Act::Credit { period: n }, Stray { row: row(d, l, n), spare })
}

pub fn stray(d: &Deal, l: &Live) -> Option<Stray> {
    next(d, l).map(|r| credit(d, l, r.n).1).filter(|s| !s.spare.is_zero())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sum {
    pub index: u64,
    pub amount: U256,
    pub at: u64,
    pub to: Party,
    pub ready: bool,
}

pub fn sums(l: &Live) -> Vec<Sum> {
    let one = |(i, o): (usize, &miknah_standard::chain::Once)| Sum { index: i as u64, amount: o.amount, at: o.at, to: if o.to_serving { Party::Serving } else { Party::Paying }, ready: !o.amount.is_zero() && l.now.timestamp >= o.at };
    l.items.once.iter().enumerate().map(one).collect()
}

pub fn claim_once(l: &Live, i: u64) -> (Act, Option<Sum>) {
    mark(PERIODS);
    let row = sums(l).into_iter().find(|s| s.index == i);
    (Act::ClaimOnce { index: i }, row)
}
