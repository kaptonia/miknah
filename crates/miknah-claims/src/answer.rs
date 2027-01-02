use miknah_standard::chain::{Claim, Live};
use miknah_standard::gate::Act;
use miknah_standard::ladder::{self, Lock};
use miknah_standard::order::Deal;
use miknah_standard::{named, periods};
use miknah_term::pay::{self, Row};
use miknah_term::seen::Figures;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, CLAIMS};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paying {
    pub first: Vec<Row>,
    pub amount: Option<U256>,
}

pub fn paying(d: &Deal, l: &Live, c: &Claim) -> Paying {
    mark(CLAIMS);
    if !named::periods_first(d, l, c) {
        return Paying { first: Vec::new(), amount: ladder::pay_now(d, l, c) };
    }
    let first = (periods::next_payable(d, l)..=l.status.last_period).map(|n| pay::row(d, l, n)).collect();
    let after = ladder::paid_up(d, l);
    Paying { first, amount: ladder::pay_now(d, &after, c) }
}

impl Paying {
    pub fn periods(&self) -> U256 {
        self.first.iter().fold(U256::ZERO, |a, r| ladder::plus(&a, &r.total))
    }

    pub fn total(&self) -> U256 {
        ladder::plus(&self.periods(), &self.amount.unwrap_or(U256::ZERO))
    }

    pub fn figures(&self) -> Figures {
        let mut rows: Vec<(&'static str, String)> = self.first.iter().flat_map(|r| r.figures().rows().to_vec()).collect();
        rows.push(("amount", self.amount.as_ref().map_or_else(|| "?".to_string(), U256::to_dec)));
        Figures::of(rows)
    }
}

pub fn pay(claim: u64) -> Act {
    Act::RespondPay { claim, sig: Vec::new() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dispute {
    Locks { lock: Option<Lock>, until: u64 },
    Ends { rung: u64, executes: Option<U256> },
}

pub fn ends_at_once(l: &Live) -> bool {
    l.status.no_judge
}

fn dispute(d: &Deal, l: &Live, c: &Claim, me: Party, window: u64) -> Dispute {
    mark(CLAIMS);
    if ends_at_once(l) {
        let rung = ladder::default_rung(l, c.ctype, c.rung).unwrap_or(0);
        return Dispute::Ends { rung, executes: ladder::executed(d, l, c, rung) };
    }
    let lock = ladder::lock(d, l, me.number(), &c.demand);
    Dispute::Locks { lock, until: l.now.timestamp.saturating_add(window) }
}

pub fn contested(d: &Deal, l: &Live, c: &Claim, me: Party) -> Dispute {
    dispute(d, l, c, me, d.offer().follow_up_window)
}

pub fn followed(d: &Deal, l: &Live, c: &Claim, me: Party) -> Dispute {
    dispute(d, l, c, me, d.quote.ruling_window)
}

impl Dispute {
    pub fn figures(&self) -> Figures {
        let of = |x: Option<&U256>| x.map_or_else(|| "?".to_string(), U256::to_dec);
        Figures::of(match self {
            Dispute::Locks { lock, .. } => vec![("lock", of(lock.as_ref().map(|k| &k.fee))), ("fromFund", of(lock.as_ref().map(|k| &k.from_fund)))],
            Dispute::Ends { rung, executes } => vec![("default", rung.to_string()), ("executes", of(executes.as_ref()))],
        })
    }
}

pub fn contest(claim: u64) -> Act {
    Act::Contest { claim, sig: Vec::new() }
}

pub fn follow(claim: u64) -> Act {
    Act::FollowUp { claim, sig: Vec::new() }
}
