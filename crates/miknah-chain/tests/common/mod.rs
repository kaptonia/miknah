#![allow(dead_code)]

use fakenode::{hex, keccak, Log, Node, View, World};
use miknah_chain::nodes::net_of;
use miknah_chain::settled::{Keep, Unkept};
use miknah_chain::{act, ChainSettings, Home, Net, NetSettings};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const CHAIN: u64 = 31_337;
pub const INSTANCE: &str = "0x00000000000000000000000000000000000000c1";
pub const STATUS: &str = "0x200d2ed2";
pub const KEY: &str = "0x1111111111111111111111111111111111111111";

pub fn no_waits() {
    miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
}

pub fn word(n: u64) -> String {
    format!("0x{n:064x}")
}

pub fn topic(sig: &str) -> String {
    hex(&keccak(sig.as_bytes()))
}

pub fn of_key(key: &str) -> String {
    format!("0x{}{}", "0".repeat(24), &key[2..])
}

pub fn log(block: u64, address: &str, topics: &[String], data: u64) -> Log {
    Log { block, address: address.into(), topics: topics.to_vec(), data: word(data) }
}

pub fn world(top: u64, changes_at: u64) -> World {
    let mut w = World::new(CHAIN, top);
    w.code = vec![(INSTANCE.into(), "0x6001".into())];
    w.views = [(0, 3), (changes_at, 4)].iter().map(|(b, n)| View { to: INSTANCE.into(), data: STATUS.into(), from_block: *b, says: Ok(word(*n)) }).collect();
    w
}

pub fn settings(nodes: &[&str], indexes: &[&str], floors: (u64, u64)) -> NetSettings {
    let all = |v: &[&str]| v.iter().map(|x| x.to_string()).collect();
    NetSettings { chains: vec![ChainSettings { chain: CHAIN, nodes: all(nodes), indexes: all(indexes), block_ms: None, floors: Some(miknah_chain::deploy::Floors { standard: floors.0, panel: floors.1 }) }], proxy: None }
}

pub fn net(nodes: &[&Node], index: Option<&Node>) -> Net {
    let urls: Vec<&str> = nodes.iter().map(|n| n.url.as_str()).collect();
    let indexes: Vec<&str> = index.iter().map(|n| n.url.as_str()).collect();
    net_of(&settings(&urls, &indexes, (1, 1)), CHAIN).expect("a net")
}

#[derive(Default)]
pub struct Memory(pub Mutex<BTreeMap<String, Vec<u8>>>);

impl Keep for Memory {
    fn load(&self, part: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(part).cloned()
    }
    fn save(&self, part: &str, plain: &[u8]) -> Result<(), Unkept> {
        self.0.lock().unwrap().insert(part.to_string(), plain.to_vec());
        Ok(())
    }
    fn parts(&self) -> Vec<String> {
        self.0.lock().unwrap().keys().cloned().collect()
    }
    fn hold(&self) -> Option<Box<dyn std::any::Any>> {
        None
    }
    fn public(&self) -> bool {
        false
    }
}

pub fn home() -> Home {
    Home::new(std::env::temp_dir(), None, vec![])
}

pub fn home_keeping(k: &Arc<Memory>) -> Home {
    Home::new(std::env::temp_dir(), Some(k.clone() as Arc<dyn Keep>), vec![])
}

pub fn within<X>(home: &Home, net: &Net, f: impl FnOnce() -> X) -> X {
    let _act = act::open(home, std::slice::from_ref(net));
    f()
}

pub fn blocks(rows: &[miknah_literals::json::In]) -> Vec<u64> {
    rows.iter().map(|r| miknah_chain::seam::read_quantity(r.get("blockNumber").and_then(|b| b.as_str()).unwrap()).unwrap()).collect()
}
