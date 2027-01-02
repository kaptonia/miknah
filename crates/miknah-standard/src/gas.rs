use miknah_literals::constants::TX_GAS_MAX;

use crate::chain::Live;
use crate::gate::{Act, Name};
use crate::state::{claimant, draw_lapsed, seat_due, Due};
use crate::order::Deal;

const BASE: u64 = 1_757_000;
const PER_TYPE: u64 = 39_000;
const PER_RUNG: u64 = 74_100;
const PER_MEMBER: u64 = 7_800;
const PER_PAIR: u64 = 111;

pub fn activation(types: u64, rungs: u64, members: u64) -> u64 {
    let square = members.saturating_mul(members);
    [BASE, PER_TYPE.saturating_mul(types), PER_RUNG.saturating_mul(rungs), PER_MEMBER.saturating_mul(members), PER_PAIR.saturating_mul(square)].iter().fold(0, |s: u64, x| s.saturating_add(*x))
}

pub fn fits(types: u64, rungs: u64, members: u64) -> bool {
    activation(types, rungs, members) <= TX_GAS_MAX
}

pub fn activation_of(d: &Deal, members: usize) -> u64 {
    let claims = &d.offer().claim_types;
    activation(claims.len() as u64, claims.iter().map(|c| c.ladder.len() as u64).sum(), members as u64)
}

pub const fn usual(act: Name) -> u64 {
    match act {
        Name::Pay | Name::Credit | Name::Contest | Name::FollowUp => 450_000,
        Name::RespondPay => 600_000,
        _ => 900_000,
    }
}

fn voids(d: &Deal, l: &Live) -> bool {
    let bare = crate::order::is_zero(&l.panel.router);
    l.status.phase == 1 && (!d.by_guild() || l.status.seats >= 3 || bare && l.status.seats >= l.panel.size)
}

pub fn pushes(d: &Deal, act: &Act, l: Option<&Live>, from: &str) -> u64 {
    let Some(l) = l else { return 0 };
    let no_judge = u64::from(l.status.no_judge && l.status.phase == 2);
    match act {
        Act::Consent { .. } | Act::AcceptFunding { .. } | Act::Deploy | Act::Init(_) | Act::Commit { .. } => 0,
        Act::Redraw { .. } => if l.status.phase == 1 { 2 } else { 0 },
        Act::ClaimOnce { .. } => 1,
        Act::Pay { .. } | Act::Credit { .. } | Act::RespondPay { .. } | Act::Settle { .. } | Act::AdvanceClaim { .. } => 1 + no_judge,
        Act::Register { .. } => 3 + no_judge,
        Act::FileClaim { .. } | Act::Terminate { .. } => no_judge,
        Act::Contest { .. } | Act::FollowUp { .. } => 2 * no_judge,
        Act::Release { .. } => {
            let side = u64::from(!from.eq_ignore_ascii_case(&l.serving));
            3 + l.claims.iter().filter(|c| matches!(c.step, 1..=3) && claimant(l, c) == side).count() as u64 + no_judge
        }
        Act::Sweep { .. } => 2 + no_judge,
        Act::Advance { seat } => match seat_due(l, *seat) {
            Some(Due::Response(_) | Due::FollowUp(_)) => 1,
            Some(Due::Offer) if voids(d, l) => 2,
            Some(_) => 0,
            None => if draw_lapsed(l) { 2 } else { 0 },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ladder::tests::{claim, live};
    use crate::order::tests::{a, deal};

    #[test]
    fn the_formula_covers_every_estimate_of_the_grid_and_stands_within_a_tenth() {
        let grid = include_str!("../tests/vectors/activation.txt");
        let (mut least, mut most, mut over) = (f64::MAX, 0f64, 0);
        for line in grid.lines() {
            let v: Vec<Option<u64>> = line.split(' ').map(|x| x.parse().ok()).collect();
            let [Some(t), Some(r), Some(m), estimated] = v[..] else { panic!("{line}") };
            let said = activation(t, r, m);
            match estimated {
                Some(e) => {
                    let ratio = said as f64 / e as f64;
                    (least, most) = (least.min(ratio), most.max(ratio));
                    assert_eq!(fits(t, r, m), e <= TX_GAS_MAX, "{line}: victim: one who signs an offer no block takes, or is refused one that fits");
                }
                None => assert!(!fits(t, r, m), "{line}"),
            }
            over += u32::from(!fits(t, r, m));
        }
        assert_eq!(grid.lines().count(), 112);
        assert!(least >= 1.0 && most <= 1.1, "{least} {most}");
        assert_eq!(over, 30);
        assert_eq!(activation_of(&deal(|_| {}), 5), activation(2, 5, 5));
    }

    #[test]
    fn room_is_left_for_each_push_the_call_makes() {
        let d = deal(|_| {});
        let mut l = live(&d, 11_000);
        let n = |act: &Act, l: &Live| pushes(&d, act, Some(l), &a(1));
        let release = Act::Release { serving: vec![], paying: vec![] };
        assert_eq!([n(&Act::Pay { period: 0 }, &l), n(&Act::Contest { claim: 0, sig: vec![] }, &l), n(&release, &l), n(&Act::Terminate { by: miknah_terms::derive::Party::Serving, sig: vec![] }, &l)], [1, 0, 3, 0]);
        l.claims = vec![claim(0, 1, 1, 5), claim(0, 1, 4, 5), claim(1, 1, 1, 5)];
        assert_eq!(n(&release, &l), 4, "a claim of the sender's own ends in the same call");
        l.status.no_judge = true;
        assert_eq!([n(&Act::Pay { period: 0 }, &l), n(&Act::Contest { claim: 0, sig: vec![] }, &l), n(&Act::ClaimOnce { index: 0 }, &l), n(&Act::Sweep { who: a(1), token: a(9) }, &l)], [2, 2, 1, 3]);
        assert_eq!(pushes(&d, &Act::Deploy, None, &a(1)), 0);
    }
}
