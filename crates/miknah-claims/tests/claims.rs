#[path = "../../miknah-term/tests/common/mod.rs"]
mod common;

use common::{claim, deal, live, n};
use miknah_claims::answer::{self, Dispute};
use miknah_claims::file::{self, Pick, TypeAt};
use miknah_claims::settle;
use miknah_claims::tick::{self, By};
use miknah_claims::view;
use miknah_standard::chain::{Claim, Live, Status};
use miknah_standard::gate::{Act, Name};
use miknah_standard::ladder;
use miknah_standard::order::Deal;
use miknah_standard::state::{state, Who, Word};
use miknah_terms::derive::Party;

const UNPAID: Pick = Pick { ctype: 0, rung: 1 };
const EARLY: Pick = Pick { ctype: 1, rung: 1 };

fn sued(d: &Deal, now: u64, c: Claim) -> Live {
    let mut l = live(d, now);
    l.status = Status { last_set: true, last_period: 2, t_stop: 12_500, claims: 1, open_claims: 1, ..l.status };
    l.types[c.ctype as usize].filed = true;
    l.claims.push(c);
    l
}

#[test]
fn several_types_filed_at_once_are_told_with_their_sum_and_what_the_other_side_holds() {
    let d = deal(|o| o.claim_types[1].claimant = 0);
    let l = live(&d, 12_500);
    let p = file::plan(&d, &l, Party::Serving, &[UNPAID, EARLY]);
    assert_eq!(p.rows.iter().map(|r| r.demand).collect::<Vec<_>>(), [Some(n(300)), Some(n(100))], "victim: one who claims three months and is told of two");
    assert_eq!((p.total(), p.held, p.over(), p.last, p.stops, p.ends_term), (n(400), n(280), true, 2, 12_500, true));
    let Act::FileClaim { filings } = file::file(&[UNPAID, EARLY]) else { panic!("a filing") };
    assert_eq!(filings.iter().map(|f| (f.claim_type, f.rung)).collect::<Vec<_>>(), [(0, 1), (1, 1)], "one transaction carries them all");
    let alone = file::plan(&d, &l, Party::Serving, &[UNPAID]);
    assert_ne!(p.figures(&[]).digest(), alone.figures(&[]).digest());
    assert_ne!(alone.figures(&[]).digest(), alone.figures(&[2]).digest(), "an amendment lost with it is part of what is agreed to");
    let mut later = l.clone();
    later.now.timestamp = 13_050;
    assert_ne!(file::plan(&d, &later, Party::Serving, &[UNPAID]).figures(&[]).digest(), alone.figures(&[]).digest(), "victim: one who agreed to three months and files for four");
}

#[test]
fn a_month_paid_ahead_is_paid_before_it_is_claimed_back() {
    let d = deal(|o| {
        o.in_advance = true;
        o.claim_types[1].ladder[1].prepaid_bps = 10_000;
    });
    let mut l = live(&d, 12_400);
    (l.status.settled, l.status.paid_through) = (2, 2);
    let e = file::first(&d, &l, Party::Paying, &[EARLY]).expect_err("the month is not paid");
    assert_eq!((e.name, e.index), ("E_PAY_EARLIER_DUE", Some(2)), "victim: one whose only claim for it brings nothing");
    assert!(file::first(&d, &l, Party::Serving, &[UNPAID]).is_ok());
    (l.status.settled, l.status.paid_through) = (3, 3);
    assert!(file::first(&d, &l, Party::Paying, &[EARLY]).is_ok());
    (l.status.settled, l.status.paid_through, l.types[1].filed) = (2, 2, true);
    assert!(file::first(&d, &l, Party::Paying, &[EARLY]).is_ok(), "one already filed is refused by its own name");
}

#[test]
fn each_type_says_whether_it_can_still_be_filed_and_by_whom() {
    let d = deal(|_| {});
    let mut l = live(&d, 12_700);
    let of = |l: &Live, me: Party| (0..2).map(|i| file::type_at(l, me, i).unwrap()).collect::<Vec<_>>();
    assert_eq!((of(&l, Party::Serving), of(&l, Party::Paying)), (vec![TypeAt::Open, TypeAt::Others], vec![TypeAt::Others, TypeAt::Open]));
    l.status = Status { last_set: true, last_period: 2, t_stop: 12_400, ..l.status };
    assert!(file::may(&l, Party::Serving, 0), "the last second of the window is in it");
    assert!(file::may_for_unpaid(&l, Party::Serving) && !file::may_for_unpaid(&l, Party::Paying));
    l.now.timestamp = 12_701;
    assert_eq!((of(&l, Party::Serving), file::may_any(&l, Party::Serving)), (vec![TypeAt::Passed; 2], false));
    l.types[0].filed = true;
    assert_eq!(file::type_at(&l, Party::Serving, 0), Some(TypeAt::Filed));
}

#[test]
fn a_claim_that_takes_part_of_the_months_is_paid_after_them_and_for_what_is_left() {
    let d = deal(|o| {
        o.in_advance = true;
        o.claim_types[1].ladder[1].prepaid_bps = 5_000;
        o.claim_types[0].ladder[1].unpaid_bps = 5_000;
        o.claim_types[0].ladder[1].periods = 1;
    });
    let mut l = sued(&d, 12_500, Claim { demand: n(200), ..claim(0, 1) });
    l.status.settled = 1;
    let p = answer::paying(&d, &l, &l.claims[0]);
    assert_eq!(p.first.iter().map(|r| r.n).collect::<Vec<_>>(), [1, 2]);
    assert_eq!((p.periods(), p.amount, p.total()), (n(202), Some(n(100)), n(302)), "victim: one told he pays half the months twice over: {p:?}");
    let whole = deal(|_| {});
    let l = sued(&whole, 12_500, Claim { demand: n(300), ..claim(0, 1) });
    let p = answer::paying(&whole, &l, &l.claims[0]);
    assert_eq!((p.first.len(), p.amount, p.total()), (0, Some(n(300)), n(300)));
}

#[test]
fn a_dispute_says_what_it_locks_or_how_it_ends_at_once() {
    let d = deal(|o| o.claim_types[0].no_judge_rung = 1);
    let mut l = sued(&d, 12_500, Claim { demand: n(300), ..claim(0, 1) });
    let x = l.claims[0].clone();
    let Dispute::Locks { lock: Some(k), until } = answer::contested(&d, &l, &x, Party::Paying) else { panic!("a judge stands") };
    assert_eq!((k.fee, k.from_row, k.from_fund, until), (k.fee, n(28), ladder::less(&k.fee, &n(28)), 12_600));
    assert!(!k.from_fund.is_zero(), "victim: one who is not told his vault pays the rest");
    l.status.no_judge = true;
    let ends = answer::contested(&d, &l, &x, Party::Paying);
    assert_eq!(ends, Dispute::Ends { rung: 1, executes: ladder::executed(&d, &l, &x, 1) }, "victim: one who contests to a judge who is gone and pays the claim by it");
    assert_ne!(ends.figures().digest(), answer::contested(&d, &live(&d, 1), &x, Party::Paying).figures().digest());
}

#[test]
fn a_settlement_says_what_it_brings_and_what_goes_with_it() {
    let d = deal(|_| {});
    let mut l = sued(&d, 12_500, Claim { demand: n(300), ..claim(0, 1) });
    l.escrow.deposit = n(120);
    let t = settle::terms(&d, &l, 0, n(150), 12_600).expect("terms");
    assert_eq!((t.executable, t.writes_off), (Some(n(120)), Some(settle::WrittenOff { periods: 3, amount: n(300) })), "victim: one told he is paid what the deposit does not hold");
    assert_eq!(settle::half(&l.claims[0]), n(150));
    let name = |amount: u64, expiry: u64, claim: u64| settle::terms(&d, &l, claim, n(amount), expiry).map(|_| "").map_err(|t| t.name);
    assert_eq!([name(301, 12_600, 0), name(1, 12_500, 0), name(1, 12_600, 4)], [Err("E_V_ARG"), Err("E_SETTLE_EXPIRED"), Err("E_SUIT_NONE")]);
    assert_eq!([0, 1, 7, 8].map(|d| settle::until(&l, d)), [None, Some(12_500 + 86_400), Some(12_500 + 7 * 86_400), None]);
    assert_eq!((settle::pays(&l, &l.claims[0]), settle::pays(&l, &claim(1, 1))), (Party::Paying, Party::Serving));
    l.claims[0].step = 4;
    assert_eq!(settle::written_off(&d, &l, &l.claims[0]), None);
}

#[test]
fn every_claim_has_the_word_the_contract_has_when_it_is_the_only_one() {
    let d = deal(|_| {});
    for step in 1..=3 {
        for (now, no_judge) in [(20_000, false), (20_001, false), (30_001, false), (20_000, true), (30_001, true)] {
            let mut l = sued(&d, now, claim(0, step));
            l.status.no_judge = no_judge;
            l.seats.push(l.seats[0].clone());
            l.seats[1].window_end = 30_000;
            let c = &l.claims[0];
            for me in Party::ALL {
                let (word, turn) = state(&d, &l, me);
                assert_eq!((view::word(&l, c), view::who(&l, c, me)), (Some(word), turn.who), "victim: one whose card and whose contract say two things: step {step} at {now} {no_judge}");
            }
            let by = tick::by(&l, 0);
            assert_eq!(by.is_some(), view::who(&l, c, Party::Serving) == Who::Anyone);
            assert!(if by == Some(By::Claim(0)) { tick::ending(&d, &l, c).is_some() } else { by.is_some() || tick::ending(&d, &l, c).is_none() }, "what ends by itself is told with its sum: step {step} at {now} {no_judge}");
        }
    }
    assert_eq!(view::word(&live(&d, 1), &claim(0, 4)), None);
    assert_eq!(tick::advance(3).name(), Name::AdvanceClaim);
}

#[test]
fn half_way_through_the_time_to_follow_up_an_unpaid_claim_says_it_is_about_to_be_written_off() {
    let d = deal(|_| {});
    let at = |now: u64, c: Claim| {
        let l = sued(&d, now, c);
        tick::lapses_unpaid(&d, &l, &l.claims[0])
    };
    assert_eq!([29_949, 29_950, 30_000, 30_001].map(|t| at(t, claim(0, 2))), [false, true, true, false], "victim: one who lets the months owed to him be written off without a word");
    assert!(!at(29_990, claim(1, 2)) && !at(29_990, claim(0, 1)));
    let l = sued(&d, 29_990, claim(0, 2));
    assert_eq!(tick::pressing(&l, Word::AwaitingFollowUp, Some(30_000)).map(|(i, _)| i), Some(0));
    assert!(tick::pressing(&l, Word::AwaitingFollowUp, Some(1)).is_none() && tick::pressing(&l, Word::AwaitingRuling, None).is_none());
}
