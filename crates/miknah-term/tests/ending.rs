mod common;

use common::{a, claim, deal, live, n};
use miknah_standard::ladder::NOTHING_OWED;
use miknah_term::end;
use miknah_terms::derive::Party;

#[test]
fn notice_names_the_last_period_its_end_and_when_the_deposit_comes_back() {
    let d = deal(|o| o.notice = 2);
    let mut l = live(&d, 11_500);
    let x = end::notice(&d, &l);
    assert_eq!((x.last, x.stops, x.periods, x.returnable), (3, 14_000, 2, 14_300), "the running period and the two of the notice");
    (l.status.last_set, l.status.last_period, l.status.t_stop) = (true, 1, 12_000);
    assert_eq!(end::notice(&d, &l).last, 1, "once it is given it stays where it was set");
    assert!(!end::due(&l));
    l.now.timestamp = 12_301;
    assert!(end::due(&l));
}

#[test]
fn a_release_says_which_address_each_part_goes_to() {
    let d = deal(|_| {});
    let l = live(&d, 10_500);
    let x = end::back(&d, &l, &NOTHING_OWED);
    assert_eq!((x.to.paying_fund, x.to.serving_fund, x.to.serving_payout), (n(280 + 3 + 28), n(60), n(28)), "victim: a payer who fronted the other side's row and is told it comes back to him");
    assert_eq!((x.paying(), x.serving()), (n(311), n(88)));
    assert_ne!(x.figures(&[]).digest(), x.figures(&[0]).digest(), "a claim that ends with it is part of what is agreed to");
    let owed = miknah_standard::ladder::Owed { serving_payout: n(5), ..NOTHING_OWED };
    assert_eq!(end::back(&d, &l, &owed).to.serving_payout, n(33));
}

#[test]
fn only_the_side_whose_claims_are_open_may_release_and_they_end_with_it() {
    let d = deal(|_| {});
    let mut l = live(&d, 10_500);
    assert!(end::may_offer(&l, Party::Serving).is_ok() && end::abandoned(&l, Party::Serving).is_empty());
    l.claims = vec![claim(0, 1), claim(1, 4), claim(0, 3)];
    assert_eq!(end::may_offer(&l, Party::Serving).map_err(|t| t.name), Err("E_RELEASE_OTHER_OPEN"));
    assert!(end::may_offer(&l, Party::Paying).is_ok());
    assert_eq!((end::abandoned(&l, Party::Serving), end::abandoned(&l, Party::Paying)), (vec![0, 2], vec![]));
}

#[test]
fn what_is_owed_is_asked_for_at_each_address_of_a_side_once() {
    let d = deal(|o| o.serving_payout = a(7));
    let l = live(&d, 10_500);
    assert_eq!(end::addresses(&d, &l, Party::Serving, &[a(1)]), [a(1), a(7)]);
    assert_eq!(end::addresses(&d, &l, Party::Paying, &[a(0xb).to_uppercase().replace("0X", "0x")]), [a(0xb), a(2)]);
}
