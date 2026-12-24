use crate::deploy::Deployment;
use crate::lang::Key;
use miknah_literals::constants as k7;

pub const DEPLOYMENTS: [Deployment; 6] = [
    of_preset(k7::NETWORK_MAINNET, crate::deploy::Kind::Wizard, Key::DeployMainnet, k7::JUDGE_REGISTRIES_MAINNET),
    of_preset(k7::NETWORK_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainSepolia, k7::JUDGE_REGISTRIES_SEPOLIA),
    of_preset(k7::NETWORK_OP_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainOpSepolia, k7::JUDGE_REGISTRIES_OP_SEPOLIA),
    of_preset(k7::NETWORK_OP, crate::deploy::Kind::Preset, Key::ChainOpMainnet, k7::JUDGE_REGISTRIES_OP),
    of_preset(k7::NETWORK_BASE, crate::deploy::Kind::Preset, Key::ChainBase, k7::JUDGE_REGISTRIES_BASE),
    of_preset(k7::NETWORK_BASE_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainBaseSepolia, k7::JUDGE_REGISTRIES_BASE_SEPOLIA),
];

pub type DeployOwn = ();

const fn of_preset(n: k7::Network, kind: crate::deploy::Kind, label: Key, at: &'static [k7::Registry]) -> Deployment {
    Deployment { name: n.name, label, kind, chain_id: n.chain_id, registry: at[0].address, from_block: at[0].from_block, nodes: n.factory, log_indexes: n.log_indexes, own: () }
}

#[cfg(not(test))]
pub fn given_indexes(chain: u64) -> &'static [&'static str] {
    miknah_chain::deploy::log_indexes_of(chain)
}

#[cfg(test)]
pub fn given_indexes(chain: u64) -> &'static [&'static str] {
    match chain {
        1 => &["https://logs.galeed.xyz/mainnet"],
        10 => &["https://logs.galeed.xyz/optimism"],
        8_453 => &["https://logs.galeed.xyz/base"],
        11_155_111 => &["https://logs.galeed.xyz/sepolia"],
        other => miknah_chain::deploy::log_indexes_of(other),
    }
}

pub fn why_said(w: &miknah_send::Why) -> String {
    use miknah_send::Why;
    let zh = crate::lang::lang() == crate::lang::Lang::Zh;
    let say = |cn: String, en: String| if zh { cn } else { en };
    match w {
        Why::GasNotText(x) => say(format!("气的估算不是字符串:{x}"), format!("Gas estimate is not a string: {x}")),
        Why::GasNotQty(x) => say(format!("气的估算不是数字:{x}"), format!("Gas estimate is not a number: {x}")),
        Why::NoAddress => say("缺发送者地址".into(), "No sender address".into()),
        Why::NonceUnread { node } => say(format!("{node}:交易序号读不成"), format!("{node}: the transaction count could not be read")),
        Why::OnChain { tx, block, .. } => say(format!("已在链上:{tx},区块 {block}"), format!("Already on chain: {tx}, block {block}")),
        Why::TooEarly { chain, head_time, after } => say(format!("链 {chain} 的最新块时刻是 {head_time},要晚于 {after}"), format!("The latest block on chain {chain} is at {head_time}; it must be later than {after}")),
        other => miknah_send::said(other),
    }
}

pub fn seed_log_indexes(c: &mut miknah_seal::ground::Chain) -> bool {
    if !miknah_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes) {
        return false;
    }
    let mut changed = false;
    for u in given_indexes(c.chain_id) {
        if c.log_indexes_seeded.iter().any(|x| x == u) {
            continue;
        }
        if !c.log_indexes.iter().any(|x| x == u) {
            c.log_indexes.push(u.to_string());
        }
        c.log_indexes_seeded.push(u.to_string());
        changed = true;
    }
    changed
}

pub fn same_index(chain: u64, a: &str, b: &str) -> bool {
    let at = |u: &str| crate::chainx::typed(&format!("{chain}={u}")).ok().map(|x| x.url.for_transport().trim_end_matches('/').to_string());
    a == b || at(a).is_some_and(|x| at(b) == Some(x))
}

pub fn index_offered(c: &mut miknah_seal::ground::Chain, taken: &[&str]) {
    if !miknah_chain::deploy::preset_registry(c.chain_id, &c.registry) {
        return;
    }
    for u in given_indexes(c.chain_id) {
        let mut held = false;
        for i in 0..c.log_indexes.len() {
            if same_index(c.chain_id, &c.log_indexes[i], u) {
                c.log_indexes[i] = u.to_string();
                held = true;
            }
        }
        if (held || taken.contains(&u)) && !c.log_indexes_seeded.iter().any(|x| x == u) {
            c.log_indexes_seeded.push(u.to_string());
        }
    }
}

pub const DEPLOY_DEFAULT: &str = "mainnet";

pub const DEPLOY_CODE_HASH: &str = k7::REGISTRY_CODE_HASH;

#[cfg(test)]
mod tests {
    use miknah_literals::constants as k7;

    #[test]
    fn every_network_has_its_deployment_row_on_its_chain() {
        for n in k7::PRESETS {
            if n.kind == k7::PresetKind::Wallet {
                assert!(super::DEPLOYMENTS.iter().all(|d| d.chain_id != n.chain_id), "{}: a wallet chain carries no deployment a new home is offered", n.name);
                continue;
            }
            let row = super::DEPLOYMENTS.iter().find(|d| d.name == n.name).unwrap_or_else(|| panic!("{}: no deployment row", n.name));
            assert_eq!(row.chain_id, n.chain_id, "{}", n.name);
            assert_eq!(row.nodes, n.factory, "{}: the deployment row carries every factory node of the preset", n.name);
            assert_eq!(row.kind == crate::deploy::Kind::Wizard, n.name == super::DEPLOY_DEFAULT, "{}", n.name);
            assert_eq!(row.kind == crate::deploy::Kind::TestOnly, n.kind == k7::PresetKind::Test, "{}", n.name);
        }
        assert!(k7::PRESETS.iter().any(|n| n.name == super::DEPLOY_DEFAULT), "the default row is a network's");
    }

    #[test]
    fn the_deployment_test_set_is_the_test_presets_in_their_order() {
        let set: Vec<u64> = crate::deploy::test_set().map(|d| d.chain_id).collect();
        let presets: Vec<u64> = k7::presets_of(k7::PresetKind::Test).map(|n| n.chain_id).collect();
        assert_eq!(set, presets, "victim: one whose test home lays chains the deployment table does not hold, or in another order");
        assert_eq!(set, k7::factory_set(true).iter().map(|n| n.chain_id).collect::<Vec<_>>());
    }
}
