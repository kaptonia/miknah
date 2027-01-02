use miknah_literals::constants as k7;

pub use zikaron_anchor::deploy::blocks_in;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub address: &'static str,
    pub code_hash: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standard {
    pub verifier: At,
    pub panel: At,
    pub term: At,
    pub bench: At,
    pub logic: &'static str,
    pub proxy_code_hash: [u8; 32],
    pub initcode: [[u8; 32]; 5],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Floors {
    pub standard: u64,
    pub panel: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Preset {
    pub chain: u64,
    pub nodes: &'static [&'static str],
    pub indexes: &'static [&'static str],
    pub block_ms: u64,
    pub floors: Option<Floors>,
}

fn hash(s: &str) -> [u8; 32] {
    miknah::hexfmt::decode(s).and_then(|b| b.try_into().ok()).unwrap_or_default()
}

pub fn standard() -> &'static Standard {
    static TABLE: std::sync::OnceLock<Standard> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let at = |address, code: &str| At { address, code_hash: hash(code) };
        Standard {
            verifier: at(k7::VERIFIER, k7::VERIFIER_CODE_HASH),
            panel: at(k7::PANEL, k7::PANEL_CODE_HASH),
            term: at(k7::TERM, k7::TERM_CODE_HASH),
            bench: at(k7::BENCH, k7::BENCH_CODE_HASH),
            logic: k7::LOGIC,
            proxy_code_hash: hash(k7::PROXY_CODE_HASH),
            initcode: [k7::VERIFIER_INITCODE_HASH, k7::PANEL_INITCODE_HASH, k7::TERM_INITCODE_HASH, k7::BENCH_INITCODE_HASH, k7::LOGIC_INITCODE_HASH].map(hash),
        }
    })
}

pub fn preset(chain: u64) -> Option<Preset> {
    let n = k7::network_of(chain)?;
    let floors = n.standard_first_block.get().zip(n.panel_first_block.get()).map(|(standard, panel)| Floors { standard: *standard, panel: *panel });
    Some(Preset { chain, nodes: n.factory, indexes: n.log_indexes, block_ms: n.block_ms, floors })
}

pub fn registry() -> [u8; 20] {
    miknah::hexfmt::decode(k7::LOGIC).and_then(|b| b.try_into().ok()).unwrap_or_default()
}

pub fn public_node(url: &str) -> bool {
    crate::rest::of_lane(url).is_none() && zikaron_net::parse(url).is_some_and(|t| !zikaron_net::only_nearby(&t.host))
}

pub fn preset_registry(chain: u64, at: &[u8; 20]) -> bool {
    k7::network_of(chain).is_some() && *at == registry()
}

pub fn keeps_its_nodes(chain: u64, at: &[u8; 20], nodes: &[String]) -> bool {
    preset_registry(chain, at) && nodes.iter().any(|n| public_node(n))
}

pub fn log_indexes_of(chain: u64) -> &'static [&'static str] {
    k7::network_of(chain).map_or(&[], |n| n.log_indexes)
}

pub fn in_the_table(url: &str) -> bool {
    k7::PRESETS.iter().any(|n| n.factory.iter().chain(n.log_indexes).any(|u| *u == url))
}

pub fn said(url: &str) -> String {
    crate::seam::NodeAt::new(url).said()
}

pub fn unfilled() -> Vec<String> {
    k7::unfilled_slots().iter().map(|s| s.name.clone()).collect()
}
