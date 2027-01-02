use miknah_standard::chain::Live;
use miknah_standard::gate::Act;
use miknah_standard::ladder::{self, Owed, Returned};
use miknah_standard::order::Deal;
use miknah_standard::{consent, named, state};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, ENDING};
use crate::seen::Figures;
use crate::Told;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notice {
    pub last: u64,
    pub stops: u64,
    pub periods: u64,
    pub returnable: u64,
}

impl Notice {
    pub fn figures(&self) -> Figures {
        Figures::of(vec![("last", self.last.to_string()), ("stops", self.stops.to_string()), ("returnable", self.returnable.to_string())])
    }
}

pub fn notice(d: &Deal, l: &Live) -> Notice {
    mark(ENDING);
    let (last, stops) = if l.status.last_set {
        (l.status.last_period, l.status.t_stop)
    } else {
        let waits = l.head.notice;
        let last = ladder::period_at(d, l, l.now.timestamp) + waits;
        (last, u64::try_from(ladder::starts(d, l, last + 1)).unwrap_or(u64::MAX))
    };
    Notice { last, stops, periods: l.head.notice, returnable: state::release_from(l, stops) }
}

pub fn terminate(by: Party) -> Act {
    Act::Terminate { by, sig: Vec::new() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Back {
    pub to: Returned,
}

impl Back {
    pub fn paying(&self) -> U256 {
        self.to.paying_fund
    }

    pub fn serving(&self) -> U256 {
        ladder::plus(&self.to.serving_fund, &self.to.serving_payout)
    }

    pub fn figures(&self, abandons: &[u64]) -> Figures {
        let t = &self.to;
        let closed = abandons.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        Figures::of(vec![("payingFund", t.paying_fund.to_dec()), ("servingFund", t.serving_fund.to_dec()), ("servingPayout", t.serving_payout.to_dec()), ("abandons", closed)])
    }
}

pub fn back(d: &Deal, l: &Live, owed: &Owed) -> Back {
    mark(ENDING);
    let to = ladder::returned(d, l, owed);
    Back { to }
}

pub fn abandoned(l: &Live, by: Party) -> Vec<u64> {
    let open = l.claims.iter().enumerate().filter(|(_, c)| matches!(c.step, 1..=3) && state::claimant(l, c) == by.number());
    open.map(|(i, _)| i as u64).collect()
}

pub fn due(l: &Live) -> bool {
    state::releasable(l)
}

pub fn may_offer(l: &Live, me: Party) -> Result<(), Told> {
    let other = if me == Party::Serving { Party::Paying } else { Party::Serving };
    match named::others_open(l, other.number()) {
        Some(t) => Err(crate::told(t.name, "本席有在审的索赔,这份放行要约对方发不出;请在索赔了结后再签")),
        None => Ok(()),
    }
}

pub fn release(serving: Vec<u8>, paying: Vec<u8>) -> Act {
    Act::Release { serving, paying }
}

pub fn addresses(d: &Deal, l: &Live, me: Party, keys: &[String]) -> Vec<String> {
    let mut all = keys.to_vec();
    all.extend([l.current(me).to_string(), consent::fund_now(d, l, me).to_string()]);
    if me == Party::Serving {
        all.push(consent::payout_now(d, l).to_string());
    }
    once_each(all)
}

pub fn once_each(all: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for a in all {
        let a = a.to_ascii_lowercase();
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

pub fn sweep(who: &str, token: &str) -> Act {
    Act::Sweep { who: who.to_string(), token: token.to_string() }
}
