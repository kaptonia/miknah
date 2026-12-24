use serde_json::{json, Value};
use sha3::{Digest, Keccak256};

pub type Hash = [u8; 32];

pub fn keccak(b: &[u8]) -> Hash {
    Keccak256::digest(b).into()
}

pub fn hex(b: &[u8]) -> String {
    b.iter().fold("0x".to_string(), |s, x| s + &format!("{x:02x}"))
}

pub fn quantity(n: u64) -> String {
    format!("0x{n:x}")
}

fn rlp(b: &[u8]) -> Vec<u8> {
    if b.len() == 1 && b[0] < 0x80 {
        return b.to_vec();
    }
    head(0x80, b.len(), b)
}

fn head(base: u8, len: usize, body: &[u8]) -> Vec<u8> {
    let mut out = if len < 56 {
        vec![base + len as u8]
    } else {
        let n: Vec<u8> = len.to_be_bytes().into_iter().skip_while(|x| *x == 0).collect();
        [&[base + 55 + n.len() as u8][..], &n].concat()
    };
    out.extend_from_slice(body);
    out
}

fn scalar(n: u64) -> Vec<u8> {
    rlp(&n.to_be_bytes().into_iter().skip_while(|x| *x == 0).collect::<Vec<u8>>())
}

const EMPTY_ROOT: Hash = [
    0x56, 0xe8, 0x1f, 0x17, 0x1b, 0xcc, 0x55, 0xa6, 0xff, 0x83, 0x45, 0xe6, 0x92, 0xc0, 0xf8, 0x6e, 0x5b, 0x48, 0xe0, 0x1b, 0x99, 0x6c, 0xad, 0xc0, 0x01, 0x62, 0x2f, 0xb5, 0xe3, 0x63, 0xb4, 0x21,
];
const NO_OMMERS: Hash = [
    0x1d, 0xcc, 0x4d, 0xe8, 0xde, 0xc7, 0x5d, 0x7a, 0xab, 0x85, 0xb5, 0x67, 0xb6, 0xcc, 0xd4, 0x1a, 0xd3, 0x12, 0x45, 0x1b, 0x94, 0x8a, 0x74, 0x13, 0xf0, 0xa1, 0x42, 0xfd, 0x40, 0xd4, 0x93, 0x47,
];
const GAS_LIMIT: u64 = 30_000_000;
const BASE_FEE: u64 = 1_000_000_000;

#[derive(Clone, Debug)]
pub struct Log {
    pub block: u64,
    pub address: String,
    pub topics: Vec<String>,
    pub data: String,
}

#[derive(Clone, Debug)]
pub struct View {
    pub to: String,
    pub data: String,
    pub from_block: u64,
    pub says: Result<String, String>,
}

#[derive(Clone, Debug)]
pub struct World {
    pub id: u64,
    pub genesis: u64,
    pub block_secs: u64,
    pub views: Vec<View>,
    pub logs: Vec<Log>,
    pub code: Vec<(String, String)>,
    hashes: Vec<Hash>,
}

impl World {
    pub fn new(id: u64, top: u64) -> World {
        let mut w = World { id, genesis: 1_800_000_000, block_secs: 12, views: vec![], logs: vec![], code: vec![], hashes: vec![] };
        let mut parent = [0u8; 32];
        for n in 0..=top {
            parent = keccak(&w.header(n, &parent));
            w.hashes.push(parent);
        }
        w
    }

    pub fn top(&self) -> u64 {
        self.hashes.len() as u64 - 1
    }

    pub fn time(&self, n: u64) -> u64 {
        self.genesis + n * self.block_secs
    }

    pub fn hash(&self, n: u64) -> Option<Hash> {
        self.hashes.get(n as usize).copied()
    }

    fn header(&self, n: u64, parent: &Hash) -> Vec<u8> {
        let mut b = Vec::new();
        for part in [rlp(parent), rlp(&NO_OMMERS), rlp(&[0; 20]), rlp(&EMPTY_ROOT), rlp(&EMPTY_ROOT), rlp(&EMPTY_ROOT), rlp(&[0; 256])] {
            b.extend(part);
        }
        for n in [0, n, GAS_LIMIT, 0, self.time(n)] {
            b.extend(scalar(n));
        }
        for part in [rlp(&[]), rlp(&[0; 32]), rlp(&[0; 8]), scalar(BASE_FEE), rlp(&EMPTY_ROOT), scalar(0), scalar(0), rlp(&[0; 32])] {
            b.extend(part);
        }
        head(0xc0, b.len(), &b)
    }

    pub fn block(&self, n: u64) -> Option<Value> {
        let hash = self.hash(n)?;
        let parent = if n == 0 { [0; 32] } else { self.hash(n - 1)? };
        let txs: Vec<String> = self.logs.iter().enumerate().filter(|(_, l)| l.block == n).map(|(i, _)| hex(&self.tx_of(i))).collect();
        Some(json!({
            "number": quantity(n), "hash": hex(&hash), "parentHash": hex(&parent), "sha3Uncles": hex(&NO_OMMERS), "miner": hex(&[0; 20]),
            "stateRoot": hex(&EMPTY_ROOT), "transactionsRoot": hex(&EMPTY_ROOT), "receiptsRoot": hex(&EMPTY_ROOT), "logsBloom": hex(&[0; 256]),
            "difficulty": "0x0", "gasLimit": quantity(GAS_LIMIT), "gasUsed": "0x0", "timestamp": quantity(self.time(n)), "extraData": "0x",
            "mixHash": hex(&[0; 32]), "nonce": hex(&[0; 8]), "baseFeePerGas": quantity(BASE_FEE), "withdrawalsRoot": hex(&EMPTY_ROOT),
            "blobGasUsed": "0x0", "excessBlobGas": "0x0", "parentBeaconBlockRoot": hex(&[0; 32]), "transactions": txs, "uncles": []
        }))
    }

    pub fn tx_of(&self, log: usize) -> Hash {
        let l = &self.logs[log];
        keccak(format!("tx {} {} {:?} {}", l.block, l.address, l.topics, l.data).as_bytes())
    }

    pub fn log(&self, i: usize) -> Value {
        spell(&self.logs[i], &self.hash(self.logs[i].block).unwrap_or_default(), &self.tx_of(i))
    }

    pub fn receipt(&self, tx: &str) -> Option<Value> {
        let i = (0..self.logs.len()).find(|i| hex(&self.tx_of(*i)).eq_ignore_ascii_case(tx))?;
        let n = self.logs[i].block;
        Some(json!({
            "transactionHash": tx, "blockNumber": quantity(n), "blockHash": hex(&self.hash(n)?), "transactionIndex": "0x0", "status": "0x1",
            "from": hex(&[1; 20]), "to": self.logs[i].address, "contractAddress": null, "gasUsed": "0x5208", "cumulativeGasUsed": "0x5208",
            "effectiveGasPrice": quantity(BASE_FEE), "logsBloom": hex(&[0; 256]), "type": "0x2", "logs": [self.log(i)]
        }))
    }
}

pub fn spell(l: &Log, block_hash: &Hash, tx: &Hash) -> Value {
    json!({
        "address": l.address, "topics": l.topics, "data": l.data, "blockNumber": quantity(l.block), "blockHash": hex(block_hash),
        "transactionHash": hex(tx), "transactionIndex": "0x0", "logIndex": "0x0", "removed": false
    })
}

pub fn chosen(filter: &Value, l: &Log) -> bool {
    let has = |want: &Value, got: &str| match want {
        Value::Null => true,
        Value::String(s) => s.eq_ignore_ascii_case(got),
        Value::Array(a) => a.is_empty() || a.iter().any(|x| x.as_str().is_some_and(|s| s.eq_ignore_ascii_case(got))),
        _ => false,
    };
    has(&filter["address"], &l.address) && filter["topics"].as_array().into_iter().flatten().enumerate().all(|(i, t)| t.is_null() || l.topics.get(i).is_some_and(|g| has(t, g)))
}
