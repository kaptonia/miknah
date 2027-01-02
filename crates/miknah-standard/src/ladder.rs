use core::cmp::Ordering::{Greater, Less};

use miknah_terms::doc::Rung;
use miknah_terms::fee::litigation;
use miknah_terms::u256::U256;

use crate::chain::{Claim, Live, Own};
use crate::order::Deal;

pub fn plus(a: &U256, b: &U256) -> U256 {
    let (s, past) = a.overflowing_add(b);
    if past { U256::MAX } else { s }
}

pub fn times(a: &U256, b: &U256) -> U256 {
    a.mul_wide(b).narrow().unwrap_or(U256::MAX)
}

pub fn less(a: &U256, b: &U256) -> U256 {
    let (d, below) = a.overflowing_sub(b);
    if below { U256::ZERO } else { d }
}

pub fn least(a: U256, b: U256) -> U256 {
    if a.cmp_u(&b) == Greater { b } else { a }
}

pub fn bps(x: &U256, bps: u64) -> U256 {
    x.mul_div_small(bps, 10000).unwrap_or(U256::MAX)
}

fn wide(n: u128) -> U256 {
    U256([n as u64, (n >> 64) as u64, 0, 0])
}

fn period_start(t0: u64, period: u64, n: u128) -> u128 {
    u128::from(t0) + n * u128::from(period)
}

pub fn starts(d: &Deal, l: &Live, n: u64) -> u128 {
    period_start(l.status.t0, d.offer().period, u128::from(n))
}

pub fn period_at(d: &Deal, l: &Live, t: u64) -> u64 {
    t.saturating_sub(l.status.t0) / d.offer().period.max(1)
}

pub fn due_at(d: &Deal, l: &Live, n: u64) -> u128 {
    let o = d.offer();
    period_start(l.status.t0, o.period, if o.in_advance { u128::from(n) } else { u128::from(n) + 1 }) + u128::from(o.due_offset)
}

pub fn past_due(d: &Deal, l: &Live, n: u64) -> bool {
    due_at(d, l, n) < u128::from(l.now.timestamp)
}

fn base_from(l: &Live, n: u64) -> usize {
    l.items.steps.iter().rposition(|s| s.from <= n).unwrap_or(0)
}

fn units_through(d: &Deal, l: &Live, o: &Own, n: u64) -> u128 {
    let end = period_start(l.status.t0, d.offer().period, u128::from(n) + 1);
    let (start, each) = (u128::from(o.start), u128::from(o.period.max(1)));
    if d.offer().in_advance {
        return if end <= start { 0 } else { (end - 1 - start) / each + 1 };
    }
    if end < start { 0 } else { (end - start) / each }
}

pub fn dues_of(d: &Deal, l: &Live, a: u64, b: u64) -> U256 {
    let mut sum = U256::ZERO;
    if b < a || l.items.steps.is_empty() {
        return sum;
    }
    let mut n = a;
    for i in base_from(l, a)..l.items.steps.len() {
        let until = l.items.steps.get(i + 1).map_or(b, |next| b.min(next.from.saturating_sub(1)));
        sum = plus(&sum, &times(&l.items.steps[i].dues, &wide(u128::from(until) - u128::from(n) + 1)));
        if until >= b {
            break;
        }
        n = until + 1;
    }
    for o in &l.items.own {
        let before = if a == 0 { 0 } else { units_through(d, l, o, a - 1) };
        sum = plus(&sum, &times(&o.amount, &wide(units_through(d, l, o, b) - before)));
    }
    sum
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Units {
    pub item: usize,
    pub count: u64,
    pub amount: U256,
}

pub fn base_of(l: &Live, n: u64) -> U256 {
    l.items.steps.get(base_from(l, n)).map_or(U256::ZERO, |s| s.dues)
}

pub fn own_in(d: &Deal, l: &Live, n: u64) -> Vec<Units> {
    let falls = |o: &Own| units_through(d, l, o, n) - if n == 0 { 0 } else { units_through(d, l, o, n - 1) };
    let row = |(item, o): (usize, &Own)| Some((item, falls(o), o)).filter(|(_, c, _)| *c > 0).map(|(item, c, o)| Units { item, count: u64::try_from(c).unwrap_or(u64::MAX), amount: times(&o.amount, &wide(c)) });
    l.items.own.iter().enumerate().filter_map(row).collect()
}

fn unsettled(d: &Deal, l: &Live) -> U256 {
    if l.status.settled > l.status.last_period { U256::ZERO } else { dues_of(d, l, l.status.settled, l.status.last_period) }
}

pub fn unpaid(d: &Deal, l: &Live) -> Option<(u64, U256)> {
    let s = &l.status;
    (s.last_set && s.settled <= s.last_period).then(|| (s.last_period - s.settled + 1, unsettled(d, l)))
}

pub fn paid_up(d: &Deal, l: &Live) -> Live {
    let mut live = landing(d, l, false).live;
    let through = live.status.last_period + 1;
    live.status.settled = live.status.settled.max(through);
    live.status.paid_through = live.status.paid_through.max(through);
    live
}

pub fn prepaid_waits(d: &Deal, l: &Live, ctype: u64, rung: u64) -> Option<u64> {
    let live = landing(d, l, true).live;
    let (claimant, g) = rung_of(&live, ctype, rung)?;
    if claimant != 1 || g.prepaid_bps == 0 || live.status.settled > live.status.last_period {
        return None;
    }
    (prepaid(d, &live).is_zero() && !prepaid(d, &paid_up(d, &live)).is_zero()).then_some(live.status.settled)
}

fn prepaid_done(l: &Live) -> bool {
    l.claims.iter().filter(|c| c.step == 4).any(|c| {
        let ladder = usize::try_from(c.ctype).ok().and_then(|t| l.types.get(t)).map(|t| t.ladder.as_slice()).unwrap_or(&[]);
        [c.rung, c.ruled_rung].iter().any(|r| usize::try_from(*r).ok().and_then(|r| ladder.get(r)).is_some_and(|r| r.prepaid_bps != 0))
    })
}

fn prepaid(d: &Deal, l: &Live) -> U256 {
    let s = &l.status;
    let runs_out = starts(d, l, s.last_period) + u128::from(d.offer().period);
    if !d.offer().in_advance || prepaid_done(l) || s.paid_through <= s.last_period || u128::from(s.t_stop) >= runs_out.min(u128::from(u64::MAX)) {
        return U256::ZERO;
    }
    dues_of(d, l, s.last_period, s.last_period)
}

fn rung_of(l: &Live, ctype: u64, rung: u64) -> Option<(u64, &Rung)> {
    let t = l.types.get(usize::try_from(ctype).ok()?)?;
    Some((t.claimant, t.ladder.get(usize::try_from(rung).ok()?)?))
}

fn rung_amount(d: &Deal, l: &Live, claimant: u64, g: &Rung) -> U256 {
    let counted = &l.head.counted;
    let respondents = if claimant == 0 { &l.escrow.deposit_target } else { &l.escrow.bond_target };
    [
        bps(&unsettled(d, l), g.unpaid_bps),
        bps(&times(counted, &U256::from_u64(l.head.notice)), g.notice_bps),
        times(counted, &U256::from_u64(g.periods)),
        bps(respondents, g.escrow_bps),
        bps(&prepaid(d, l), g.prepaid_bps),
        g.fixed,
    ]
    .iter()
    .fold(U256::ZERO, |sum, x| plus(&sum, x))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Overdue {
    pub from: u64,
    pub through: u64,
    pub amount: U256,
}

fn overdue(d: &Deal, l: &Live) -> Option<Overdue> {
    let s = &l.status;
    if !s.no_judge || s.phase != 2 || s.settled > s.last_period || !past_due(d, l, s.settled) {
        return None;
    }
    let (mut through, mut hi) = (s.settled, s.last_period);
    while through < hi {
        let mid = through + (hi - through).div_ceil(2);
        if past_due(d, l, mid) {
            through = mid;
        } else {
            hi = mid - 1;
        }
    }
    Some(Overdue { from: s.settled, through, amount: least(dues_of(d, l, s.settled, through), l.escrow.deposit) })
}

pub struct Landing {
    pub live: Live,
    pub overdue: Option<Overdue>,
}

pub fn landing(d: &Deal, l: &Live, stops: bool) -> Landing {
    let mut live = l.clone();
    let paid = overdue(d, l);
    if let Some(o) = &paid {
        if dues_of(d, l, o.from, o.through).cmp_u(&l.escrow.deposit) != Greater {
            live.status.paid_through = o.through + 1;
        }
        live.status.settled = o.through + 1;
        live.escrow.deposit = less(&live.escrow.deposit, &o.amount);
    }
    if stops && !live.stopped() {
        live.status.last_set = true;
        live.status.last_period = period_at(d, &live, live.now.timestamp);
        live.status.t_stop = live.now.timestamp;
    }
    Landing { live, overdue: paid }
}

fn on_landing(d: &Deal, l: &Live, stops: bool, ctype: u64, rung: u64) -> Option<(Live, u64, U256)> {
    let live = landing(d, l, stops).live;
    let (claimant, amount) = rung_of(&live, ctype, rung).map(|(c, g)| (c, rung_amount(d, &live, c, g)))?;
    Some((live, claimant, amount))
}

pub fn demand(d: &Deal, l: &Live, ctype: u64, rung: u64) -> Option<U256> {
    on_landing(d, l, true, ctype, rung).map(|(_, _, a)| a)
}

pub fn pay_now(d: &Deal, l: &Live, c: &Claim) -> Option<U256> {
    on_landing(d, l, false, c.ctype, c.rung).map(|(_, _, a)| least(a, c.demand))
}

pub fn executed(d: &Deal, l: &Live, c: &Claim, rung: u64) -> Option<U256> {
    let (live, claimant, amount) = on_landing(d, l, false, c.ctype, rung)?;
    Some(bounded(&live, claimant, least(amount, c.demand)))
}

pub fn settled_at(d: &Deal, l: &Live, c: &Claim, amount: &U256) -> Option<U256> {
    let most = executed(d, l, c, c.rung)?;
    Some(least(*amount, most))
}

fn bounded(l: &Live, claimant: u64, amount: U256) -> U256 {
    least(amount, if claimant == 0 { l.escrow.deposit } else { l.escrow.bond })
}

pub fn default_rung(l: &Live, ctype: u64, rung: u64) -> Option<u64> {
    l.types.get(usize::try_from(ctype).ok()?).map(|t| t.no_judge_rung.min(rung))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lock {
    pub fee: U256,
    pub from_row: U256,
    pub from_fund: U256,
}

pub fn lock(d: &Deal, l: &Live, side: u64, priced_on: &U256) -> Option<Lock> {
    let fee = litigation(&d.settled_quote()?, priced_on);
    let row = if side == 0 { l.escrow.row_serving } else { l.escrow.row_paying };
    let short = row.cmp_u(&fee) == Less;
    Some(Lock { fee, from_row: if short { row } else { fee }, from_fund: less(&fee, &row) })
}

pub fn held_of(d: &Deal, l: &Live, me: u64) -> U256 {
    if !matches!(l.status.phase, 1 | 2) {
        return U256::ZERO;
    }
    let e = &l.escrow;
    let own = d.offer().serving_row_by == 1;
    let locked = l.claims.iter().map(|c| if crate::state::claimant(l, c) == me { c.lf_claimant } else { c.lf_respondent });
    let paying = [e.deposit, e.reserve, e.row_paying, e.standby_held, e.once_held, if own { U256::ZERO } else { e.row_serving }];
    let serving = [e.bond, if own { e.row_serving } else { U256::ZERO }];
    let mine: &[U256] = if me == 1 { &paying } else { &serving };
    mine.iter().copied().chain(locked).fold(U256::ZERO, |x, y| plus(&x, &y))
}

pub fn respond_reserve(d: &Deal, l: &Live, me: u64) -> U256 {
    if !matches!(l.status.phase, 1 | 2) {
        return U256::ZERO;
    }
    let past = |t: &crate::chain::Type| l.stopped() && l.now.timestamp > crate::state::filing_ends(l, t);
    let dearest = |i: usize, rungs: usize| (1..rungs).filter_map(|r| lock(d, l, me, &demand(d, l, i as u64, r as u64)?)).map(|k| k.fee).max_by(U256::cmp_u).unwrap_or(U256::ZERO);
    let fees = l.types.iter().enumerate().filter(|(_, t)| t.claimant != me && !t.filed && !past(t)).fold(U256::ZERO, |sum, (i, t)| plus(&sum, &dearest(i, t.ladder.len())));
    less(&fees, if me == 0 { &l.escrow.row_serving } else { &l.escrow.row_paying })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Returned {
    pub paying_fund: U256,
    pub serving_fund: U256,
    pub serving_payout: U256,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owed {
    pub paying_fund: U256,
    pub serving_fund: U256,
    pub serving_payout: U256,
}

pub const NOTHING_OWED: Owed = Owed { paying_fund: U256::ZERO, serving_fund: U256::ZERO, serving_payout: U256::ZERO };

pub fn returned(d: &Deal, l: &Live, owed: &Owed) -> Returned {
    let Landing { live: mut after, overdue } = landing(d, l, false);
    let judge_took = take_standby(d, &mut after);
    for i in 0..after.claims.len() {
        abandon(d, &mut after, i);
    }
    let e = &after.escrow;
    let (serving, own_first) = (e.row_serving, d.offer().serving_row_by == 1);
    let own = if own_first { serving } else { less(&serving, &e.lf) };
    let back = [e.deposit, e.reserve, e.row_paying, if judge_took { U256::ZERO } else { l.escrow.standby_held }, owed.paying_fund];
    Returned {
        paying_fund: back.iter().fold(U256::ZERO, |sum, x| plus(&sum, x)),
        serving_fund: plus(&plus(&e.bond, &own), &owed.serving_fund),
        serving_payout: plus(&plus(&less(&serving, &own), &owed.serving_payout), &overdue.map_or(U256::ZERO, |o| o.amount)),
    }
}

fn take_standby(d: &Deal, l: &mut Live) -> bool {
    let run_out = u128::from(l.now.timestamp) >= starts(d, l, l.status.held_period) + u128::from(d.offer().period);
    l.escrow.standby_held = U256::ZERO;
    (run_out || l.stopped()) && l.judge_stands()
}

fn abandon(d: &Deal, l: &mut Live, i: usize) {
    let c = l.claims[i].clone();
    if c.step == 4 {
        return;
    }
    let claimant = crate::state::claimant(l, &c);
    let unpaid = rung_of(l, c.ctype, c.rung).is_some_and(|(_, g)| g.unpaid_bps != 0);
    if c.seat != 0 && unpaid {
        let fee = least(bps(&unsettled(d, l), d.quote.premium_bps), l.escrow.reserve);
        l.escrow.reserve = less(&l.escrow.reserve, &fee);
    }
    let e = &mut l.escrow;
    let (of_claimant, of_respondent) = if claimant == 0 { (&mut e.row_serving, &mut e.row_paying) } else { (&mut e.row_paying, &mut e.row_serving) };
    *of_claimant = plus(of_claimant, &c.lf_claimant);
    *of_respondent = plus(of_respondent, &c.lf_respondent);
    if unpaid {
        l.status.settled = l.status.settled.max(l.status.last_period + 1);
    }
    l.claims[i].step = 4;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ending {
    pub outcome: u64,
    pub rung: u64,
    pub executed: Option<U256>,
}

pub fn ending(d: &Deal, l: &Live, c: &Claim) -> Option<Ending> {
    if c.step == 1 && l.now.timestamp > c.respond_by {
        return Some(Ending { outcome: 2, rung: c.rung, executed: executed(d, l, c, c.rung) });
    }
    if c.step == 2 && l.now.timestamp > c.follow_by {
        return Some(Ending { outcome: 5, rung: 0, executed: Some(U256::ZERO) });
    }
    let rung = default_rung(l, c.ctype, c.rung).filter(|_| l.status.no_judge && matches!(c.step, 2 | 3))?;
    Some(Ending { outcome: 6, rung, executed: executed(d, l, c, rung) })
}

pub fn standby(d: &Deal, l: &Live, dues: &U256) -> U256 {
    if l.judge_stands() { bps(dues, d.quote.premium_bps) } else { U256::ZERO }
}

pub fn mul_div_up(x: &U256, num: &U256, den: &U256) -> Option<U256> {
    if den.is_zero() {
        return None;
    }
    let product = x.mul_wide(num).0;
    let (mut q, mut rem) = (U256::ZERO, U256::ZERO);
    for i in (0..512).rev() {
        let bit = product[i / 64] >> (i % 64) & 1;
        let top = rem.bit(255);
        rem = rem.overflowing_add(&rem).0.overflowing_add(&U256::from_u64(bit)).0;
        let takes = top || rem.cmp_u(den) != Less;
        if takes {
            rem = rem.overflowing_sub(den).0;
        }
        if q.bit(255) {
            return None;
        }
        q = q.overflowing_add(&q).0.overflowing_add(&U256::from_u64(u64::from(takes))).0;
    }
    if rem.is_zero() {
        return Some(q);
    }
    let (up, past) = q.overflowing_add(&U256::ONE);
    (!past).then_some(up)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::chain::{Escrow, Head, Items, Panel, Seat, Status, Step, Type};
    use crate::order::tests::{a, deal};
    use miknah_chain::view::{Agreement, Now};

    pub(crate) fn n(x: u64) -> U256 {
        U256::from_u64(x)
    }

    pub(crate) fn live(d: &Deal, now: u64) -> Live {
        let o = d.offer();
        Live {
            now: Now { block: 1000, timestamp: now },
            agreement: Agreement::Agreed,
            status: Status {
                phase: 2,
                terminal: 0,
                no_judge: false,
                t0: 10_000,
                last_set: false,
                last_period: 0,
                t_stop: 0,
                settled: 0,
                open_claims: 0,
                standing: 1,
                seats: 1,
                claims: 0,
                pending_draw: false,
                draw_block: 0,
                draw_deadline: 0,
                paid_through: 0,
                held_period: 0,
            },
            escrow: Escrow {
                deposit: n(280),
                reserve: n(3),
                bond: n(60),
                row_paying: n(28),
                row_serving: n(28),
                lf: n(28),
                deposit_target: n(280),
                bond_target: n(60),
                locked: U256::ZERO,
                once_held: U256::ZERO,
                standby_held: U256::ZERO,
                unpaid: U256::ZERO,
            },
            head: Head { hash: o.terms_hash, seq: 0, dues: o.fee, counted: o.fee, notice: o.notice },
            items: Items { own: vec![], steps: vec![Step { from: 0, dues: o.fee }], once: vec![] },
            types: o
                .claim_types
                .iter()
                .map(|c| Type { claimant: c.claimant, claim_window: c.claim_window, no_judge_rung: c.no_judge_rung, filed: false, class_hash: [0; 32], ladder: c.ladder.clone() })
                .collect(),
            claims: vec![],
            seats: vec![Seat { judge: a(3), terms_hash: [0; 32], window_start: 0, window_end: 0, accepted: 10_000, state: 0, amount: n(340), standby_credited: U256::ZERO, ruling_credited: U256::ZERO, parties: vec![] }],
            panel: Panel { root: a(0), index: 0, hash: [0; 32], size: 0, router: a(0) },
            paid_out: [U256::ZERO; 3],
            serving: a(1),
            paying: a(2),
            balance: n(399),
        }
    }

    pub(crate) fn claim(ctype: u64, rung: u64, step: u64, demand: u64) -> Claim {
        Claim {
            ctype,
            rung,
            step,
            outcome: 0,
            ruled_rung: 0,
            seat: 2,
            respond_by: 20_000,
            follow_by: 30_000,
            demand: n(demand),
            lf_respondent: U256::ZERO,
            lf_claimant: U256::ZERO,
            executed: U256::ZERO,
            standby: U256::ZERO,
            ruling: U256::ZERO,
        }
    }

    #[test]
    fn dues_follow_the_steps_and_the_units_of_items_on_a_period_of_their_own() {
        let d = deal(|_| {});
        let mut l = live(&d, 13_500);
        l.items.steps.push(Step { from: 2, dues: n(130) });
        l.items.own.push(Own { amount: n(7), period: 400, start: 12_000 });
        assert_eq!([(0, 1), (1, 2), (2, 2), (2, 4), (3, 2)].map(|(a, b)| dues_of(&d, &l, a, b)), [n(200), n(230 + 14), n(130 + 14), n(390 + 7 * 7), n(0)]);
        let ahead = deal(|o| o.in_advance = true);
        assert_eq!([dues_of(&ahead, &l, 1, 1), dues_of(&ahead, &l, 2, 2)], [n(100), n(130 + 21)], "in advance a unit falls due at the start of its own period");
        assert_eq!((due_at(&d, &l, 0), due_at(&ahead, &l, 0)), (11_050, 10_050));
    }

    #[test]
    fn the_three_figures_are_told_apart() {
        let d = deal(|_| {});
        let mut l = live(&d, 12_500);
        assert_eq!(demand(&d, &l, 0, 2), Some(n(3 * 100 + 100 + 7)), "the term stops in the period running, and the demand has no bound");
        l.status = Status { last_set: true, last_period: 2, t_stop: 12_500, claims: 1, open_claims: 1, ..l.status };
        let c = claim(0, 2, 1, 407);
        l.claims.push(c.clone());
        assert_eq!((pay_now(&d, &l, &c), executed(&d, &l, &c, 2), executed(&d, &l, &c, 1)), (Some(n(407)), Some(n(280)), Some(n(280))), "victim: one who waits for the demand when only the deposit can be taken");
        l.status.settled = 2;
        assert_eq!((pay_now(&d, &l, &c), executed(&d, &l, &c, 1)), (Some(n(207)), Some(n(100))), "what was paid since is not paid again");
        assert_eq!([999, 150].map(|x| settled_at(&d, &l, &c, &n(x))), [Some(n(207)), Some(n(150))], "victim: one told a settlement brings the month that was paid since");
        assert_eq!(demand(&d, &l, 9, 1), None);
        let lf = lock(&d, &l, 1, &c.demand).unwrap();
        assert_eq!((lf.fee, lf.from_row, lf.from_fund), (n(40), n(28), n(12)), "a fee priced on the demand passes the row it is held in");
    }

    #[test]
    fn with_no_judge_the_overdue_periods_are_paid_out_of_the_deposit_first() {
        let d = deal(|_| {});
        let mut l = live(&d, 13_060);
        l.status = Status { no_judge: true, last_set: true, last_period: 4, t_stop: 12_000, standing: 0, ..l.status };
        let after = landing(&d, &l, false);
        assert_eq!(after.overdue, Some(Overdue { from: 0, through: 2, amount: n(280) }));
        assert_eq!((after.live.status.settled, after.live.escrow.deposit, after.live.status.paid_through), (3, U256::ZERO, 0), "marked settled though the deposit fell short");
        l.now.timestamp = 12_060;
        let after = landing(&d, &l, false);
        assert_eq!((after.live.status.settled, after.live.escrow.deposit, after.live.status.paid_through), (2, n(80), 2));
        let c = claim(0, 1, 2, 500);
        assert_eq!(executed(&d, &l, &c, 1), Some(n(80)), "victim: one shown the deposit as it was before the call paid the overdue periods from it");
        l.now.timestamp = 11_050;
        assert_eq!(landing(&d, &l, false).overdue, None, "the last second of a due period is not past it");
    }

    #[test]
    fn a_prepaid_last_period_is_counted_once() {
        let d = deal(|o| {
            o.in_advance = true;
            o.claim_types[1].ladder[1].prepaid_bps = 5000;
        });
        let mut l = live(&d, 12_400);
        l.status = Status { settled: 3, paid_through: 3, ..l.status };
        assert_eq!(demand(&d, &l, 1, 1), Some(n(50 + 100 + 30 + 3)));
        l.claims.push(Claim { step: 4, ruled_rung: 1, ..claim(1, 1, 4, 0) });
        assert_eq!(demand(&d, &l, 1, 1), Some(n(133)), "a rung that carried it has ended once");
        l.claims.clear();
        l.status.paid_through = 2;
        assert_eq!(demand(&d, &l, 1, 1), Some(n(133)), "settled by a claim is not paid ahead");
    }

    #[test]
    fn a_month_paid_ahead_is_claimed_back_only_after_it_was_paid() {
        let d = deal(|o| {
            o.in_advance = true;
            o.claim_types[1].ladder[1].prepaid_bps = 5000;
        });
        let mut l = live(&d, 12_400);
        l.status = Status { settled: 1, paid_through: 1, ..l.status };
        assert_eq!((prepaid_waits(&d, &l, 1, 1), prepaid_waits(&d, &l, 0, 1), prepaid_waits(&d, &l, 1, 0)), (Some(1), None, None), "victim: one whose only claim for the month ahead brings nothing because he had not paid it");
        l.status = Status { settled: 3, paid_through: 3, ..l.status };
        assert_eq!(prepaid_waits(&d, &l, 1, 1), None);
        l.claims.push(Claim { step: 4, ruled_rung: 1, ..claim(1, 1, 4, 0) });
        l.status = Status { settled: 1, paid_through: 1, ..l.status };
        assert_eq!(prepaid_waits(&d, &l, 1, 1), None, "it was carried once already; paying first would change nothing");
        let arrears = deal(|o| o.claim_types[1].ladder[1].prepaid_bps = 5000);
        assert_eq!(prepaid_waits(&arrears, &live(&arrears, 12_400), 1, 1), None);
        l.claims.clear();
        l.status = Status { last_set: true, last_period: 2, t_stop: 12_400, ..l.status };
        assert_eq!(unpaid(&d, &l), Some((2, n(200))));
        assert_eq!(unpaid(&d, &paid_up(&d, &l)), None);
    }

    #[test]
    fn what_answering_every_claim_would_take_is_told_beyond_the_row_already_held() {
        let d = deal(|_| {});
        let mut l = live(&d, 12_500);
        let dear = lock(&d, &l, 1, &demand(&d, &l, 0, 2).unwrap()).unwrap().fee;
        assert_eq!(respond_reserve(&d, &l, 1), less(&dear, &n(28)));
        assert!(!respond_reserve(&d, &l, 1).is_zero(), "victim: a payer whose vault holds nothing the day he is claimed against");
        l.escrow.row_paying = U256::ZERO;
        assert_eq!(respond_reserve(&d, &l, 1), dear);
        l.types[0].filed = true;
        assert_eq!(respond_reserve(&d, &l, 1), U256::ZERO);
        l.types[0].filed = false;
        l.status = Status { last_set: true, last_period: 2, t_stop: 12_000, ..l.status };
        l.now.timestamp = 12_300;
        assert!(!respond_reserve(&d, &l, 1).is_zero());
        l.now.timestamp = 12_301;
        assert_eq!(respond_reserve(&d, &l, 1), U256::ZERO, "past its window a type can no longer be filed");
    }

    #[test]
    fn a_price_is_carried_over_rounded_up_and_past_the_word_it_has_no_value() {
        assert_eq!(mul_div_up(&n(10), &n(1), &n(3)), Some(n(4)));
        assert_eq!(mul_div_up(&n(9), &n(1), &n(3)), Some(n(3)));
        assert_eq!(mul_div_up(&U256::MAX, &n(7), &n(7)), Some(U256::MAX));
        assert_eq!(mul_div_up(&U256::MAX, &n(8), &n(7)), None);
        assert_eq!(mul_div_up(&U256::MAX, &U256::MAX, &U256::MAX), Some(U256::MAX));
        assert_eq!(mul_div_up(&n(1), &n(1), &U256::MAX), Some(n(1)));
    }

    fn back(d: &Deal, l: &Live) -> [u64; 3] {
        let r = returned(d, l, &Owed { paying_fund: n(9), ..NOTHING_OWED });
        [r.paying_fund, r.serving_fund, r.serving_payout].map(|x| x.0[0])
    }

    #[test]
    fn what_a_release_returns_is_told_in_the_order_the_contract_takes_it() {
        let d = deal(|_| {});
        let premium = d.quote.premium_bps;
        assert!(premium > 0);
        let mut l = live(&d, 12_500);
        assert_eq!(back(&d, &l), [280 + 3 + 28 + 9, 60, 28]);
        l.status = Status { settled: 1, last_set: true, last_period: 2, t_stop: 12_500, held_period: 0, ..l.status };
        l.escrow.standby_held = n(1);
        assert_eq!(back(&d, &l)[0], 280 + 3 + 28 + 9, "the period has run out and the judge stood by: the fee is the judge's");
        l.claims = vec![Claim { lf_claimant: n(5), lf_respondent: n(6), ..claim(0, 1, 3, 200) }, claim(0, 2, 1, 300)];
        l.escrow.reserve = n(1_000);
        let fee = 200 * premium / 10_000;
        assert_eq!(back(&d, &l), [280 + 1_000 - fee + 28 + 6 + 9, 60 + 5, 28], "victim: one told he gets back the judge's fee on the months his open claim wrote off, or told it twice");
        l.claims.clear();
        l.status = Status { no_judge: true, standing: 0, last_period: 0, ..l.status };
        assert_eq!(back(&d, &l)[0], 280 + 1_000 + 28 + 1 + 9, "nobody stood by: the held fee goes back");
    }

    #[test]
    fn a_claims_own_window_decides_it_before_the_judge_who_is_gone_does() {
        let d = deal(|_| {});
        let mut l = live(&d, 30_001);
        l.status = Status { no_judge: true, standing: 0, last_set: true, last_period: 2, t_stop: 12_500, ..l.status };
        let of = |l: &Live, step: u64| ending(&d, l, &claim(0, 2, step, 407)).map(|e| (e.outcome, e.rung));
        assert_eq!((of(&l, 1), of(&l, 2)), (Some((2, 2)), Some((5, 0))), "victim: one told he will be paid on a claim he let lapse");
        assert_eq!(ending(&d, &l, &claim(0, 2, 2, 407)).and_then(|e| e.executed), Some(U256::ZERO));
        l.now.timestamp = 30_000;
        assert_eq!((of(&l, 2), of(&l, 3)), (Some((6, default_rung(&l, 0, 2).unwrap())), Some((6, default_rung(&l, 0, 2).unwrap()))));
        l.now.timestamp = 20_000;
        l.status.no_judge = false;
        assert_eq!([1, 2, 3, 4].map(|s| of(&l, s)), [None; 4]);
    }
}
