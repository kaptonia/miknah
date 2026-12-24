mod world;

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
pub use world::{hex, keccak, quantity, Hash, Log, View, World};

#[derive(Clone, Debug, Default)]
pub struct Manner {
    pub head: u64,
    pub step: u64,
    pub stop_at: Option<u64>,
    pub max_span: Option<u64>,
    pub lacks: Vec<&'static str>,
    pub no_batch: bool,
    pub answers_as: Option<u64>,
    pub says_instead: Vec<(String, String)>,
    pub slow: Duration,
    pub index: bool,
    pub withholds: Vec<usize>,
    pub invents: Vec<Log>,
    pub refuses_logs: Option<&'static str>,
    pub traces: Vec<(String, Value)>,
    pub takes: Vec<(String, String)>,
}

impl Manner {
    pub fn node(head: u64) -> Manner {
        Manner { head, ..Manner::default() }
    }

    pub fn index(head: u64) -> Manner {
        Manner { head, index: true, ..Manner::default() }
    }
}

struct Shared {
    world: Arc<World>,
    manner: Mutex<Manner>,
    asks: Mutex<Vec<(String, Value)>>,
    stop: AtomicBool,
}

pub struct Node {
    pub url: String,
    shared: Arc<Shared>,
}

impl Node {
    pub fn open(world: &Arc<World>, manner: Manner) -> Node {
        let door = TcpListener::bind("127.0.0.1:0").expect("本机口开得了");
        let url = format!("http://{}", door.local_addr().expect("口有地址"));
        let shared = Arc::new(Shared { world: Arc::clone(world), manner: Mutex::new(manner), asks: Mutex::new(vec![]), stop: AtomicBool::new(false) });
        let own = Arc::clone(&shared);
        std::thread::spawn(move || {
            for s in door.incoming().flatten() {
                if own.stop.load(Ordering::SeqCst) {
                    break;
                }
                let own = Arc::clone(&own);
                std::thread::spawn(move || serve(&own, s));
            }
        });
        Node { url, shared }
    }

    pub fn change(&self, f: impl FnOnce(&mut Manner)) {
        f(&mut self.shared.manner.lock().unwrap());
    }

    pub fn head(&self) -> u64 {
        self.shared.manner.lock().unwrap().head
    }

    pub fn asks(&self) -> Vec<(String, Value)> {
        self.shared.asks.lock().unwrap().clone()
    }

    pub fn count(&self, method: &str) -> usize {
        self.asks().iter().filter(|(m, _)| m == method).count()
    }

    pub fn highest_asked(&self) -> Option<u64> {
        self.asks().iter().flat_map(|(_, p)| p.as_array().cloned().unwrap_or_default()).filter_map(|p| number(&p)).max()
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.url.trim_start_matches("http://"));
    }
}

fn number(v: &Value) -> Option<u64> {
    let s = v.as_str()?.strip_prefix("0x")?;
    (s.len() <= 16).then(|| u64::from_str_radix(s, 16).ok()).flatten()
}

fn serve(s: &Shared, stream: TcpStream) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let Ok(mut out) = stream.try_clone() else { return };
    let mut r = BufReader::new(stream);
    loop {
        let (mut len, mut close, mut first) = (0usize, false, true);
        loop {
            let mut l = String::new();
            if r.read_line(&mut l).unwrap_or(0) == 0 {
                return;
            }
            let low = l.trim().to_ascii_lowercase();
            if low.is_empty() && !first {
                break;
            }
            first = false;
            if let Some(n) = low.strip_prefix("content-length:") {
                len = n.trim().parse().unwrap_or(0);
            }
            close |= low == "connection: close";
        }
        let mut body = vec![0; len];
        if r.read_exact(&mut body).is_err() {
            return;
        }
        let said = reply(s, &serde_json::from_slice(&body).unwrap_or(Value::Null)).to_string();
        let head = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{}\r\n", said.len(), if close { "Connection: close\r\n" } else { "" });
        if out.write_all(head.as_bytes()).and_then(|_| out.write_all(said.as_bytes())).is_err() || close {
            return;
        }
    }
}

fn reply(s: &Shared, q: &Value) -> Value {
    if let Some(many) = q.as_array() {
        if s.manner.lock().unwrap().no_batch {
            return json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32600, "message": "batch requests are not supported" } });
        }
        return Value::Array(many.iter().map(|q| one(s, q)).collect());
    }
    one(s, q)
}

fn one(s: &Shared, q: &Value) -> Value {
    let method = q["method"].as_str().unwrap_or("").to_string();
    s.asks.lock().unwrap().push((method.clone(), q["params"].clone()));
    let m = {
        let mut m = s.manner.lock().unwrap();
        let now = m.clone();
        m.head = (m.head + m.step).min(m.stop_at.unwrap_or(u64::MAX)).min(s.world.top());
        now
    };
    std::thread::sleep(m.slow);
    match answer(&s.world, &m, &method, &q["params"]) {
        Ok(v) => json!({ "jsonrpc": "2.0", "id": q["id"], "result": v }),
        Err((code, message, data)) => {
            let mut e = json!({ "code": code, "message": message });
            if let Some(d) = data {
                e["data"] = json!(d);
            }
            json!({ "jsonrpc": "2.0", "id": q["id"], "error": e })
        }
    }
}

type Refusal = (i64, String, Option<String>);

fn plain(code: i64, m: impl Into<String>) -> Refusal {
    (code, m.into(), None)
}

fn at(m: &Manner, p: &Value) -> Result<u64, Refusal> {
    match p.as_str() {
        Some("latest" | "pending" | "safe" | "finalized") | None => Ok(m.head),
        Some("earliest") => Ok(0),
        Some(_) => number(p).filter(|n| *n <= m.head).ok_or_else(|| plain(-32000, "header not found")),
    }
}

fn answer(w: &World, m: &Manner, method: &str, p: &Value) -> Result<Value, Refusal> {
    let absent = || plain(-32601, format!("the method {method} does not exist/is not available"));
    if m.lacks.contains(&method) || (m.index && !matches!(method, "eth_chainId" | "eth_blockNumber" | "eth_getLogs")) {
        return Err(absent());
    }
    let block = |n: u64| w.block(n).filter(|_| n <= m.head).unwrap_or(Value::Null);
    match method {
        "eth_chainId" => Ok(json!(quantity(m.answers_as.unwrap_or(w.id)))),
        "eth_blockNumber" => Ok(json!(quantity(m.head))),
        "eth_getBlockByNumber" => Ok(at(m, &p[0]).map(block).unwrap_or(Value::Null)),
        "eth_getBlockByHash" => Ok((0..=m.head).find(|n| w.hash(*n).is_some_and(|h| p[0].as_str().is_some_and(|x| x.eq_ignore_ascii_case(&hex(&h))))).map(block).unwrap_or(Value::Null)),
        "eth_getBalance" => at(m, &p[1]).map(|_| json!("0xde0b6b3a7640000")),
        "eth_getTransactionCount" => at(m, &p[1]).map(|_| json!("0x0")),
        "eth_getCode" => at(m, &p[1]).map(|_| json!(w.code.iter().find(|(a, _)| p[0].as_str().is_some_and(|x| x.eq_ignore_ascii_case(a))).map_or("0x", |(_, c)| c))),
        "eth_call" => call(w, m, &p[0], at(m, &p[1])?),
        "eth_getLogs" => logs(w, m, &p[0]),
        "eth_getTransactionReceipt" => {
            let r = p[0].as_str().and_then(|t| w.receipt(t)).unwrap_or(Value::Null);
            Ok(if number(&r["blockNumber"]).is_some_and(|n| n <= m.head) { r } else { Value::Null })
        }
        "eth_getTransactionByHash" => Ok(Value::Null),
        "eth_gasPrice" => Ok(json!("0x3b9aca00")),
        "eth_maxPriorityFeePerGas" => Ok(json!("0x3b9aca00")),
        "eth_estimateGas" => Ok(json!("0x186a0")),
        "eth_sendRawTransaction" => {
            let raw = p[0].as_str().unwrap_or("0x");
            m.takes.iter().find(|(r, _)| r == raw).map(|(_, h)| json!(h)).ok_or_else(|| plain(-32000, "transaction rejected"))
        }
        "debug_traceTransaction" | "trace_transaction" => {
            m.traces.iter().find(|(t, _)| p[0].as_str().is_some_and(|x| x.eq_ignore_ascii_case(t))).map(|(_, v)| v.clone()).ok_or_else(absent)
        }
        _ => Err(absent()),
    }
}

fn call(w: &World, m: &Manner, q: &Value, n: u64) -> Result<Value, Refusal> {
    let field = |k: &str| q[k].as_str().unwrap_or("").to_string();
    let data = [field("data"), field("input")].into_iter().find(|s| !s.is_empty()).unwrap_or_default();
    if let Some((_, v)) = m.says_instead.iter().find(|(d, _)| d.eq_ignore_ascii_case(&data)) {
        return Ok(json!(v));
    }
    let to = field("to");
    let known = w.views.iter().filter(|v| v.to.eq_ignore_ascii_case(&to) && v.data.eq_ignore_ascii_case(&data) && v.from_block <= n).max_by_key(|v| v.from_block);
    match known.map(|v| &v.says) {
        None => Ok(json!("0x")),
        Some(Ok(v)) => Ok(json!(v)),
        Some(Err(d)) => Err((3, "execution reverted".into(), Some(d.clone()))),
    }
}

fn logs(w: &World, m: &Manner, f: &Value) -> Result<Value, Refusal> {
    if let Some(why) = m.refuses_logs {
        return Err(plain(-32005, why));
    }
    let from = number(&f["fromBlock"]).unwrap_or(0);
    let asked = number(&f["toBlock"]).unwrap_or(m.head);
    if let Some(cap) = m.max_span.filter(|cap| asked.saturating_sub(from) + 1 > *cap) {
        return Err(plain(-32602, format!("query spans {} blocks ({from} to {asked}), but only {cap} are allowed for this request; narrow the block range", asked - from + 1)));
    }
    let to = asked.min(m.head);
    let mut out: Vec<(u64, Value)> = w.logs.iter().enumerate().filter(|(i, l)| (from..=to).contains(&l.block) && !m.withholds.contains(i) && world::chosen(f, l)).map(|(i, l)| (l.block, w.log(i))).collect();
    out.extend(m.invents.iter().filter(|l| (from..=to).contains(&l.block) && world::chosen(f, l)).map(|l| {
        let tx = keccak(format!("invented {} {}", l.block, l.data).as_bytes());
        (l.block, world::spell(l, &w.hash(l.block).unwrap_or_default(), &tx))
    }));
    out.sort_by_key(|(n, _)| *n);
    Ok(Value::Array(out.into_iter().map(|(_, v)| v).collect()))
}
