use fakenode::{hex, keccak, quantity, Log, Manner, Node, View, World};
use std::sync::Arc;
use zikaron::json::Value;
use zikaron_anchor::{action, patience, scan};
use zikaron_send::node::{self, Endpoint, IndexTable};

const CHAIN: u64 = 31_337;
const INSTANCE: &str = "0x00000000000000000000000000000000000000c1";
const STATUS: &str = "0x200d2ed2";
const KEY: [u8; 32] = [0x11; 32];

fn word(n: u64) -> String {
    format!("0x{n:064x}")
}

fn topic(name: &str) -> [u8; 32] {
    keccak(name.as_bytes())
}

fn log(block: u64, what: &str, data: u64) -> Log {
    Log { block, address: INSTANCE.into(), topics: vec![hex(&topic(what)), hex(&KEY)], data: word(data) }
}

fn world(top: u64, settles_at: u64) -> World {
    let mut w = World::new(CHAIN, top);
    w.code = vec![(INSTANCE.into(), "0x6001".into())];
    w.views = [(0, 3), (settles_at, 4)].iter().map(|(b, n)| View { to: INSTANCE.into(), data: STATUS.into(), from_block: *b, says: Ok(word(*n)) }).collect();
    w
}

fn eps(nodes: &[&Node]) -> Vec<Endpoint> {
    nodes.iter().map(|n| Endpoint::at(CHAIN, n.url.as_str())).collect()
}

fn settled_at(eps: &[Endpoint], block: u64) -> Result<(String, bool), String> {
    let q = Value::Arr(vec![Value::Obj(vec![("to".into(), Value::Str(INSTANCE.into())), ("data".into(), Value::Str(STATUS.into()))]), Value::Str(quantity(block))]);
    node::ask_call(eps, "eth_call", &q).map(|r| (r.value.as_str().unwrap_or("").to_string(), r.single_source)).map_err(|(t, _)| format!("{t:?}"))
}

fn first_head_wins(nodes: &[&Node]) -> u64 {
    nodes.iter().map(|n| n.head()).max().unwrap()
}

fn filter(address: bool, what: &str) -> scan::LogFilter {
    let mut a = [0u8; 20];
    a[19] = 0xc1;
    scan::LogFilter { addresses: if address { vec![a] } else { vec![] }, topics: vec![scan::Topic::One(topic(what)), scan::Topic::One(KEY)] }
}

fn logs_by(nodes: &[&Node], index: Option<&Node>, f: &scan::LogFilter, from: u64, to: u64) -> scan::AgreedLogs {
    let _a = action::open(None);
    node::read_index_table(IndexTable { nodes: index.iter().map(|i| (CHAIN, i.url.clone())).collect(), seeded: vec![] });
    let opened = nodes.iter().map(|n| node::endpoint_at(&n.url).unwrap()).collect();
    scan::logs_agreed(opened, CHAIN, f, from, to)
}

fn asked_once(n: &Node, from: u64, to: u64) -> Result<usize, String> {
    let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"eth_getLogs\",\"params\":[{{\"address\":\"{INSTANCE}\",\"fromBlock\":\"{}\",\"toBlock\":\"{}\"}}]}}", quantity(from), quantity(to));
    let v = post(&n.url, &body);
    v["result"].as_array().map(Vec::len).ok_or_else(|| v["error"]["message"].as_str().unwrap_or("").to_string())
}

fn post(url: &str, body: &str) -> serde_json::Value {
    use std::io::{Read, Write};
    let host = url.trim_start_matches("http://");
    let mut s = std::net::TcpStream::connect(host).unwrap();
    write!(s, "POST / HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    let mut all = String::new();
    s.read_to_string(&mut all).unwrap();
    serde_json::from_str(all.split_once("\r\n\r\n").unwrap().1).unwrap()
}

#[test]
fn form_one_two_nodes_two_blocks_apart() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let w = Arc::new(world(400, 99));
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(98)));
    let e = eps(&[&a, &b]);
    let _act = action::open(None);
    let (head, places) = node::head_block(&e, CHAIN).unwrap();
    assert_eq!((head, places), (98, 2));
    assert_eq!(settled_at(&e, head).unwrap(), (word(3), false));
    assert!(b.highest_asked().unwrap_or(0) <= 98, "the node behind is asked for no block it has not reached");

    let sick = first_head_wins(&[&a, &b]);
    let r = settled_at(&e, sick);
    assert!(!matches!(r, Ok((_, false))), "a reader pinned at the higher head reads one source or none, and is caught: {r:?}");

    drop(_act);
    let far = Node::open(&w, Manner::node(300));
    let _act = action::open(None);
    let r = node::head_block(&eps(&[&far, &b]), CHAIN);
    assert!(format!("{r:?}").contains("Behind") || matches!(r, Ok((98, 1) | (300, 1))), "a node two hundred blocks behind is named: {r:?}");
}

#[test]
fn form_two_and_three_a_write_is_read_after_it() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let w = Arc::new(world(400, 51));
    let open = |head, step| Node::open(&w, Manner { step, ..Manner::node(head) });
    let (a, b) = (open(50, 1), open(50, 1));
    let e = eps(&[&a, &b]);
    {
        let _act = action::open(None);
        for x in &e {
            action::landed(x.url.for_transport(), 51);
        }
        let (head, _) = node::head_block(&e, CHAIN).unwrap();
        assert!(head >= 51, "the read waits until the nodes hold the block written: {head}");
        assert_eq!(settled_at(&e, head).unwrap().0, word(4));
    }

    let (a, b) = (open(50, 0), open(50, 0));
    let e = eps(&[&a, &b]);
    {
        let _act = action::open(None);
        let (head, _) = node::head_block(&e, CHAIN).unwrap();
        assert_eq!(settled_at(&e, head).unwrap().0, word(3), "a reader with no floor, in another process, answers the state before its own write, and is caught");
    }
    let _act = action::open(None);
    for x in &e {
        action::landed(x.url.for_transport(), 51);
    }
    assert!(node::head_block(&e, CHAIN).is_err(), "nodes that never reach the floor are an unread chain, never the old state");
}

#[test]
fn form_four_the_index_lags_then_catches_up() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let mut w = world(400, 1);
    w.logs = vec![log(20, "Opened", 1), log(95, "Opened", 2)];
    let w = Arc::new(w);
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let index = Node::open(&w, Manner { step: 5, ..Manner::index(90) });
    let r = logs_by(&[&a, &b], Some(&index), &filter(false, "Opened"), 0, 100);
    assert!(r.agreed && r.by_index, "{r:?}");
    assert_eq!(r.logs.len(), 2, "an index that catches up is waited for");

    let stuck = Node::open(&w, Manner::index(90));
    let r = logs_by(&[&a, &b], Some(&stuck), &filter(false, "Opened"), 0, 100);
    assert!(!r.agreed, "an index that stands still leaves the read unread: {r:?}");
    let r = logs_by(&[&a, &b], Some(&stuck), &filter(true, "Opened"), 0, 100);
    assert_eq!((r.agreed, r.logs.len()), (true, 2), "with an address the stretch past the index's head is asked of the nodes: {r:?}");

    let sick = asked_once(&stuck, 0, 100).unwrap();
    assert_eq!(sick, 1, "a reader that takes the index's answer as whole loses block 95, and is caught");
}

#[test]
fn form_five_a_node_refuses_a_wide_range() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let mut w = world(9_100, 1);
    w.logs = [10, 1_500, 4_000, 8_999].iter().enumerate().map(|(i, b)| log(*b, "PeriodPaid", i as u64)).collect();
    let w = Arc::new(w);
    let m = || Manner { max_span: Some(1_000), ..Manner::node(9_000) };
    let (a, b) = (Node::open(&w, m()), Node::open(&w, m()));
    let r = logs_by(&[&a, &b], None, &filter(true, "PeriodPaid"), 1, 9_000);
    let blocks: Vec<u64> = r.logs.iter().filter_map(zikaron_anchor::settled::block_of).collect();
    assert_eq!(blocks, vec![10, 1_500, 4_000, 8_999], "every stretch is asked, in order");
    assert!(r.answered >= 1 && r.refused.is_empty(), "a range every node refuses is cut and read whole from the first that finishes, marked as one source: {r:?}");

    assert!(asked_once(&a, 1, 9_000).unwrap_err().contains("narrow the block range"));
    assert_eq!(asked_once(&a, 1, 1_000).unwrap(), 1, "a reader that keeps the first stretch loses the rest, and is caught");
}

#[test]
fn an_index_that_withholds_or_invents() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let mut w = world(200, 1);
    w.logs = vec![log(20, "Consented", 1), log(30, "Consented", 2)];
    let w = Arc::new(w);
    let (a, b) = (Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100)));
    let f = filter(true, "Consented");
    let short = Node::open(&w, Manner { withholds: vec![1], ..Manner::index(100) });
    let by_index = logs_by(&[&a, &b], Some(&short), &f, 0, 100);
    assert_eq!((by_index.by_index, by_index.logs.len()), (true, 1), "a reader of the index alone misses the consent withheld, and is caught");
    assert_eq!(logs_by(&[&a, &b], None, &f, 0, 100).logs.len(), 2, "the way by the nodes lists it");

    let false_one = Node::open(&w, Manner { invents: vec![log(40, "Consented", 9)], ..Manner::index(100) });
    let r = logs_by(&[&a, &b], Some(&false_one), &f, 0, 100);
    assert_eq!((r.by_index, r.logs.len()), (false, 2), "a log no receipt carries throws the index out: {r:?}");
    let q = post(&false_one.url, &format!("{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"eth_getLogs\",\"params\":[{{\"address\":\"{INSTANCE}\",\"fromBlock\":\"0x0\",\"toBlock\":\"0x64\"}}]}}"));
    assert_eq!(q["result"].as_array().unwrap().len(), 3, "a reader that checks no receipt counts the invented log, and is caught");
}

#[test]
fn a_node_without_traces_says_so() {
    patience::set_waits(Some(std::time::Duration::ZERO));
    let w = Arc::new(world(200, 1));
    let tx = format!("0x{}", "ab".repeat(32));
    let traced = Node::open(&w, Manner { traces: vec![(tx.clone(), serde_json::json!({ "type": "CALL" }))], ..Manner::node(100) });
    let bare = Node::open(&w, Manner { lacks: vec!["debug_traceTransaction", "trace_transaction"], ..Manner::node(100) });
    let ask = |n: &Node| {
        let mut ep = node::endpoint_at(&n.url).unwrap();
        patience::ask(ep.as_mut(), "debug_traceTransaction", &Value::Arr(vec![Value::Str(tx.clone())]))
    };
    assert!(ask(&traced).is_ok());
    let e = ask(&bare).unwrap_err();
    assert!(patience::lacks_the_method("debug_traceTransaction", &e), "{e:?}");
}
