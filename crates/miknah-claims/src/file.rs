use miknah_standard::chain::Live;
use miknah_standard::gate::{Act, Filing};
use miknah_standard::ladder;
use miknah_standard::order::Deal;
use miknah_standard::state;
use miknah_term::seen::Figures;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, CLAIMS};
use crate::{told, Told};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub ctype: u64,
    pub rung: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub pick: Pick,
    pub demand: Option<U256>,
    pub fee: Option<U256>,
    pub bearer: u64,
    pub default: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub rows: Vec<Row>,
    pub held: U256,
    pub last: u64,
    pub stops: u64,
    pub ends_term: bool,
}

pub fn demand(d: &Deal, l: &Live, p: Pick) -> Option<U256> {
    ladder::demand(d, l, p.ctype, p.rung)
}

pub fn plan(d: &Deal, l: &Live, me: Party, picks: &[Pick]) -> Plan {
    mark(CLAIMS);
    let after = ladder::landing(d, l, true).live;
    let row = |p: &Pick| {
        let demand = demand(d, l, *p);
        let bearer = usize::try_from(p.ctype).ok().and_then(|t| l.types.get(t)).and_then(|t| t.ladder.get(usize::try_from(p.rung).ok()?)).map_or(0, |g| g.fee_bearer);
        Row { pick: *p, demand, fee: demand.and_then(|x| ladder::lock(d, l, me.number(), &x)).map(|k| k.fee), bearer, default: ladder::default_rung(l, p.ctype, p.rung).unwrap_or(0) }
    };
    let held = if me == Party::Serving { l.escrow.deposit } else { l.escrow.bond };
    Plan { rows: picks.iter().map(row).collect(), held, last: after.status.last_period, stops: after.status.t_stop, ends_term: !l.stopped() }
}

impl Plan {
    pub fn total(&self) -> U256 {
        self.rows.iter().filter_map(|r| r.demand).fold(U256::ZERO, |a, b| ladder::plus(&a, &b))
    }

    pub fn over(&self) -> bool {
        self.total().cmp_u(&self.held) == core::cmp::Ordering::Greater
    }

    pub fn figures(&self, lost: &[u64]) -> Figures {
        let of = |x: &Option<U256>| x.as_ref().map_or_else(|| "?".to_string(), U256::to_dec);
        let mut rows: Vec<(&'static str, String)> = self.rows.iter().flat_map(|r| [("type", r.pick.ctype.to_string()), ("rung", r.pick.rung.to_string()), ("demand", of(&r.demand)), ("fee", of(&r.fee))]).collect();
        rows.extend([("last", self.last.to_string()), ("lost", lost.iter().map(u64::to_string).collect::<Vec<_>>().join(","))]);
        Figures::of(rows)
    }
}

pub fn may(l: &Live, me: Party, ctype: usize) -> bool {
    l.status.phase == 2 && l.types.get(ctype).is_some_and(|t| state::may_file_type(l, me, t))
}

pub fn may_any(l: &Live, me: Party) -> bool {
    (0..l.types.len()).any(|i| may(l, me, i))
}

pub fn may_for_unpaid(l: &Live, me: Party) -> bool {
    (0..l.types.len()).any(|i| may(l, me, i) && l.types[i].ladder.iter().any(|g| g.unpaid_bps != 0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeAt {
    Filed,
    Passed,
    Open,
    Others,
}

pub fn type_at(l: &Live, me: Party, ctype: usize) -> Option<TypeAt> {
    let t = l.types.get(ctype)?;
    Some(match () {
        _ if t.filed => TypeAt::Filed,
        _ if l.stopped() && l.now.timestamp > state::filing_ends(l, t) => TypeAt::Passed,
        _ if t.claimant == me.number() => TypeAt::Open,
        _ => TypeAt::Others,
    })
}

pub fn pays_first(d: &Deal, l: &Live, me: Party, picks: &[Pick]) -> Option<u64> {
    if me != Party::Paying {
        return None;
    }
    let open = |p: &&Pick| usize::try_from(p.ctype).is_ok_and(|t| may(l, me, t));
    picks.iter().filter(open).find_map(|p| ladder::prepaid_waits(d, l, p.ctype, p.rung))
}

pub fn first(d: &Deal, l: &Live, me: Party, picks: &[Pick]) -> Result<(), Told> {
    match pays_first(d, l, me, picks) {
        Some(n) => Err(Told { index: Some(n), ..told("E_PAY_EARLIER_DUE", format!("请先付第 {} 期;未付的期没有预付可退,这类索赔只能起诉一次", n + 1)) }),
        None => Ok(()),
    }
}

pub fn file(picks: &[Pick]) -> Act {
    let one = |p: &Pick| Filing { claim_type: p.ctype, rung: p.rung, sig: Vec::new() };
    let most = picks.len();
    Act::FileClaim { filings: picks.iter().take(most).map(one).collect() }
}
