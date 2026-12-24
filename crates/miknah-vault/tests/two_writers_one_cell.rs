mod common;
use common::*;

use miknah_store::floor;
use miknah_store::record::Kind;
use miknah_vault::store;

const T: &str = "a_cell_changed_by_another_run_in_between_is_kept_in_each_of_the_five_kinds_of_file";

#[test]
fn a_cell_changed_by_another_run_in_between_is_kept_in_each_of_the_five_kinds_of_file() {
    const OTHER: &str = "0x00000000000000000000000000000000000000c1";
    if let Some((_, w)) = step() {
        let (data, _s) = opened(&w.join("data"), PIN);
        store::change_global(&data, |g| { g.past_cases = true; Ok(()) }).expect("global");
        store::change_identity(&data, SERVING, |t| t.serving_fund = OTHER.into()).expect("identity settings");
        store::change_home(&data, SERVING, |s| s.rest_on = !s.rest_on).expect("home settings");
        store::open_write(&data, "b", NOW).expect("writes").change_field(SERVING, Kind::Template, ID, "b", Some("B"), NOW).expect("a cell of the record");
        store::change_register(&data, |r| { r.rows[0].label = "乙改的".into(); Ok(()) }).expect("the register");
        store::change_floors(&data, SERVING, |f| { f.put(floor::Row { chain: 8453, block: 2, node: "https://b.example".into(), at: NOW }); Ok(()) }).expect("floors");
        return;
    }
    let (data, _s) = home("cells");
    let st = store::open_write(&data, "a", NOW).expect("writes");
    store::change_floors(&data, SERVING, |f| { f.put(floor::Row { chain: 10, block: 1, node: "https://a.example".into(), at: NOW }); Ok(()) }).expect("floors");
    let filed = store::change_register(&data, |r| Ok(r.rows[0].clone())).expect("the register");
    let first = (store::read_global(&data).expect("g"), store::read_identity(&data, SERVING).expect("i"), store::home_settings(&data, SERVING).expect("h"), st.get(SERVING, Kind::Template.home(), ID).expect("r"), store::read_floors(&data, SERVING).expect("f"));
    miknah_store::writer::let_go(&data);
    does(T, "other", std::path::Path::new(&data).parent().expect("the folder it lies in"));
    store::change_global(&data, |g| { g.serving_ready = !first.0.serving_ready; Ok(()) }).expect("global");
    store::change_identity(&data, SERVING, |t| t.paying_fund = OTHER.into()).expect("identity settings");
    store::change_home(&data, SERVING, |s| s.testing = !s.testing).expect("home settings");
    st.change_field(SERVING, Kind::Template, ID, "a", Some("A"), NOW).expect("a cell of the record");
    store::change_register(&data, |r| { r.rows[0].backed_file = !r.rows[0].backed_file; Ok(()) }).expect("the register");
    store::change_floors(&data, SERVING, |f| { f.put(floor::Row { chain: 10, block: 9, node: "https://a.example".into(), at: NOW }); Ok(()) }).expect("floors");

    let g = store::read_global(&data).expect("g");
    assert!(g.past_cases && g.serving_ready != first.0.serving_ready, "victim: one whose setting made in another window is undone by the next one made here");
    let i = store::read_identity(&data, SERVING).expect("i");
    assert_eq!((i.serving_fund.as_str(), i.paying_fund.as_str()), (OTHER, OTHER));
    let h = store::home_settings(&data, SERVING).expect("h").expect("there");
    let was = first.2.expect("there");
    assert!(h.rest_on != was.rest_on && h.testing != was.testing);
    let r = st.get(SERVING, Kind::Template.home(), ID).expect("r");
    let cell = |k: &str| r.fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    assert_eq!((cell("name"), cell("a"), cell("b")), (Some("海报"), Some("A"), Some("B")));
    let mut f: Vec<(u64, u64)> = store::read_floors(&data, SERVING).expect("f").rows.iter().map(|r| (r.chain, r.block)).collect();
    f.sort();
    assert_eq!(f, [(10, 9), (8453, 2)]);
    let row = store::change_register(&data, |r| Ok(r.rows[0].clone())).expect("the register");
    assert!(row.label == "乙改的" && row.backed_file != filed.backed_file);
}
