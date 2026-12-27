mod common;

use common::{deal, live, n};
use miknah_standard::chain::Once;
use miknah_standard::gate::Act;
use miknah_term::pay;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

#[test]
fn a_run_pays_the_next_period_that_has_begun_and_no_other() {
    let d = deal(|_| {});
    let mut l = live(&d, 12_500);
    assert_eq!(pay::asked(&d, &l, None), Ok(vec![0, 1, 2]));
    assert_eq!(pay::asked(&d, &l, Some(0)), Ok(vec![0]));
    assert_eq!(pay::asked(&d, &l, Some(1)).map_err(|t| t.name), Err("E_PAY_EARLIER_DUE"), "victim: one who pays the second month while the first stands unpaid");
    assert_eq!(pay::next(&d, &l).map(|r| (r.n, r.due, r.dues, r.standby, r.total)), Some((0, 11_050, n(100), n(1), n(101))));
    l.status.settled = 3;
    assert_eq!(pay::next(&d, &l), None);
    assert_eq!(pay::asked(&d, &l, None).map_err(|t| (t.name, t.index)), Err(("E_PAY_NOT_BEGUN", Some(3))));
    l.status.phase = 1;
    l.status.settled = 0;
    assert_eq!(pay::next(&d, &l), None, "nothing is owed before a judge accepts");
}

#[test]
fn with_no_judge_what_is_overdue_is_left_to_the_deposit_and_named() {
    let d = deal(|_| {});
    let mut l = live(&d, 12_100);
    (l.status.no_judge, l.status.last_set, l.status.last_period, l.status.standing) = (true, true, 2, 0);
    let left: Vec<(u64, &str)> = pay::from_the_deposit(&d, &l).into_iter().map(|(n, t)| (n, t.name)).collect();
    assert_eq!(left, [(0, "E_PAY_BY_DEPOSIT"), (1, "E_PAY_BY_DEPOSIT")]);
    assert_eq!(pay::asked(&d, &l, None), Ok(vec![2]), "victim: one who pays a month the deposit pays for him");
    assert_eq!(pay::next(&d, &l).map(|r| (r.n, r.standby)), Some((2, U256::ZERO)), "no judge stands by, so none is paid to");
    assert!(pay::from_the_deposit(&d, &live(&d, 12_100)).is_empty());
}

#[test]
fn money_sent_to_the_address_is_credited_once_it_covers_a_period() {
    let d = deal(|_| {});
    let mut l = live(&d, 10_500);
    assert_eq!(pay::stray(&d, &l), None, "what the contract holds is not stray");
    l.balance = n(399 + 100);
    let short = pay::stray(&d, &l).expect("stray");
    assert_eq!((short.spare, short.enough()), (n(100), false), "the standby fee is owed as well");
    l.balance = n(399 + 101);
    assert!(pay::stray(&d, &l).expect("stray").enough());
    assert!(matches!(pay::credit(&d, &l, 0), (Act::Credit { period: 0 }, s) if s.row.total == n(101)));
}

#[test]
fn a_sum_of_an_amendment_is_told_with_its_time_and_the_side_it_goes_to() {
    let d = deal(|_| {});
    let mut l = live(&d, 12_000);
    l.items.once = vec![Once { amount: n(7), at: 12_001, to_serving: true }, Once { amount: n(9), at: 12_000, to_serving: false }, Once { amount: U256::ZERO, at: 1, to_serving: true }];
    let told: Vec<(u64, U256, Party, bool)> = pay::sums(&l).into_iter().map(|s| (s.index, s.amount, s.to, s.ready)).collect();
    assert_eq!(told, [(0, n(7), Party::Serving, false), (1, n(9), Party::Paying, true), (2, U256::ZERO, Party::Serving, false)], "a sum already credited is at nought");
    assert_eq!(pay::claim_once(&l, 9).1, None);
}
