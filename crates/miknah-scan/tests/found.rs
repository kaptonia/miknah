use std::sync::Arc;

use fakenode::{hex, keccak, Log, Manner, Node, World};
use miknah_chain::nodes::net_of;
use miknah_chain::{act, deploy, ChainSettings, Home, Net, NetSettings};
use miknah_literals::constants as k7;
use miknah_literals::literals as lit;
use miknah_scan::consents::{watch, OwnPaper, Verdict, Watched};
use miknah_scan::scan::{by_keys, discover, Said, Sweep};
use miknah_standard::consent::Paper;
use miknah_store::consents::{Consent, Consents};
use miknah_terms::derive::{instance_of, runtime, Party};

const CHAIN: u64 = 31_337;
const KEY: &str = "0x1111111111111111111111111111111111111111";
const OTHER: &str = "0x2222222222222222222222222222222222222222";

fn logic() -> String {
    k7::LOGIC.to_ascii_lowercase()
}

fn of_key(key: &str) -> String {
    format!("0x{}{}", "0".repeat(24), &key[2..])
}

fn event(sig: &str) -> String {
    hex(&keccak(sig.as_bytes()))
}

fn opened(id: u8, address: &str, block: u64) -> Log {
    Log { block, address: address.into(), topics: vec![event(lit::EVENT_OPENED), hex(&[id; 32]), of_key(OTHER), of_key(KEY)], data: format!("0x{:064x}{}", 0, "05".repeat(32)) }
}

fn place(id: u8) -> String {
    instance_of(&logic(), &[id; 32])
}

fn world(chain: u64, top: u64) -> World {
    let mut w = World::new(chain, top);
    let ours = hex(&runtime(&logic()));
    w.code = vec![(place(1), ours.clone()), (place(2), ours.clone()), (OTHER.into(), "0x6001".into()), (KEY.into(), ours), (logic(), "0x6002".into())];
    w
}

fn net(chain: u64, nodes: &[&str], indexes: &[&str], from: u64) -> Net {
    let all = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
    let row = ChainSettings { chain, nodes: all(nodes), indexes: all(indexes), block_ms: None, floors: Some(deploy::Floors { standard: from, panel: from }) };
    net_of(&NetSettings { chains: vec![row], proxy: None }, chain).unwrap()
}

fn home() -> Home {
    miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    Home::new(std::env::temp_dir(), None, vec![])
}

fn sweep(n: &Net, at: u64) -> miknah_scan::fault::R<Sweep> {
    let h = home();
    let _act = act::open(&h, std::slice::from_ref(n));
    by_keys(n, Party::Paying, &[KEY.to_string()], &[], at)
}

#[test]
fn no_contract_is_said_once_the_index_has_answered_and_only_then() {
    let mut w = world(CHAIN, 100);
    let bare = Arc::new(w.clone());
    w.logs = vec![opened(1, &place(1), 40)];
    let w = Arc::new(w);
    let two = |w: &Arc<World>| [Node::open(w, Manner::node(100)), Node::open(w, Manner::node(100))];
    let said = |nodes: &[Node; 2], index: Option<&Node>| sweep(&net(CHAIN, &[&nodes[0].url, &nodes[1].url], &index.map(|i| i.url.as_str()).into_iter().collect::<Vec<_>>(), 1), 100);
    let walked = |nodes: &[Node; 2]| {
        let logs = nodes.iter().flat_map(Node::asks).filter(|(m, _)| m == "eth_getLogs").map(|(_, p)| p[0]["address"].to_string().to_ascii_lowercase());
        logs.filter(|at| !at.contains(&k7::SUCCESSION_BOOK.to_ascii_lowercase())).count()
    };

    let index = Node::open(&bare, Manner::index(100));
    let shut = two(&bare);
    shut.iter().for_each(|n| n.change(|m| m.refuses_logs = Some("please specify an address in your request")));
    let s = said(&shut, Some(&index)).unwrap();
    assert_eq!((s.contracts.len(), s.said, s.agreement), (0, Said::Nothing, miknah_chain::Agreement::Agreed), "victim: one with a new home, told on every chain that it could not be read");
    assert_eq!(walked(&shut), 0, "the index has answered the whole of it, and no node is asked again");

    let nodes = two(&w);
    let index = Node::open(&w, Manner { refuses_logs: Some("over capacity"), ..Manner::index(100) });
    assert_eq!(said(&nodes, Some(&index)).unwrap_err().name(), "E_CHAIN_LOG_INDEX", "victim: one told there is none where the index did not answer");
    let index = Node::open(&w, Manner::index(30));
    assert_eq!(said(&nodes, Some(&index)).unwrap_err().name(), "E_CHAIN_LOG_INDEX", "victim: one told there is none by an index that has not come to his block");
    assert_eq!(walked(&nodes), 0, "an unanswered index is not made up for by the nodes");

    assert_eq!(said(&two(&bare), None).unwrap().said, Said::Nothing, "a chain with no index is read from its nodes");
    let one = two(&bare);
    one[1].change(|m| m.refuses_logs = Some("logs are off"));
    assert_eq!(said(&one, None).unwrap().said, Said::NotFound, "victim: one told there is none on the word of a single node");
}

#[test]
fn an_event_from_another_contract_is_dropped_and_counted() {
    let mut w = world(CHAIN, 100);
    w.logs = vec![opened(1, &place(1), 40), opened(2, OTHER, 41), opened(3, KEY, 42), opened(2, &place(2), 43)];
    let w = Arc::new(w);
    let nodes = [Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100))];
    let s = sweep(&net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[], 1), 100).unwrap();
    assert_eq!(s.contracts.iter().map(|o| (o.instance.clone(), o.block)).collect::<Vec<_>>(), [(place(1), 40), (place(2), 43)]);
    assert_eq!(s.foreign, 2, "other code, and the standard's code at an address the number does not give: victim: one who pays a contract somebody else wrote");
}

#[test]
fn a_chain_that_cannot_be_read_does_not_hide_the_others() {
    let mut w = world(CHAIN, 100);
    w.logs = vec![opened(1, &place(1), 40)];
    let w = Arc::new(w);
    let nodes = [Node::open(&w, Manner::node(100)), Node::open(&w, Manner::node(100))];
    let nets = [net(31_338, &["http://127.0.0.1:9"], &[], 1), net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[], 1)];
    let h = home();
    let _act = act::open(&h, &nets);
    let d = discover(&nets, Party::Paying, &[KEY.to_string()], &[]);
    assert_eq!((d.contracts.len(), d.unscanned.len(), d.unscanned[0].0), (1, 1, 31_338));
    assert!(!d.nothing());
    let d = discover(&nets[..1], Party::Paying, &[KEY.to_string()], &[]);
    assert!(d.contracts.is_empty() && !d.nothing(), "victim: one told he owes nothing while his chain was never read");
}

fn consented(digest: u8, block: u64) -> Log {
    Log { block, address: logic(), topics: vec![event(lit::EVENT_CONSENTED), of_key(KEY), hex(&[digest; 32])], data: "0x".into() }
}

fn held(rows: &[(u8, bool, bool)]) -> Consents {
    let row = |(d, own, acknowledged): &(u8, bool, bool)| Consent { chain: CHAIN, digest: hex(&[*d; 32]), at: 1, own: *own, document: None, acknowledged: *acknowledged };
    Consents { rows: rows.iter().map(row).collect() }
}

fn look(n: &Net, held: &Consents, at: u64) -> Watched {
    let h = home();
    let _act = act::open(&h, std::slice::from_ref(n));
    let papers = [OwnPaper { contract: "31337-a".into(), paper: Paper::Offer, digest: [7; 32] }];
    watch(n, &[KEY.to_string()], held, &papers, n.standard_from(), at).unwrap()
}

#[test]
fn a_registration_this_machine_did_not_send_is_strange_and_an_index_that_did_not_answer_is_no_no() {
    let mut w = world(CHAIN, 200);
    w.logs = vec![consented(6, 20), consented(7, 30)];
    let w = Arc::new(w);
    let nodes = [Node::open(&w, Manner::node(200)), Node::open(&w, Manner::node(200))];
    let index = Node::open(&w, Manner::index(200));
    let n = net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[&index.url], 1);

    let got = look(&n, &held(&[(6, true, false)]), 200);
    assert_eq!((got.rows.len(), got.strange.len(), got.verdict), (2, 1, Verdict::Strange), "victim: one whose stolen key registered a consent");
    assert_eq!(got.strange[0].paper, Some(("31337-a".to_string(), Paper::Offer)), "which paper it answers is said, so it can be acknowledged");
    assert_eq!(look(&n, &held(&[(6, true, false), (7, false, true)]), 200).verdict, Verdict::Clear, "each is this machine's own or acknowledged");
    assert_eq!(look(&n, &held(&[(6, true, false), (7, false, false)]), 200).verdict, Verdict::Strange, "a row that is merely known of is not acknowledged");
    assert_eq!(nodes.iter().map(|x| x.count("eth_getLogs")).sum::<usize>(), 0, "no node is asked the same again");

    index.change(|m| m.refuses_logs = Some("over capacity"));
    let got = look(&n, &held(&[(6, true, false), (7, true, false)]), 200);
    assert_eq!((got.verdict, got.read.unwrap_err().name(), got.rows.len()), (Verdict::Unread, "E_CHAIN_LOG_INDEX".to_string(), 0), "victim: one told nobody used his key where nobody looked");
}
