use miknah_chain::nodes;
use miknah_seal::ground::{Chain, Ground};

pub use zikaron_send::node::*;

use miknah_chain::ask::{core_from, core_value};

#[derive(Clone, Debug)]
pub struct Reading {
    pub value: miknah::json::Value,
    pub sources: usize,
    pub single_source: bool,
    pub unanswered: Vec<zikaron_send::Why>,
    pub differed: Vec<zikaron_send::Why>,
}

impl From<zikaron_send::node::Reading> for Reading {
    fn from(r: zikaron_send::node::Reading) -> Reading {
        Reading { value: core_from(&r.value), sources: r.sources, single_source: r.single_source, unanswered: r.unanswered, differed: r.differed }
    }
}

pub fn ask(eps: &[Endpoint], method: &str, params: &miknah::json::Value) -> Result<Reading, zikaron_send::Trouble> {
    zikaron_send::node::ask(eps, method, &core_value(params)).map(Reading::from)
}

pub fn ask_named(eps: &[Endpoint], method: &str, params: &miknah::json::Value, facts: &[&str]) -> Result<Reading, zikaron_send::Trouble> {
    zikaron_send::node::ask_named(eps, method, &core_value(params), facts).map(Reading::from)
}

pub fn ask_call(eps: &[Endpoint], method: &str, params: &miknah::json::Value) -> Result<Reading, (zikaron_send::Trouble, bool)> {
    zikaron_send::node::ask_call(eps, method, &core_value(params)).map(Reading::from)
}

pub fn balance(eps: &[Endpoint], chain: u64, who: &[u8; 20]) -> Result<(u128, Reading), zikaron_send::Trouble> {
    zikaron_send::node::balance(eps, chain, who).map(|(n, r)| (n, r.into()))
}

pub fn endpoint_at(url: &str) -> Option<Box<dyn miknah_chain::rpc::Endpoint + Send>> {
    nodes::host().ok()?;
    zikaron_send::node::endpoint_at(url)
}

pub fn nodes_of(g: &Ground, chain: u64) -> Vec<Endpoint> {
    let mut out: Vec<Endpoint> = g.of(chain).map(|c| c.specs().iter().filter_map(|spec| Endpoint::parse(spec)).collect()).unwrap_or_default();
    out.extend(g.rest_asked(chain).iter().map(|b| Endpoint { chain, url: NodeAddr::rest(b, chain) }));
    out
}

pub fn log_index_in_use(c: &Chain, url: &str) -> bool {
    let given = c.log_indexes_seeded.iter().any(|s| s == url);
    (!given || miknah_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes)) && miknah_chain::seam::parse_url(url).is_ok()
}

pub fn log_indexes_of(g: &Ground) -> Vec<(u64, String)> {
    let mut out: Vec<(u64, String)> = Vec::new();
    for c in g.all() {
        for u in &c.log_indexes {
            if log_index_in_use(c, u) && !out.iter().any(|(x, y)| *x == c.chain_id && y == u) {
                out.push((c.chain_id, u.clone()));
            }
        }
    }
    out
}

pub fn index_table(g: &Ground) -> IndexTable {
    IndexTable { nodes: log_indexes_of(g), seeded: Vec::new() }
}

pub fn written_of(g: &Ground, chain: u64) -> Vec<String> {
    nodes_of(g, chain).into_iter().map(|e| e.url.for_transport().to_string()).collect()
}

pub fn settings_nodes(g: &Ground) -> Vec<Endpoint> {
    miknah_chain::action::take_asks_cap(g.log_asks.unwrap_or(miknah_literals::constants::LOG_ASKS_MAX));
    let mut out: Vec<Endpoint> = g.endpoints().iter().filter_map(|spec| Endpoint::parse(spec)).collect();
    for chain in g.chains() {
        out.extend(g.rest_asked(chain).iter().map(|b| Endpoint { chain, url: NodeAddr::rest(b, chain) }));
    }
    out
}
