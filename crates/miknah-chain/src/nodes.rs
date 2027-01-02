use std::cell::RefCell;
use std::sync::{Arc, OnceLock};

use zikaron_anchor::node::{self, Endpoint, Https, IndexTable};
use zikaron_anchor::{judge, rest, rpc};
use zikaron_core::json::Value;

use miknah_literals::constants as k7;
use miknah_literals::literals as lit;

use crate::deploy::{self, Floors, Standard};
use crate::said::{of_trouble, Fault, R};
use crate::seam::{self, NodeAt};

pub const FACTS: judge::FactTables = judge::FactTables {
    block: &["baseFeePerGas", "hash", "number", "parentHash", "timestamp"],
    fee_history: &[],
    tx: &["blockHash", "blockNumber", "from", "hash", "input", "nonce", "to", "transactionIndex", "value"],
    receipt: &["blockHash", "blockNumber", "contractAddress", "from", "gasUsed", "status", "to", "transactionHash", "transactionIndex"],
    receipt_maybe: &[],
};

thread_local! {
    static WAY: RefCell<Option<zikaron_net::Choice>> = const { RefCell::new(None) };
}

pub fn way_here() -> Option<zikaron_net::Choice> {
    WAY.with(|w| w.borrow().clone())
}

struct ByWay {
    way: zikaron_net::Choice,
    ep: Box<dyn rpc::Endpoint + Send>,
}

impl ByWay {
    fn on<X>(&mut self, ask: impl FnOnce(&mut dyn rpc::Endpoint) -> X) -> X {
        struct Back(Option<zikaron_net::Choice>);
        impl Drop for Back {
            fn drop(&mut self) {
                WAY.with(|w| *w.borrow_mut() = self.0.take());
            }
        }
        let _back = Back(WAY.with(|w| w.borrow_mut().replace(self.way.clone())));
        ask(self.ep.as_mut())
    }
}

impl rpc::Endpoint for ByWay {
    fn call(&mut self, method: &str, params: &Value) -> Result<zikaron_anchor::wire::W, rpc::Trouble> {
        self.on(|ep| ep.call(method, params))
    }

    fn call_within(&mut self, method: &str, params: &Value, within: std::time::Duration) -> Result<zikaron_anchor::wire::W, rpc::Trouble> {
        self.on(|ep| ep.call_within(method, params, within))
    }

    fn waits_out_limits(&self, method: &str) -> bool {
        self.ep.waits_out_limits(method)
    }

    fn asks_a_node(&self) -> bool {
        self.ep.asks_a_node()
    }

    fn call_batch(&mut self, asks: &[rpc::Ask<'_>]) -> Option<Result<rpc::Batched, rpc::Trouble>> {
        self.on(|ep| ep.call_batch(asks))
    }

    fn another(&self) -> Option<Box<dyn rpc::Endpoint + Send>> {
        Some(Box::new(ByWay { way: self.way.clone(), ep: self.ep.another()? }))
    }

    fn name(&self) -> String {
        self.ep.name()
    }

    fn place(&self) -> String {
        self.ep.place()
    }
}

fn opened(url: &str) -> Option<Box<dyn rpc::Endpoint + Send>> {
    let ep = opened_plain(url)?;
    Some(match crate::act::way_of_this_action() {
        Some(way) => Box::new(ByWay { way, ep }),
        None => ep,
    })
}

fn opened_plain(url: &str) -> Option<Box<dyn rpc::Endpoint + Send>> {
    if let Some((base, _)) = rest::of_lane(url) {
        let base = base.to_string();
        return rest::Rest::open(url, move |f| rpc::transport_said(&base, &f)).map(|r| Box::new(r) as Box<dyn rpc::Endpoint + Send>);
    }
    match zikaron_net::parse(url)?.scheme {
        zikaron_net::Scheme::Http => rpc::Http::new(url).map(|h| Box::new(h) as Box<dyn rpc::Endpoint + Send>),
        zikaron_net::Scheme::Https => Https::new(url).map(|h| Box::new(h) as Box<dyn rpc::Endpoint + Send>),
    }
}

fn node_row(a: &rpc::Asked<'_>) -> Vec<(String, miknah::json::Value)> {
    use miknah::json::Value as V;
    use rpc::Ended;
    let (word, extra): (&str, Vec<(&str, V)>) = match &a.ended {
        Ended::Answered { logs, bytes } => ("answered", vec![("logs", logs.map_or(V::Null, |n| V::Int(n as u64))), ("bytes", V::Int(*bytes as u64))]),
        Ended::Rejected(words) => ("rejected", vec![("words", V::Str((*words).to_string()))]),
        Ended::Deadline => ("deadline", Vec::new()),
        Ended::Closed => ("closed", Vec::new()),
        Ended::Status(code) => ("status", vec![("status", V::Int(u64::from(*code)))]),
        Ended::Broke(kind) => ("broke", vec![("kind", V::Str((*kind).to_string()))]),
        Ended::Unserved => ("unserved", Vec::new()),
        Ended::Contradiction => ("contradiction", Vec::new()),
    };
    let block = |v: &Value| match v {
        Value::Str(s) => V::Str(s.clone()),
        Value::Int(n) => V::Int(*n),
        _ => V::Null,
    };
    let mut row = miknah::asks::row(a.at, a.place, a.lane.word(), a.method, a.took, word);
    row.push(("from".into(), block(a.from)));
    row.push(("to".into(), block(a.to)));
    if !a.methods.is_empty() {
        let mut each: Vec<&str> = a.methods.to_vec();
        each.sort_unstable();
        each.dedup();
        row.push(("batch".into(), V::Int(a.methods.len() as u64)));
        row.push(("methods".into(), V::Arr(each.into_iter().map(|m| V::Str(m.to_string())).collect())));
    }
    row.extend(extra.into_iter().map(|(k, v)| (k.to_string(), v)));
    row
}

pub fn host() -> R<()> {
    static STOOD: OnceLock<Result<(), &'static str>> = OnceLock::new();
    let stood = STOOD.get_or_init(|| {
        let own = zikaron_net::Host { user_agent: lit::USER_AGENT, timeout_secs: lit::TIMEOUT_SECS_VAR, timeout_ms: lit::TIMEOUT_MS_VAR, max_answer_bytes: lit::MAX_ANSWER_BYTES_VAR };
        if !zikaron_net::host_is(own) {
            return Err("host");
        }
        if !node::open_nodes_with(Arc::new(opened)) {
            return Err("nodes");
        }
        if !judge::compare_by(FACTS) {
            return Err("facts");
        }
        if miknah::asks::on() && !rpc::watch_asks(|a| miknah::asks::put(node_row(a))) {
            return Err("asks");
        }
        node::read_index_table_by_default(IndexTable::default());
        crate::action::take_asks_cap(k7::LOG_ASKS_MAX);
        zikaron_net::follow_the_system();
        Ok(())
    });
    stood.map_err(|what| Fault::Usage(format!("读链层在本应用登记之前已被别处登记({what}),本次运行不读链")))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChainSettings {
    pub chain: u64,
    pub nodes: Vec<String>,
    pub indexes: Vec<String>,
    pub block_ms: Option<u64>,
    pub floors: Option<Floors>,
}

#[derive(Clone, Debug, Default)]
pub struct NetSettings {
    pub chains: Vec<ChainSettings>,
    pub proxy: Option<String>,
}

struct Inner {
    chain: u64,
    eps: Vec<Endpoint>,
    indexes: Vec<String>,
    block_ms: u64,
    floors: Floors,
}

#[derive(Clone)]
pub struct Net(Arc<Inner>);

impl std::fmt::Debug for Net {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Net").field("chain", &self.0.chain).field("nodes", &self.nodes()).finish()
    }
}

impl Net {
    pub fn chain(&self) -> u64 {
        self.0.chain
    }

    pub fn places(&self) -> usize {
        crate::endpoints::distinct_places(self.0.eps.iter().map(|e| e.url.for_transport()))
    }

    pub fn block_ms(&self) -> u64 {
        self.0.block_ms
    }

    pub fn standard_from(&self) -> u64 {
        self.0.floors.standard
    }

    pub fn panel_from(&self) -> u64 {
        self.0.floors.panel
    }

    pub fn standard(&self) -> &'static Standard {
        deploy::standard()
    }

    pub fn blocks_in(&self, ms: u64) -> u64 {
        (ms / self.0.block_ms.max(1)).max(1)
    }

    pub fn nodes(&self) -> Vec<NodeAt> {
        self.0.eps.iter().map(|e| NodeAt::new(e.url.for_transport())).collect()
    }

    pub fn at_host(&self, host: &str) -> Option<Net> {
        let of = |e: &&Endpoint| zikaron_net::parse(e.url.for_transport()).is_some_and(|t| t.host.eq_ignore_ascii_case(host));
        let one = self.0.eps.iter().find(of)?.clone();
        Some(Net(Arc::new(Inner { chain: self.0.chain, eps: vec![one], indexes: self.0.indexes.clone(), block_ms: self.0.block_ms, floors: self.0.floors })))
    }

    pub fn has_index(&self) -> bool {
        !self.0.indexes.is_empty()
    }

    pub(crate) fn index_nodes(&self) -> Vec<(u64, String)> {
        self.0.indexes.iter().map(|i| (self.0.chain, i.clone())).collect()
    }

    pub(crate) fn eps(&self) -> &[Endpoint] {
        &self.0.eps
    }

    pub(crate) fn urls(&self) -> Vec<node::NodeAddr> {
        self.0.eps.iter().map(|e| e.url.clone()).collect()
    }

    pub fn each(&self) -> Vec<Net> {
        self.0.eps.iter().map(|e| Net(Arc::new(Inner { chain: self.0.chain, eps: vec![e.clone()], indexes: self.0.indexes.clone(), block_ms: self.0.block_ms, floors: self.0.floors }))).collect()
    }

    pub(crate) fn serving(&self) -> R<Vec<Endpoint>> {
        node::serving(&self.0.eps, self.0.chain).map(|(eps, _)| eps).map_err(|t| of_trouble(&t))
    }

    pub(crate) fn opened(&self) -> R<Vec<(String, Box<dyn rpc::Endpoint + Send>)>> {
        node::open_each(&self.0.eps, self.0.chain).map(|(nodes, _)| nodes).map_err(|t| of_trouble(&t))
    }
}

pub fn net_of(settings: &NetSettings, chain: u64) -> R<Net> {
    host()?;
    let row = settings.chains.iter().find(|c| c.chain == chain).ok_or_else(|| Fault::Usage(format!("未添加这条链:{chain}")))?;
    if row.nodes.is_empty() {
        return Err(Fault::Usage(format!("这条链没有节点:{chain}")));
    }
    for (i, n) in row.nodes.iter().chain(&row.indexes).enumerate() {
        seam::node_at(i + 1, n)?;
    }
    let preset = deploy::preset(chain);
    let floors = row.floors.or_else(|| preset.as_ref().and_then(|p| p.floors)).unwrap_or_default();
    let block_ms = row.block_ms.or(preset.map(|p| p.block_ms)).filter(|ms| *ms > 0).unwrap_or(k7::BLOCK_MS_UNMEASURED);
    let mut indexes: Vec<String> = Vec::new();
    for i in &row.indexes {
        if !indexes.contains(i) {
            indexes.push(i.clone());
        }
    }
    let eps = row.nodes.iter().map(|n| Endpoint::at(chain, n.as_str())).collect();
    Ok(Net(Arc::new(Inner { chain, eps, indexes, block_ms, floors })))
}

pub fn preset_indexes(chain: u64, nodes: &[String]) -> Vec<String> {
    if !nodes.is_empty() && !nodes.iter().any(|n| deploy::public_node(n)) {
        return Vec::new();
    }
    deploy::preset(chain).map(|p| p.indexes.iter().map(|i| i.to_string()).collect()).unwrap_or_default()
}

pub fn take_route(settings: &NetSettings) -> R<()> {
    host()?;
    let choice = match settings.proxy.as_deref() {
        None => zikaron_net::Choice::System,
        Some(typed) => choice_of(typed)?,
    };
    set_way(choice);
    Ok(())
}

pub fn follow_the_terminal() {
    if host().is_ok() {
        zikaron_net::follow_the_terminal();
    }
}

pub fn trust(der: &[u8]) -> R<()> {
    if zikaron_net::drive_trust_root(der) { Ok(()) } else { Err(Fault::Usage("一次只另信一张根证书".into())) }
}

pub fn choice_of(text: &str) -> R<zikaron_net::Choice> {
    match text.trim() {
        "system" => Ok(zikaron_net::Choice::System),
        "none" => Ok(zikaron_net::Choice::Off),
        typed => zikaron_net::proxy_of(typed).map(zikaron_net::Choice::Manual).map_err(|why| {
            let word = match why {
                zikaron_net::NotAProxy::Shape => "shape",
                zikaron_net::NotAProxy::Credentials => "credentials",
            };
            Fault::Usage(format!("{word} 出路只收 system、none 或 http、https、socks5、socks4 的 协议://[用户[:口令]@]主机:端口,给的那一串 {} 字节读不成", typed.len()))
        }),
    }
}

pub fn choice_word(c: &zikaron_net::Choice) -> String {
    match c {
        zikaron_net::Choice::System => "system".into(),
        zikaron_net::Choice::Off => "none".into(),
        zikaron_net::Choice::Manual(p) => p.spelled(),
    }
}

pub fn set_way(c: zikaron_net::Choice) {
    zikaron_net::set_choice(c);
}

pub fn forget_checked() {
    node::forget_serving();
}

pub fn forget(_net: &Net) {
    forget_checked();
}
