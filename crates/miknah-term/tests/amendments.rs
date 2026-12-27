mod common;

use common::{deal, live, n};
use miknah_amend::compose::Sheet;
use miknah_amend::doc::Amendment;
use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_term::amend::{self, No, Stage};
use miknah_terms::derive::Party;

fn sheet(d: &Deal, l: &Live, items: &str) -> Sheet {
    let mut s = amend::from_head(d, l, None);
    s.put("items", items).expect("items");
    s
}

fn written(d: &Deal, l: &Live, items: &str) -> Amendment {
    amend::trial(d, l, &sheet(d, l, items)).expect("written").1
}

#[test]
fn both_sides_are_told_the_same_fee_and_each_its_own_net() {
    let d = deal(|_| {});
    let l = live(&d, 10_500);
    let (_, a, x) = amend::trial(&d, &l, &sheet(&d, &l, r#"[{"amount":"20","form":1},{"amount":"-7","at":0,"form":0}]"#)).expect("a trial");
    assert_eq!((x.dues, x.counted, x.deposit, x.bond), (n(120), n(120), n(340), n(60)));
    let (paying, serving) = (x.paying.expect("a net").to_dec(), x.serving.expect("a net").to_dec());
    assert_eq!((paying.as_str(), serving.as_str()), ("72", "7"), "sixty more of deposit and six more on each of the two rows he fronts; the serving side pays the seven");
    assert_eq!((x.brings(Party::Paying), x.brings(Party::Serving)), (Some(n(72)), Some(n(7))));
    assert_eq!((x.once.to_dec().as_str(), x.arrives), ("-7", 0));
    assert_eq!(amend::walked(&d, &l, &[Some(a.clone()), None]), [Some(amend::after(&d, &l, &a).expect("figures")), None]);
}

#[test]
fn an_amendment_is_at_one_stage_for_each_side_and_is_overtaken_by_another() {
    let d = deal(|_| {});
    let mut l = live(&d, 10_500);
    let a = written(&d, &l, r#"[{"amount":"20","form":1}]"#);
    let both = |l: &Live, consents| [Party::Serving, Party::Paying].map(|p| amend::stage(l, &a, consents, p));
    assert_eq!(both(&l, [false, false]), [Stage::ToSign, Stage::ToSign]);
    assert_eq!(both(&l, [true, false]), [Stage::AwaitingOther, Stage::ToSign], "victim: one told to wait for the other when it is he who has not signed");
    assert_eq!(both(&l, [true, true]), [Stage::ToRegister, Stage::ToRegister]);
    assert!(amend::fresh(&l, &a).is_ok());
    (l.head.seq, l.head.hash) = (1, [8; 32]);
    assert_eq!(both(&l, [true, true]), [Stage::Stale, Stage::Stale]);
    assert_eq!(amend::fresh(&l, &a).map_err(|t| (t.name, t.index)), Err(("E_AMENDMENT_STALE", Some(1))));
    assert!(Stage::ALL.iter().all(|s| Stage::of_word(s.word()) == Some(*s)));
}

#[test]
fn a_change_the_contract_would_refuse_is_refused_with_its_number_while_it_is_written() {
    let d = deal(|o| o.in_advance = true);
    let l = live(&d, 10_500);
    let no = |s: Sheet| amend::trial(&d, &l, &s).map(|_| ()).err();
    assert_eq!(no(sheet(&d, &l, r#"[{"amount":"-101","form":1}]"#)), Some(No::Guard(5)));
    let with = |f: fn(&mut Sheet)| {
        let mut s = sheet(&d, &l, "[]");
        f(&mut s);
        no(s)
    };
    assert_eq!(with(|s| s.deposit_periods = 1), Some(No::Guard(6)), "one period less twenty");
    assert_eq!(with(|s| s.bond = "0".into()), Some(No::Guard(7)));
    assert!(matches!(with(|s| s.notice = 0), Some(No::Written(_))));
    let same = amend::trial(&d, &l, &sheet(&d, &l, "[]")).expect("nothing changed").1;
    assert!(amend::changes_nothing(&amend::from_head(&d, &l, None), &same));
    assert!(!amend::changes_nothing(&amend::from_head(&d, &l, None), &written(&d, &l, r#"[{"amount":"1","form":1}]"#)));
    let mut l = l;
    (l.status.last_set, l.status.t_stop) = (true, 10_500);
    assert_eq!(amend::running(&l).map_err(|t| t.name), Err("E_AMENDMENT_STOPPED"));
}
