use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use fakenode::{hex, keccak, Log, Manner, Node, World};
use miknah_chain::nodes::net_of;
use miknah_chain::settled::{Keep, Unkept};
use miknah_chain::{act, deploy, ChainSettings, Home, Net, NetSettings};
use miknah_literals::constants as k7;
use miknah_literals::literals as lit;
use miknah_scan::consents::{checked_through, watch, OwnPaper, Verdict, Watched, Way};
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

#[derive(Default)]
struct Memory(Mutex<BTreeMap<String, Vec<u8>>>);

impl Keep for Memory {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(part).cloned()
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
        Ok(())
    }
}

fn home(k: Option<&Arc<Memory>>) -> Home {
    miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    Home::new(std::env::temp_dir(), k.map(|k| k.clone() as Arc<dyn Keep>), vec![])
}

fn sweep(n: &Net, at: u64) -> miknah_scan::fault::R<Sweep> {
    let h = home(None);
    let _act = act::open(&h, std::slice::from_ref(n));
    by_keys(&h, n, Party::Paying, &[KEY.to_string()], &[], at)
}

#[test]
fn no_contract_is_said_only_when_the_index_and_the_nodes_both_say_so() {
    let mut w = world(CHAIN, 100);
    let bare = Arc::new(w.clone());
    w.logs = vec![opened(1, &place(1), 40)];
    let w = Arc::new(w);
    let two = |w: &Arc<World>| [Node::open(w, Manner::node(100)), Node::open(w, Manner::node(100))];
    let said = |nodes: &[Node; 2], index: &Node| sweep(&net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[&index.url], 1), 100);

    let (nodes, index) = (two(&bare), Node::open(&bare, Manner::index(100)));
    let s = said(&nodes, &index).unwrap();
    assert_eq!((s.contracts.len(), s.said), (0, Said::Nothing));
    assert!(nodes[0].count("eth_getLogs") > 0, "the nodes were asked for themselves");

    let (nodes, index) = (two(&w), Node::open(&w, Manner { withholds: vec![0], ..Manner::index(100) }));
    let s = said(&nodes, &index).unwrap();
    assert_eq!((s.contracts.len(), s.said), (1, Said::Found), "victim: one told he has no contract because the index held it back");

    let index = Node::open(&bare, Manner::index(100));
    let shut = two(&bare);
    shut.iter().for_each(|n| n.change(|m| m.refuses_logs = Some("please specify an address in your request")));
    assert_eq!(said(&shut, &index).unwrap().said, Said::NotFound, "victim: one told there is none where nobody could look");

    let (nodes, index) = (two(&w), Node::open(&w, Manner { refuses_logs: Some("over capacity"), ..Manner::index(100) }));
    let f = said(&nodes, &index).unwrap_err();
    assert_eq!(f.name(), "E_CHAIN_LOG_INDEX");
    assert_eq!(nodes[0].count("eth_getLogs"), 0, "an unanswered index is not made up for by the nodes");

    let index = Node::open(&w, Manner::index(100));
    let cut = two(&w);
    cut.iter().for_each(|n| n.change(|m| m.max_span = Some(10)));
    assert_eq!(said(&cut, &index).unwrap().contracts.len(), 1);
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
    let h = home(None);
    let _act = act::open(&h, &nets);
    let d = discover(&h, &nets, Party::Paying, &[KEY.to_string()], &[]);
    assert_eq!((d.contracts.len(), d.unscanned.len(), d.unscanned[0].0), (1, 1, 31_338));
    assert!(!d.nothing());
    let d = discover(&h, &nets[..1], Party::Paying, &[KEY.to_string()], &[]);
    assert!(d.contracts.is_empty() && !d.nothing(), "victim: one told he owes nothing while his chain was never read");
}

fn consented(digest: u8, block: u64) -> Log {
    Log { block, address: logic(), topics: vec![event(lit::EVENT_CONSENTED), of_key(KEY), hex(&[digest; 32])], data: "0x".into() }
}

fn held(rows: &[(u8, bool, bool)]) -> Consents {
    let row = |(d, own, acknowledged): &(u8, bool, bool)| Consent { chain: CHAIN, digest: hex(&[*d; 32]), at: 1, own: *own, document: None, acknowledged: *acknowledged };
    Consents { rows: rows.iter().map(row).collect() }
}

fn look(h: &Home, n: &Net, held: &Consents, at: u64) -> Watched {
    let _act = act::open(h, std::slice::from_ref(n));
    let papers = [OwnPaper { contract: "31337-a".into(), paper: Paper::Offer, digest: [7; 32] }];
    watch(h, n, &[KEY.to_string()], held, &papers, n.standard_from(), at).unwrap()
}

#[test]
fn a_consent_one_way_keeps_back_the_other_way_tells() {
    let mut w = world(CHAIN, 200);
    w.logs = vec![consented(6, 20), consented(7, 30)];
    let w = Arc::new(w);
    let nodes = [Node::open(&w, Manner::node(200)), Node::open(&w, Manner::node(200))];
    let index = Node::open(&w, Manner { withholds: vec![1], ..Manner::index(200) });
    let n = net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[&index.url], 1);
    let h = home(None);

    let got = look(&h, &n, &held(&[(6, true, false)]), 200);
    assert_eq!((got.rows.len(), got.strange.len(), &got.verdict), (2, 1, &Verdict::Strange), "victim: one whose stolen key registered a consent the index held back");
    assert_eq!(got.strange[0].paper, Some(("31337-a".to_string(), Paper::Offer)), "which paper it answers is said, so it can be acknowledged");
    let got = look(&h, &n, &held(&[(6, true, false), (7, false, true)]), 200);
    assert_eq!(got.verdict, Verdict::Clear, "both ways answered, and each is this machine's own or acknowledged");
    let got = look(&h, &n, &held(&[(6, true, false), (7, false, false)]), 200);
    assert_eq!(got.verdict, Verdict::Strange, "a row that is merely known of is not acknowledged");

    index.change(|m| m.refuses_logs = Some("over capacity"));
    let got = look(&h, &n, &held(&[(6, true, false), (7, true, false)]), 200);
    assert_eq!(got.verdict, Verdict::Unsettled { missing: vec![Way::Index], through: Some(200) });
    index.change(|m| m.refuses_logs = None);
    nodes.iter().for_each(|x| x.change(|m| m.refuses_logs = Some("logs are off")));
    let got = look(&h, &n, &held(&[(6, true, false), (7, true, false)]), 200);
    assert_eq!(got.verdict, Verdict::Unsettled { missing: vec![Way::Nodes], through: None });
}

#[test]
fn a_long_walk_is_done_in_parts_and_goes_on_from_where_it_was_cut() {
    let top = 300_000;
    let mut w = world(CHAIN, top);
    w.logs = vec![consented(6, 50), consented(7, top - 100)];
    let w = Arc::new(w);
    let nodes = [Node::open(&w, Manner { max_span: Some(10_000), ..Manner::node(top) }), Node::open(&w, Manner { max_span: Some(10_000), ..Manner::node(top) })];
    let index = Node::open(&w, Manner::index(top));
    let n = net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[&index.url], 1);
    let memory = Arc::new(Memory::default());
    let own = held(&[(6, true, false), (7, true, false)]);

    let first = look(&home(Some(&memory)), &n, &own, top);
    let Verdict::Unsettled { missing, through: Some(b) } = first.verdict.clone() else { panic!("{:?}", first.verdict) };
    assert!(missing == [Way::Nodes] && b < top, "{b}");
    let h = home(Some(&memory));
    let at = {
        let _act = act::open(&h, std::slice::from_ref(&n));
        checked_through(&n, &first).unwrap()
    };
    assert_eq!(at, Some(1_800_000_000 + 12 * b), "checked up to a second that can be shown; victim: one told there is none while half the chain is unread");
    let before = nodes[0].asks().len();
    let mut last = look(&h, &n, &own, top);
    let lowest = nodes[0].asks()[before..].iter().filter(|(m, _)| m == "eth_getLogs").filter_map(|(_, p)| u64::from_str_radix(p[0]["fromBlock"].as_str()?.trim_start_matches("0x"), 16).ok()).min();
    assert!(lowest.is_some_and(|x| x > 1_000), "the second pass starts where the first ended: {lowest:?}");
    for _ in 0..4 {
        if last.verdict == Verdict::Clear {
            break;
        }
        last = look(&h, &n, &own, top);
    }
    assert_eq!((last.verdict, last.rows.len()), (Verdict::Clear, 2));
}

const WALKER: &str = "MIKNAH_TEST_WALKER";

struct OnDisk {
    dir: std::path::PathBuf,
    stops_at: usize,
    saved: std::sync::atomic::AtomicUsize,
}

impl OnDisk {
    fn at(dir: &std::path::Path, stops_at: usize) -> Home {
        miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let k = OnDisk { dir: dir.to_path_buf(), stops_at, saved: Default::default() };
        Home::new(std::env::temp_dir(), Some(Arc::new(k)), vec![])
    }

    fn logs(&self) -> miknah_chain::kept::Logs<miknah_chain::kept::Plain> {
        miknah_chain::kept::Logs(miknah_chain::kept::Plain(self.dir.clone()))
    }
}

impl Keep for OnDisk {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.logs().load(part)
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        if part.starts_with("walk") && self.saved.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1 == self.stops_at {
            println!("\nSTANDS");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        self.logs().save(part, plain)
    }
}

fn from_blocks(n: &Node, since: usize) -> Vec<u64> {
    n.asks()[since..].iter().filter(|(m, _)| m == "eth_getLogs").filter_map(|(_, p)| u64::from_str_radix(p[0]["fromBlock"].as_str()?.trim_start_matches("0x"), 16).ok()).collect()
}

#[test]
fn a_walk_killed_part_way_goes_on_from_the_block_it_had_kept() {
    let top = 300_000;
    let own = held(&[(6, true, false), (7, true, false)]);
    if let Ok(v) = std::env::var(WALKER) {
        let v: Vec<&str> = v.split('|').collect();
        let (h, n) = (OnDisk::at(v[0].as_ref(), v[4].parse().unwrap()), net(CHAIN, &v[1..3], &v[3..4], 1));
        for _ in 0..8 {
            look(&h, &n, &own, top);
        }
        println!("\nENDED");
        return;
    }
    let mut w = world(CHAIN, top);
    w.logs = vec![consented(6, 50), consented(7, top - 100)];
    let w = Arc::new(w);
    let narrow = || Node::open(&w, Manner { max_span: Some(10_000), ..Manner::node(top) });
    for stops_at in [1, 2] {
        let (nodes, index) = ([narrow(), narrow()], Node::open(&w, Manner::index(top)));
        let dir = std::env::temp_dir().join(format!("miknah-scan-test-walk-{stops_at}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let args = [dir.display().to_string(), nodes[0].url.clone(), nodes[1].url.clone(), index.url.clone(), stops_at.to_string()].join("|");
        let mut c = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "a_walk_killed_part_way_goes_on_from_the_block_it_had_kept", "--nocapture"])
            .env(WALKER, args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut said = std::io::BufReader::new(c.stdout.take().unwrap());
        let mut line = String::new();
        while line != "STANDS\n" {
            line.clear();
            assert_ne!(std::io::BufRead::read_line(&mut said, &mut line).unwrap(), 0, "it never got that far");
        }
        c.kill().unwrap();
        assert!(!c.wait().unwrap().success());
        let kept = |d: &std::path::Path| -> Option<u64> {
            let k = miknah_chain::kept::Logs(miknah_chain::kept::Plain(d.to_path_buf()));
            k.parts().iter().filter(|p| p.starts_with("walk")).find_map(|p| serde_json::from_slice::<serde_json::Value>(&k.load(p)?).ok()?["through"].as_u64())
        };
        let through = kept(&dir);
        assert_eq!(through.is_some(), stops_at == 2, "what was kept before the kill, and only that: {through:?}");
        let since = nodes[0].asks().len();
        let n = net(CHAIN, &[&nodes[0].url, &nodes[1].url], &[&index.url], 1);
        let h = OnDisk::at(&dir, usize::MAX);
        let mut last = look(&h, &n, &own, top);
        assert_eq!(from_blocks(&nodes[0], since).into_iter().min(), Some(through.map_or(1, |t| t + 1)), "victim: one whose machine goes off each evening and whose check begins at the first block again each morning");
        for _ in 0..8 {
            if last.verdict == Verdict::Clear {
                break;
            }
            last = look(&h, &n, &own, top);
        }
        assert_eq!((last.verdict, last.rows.len()), (Verdict::Clear, 2), "nothing was lost with the process");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
