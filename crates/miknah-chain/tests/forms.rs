mod common;

use common::*;
use fakenode::{hex, Manner, Node, View};
use miknah_chain::act;
use miknah_chain::floor::{self, Floor};
use miknah_chain::logs::{self, Deployed, LogAsk, Seat};
use miknah_chain::multi::{self, Ask};
use miknah_chain::said::{self, Revert};
use miknah_chain::seam::Upto;
use miknah_chain::send::{self, Again, Deed};
use miknah_chain::trace::{self, Traced};
use miknah_chain::view::{self, book, Agreement};
use miknah_chain::{Fault, Home};
use miknah_literals::literals as lit;
use std::sync::Arc;

fn status(net: &miknah_chain::Net, at: u64) -> miknah_chain::R<(String, view::Reading)> {
    view::call(net, INSTANCE, STATUS, at)
}

fn aggregated(asks: &[Ask]) -> String {
    let w = Arc::new(world(4, 1));
    let probe = Node::open(&w, Manner::node(3));
    let n = net(&[&probe], None);
    let _ = within(&home(), &n, || multi::read(&n, asks, 3));
    probe.asks().iter().filter(|(m, _)| m == "eth_call").find_map(|(_, p)| p[0]["data"].as_str().map(str::to_string)).expect("the batch was asked")
}

fn answered(rows: &[(bool, String)]) -> String {
    let small = |n: usize| format!("{n:064x}");
    let each: Vec<String> = rows.iter().map(|(ok, d)| format!("{}{}{}{}", small(usize::from(*ok)), small(64), small((d.len() - 2) / 2), &d[2..])).collect();
    let mut at = rows.len() * 32;
    let mut heads = String::new();
    for e in &each {
        heads += &small(at);
        at += e.len() / 2;
    }
    format!("0x{}{}{heads}{}", small(32), small(rows.len()), each.concat())
}

const MULTICALL: &str = "0xcA11bde05977b3631167028862bE2a173976CA11";

#[test]
fn form_one_two_nodes_two_blocks_apart_are_read_at_the_height_both_hold() {
    no_waits();
    let ask = Ask { to: INSTANCE.into(), data: vec![0x20, 0x0d, 0x2e, 0xd2] };
    let batch = aggregated(std::slice::from_ref(&ask));
    let mut w = world(400, 99);
    for (from, n) in [(0, 3), (99, 4)] {
        w.views.push(View { to: MULTICALL.into(), data: batch.clone(), from_block: from, says: Ok(answered(&[(true, word(n))])) });
    }
    w.logs = vec![log(97, INSTANCE, &[topic("X()")], 1), log(99, INSTANCE, &[topic("X()")], 2)];
    let w = Arc::new(w);
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(98)));
    let n = net(&[&a, &b], None);
    within(&home(), &n, || {
        let (head, r) = view::height(&n).unwrap();
        assert_eq!((head, r.agreement, r.endpoints), (98, Agreement::Agreed, 2));
        let (said, r) = status(&n, head).unwrap();
        assert_eq!((said, r.agreement), (word(3), Agreement::Agreed));
        let got = multi::read(&n, std::slice::from_ref(&ask), head).unwrap();
        assert_eq!((got.value, got.agreement), (vec![Ok(miknah::hexfmt::decode(&word(3)).unwrap())], Agreement::Agreed));
        assert_eq!(view::balance(&n, INSTANCE, head).unwrap().0, "1000000000000000000");
        assert_eq!(view::now(&n, head).unwrap().0, view::Now { block: 98, timestamp: w.time(98) });
        let (rows, _) = logs::of_instance(&n, INSTANCE, 1, Upto::Latest).unwrap();
        assert_eq!(blocks(&rows), [97]);
    });
    assert!(b.highest_asked().unwrap_or(0) <= 98, "the node behind is asked for no block it has not reached");
    let sick = within(&home(), &n, || status(&n, 100));
    assert!(!matches!(&sick, Ok((_, r)) if r.agreement == Agreement::Agreed), "a reader pinned at the higher head reads one source or none, and is caught: {sick:?}");
    let far = Node::open(&w, Manner::node(300));
    let n = net(&[&far, &b], None);
    match within(&home(), &n, || view::height(&n)) {
        Err(Fault::Disagree(d)) => assert!(d.starts_with("behind ") && d.contains(b.url.trim_start_matches("http://")), "the node behind is named: {d}"),
        other => panic!("two hundred blocks apart is no common head: {other:?}"),
    }
}

#[test]
fn form_two_what_was_written_is_read_a_second_later() {
    no_waits();
    let w = Arc::new(world(400, 51));
    let open = |head, step| Node::open(&w, Manner { step, stop_at: Some(60), ..Manner::node(head) });
    let (a, b) = (open(50, 1), open(50, 1));
    let n = net(&[&a, &b], None);
    let h = home();
    within(&h, &n, || {
        floor::landed_here(&h, &n, 51);
        let (head, _) = view::height(&n).unwrap();
        assert!(head >= 51, "{head}");
        assert_eq!(status(&n, head).unwrap().0, word(4), "victim: one who just paid, sees the fourth period still due and pays again");
    });
    let (a, b) = (open(51, 0), open(50, 1));
    let n = net(&[&a, &b], None);
    let h = home();
    within(&h, &n, || {
        floor::landed_here(&h, &n, 51);
        assert_eq!(view::height(&n).unwrap().1.endpoints, 2, "one node there: the other is waited for");
    });
    let (a, b) = (open(50, 0), open(50, 0));
    let n = net(&[&a, &b], None);
    let old = within(&home(), &n, || view::height(&n).and_then(|(at, _)| status(&n, at)));
    assert_eq!(old.unwrap().0, word(3), "a reader without the floor answers the state before its own write, and is caught");
}

const WRITER: &str = "FORMS_WRITER";
const READER: &str = "FORMS_READER";

fn told(var: &str, value: &str) -> String {
    let out = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "form_three_one_process_writes_and_the_next_one_reads", "--nocapture"]).env(var, value).output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().find_map(|l| l.split_once("SAID ").map(|(_, s)| s.to_string())).unwrap_or_else(|| panic!("{} {}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

fn as_child() -> bool {
    use miknah_store::floor::{Floors, Row};
    no_waits();
    if let Ok(v) = std::env::var(WRITER) {
        let (file, urls) = v.split_once('|').unwrap();
        let n = miknah_chain::nodes::net_of(&settings(&urls.split(',').collect::<Vec<_>>(), &[], (1, 1)), CHAIN).unwrap();
        let h = home();
        within(&h, &n, || floor::landed_here(&h, &n, 51));
        let mut kept = Floors::default();
        h.floors().iter().for_each(|f| kept.put(Row { chain: f.chain, block: f.block, node: n.nodes()[0].said(), at: f.at }));
        miknah_store::atomic::write_atomic(file, &kept.seal()).unwrap();
        println!("SAID written");
        return true;
    }
    let Ok(v) = std::env::var(READER) else { return false };
    let (file, urls) = v.split_once('|').unwrap();
    let kept = Floors::open(&miknah_store::atomic::read_file(file).unwrap()).unwrap();
    let floors = kept.rows.iter().map(|r| Floor { chain: r.chain, block: r.block, at: r.at }).collect();
    let n = miknah_chain::nodes::net_of(&settings(&urls.split(',').collect::<Vec<_>>(), &[], (1, 1)), CHAIN).unwrap();
    let h = Home::new(std::env::temp_dir(), None, floors);
    let got = within(&h, &n, || view::height(&n).and_then(|(at, _)| status(&n, at)));
    println!("SAID {}", got.map_or_else(|f| format!("{} {}", f.name(), f.detail()), |(v, _)| v));
    true
}

#[test]
fn form_three_one_process_writes_and_the_next_one_reads() {
    if as_child() {
        return;
    }
    let w = Arc::new(world(400, 51));
    let (a, b) = (Node::open(&w, Manner::node(45)), Node::open(&w, Manner::node(45)));
    let file = std::env::temp_dir().join(format!("miknah-chain-floor-{}", std::process::id()));
    let args = format!("{}|{},{}", file.display(), a.url, b.url);
    assert_eq!(told(WRITER, &args), "written");
    let stuck = told(READER, &args);
    assert!(stuck.starts_with("E_CHAIN_DISAGREE behind ") && stuck.ends_with(" 51"), "victim: one whose next command shows the state before the last: {stuck}");
    a.change(|m| m.step = 3);
    b.change(|m| m.step = 3);
    assert_eq!(told(READER, &args), word(4));
    let old = |by: u64| {
        let mut f = miknah_store::floor::Floors::open(&std::fs::read(&file).unwrap()).unwrap();
        f.rows[0].at -= by;
        std::fs::write(&file, f.seal()).unwrap();
    };
    a.change(|m| (m.step, m.head) = (0, 45));
    b.change(|m| (m.step, m.head) = (0, 45));
    old(130);
    assert_eq!(told(READER, &args), word(3), "past two minutes the floor holds no one up");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_block_another_party_names_is_waited_for_only_when_it_can_be() {
    no_waits();
    let mut w = world(400, 51);
    w.logs = vec![log(51, INSTANCE, &[topic("X()")], 1)];
    let w = Arc::new(w);
    let tx = hex(&w.tx_of(0));
    let (a, b) = (Node::open(&w, Manner::node(51)), Node::open(&w, Manner { step: 1, stop_at: Some(60), ..Manner::node(50) }));
    let n = net(&[&a, &b], None);
    within(&home(), &n, || {
        assert_eq!(floor::told_tx(&n, &tx).unwrap(), Some(51));
        let (head, _) = view::height(&n).unwrap();
        assert!(head >= 51);
    });
    let (a, b) = (Node::open(&w, Manner::node(50)), Node::open(&w, Manner::node(50)));
    let n = net(&[&a, &b], None);
    within(&home(), &n, || {
        assert!(!floor::told_block(&n, 9_000_000).unwrap(), "victim: one kept waiting by a height nobody will reach");
        assert_eq!(view::height(&n).unwrap().0, 50);
        assert_eq!(floor::told_tx(&n, &format!("0x{}", "ab".repeat(32))).unwrap(), None);
    });
}

#[test]
fn form_four_a_log_index_that_lags_is_waited_for_or_said() {
    no_waits();
    let mut w = world(400, 1);
    let opened = [topic(lit::EVENT_OPENED), word(7), of_key(KEY), of_key(INSTANCE)];
    w.logs = vec![log(20, INSTANCE, &opened, 1), log(95, INSTANCE, &opened, 2)];
    let w = Arc::new(w);
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let keys = [KEY.to_string()];
    let index = Node::open(&w, Manner { step: 5, ..Manner::index(90) });
    let n = net(&[&a, &b], Some(&index));
    let (rows, r) = within(&home(), &n, || logs::opened_by(&n, Seat::Serving, &keys, Upto::Latest)).unwrap();
    assert_eq!((blocks(&rows), r.agreement), (vec![20, 95], Agreement::Agreed), "an index that catches up is waited for");
    let of_the_other = within(&home(), &n, || logs::opened_by(&n, Seat::Paying, &keys, Upto::Latest)).unwrap().0;
    assert!(of_the_other.is_empty(), "the other side's contracts are not this side's");

    let stuck = Node::open(&w, Manner::index(90));
    let n = net(&[&a, &b], Some(&stuck));
    let f = within(&home(), &n, || logs::opened_by(&n, Seat::Serving, &keys, Upto::Latest)).unwrap_err();
    assert_eq!(f.name(), "E_CHAIN_LOG_INDEX", "victim: one told they have no contract when the index had not reached it: {f:?}");
    let (rows, _) = within(&home(), &n, || logs::of_instance(&n, INSTANCE, 1, Upto::Latest)).unwrap();
    assert_eq!(blocks(&rows), [20, 95], "with an address the stretch past the index's head is asked of the nodes");
}

#[test]
fn form_five_a_wide_range_is_cut_until_the_nodes_take_it() {
    no_waits();
    let mut w = world(9_100, 1);
    w.logs = [10, 1_500, 4_000, 8_999].iter().map(|b| log(*b, INSTANCE, &[topic("PeriodPaid(uint64)")], *b)).collect();
    let w = Arc::new(w);
    let open = |cap| Node::open(&w, Manner { max_span: Some(cap), ..Manner::node(9_000) });
    let (a, b) = (open(1_000), open(1_000));
    let n = net(&[&a, &b], None);
    let (rows, _) = within(&home(), &n, || logs::of_instance(&n, INSTANCE, 1, Upto::Latest)).unwrap();
    assert_eq!(blocks(&rows), [10, 1_500, 4_000, 8_999], "every stretch is asked, in order");
    let (a, b) = (open(3), open(3));
    let n = net(&[&a, &b], None);
    let f = within(&home(), &n, || logs::of_instance(&n, INSTANCE, 1, Upto::Latest)).unwrap_err();
    assert_eq!(f.name(), "E_CHAIN_OVER_ASKS", "victim: one shown the first stretch as the whole: {f:?}");
}

fn consent_world(top: u64, at: &[u64]) -> fakenode::World {
    let mut w = world(top, 1);
    let logic = miknah_literals::constants::LOGIC;
    w.code.push((logic.into(), "0x6002".into()));
    w.logs = at.iter().map(|b| log(*b, logic, &[topic(lit::EVENT_CONSENTED), of_key(KEY), word(*b)], 0)).collect();
    w
}

#[test]
fn a_consent_the_index_withholds_is_listed_by_the_nodes() {
    no_waits();
    let w = Arc::new(consent_world(200, &[20, 30]));
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let keys = [KEY.to_string()];
    let short = Node::open(&w, Manner { withholds: vec![1], ..Manner::index(100) });
    let n = net(&[&a, &b], Some(&short));
    let h = home();
    let two = within(&h, &n, || logs::consented_both(&h, &n, &keys, 100));
    assert_eq!(blocks(two.index.as_ref().unwrap()), [20], "the index alone misses one, and is caught");
    assert_eq!(blocks(two.nodes.as_ref().unwrap()), [20, 30], "victim: one not told their key consented to something");
    assert!(two.both_whole(100));
    let down = Node::open(&w, Manner { refuses_logs: Some("down"), ..Manner::index(100) });
    let n = net(&[&a, &b], Some(&down));
    let two = within(&h, &n, || logs::consented_both(&h, &n, &keys, 100));
    assert!(two.index.is_err() && !two.both_whole(100), "an index that did not answer is no first way, though the nodes stood in for it");
    let n = net(&[&a, &b], None);
    assert!(within(&h, &n, || logs::consented_both(&h, &n, &keys, 100)).index.is_err());
}

#[test]
fn the_way_by_the_nodes_is_walked_in_trips_and_taken_up_where_it_stopped() {
    no_waits();
    let w = Arc::new(consent_world(300_000, &[500, 127_990, 200_000, 299_999]));
    let open = || Node::open(&w, Manner { max_span: Some(10_000), ..Manner::node(300_000) });
    let (a, b) = (open(), open());
    let n = net(&[&a, &b], None);
    let keys = [KEY.to_string()];
    let kept = Arc::new(Memory::default());
    let trip = |to| {
        let h = home_keeping(&kept);
        within(&h, &n, || logs::consented_both(&h, &n, &keys, to))
    };
    let first = trip(300_000);
    assert_eq!((blocks(first.nodes.as_ref().unwrap()), first.nodes_through), (vec![500, 127_990], 128_000), "the first trip stops, and says how far it came");
    assert!(!first.both_whole(300_000), "victim: one told there is no unknown consent while half the chain is unread");
    let before = a.asks().len();
    let second = trip(300_000);
    assert_eq!((blocks(second.nodes.as_ref().unwrap()), second.nodes_through), (vec![500, 127_990, 200_000, 299_999], 300_000));
    let lowest = a.asks()[before..].iter().filter(|(m, _)| m == "eth_getLogs").filter_map(|(_, p)| u64::from_str_radix(p[0]["fromBlock"].as_str()?.trim_start_matches("0x"), 16).ok()).min().unwrap();
    assert!(lowest > 120_000, "a new process goes on from where the last one stopped: {lowest}");
}

#[test]
fn a_node_that_lies_or_an_index_that_invents_is_caught() {
    no_waits();
    let mut w = world(200, 150);
    w.logs = vec![log(20, INSTANCE, &[topic("X()")], 1)];
    let w = Arc::new(w);
    let a = Node::open(&w, Manner::node(100));
    let liar = Node::open(&w, Manner { says_instead: vec![(STATUS.into(), word(9))], ..Manner::node(100) });
    let n = net(&[&a, &liar], None);
    let f = within(&home(), &n, || status(&n, 100)).unwrap_err();
    assert_eq!(f.name(), "E_CHAIN_DISAGREE", "{f:?}");
    let b = Node::open(&w, Manner::node(100));
    let invents = Node::open(&w, Manner { invents: vec![log(40, INSTANCE, &[topic("X()")], 9)], ..Manner::index(100) });
    let n = net(&[&a, &b], Some(&invents));
    let (rows, _) = within(&home(), &n, || logs::of_instance(&n, INSTANCE, 1, Upto::Latest)).unwrap();
    assert_eq!(blocks(&rows), [20], "a log no receipt carries throws the index out");
}

#[test]
fn a_refusal_by_the_contract_is_one_two_places_gave() {
    no_waits();
    let mut w = world(200, 150);
    let bad_terms = format!("{}{:064x}", &topic("BadTerms(uint8)")[..10], 7);
    w.views.push(View { to: INSTANCE.into(), data: "0x11111111".into(), from_block: 0, says: Err(bad_terms) });
    let w = Arc::new(w);
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let n = net(&[&a, &b], None);
    let preview = |n: &miknah_chain::Net| within(&home(), n, || view::preview(n, KEY, INSTANCE, "0x11111111", 100));
    assert_eq!(preview(&n).unwrap(), Err(Revert::Named { name: "BadTerms", arg: Some(7) }));
    let f = within(&home(), &n, || view::call(&n, INSTANCE, "0x11111111", 100)).unwrap_err();
    assert!(said::reverted(&f) && said::contract_of(&f) == Some(said::Contract::Named("BadTerms")), "{f:?}");
    let mute = Node::open(&w, Manner { lacks: vec!["eth_call"], ..Manner::node(100) });
    let n = net(&[&a, &mute], None);
    let f = preview(&n).unwrap_err();
    assert!(f.name() == "E_CHAIN_UNREAD" && f.detail().starts_with("single "), "victim: one told the contract refuses on one node's word: {f:?}");
}

#[test]
fn no_code_is_said_only_when_two_places_say_it() {
    no_waits();
    let w = Arc::new(world(200, 150));
    let a = Node::open(&w, Manner::node(100));
    let n = net(&[&a], None);
    within(&home(), &n, || {
        assert_eq!(view::height(&n).unwrap().1.agreement, Agreement::Single);
        assert_eq!(view::now(&n, 100).unwrap().1.agreement, Agreement::Single);
        assert_eq!(view::code(&n, INSTANCE, 100).unwrap().0, [0x60, 0x01]);
        assert_eq!(view::code(&n, KEY, 100).unwrap_err().name(), "E_CHAIN_UNREAD", "victim: one told their contract does not exist because one node is behind");
    });
    let b = Node::open(&w, Manner::node(100));
    let n = net(&[&a, &b], None);
    assert!(within(&home(), &n, || view::code(&n, KEY, 100)).unwrap().0.is_empty());
}

#[test]
fn an_address_with_no_code_goes_into_no_question_for_logs() {
    no_waits();
    let mut w = world(200, 150);
    w.logs = vec![log(20, INSTANCE, &[topic("X()")], 1)];
    let w = Arc::new(w);
    let (a, b, index) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)), Node::open(&w, Manner::index(100)));
    let n = net(&[&a, &b], Some(&index));
    let ask = LogAsk::instances(&[INSTANCE.to_string(), KEY.to_string()], Deployed::Look, 1, Upto::Latest);
    let (rows, r) = within(&home(), &n, || logs::logs_asked(&n, &ask)).unwrap();
    assert_eq!(blocks(&rows), [20]);
    assert!(r.left.iter().any(|(_, why)| why == "没有代码"), "{:?}", r.left);
    let asked = format!("{:?}", index.asks());
    assert!(asked.contains(&INSTANCE[2..]) && !asked.contains(&KEY[2..]), "victim: one whose whole page of contracts goes unread for one address not yet deployed");
    let (rows, _) = within(&home(), &n, || logs::of_instance(&n, KEY, 0, Upto::Latest)).unwrap();
    assert!(rows.is_empty());
}

#[test]
fn a_call_inside_is_found_and_a_node_without_traces_says_so() {
    no_waits();
    let w = Arc::new(world(200, 150));
    let tx = format!("0x{}", "ab".repeat(32));
    let tree = |input: &str| serde_json::json!({ "type": "CALL", "from": KEY, "to": "0x00000000000000000000000000000000000000ee", "input": "0x", "calls": [{ "type": "CALL", "from": "0x00000000000000000000000000000000000000ee", "to": INSTANCE, "input": input }] });
    let traced = |input: &str| Node::open(&w, Manner { traces: vec![(tx.clone(), tree(input))], ..Manner::node(100) });
    let bare = || Node::open(&w, Manner { lacks: vec!["debug_traceTransaction", "trace_transaction"], ..Manner::node(100) });
    let find = |nodes: &[&Node]| {
        let n = net(nodes, None);
        within(&home(), &n, || trace::find(&n, &tx, INSTANCE, "0x11111111"))
    };
    let (a, b, liar, c, d) = (traced("0x1111111101"), traced("0x1111111101"), traced("0x1111111102"), bare(), bare());
    assert!(matches!(find(&[&a, &b]).unwrap().0, Traced::Found { call, agreement: Agreement::Agreed, endpoints: 2 } if call.input == "0x1111111101"));
    assert!(matches!(find(&[&a, &c]).unwrap().0, Traced::Found { agreement: Agreement::Single, .. }));
    assert_eq!(find(&[&c, &d]).unwrap().0, Traced::Untraced);
    assert_eq!(find(&[&a, &liar]).unwrap_err().name(), "E_CHAIN_DISAGREE");
}

#[test]
fn what_a_send_costs_is_read_at_one_height() {
    no_waits();
    let oracle = "0x420000000000000000000000000000000000000f";
    let deed = Deed { to: [0xc1; 20], value: 5, data: vec![1, 2, 3], again: Again::Same, pushes: 1, route: false };
    let price = |w: fakenode::World| {
        let w = Arc::new(w);
        let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(98)));
        let n = net(&[&a, &b], None);
        let got = within(&home(), &n, || send::price(&n, &[0x11; 20], &deed, 98));
        (got, [a.asks(), b.asks()].concat())
    };
    let mut w = world(200, 1);
    w.code.push((oracle.into(), "0x6001".into()));
    let (_, asks) = price(w.clone());
    let data = asks.iter().filter(|(m, p)| m == "eth_call" && p[0]["to"] == oracle).find_map(|(_, p)| p[0]["data"].as_str().map(str::to_string)).expect("the charge for data is asked");
    for (from, fee) in [(0, 1_000), (99, 9_000)] {
        w.views.push(View { to: oracle.into(), data: data.clone(), from_block: from, says: Ok(word(fee)) });
    }
    let (got, asks) = price(w);
    let p = got.expect("two nodes a block apart still price it");
    assert_eq!((p.estimated, p.limit, p.fees.data), (100_000, 150_000 + 1_015_873, 1_000), "victim: one whose send is refused because two nodes priced two blocks");
    assert_eq!(p.need_wei, u128::from(p.fees.max_fee) * u128::from(p.limit) + 1_000 + 5);
    assert!(asks.iter().filter(|(m, _)| m == "eth_call" || m == "eth_getCode" || m == "eth_estimateGas").all(|(_, p)| p[1] == "0x62"), "{asks:?}");
}

#[test]
fn a_node_of_another_chain_in_the_list_counts_for_nothing() {
    no_waits();
    let mut w = world(200, 150);
    w.logs = vec![log(20, INSTANCE, &[topic("X()")], 1)];
    let w = Arc::new(w);
    let tx = hex(&w.tx_of(0));
    let (a, b, other) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)), Node::open(&w, Manner { answers_as: Some(5), ..Manner::node(100) }));
    let n = net(&[&other, &a, &b], None);
    within(&home(), &n, || {
        let r = miknah_chain::txs::receipt(&n, &tx).unwrap().unwrap();
        assert_eq!((r.block, r.status, r.logs.len(), r.agreement), (20, 1, 1, Agreement::Agreed));
        let told = miknah_chain::fate::fate(&n, &[0x11; 20], &[(0, [9; 32])]).unwrap();
        assert_eq!(told.len(), 2, "{told:?}");
        assert_eq!(miknah_chain::fate::settle_fate(&n, &[0x11; 20], &[(0, [9; 32])]).unwrap(), Some(miknah_chain::fate::Fate::Unused { nonce: 0 }));
    });
    assert_eq!(other.count("eth_getTransactionReceipt"), 0);
    let n = net(&[&other], None);
    assert_eq!(within(&home(), &n, || view::height(&n)).unwrap_err().name(), "E_CHAIN_WRONG");
}

#[test]
fn a_page_draws_from_its_book_and_asks_no_node() {
    no_waits();
    let w = Arc::new(world(200, 60));
    let (a, b) = (Node::open(&w, Manner::node(50)), Node::open(&w, Manner::node(50)));
    let n = net(&[&a, &b], None);
    let draw = |r: &Arc<book::Recall>| book::within(r, || view::height(&n).and_then(|(at, _)| status(&n, at)).map(|(v, _)| v));
    let store = within(&home(), &n, || book::read_again(&n, &[], 1)).unwrap();
    let page = book::Recall::over(Arc::new(store));
    let asked = a.asks().len();
    assert_eq!(draw(&page).unwrap_err().name(), "E_CHAIN_UNREAD");
    let wanted = page.take_wanted();
    assert_eq!((wanted.len(), a.asks().len()), (1, asked), "what the book lacks is wanted, not asked");
    let page = book::Recall::over(Arc::new(within(&home(), &n, || book::read_again(&n, &wanted, 2)).unwrap()));
    assert_eq!(draw(&page).unwrap(), word(3));
    assert!(!page.missed());
    a.change(|m| m.head = 70);
    b.change(|m| m.head = 70);
    let page = book::Recall::over(Arc::new(within(&home(), &n, || book::read_again(&n, &wanted, 3)).unwrap()));
    assert_eq!(draw(&page).unwrap(), word(4), "the next trip answers the same question at the new height");
    assert!(book::within(&page, || logs::of_instance(&n, INSTANCE, 1, Upto::Latest)).is_err(), "a page never goes out");
}

#[test]
fn a_batch_asked_ahead_answers_the_reads_that_follow_it() {
    no_waits();
    let w = Arc::new(world(200, 60));
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let n = net(&[&a, &b], None);
    within(&home(), &n, || {
        let (at, _) = view::height(&n).unwrap();
        let addrs = [INSTANCE.to_string()];
        view::together(&n, || {
            view::ahead_codes(&n, &addrs, at);
            view::ahead_balances(&n, &addrs, at);
            view::ahead_calls(&n, None, &[(INSTANCE.into(), STATUS.into())], at);
        });
        let (calls, codes, balances) = (a.count("eth_call"), a.count("eth_getCode"), a.count("eth_getBalance"));
        assert_eq!((calls, codes, balances), (1, 1, 1), "one trip carries the three");
        assert_eq!(status(&n, at).unwrap().0, word(4));
        assert_eq!(view::code(&n, INSTANCE, at).unwrap().0.len(), 2);
        assert_eq!(view::balance(&n, INSTANCE, at).unwrap().1.agreement, Agreement::Agreed);
        assert_eq!((a.count("eth_call"), a.count("eth_getCode"), a.count("eth_getBalance")), (1, 1, 1), "victim: one who waits a round trip for each cell of a page");
        assert_eq!(view::call_from(&n, KEY, INSTANCE, STATUS, at).unwrap().0, word(4));
    });
}

#[test]
fn fees_are_read_and_the_block_after_the_floors_is_where_lists_begin() {
    no_waits();
    let panel = miknah_literals::constants::PANEL;
    let mut w = world(200, 60);
    w.code.push((panel.into(), "0x6003".into()));
    w.logs = vec![log(9, panel, &[topic(lit::EVENT_ENGAGED), of_key(KEY), of_key(INSTANCE)], 1), log(12, panel, &[topic(lit::EVENT_ENGAGED), of_key(INSTANCE), of_key(KEY)], 1)];
    let w = Arc::new(w);
    let (a, b, index) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)), Node::open(&w, Manner::index(100)));
    let n = net(&[&a, &b], Some(&index));
    within(&home(), &n, || {
        let (rows, _) = logs::engaged_under(&n, KEY, Upto::Latest).unwrap();
        assert_eq!(blocks(&rows), [9], "the contracts a judge sits on, and no other judge's");
        assert!(send::suggested_fees(&n).unwrap().max_fee > 0);
        assert!(view::base_fee(&n).is_some());
        assert_eq!(view::chain_guard(&n, CHAIN).unwrap().0, CHAIN);
        assert_eq!(view::chain_guard(&n, 5).unwrap_err().name(), "E_CHAIN_WRONG");
    });
}

#[test]
fn a_chain_no_one_added_and_a_proxy_no_one_can_read_are_refused_by_name() {
    use miknah_chain::nodes::{choice_of, choice_word, net_of, preset_indexes};
    let s = settings(&["http://127.0.0.1:1"], &[], (1, 1));
    assert_eq!(net_of(&s, 5).unwrap_err().name(), "E_CHAIN_USAGE");
    assert!(net_of(&settings(&["ftp://x"], &[], (1, 1)), CHAIN).is_err());
    for said in ["system", "none", "socks5://127.0.0.1:9050"] {
        assert_eq!(choice_word(&choice_of(said).unwrap()), said);
    }
    let f = choice_of("http://user name:secret@h:1").unwrap_err();
    assert!(!f.detail().contains("secret"), "victim: one whose proxy password is in a log: {f:?}");
    assert!(preset_indexes(8453, &["http://127.0.0.1:8545".into()]).is_empty(), "a test chain of one's own takes no public index");
}

#[test]
fn an_action_is_opened_once_and_the_chains_are_read_side_by_side() {
    no_waits();
    let w = Arc::new(world(200, 60));
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let n = net(&[&a, &b], None);
    let h = home();
    act::entry(&h, std::slice::from_ref(&n), || {
        assert_eq!(view::height(&n).unwrap().0, 100);
        let got = act::side_by_side(vec![1u64, 2, 3], { let n = n.clone(); move |_| view::height(&n).map(|(at, _)| at) });
        assert!(got.into_iter().all(|x| x.unwrap() == 100));
        let got = act::each_chain(vec![(n.clone(), ())], None, |n, ()| view::height(&n).map(|(at, _)| at), |_, _| {});
        assert!(matches!(got.as_slice(), [(CHAIN, miknah_chain::endpoints::Got::Read(100))]));
        let (x, y) = act::both({ let n = n.clone(); move || view::height(&n).unwrap().0 }, || 7);
        assert_eq!((x, y), (100, 7));
    });
    assert_eq!(a.count("eth_blockNumber"), 1, "one action reads the head once");
}
