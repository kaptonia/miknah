use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use galeed::cryptox::{self, Privkey};
use galeed::hexform;
use galeed::json;
use miknah_chain::nodes::net_of;
use miknah_chain::settled::{Keep, Unkept};
use miknah_chain::{act, ChainSettings, Home, Net, NetSettings};
use miknah_galeed::Value;
use miknah_scan::fast;
use miknah_scan::ledger::{basis_of, read, read_over, Emitter, Window};

const CHAIN: u64 = 31_337;
const REGISTRY: &str = "0x00000000000000000000000000000000000000aa";

fn hx(b: &[u8]) -> String {
    format!("0x{}", b.iter().map(|x| format!("{x:02x}")).collect::<String>())
}

fn qty(n: &[u8]) -> String {
    let t: Vec<u8> = n.iter().copied().skip_while(|b| *b == 0).collect();
    if t.is_empty() { "0x0".into() } else { format!("0x{}", hx(&t)[2..].trim_start_matches('0')) }
}

fn rlp_bytes(b: &[u8]) -> Vec<u8> {
    match b.len() {
        1 if b[0] < 0x80 => b.to_vec(),
        n if n < 56 => [vec![0x80 + n as u8], b.to_vec()].concat(),
        n => {
            let l: Vec<u8> = (n as u64).to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
            [vec![0xb7 + l.len() as u8], l, b.to_vec()].concat()
        }
    }
}

fn rlp_list(items: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = items.concat();
    match body.len() {
        n if n < 56 => [vec![0xc0 + n as u8], body].concat(),
        n => {
            let l: Vec<u8> = (n as u64).to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
            [vec![0xf7 + l.len() as u8], l, body].concat()
        }
    }
}

fn int(n: u64) -> Vec<u8> {
    n.to_be_bytes().into_iter().skip_while(|b| *b == 0).collect()
}

fn trim(b: &[u8]) -> Vec<u8> {
    b.iter().copied().skip_while(|x| *x == 0).collect()
}

fn signed_tx(k: &Privkey, nonce: u64, input: &[u8]) -> (String, Value) {
    let to = hexform::decode_form(REGISTRY);
    let gas_price = int(1_000_000_000);
    let gas = int(200_000);
    let base = [rlp_bytes(&int(nonce)), rlp_bytes(&gas_price), rlp_bytes(&gas), rlp_bytes(&to), rlp_bytes(&[]), rlp_bytes(input)];
    let unsigned = rlp_list(&[base.to_vec(), vec![rlp_bytes(&int(CHAIN)), rlp_bytes(&[]), rlp_bytes(&[])]].concat());
    let (r, s, v27) = cryptox::sign_digest(k.bytes(), &cryptox::keccak256(&unsigned)).expect("signed");
    let v = u64::from(v27 - 27) + CHAIN * 2 + 35;
    let signed = rlp_list(&[base.to_vec(), vec![rlp_bytes(&int(v)), rlp_bytes(&trim(&r)), rlp_bytes(&trim(&s))]].concat());
    let hash = hx(&cryptox::keccak256(&signed));
    let j = format!(
        r#"{{"hash":"{hash}","type":"0x0","nonce":"{}","gasPrice":"{}","gas":"{}","to":"{REGISTRY}","value":"0x0","input":"{}","v":"{}","r":"{}","s":"{}"}}"#,
        qty(&int(nonce)),
        qty(&gas_price),
        qty(&gas),
        hx(input),
        qty(&int(v)),
        qty(&r),
        qty(&s)
    );
    (hash, json::read_open(j.as_bytes()).expect("a transaction"))
}

fn entry(k: &Privkey, seq: u64, prev: Option<&str>, entry_type: &str, body: &str) -> Vec<u8> {
    let addr = hexform::encode(&k.address());
    let mut six = vec![
        ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
        ("entryType".to_string(), json::Value::Str(entry_type.into())),
        ("judge".to_string(), json::Value::Str(addr)),
        ("prev".to_string(), prev.map_or(json::Value::Null, |p| json::Value::Str(p.into()))),
        ("seq".to_string(), json::Value::Int(seq)),
        ("spec".to_string(), json::Value::Str(galeed::LAW.into())),
    ];
    let signed = galeed::sign::sign_as(k, &json::canonical(&json::Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    six.push(("sig".to_string(), json::Value::Str(hexform::encode(&signed.sig))));
    json::canonical(&json::Value::Obj(six)).expect("canonical")
}

fn carried(b: &[u8]) -> Vec<u8> {
    let mut d = vec![0u8; 32];
    d[31] = 32;
    let mut len = [0u8; 32];
    len[24..].copy_from_slice(&(b.len() as u64).to_be_bytes());
    d.extend_from_slice(&len);
    d.extend_from_slice(b);
    while d.len() % 32 != 0 {
        d.push(0);
    }
    d
}

struct Book {
    logs: Vec<String>,
    txs: Vec<(String, Value)>,
}

fn long_book(k: &Privkey, n: u64, amanah_at: u64) -> (Book, String) {
    let sender = format!("0x{}{}", "0".repeat(24), &hexform::encode(&k.address())[2..]);
    let mut entries: Vec<Vec<u8>> = vec![entry(k, 0, None, "genesis", r#"{"statement_md":"g"}"#)];
    for s in 1..=n {
        let prev = hexform::encode(&cryptox::sha256(entries.last().expect("one")));
        entries.push(if s == amanah_at { entry(k, s, Some(&prev), "amanah", r#"{"text_md":"the judge's covenant","version":1}"#) } else { entry(k, s, Some(&prev), "annotation", &format!(r#"{{"note_md":"{s}"}}"#)) });
    }
    let mut logs = Vec::new();
    let mut txs = Vec::new();
    for (i, e) in entries.iter().enumerate() {
        let h = cryptox::sha256(e);
        let mut input = vec![0x12, 0x34, 0x56, 0x78];
        input.extend_from_slice(&h);
        let (hash, tx) = signed_tx(k, i as u64, &input);
        let block = 100 + i as u64;
        logs.push(format!(
            r#"{{"address":"{REGISTRY}","blockHash":"0x{:064x}","blockNumber":"0x{block:x}","data":"{}","logIndex":"0x0","topics":["{}","{sender}","{}"],"transactionHash":"{hash}"}}"#,
            block,
            hx(&carried(e)),
            miknah_scan::scan::anchored_topic0(),
            hx(&h)
        ));
        txs.push((hash, tx));
    }
    (Book { logs, txs }, hexform::encode(&cryptox::sha256(&entries[amanah_at as usize])))
}

struct Kits {
    txs: Vec<(String, Value)>,
    asked: Mutex<Vec<String>>,
}

impl miknah_scan::ledger::Evidence for Kits {
    fn tx(&self, _chain_id: u64, tx: &str) -> miknah_scan::fault::R<Option<Value>> {
        self.asked.lock().expect("lock").push(tx.to_string());
        Ok(self.txs.iter().find(|(h, _)| h.eq_ignore_ascii_case(tx)).map(|(_, v)| v.clone()))
    }
    fn status(&self, _tx: &str) -> miknah_scan::fault::R<Option<bool>> {
        Ok(Some(true))
    }
    fn time(&self, _chain_id: u64, _block_hash: &str, number: u64) -> miknah_scan::fault::R<u64> {
        Ok(1_700_000_000 + number)
    }
    fn code_at(&self, _chain_id: u64, _block_hash: &str, _who: &str, _number: u64) -> Option<bool> {
        Some(false)
    }
    fn code_hash_at(&self, _addr: &str, _block: u64) -> miknah_scan::fault::R<String> {
        Ok(format!("0x{}", "cc".repeat(32)))
    }
}

fn node(logs: &[String]) -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let logs: Arc<serde_json::Value> = Arc::new(serde_json::from_str(&format!("[{}]", logs.join(","))).unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let logs = logs.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(c.try_clone().ok()?);
                let (mut len, mut line) = (0, String::new());
                while line != "\r\n" {
                    line.clear();
                    if r.read_line(&mut line).ok()? == 0 {
                        return None;
                    }
                    if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = n.trim().parse().ok()?;
                    }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).ok()?;
                let one = |q: &serde_json::Value| {
                    let result = match q["method"].as_str().unwrap_or("") {
                        "eth_chainId" => serde_json::json!(format!("0x{CHAIN:x}")),
                        "eth_blockNumber" => serde_json::json!("0x3e8"),
                        "eth_getCode" => serde_json::json!("0x6001"),
                        "eth_getLogs" => (*logs).clone(),
                        _ => serde_json::Value::Null,
                    };
                    serde_json::json!({ "jsonrpc": "2.0", "id": q["id"], "result": result })
                };
                let said = match serde_json::from_slice(&body).ok()? {
                    serde_json::Value::Array(all) => serde_json::Value::Array(all.iter().map(one).collect()),
                    q => one(&q),
                }
                .to_string();
                write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).ok()
            });
        }
    });
    url
}

fn net(chain: u64, nodes: &[&str]) -> Net {
    let row = ChainSettings { chain, nodes: nodes.iter().map(|n| n.to_string()).collect(), ..ChainSettings::default() };
    net_of(&NetSettings { chains: vec![row], proxy: None }, chain).unwrap()
}

fn home(k: Option<Arc<dyn Keep>>) -> Home {
    miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    Home::new(std::env::temp_dir(), k, vec![])
}

fn window(chain_id: u64, root: &str) -> Window {
    Window { chain_id, from: 0, to: 1_000, registries: vec![Emitter::Address(REGISTRY.into())], senders: vec![root.to_string()] }
}

fn judge(seed: u8) -> (Privkey, String) {
    let k = Privkey::from_bytes(&[seed; 32]).expect("a key");
    let root = hexform::encode(&k.address());
    (k, root)
}

#[test]
fn a_long_ledger_read_cold_asks_evidence_only_of_the_deciding_set_and_judges_as_the_whole_read() {
    let (k, root) = judge(0x11);
    let (book, want) = long_book(&k, 60, 31);
    let basis = basis_of(&[window(CHAIN, &root)]);
    let (a, b) = (node(&book.logs), node(&book.logs));
    let net = net(CHAIN, &[&a, &b]);
    let h = home(None);
    let kits = || Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let ev = kits();
    let whole = {
        let _act = act::open(&h, std::slice::from_ref(&net));
        read(&net, &ev, &root, &basis, 1_000).expect("read")
    };
    assert_eq!((ev.asked.into_inner().unwrap().len(), whole.records.len()), (61, 61), "the whole read proves every anchor: {:?}", whole.not_anchors);
    let ev = kits();
    let quick = {
        let _act = act::open(&h, std::slice::from_ref(&net));
        fast::read(&net, &[], &ev, 1_000, &root, &basis, &fast::wants_entry(&want)).expect("read")
    };
    assert!(quick.undecided().is_none(), "{:?}", quick.undecided());
    assert_eq!(ev.asked.into_inner().unwrap().len(), 2, "the fast read proves the first entry and the entry asked for, nothing else");
    let l = quick.ledger();
    assert!(l.entry(&want).is_some() && whole.entry(&want).is_some() && l.lineage.contains(&root), "victim: one shown another covenant than the whole ledger holds");
    assert_eq!(l.untested.len(), 59);
}

#[test]
fn a_chain_of_the_basis_that_is_not_added_or_not_read_is_named() {
    let (k, root) = judge(0x13);
    let (book, want) = long_book(&k, 6, 3);
    let basis = basis_of(&[window(10, &root), window(CHAIN, &root)]);
    let (a, b) = (node(&book.logs), node(&book.logs));
    let here = net(CHAIN, &[&a, &b]);
    let h = home(None);
    let ev = Kits { txs: book.txs.clone(), asked: Mutex::new(Vec::new()) };
    let _act = act::open(&h, std::slice::from_ref(&here));
    let f = fast::read(&here, &[], &ev, 1_000, &root, &basis, &fast::wants_entry(&want)).expect("read");
    assert_eq!((f.ledger().unadded.clone(), f.ledger().unread.clone()), (vec![10], vec![]));
    let dead = net(10, &["http://127.0.0.1:9"]);
    let l = read_over(&here, std::slice::from_ref(&dead), &ev, 1_000, &root, &basis, None).expect("read");
    assert_eq!((l.unadded.clone(), l.unread.clone()), (vec![], vec![10]), "victim: one told the judge's record is whole while a chain of it was not read");
    assert!(l.entry(&want).is_some());
}

#[derive(Default)]
struct Shelf(Mutex<BTreeMap<String, Vec<u8>>>);

impl miknah_send::checked::Room for Shelf {
    type Fail = miknah_seal::Trouble;
    fn read(&self, file: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(file).cloned()
    }
    fn put(&self, file: &str, plain: &[u8]) -> Result<(), miknah_seal::Trouble> {
        self.0.lock().unwrap().insert(file.to_string(), plain.to_vec());
        Ok(())
    }
}

impl Keep for Shelf {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(part).cloned()
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
        Ok(())
    }
}

#[test]
fn a_settled_blocks_time_is_asked_once_and_new_blocks_only_after() {
    miknah_scan::judged::keep_in(Some(Arc::new(Shelf::default())));
    let step = |head: u64, blocks: &[u64]| {
        let world = Arc::new(fakenode::World::new(CHAIN, head));
        let nodes = [fakenode::Node::open(&world, fakenode::Manner::node(head)), fakenode::Node::open(&world, fakenode::Manner::node(head))];
        let net = net(CHAIN, &[&nodes[0].url, &nodes[1].url]);
        let h = home(Some(Arc::new(Shelf::default())));
        let _act = act::open(&h, std::slice::from_ref(&net));
        miknah_scan::scan::ahead_stamps(&net, blocks);
        let times: Vec<u64> = blocks.iter().map(|b| miknah_scan::scan::block_stamp(&net, *b).unwrap()).collect();
        let mut asked: Vec<u64> = nodes[0].asks().iter().filter(|(m, _)| m == "eth_getBlockByNumber").filter_map(|(_, p)| u64::from_str_radix(p[0].as_str()?.trim_start_matches("0x"), 16).ok()).collect();
        asked.sort_unstable();
        asked.dedup();
        (times, asked)
    };
    let old: Vec<u64> = (100..120).collect();
    let more: Vec<u64> = old.iter().copied().chain([900, 999]).collect();
    let (first, asked) = step(1_000, &old);
    assert_eq!(asked, old);
    let (second, asked) = step(1_010, &more);
    assert_eq!((asked, &second[..20]), (vec![900, 999], &first[..]), "only the two new blocks are asked for");
    let (third, asked) = step(1_020, &more);
    assert_eq!((asked, &third), (vec![999], &second), "a block too near the head to be settled is asked for again");
    miknah_scan::judged::keep_in(None);
}
