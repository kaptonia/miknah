use super::*;
use crate::fault::{Fault, Known};
use crate::lang::{fill1, t, Key};
use miknah_vault::chains::{self as cs, Kept, Refused};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Add,
    Test,
    Home,
}

pub const LABELS: [Key; cs::FIXED] = [Key::ContractDeployer, Key::ContractMulticall, Key::SetStandardContract, Key::ContractVerifier, Key::ContractPanel, Key::ContractTerm, Key::ContractBench, Key::ContractBook, Key::SetJudgeRegistry];

pub fn cell_label(i: usize) -> String {
    let key = match i {
        cs::CELL_NAME => Key::GoodsName,
        cs::CELL_CHAIN => Key::SetChainId,
        cs::CELL_FROM => Key::BasisFrom,
        cs::CELL_NODES => Key::NetRpcTitle,
        cs::CELL_REST => Key::NetRestTitle,
        cs::CELL_INDEXES => Key::NetLogIndexTitle,
        cs::CELL_TOKEN => Key::ContractToken,
        i => LABELS.get(i.wrapping_sub(cs::CELL_CONTRACTS)).copied().unwrap_or(Key::ContractToken),
    };
    t(key).to_string()
}

pub fn preset_words(chain: u64) -> String {
    let name = crate::house::coin::chain_name(chain, None);
    use miknah_literals::constants::PresetKind;
    let key = match miknah_literals::constants::network_of(chain).map(|n| n.kind) {
        Some(PresetKind::Test) => Key::ChainPresetTest,
        Some(PresetKind::Factory) => Key::ChainPresetTrade,
        _ => Key::ChainPresetWallet,
    };
    fill1(key, &name)
}

pub fn fault_of(r: &Refused) -> Fault {
    let shaped = |w: String| Fault::known(Known::SettingsShape, crate::lang::both_of(|| w.clone()));
    match r {
        Refused::Missing(v) => Fault::known(Known::FieldMissing, crate::lang::both_of(|| v.iter().map(|i| cell_label(*i)).collect::<Vec<_>>().join(" "))),
        Refused::Whole(i) => shaped(fill1(Key::ChainCellWhole, &cell_label(*i))),
        Refused::Address(i) => Fault::known(Known::AddressShape, crate::lang::both_of(|| cell_label(*i))),
        Refused::Fixed(i) => shaped(fill1(Key::ChainCellFixed, &cell_label(*i))),
        Refused::Node(u) | Refused::Index(u) => shaped(crate::chainx::address_said(u)),
        Refused::Rest(b) => shaped(b.clone()),
        Refused::TestMode => Fault::known(Known::TestModeFixed, String::new()),
        Refused::Listed(c) => Fault::known(Known::NetworkListed, c.to_string()),
        Refused::Preset(c) => shaped(preset_words(*c)),
    }
}

pub fn cell_of(r: &Refused) -> Option<usize> {
    match r {
        Refused::Missing(v) => v.first().copied(),
        Refused::Whole(i) | Refused::Address(i) | Refused::Fixed(i) => Some(*i),
        Refused::Node(_) => Some(cs::CELL_NODES),
        Refused::Rest(_) => Some(cs::CELL_REST),
        Refused::Index(_) => Some(cs::CELL_INDEXES),
        Refused::Listed(_) | Refused::Preset(_) => Some(cs::CELL_CHAIN),
        Refused::TestMode => None,
    }
}

pub fn wallet_banner(lang: crate::lang::Lang, w: &miknah_cli::deskops::chain::WalletCheck) -> Option<String> {
    use miknah_cli::deskops::chain::WalletRow as R;
    let key = match w.first_failed()? {
        R::Chain => Key::WcChainMismatch,
        R::Reach => Key::SyncNextTransport,
        R::Agree => Key::SetCoSingle,
        R::BaseFee => Key::WcNoBaseFee,
        R::Coins => return Some(crate::house::i18n::filln_in(lang, Key::WcCoinsUnread, &[&w.unread_coins().join("\u{3001}")])),
    };
    Some(crate::house::i18n::get(lang, key).0)
}

pub(super) fn check_nodes(shell: &Shell, c: &miknah_seal::ground::Chain) -> Vec<String> {
    miknah_vault::store::nodes_in(&shell.settings, c.chain_id)
}

pub(super) fn check_chain(shell: &mut Shell, cells: &[String], then: Then) -> Result<Spawned, Fault> {
    if then != Then::Test {
        shell.may_save_settings()?;
    }
    let asked = cs::asked_of(cells).map_err(|r| fault_of(&r))?;
    if then == Then::Add {
        cs::may_add(&shell.settings, asked.chain.chain_id).map_err(|r| fault_of(&r))?;
    }
    let known = shell.settings.chain(asked.chain.chain_id).is_some();
    let adds = then == Then::Add || (then == Then::Home && !known);
    let mut args = crate::house::ours::args_of(cells);
    if then == Then::Add && asked.kind == cs::Kind::Trade {
        args.push(("deploy", "true".into()));
    }
    let req = shell.asks(if adds { "chain-add" } else { "chain-check" }, &args);
    let session = shell.desk.session.fork().map_err(Fault::from)?;
    let cells = cells.to_vec();
    shell.desk.held.checked = None;
    let run = move || crate::house::landed::Landed::Chain(then, cells, miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default());
    let started = shell.house_spawn(Kind::ChainCheck, crate::house::desk::Site::Sheet(crate::house::ours::SHEET), adds, run);
    Ok(if started { Spawned::Started } else { Spawned::InFlight })
}

pub fn kept_word(k: Kept) -> Option<String> {
    let said = |k: Key| Some(t(k).to_string());
    match k {
        Kept::Contracts(n) => Some(fill1(Key::ChainKeptOrders, &n.to_string())),
        Kept::Offers(n) => Some(fill1(Key::ChainKeptSelling, &n.to_string())),
        Kept::Owed => said(Key::ChainKeptOwed),
        Kept::Former => said(Key::ChainKeptFormer),
        Kept::Unread => said(Key::ChainKeptUnread),
        Kept::Rotating => said(Key::ChainKeptRotating),
        Kept::Records => said(Key::ChainKeptRecords),
        Kept::Flowing => said(Key::ChainKeptFlowing),
        Kept::Approved => said(Key::ChainKeptApproved),
        Kept::Only => said(Key::ChainKeptOnly),
        Kept::TestMode => said(Key::FaultWhatTestModeFixed),
        Kept::NotAdded => None,
    }
}

pub fn removable(shell: &Shell, chain: u64) -> Result<(), Kept> {
    let here = cs::here_on(&shell.desk.data, &shell.desk.addr, chain);
    match cs::removable(&shell.settings, chain, here, None) {
        Err(Kept::Unread) => shell.desk.held.chains.as_ref().and_then(|all| all.iter().find(|(c, _)| *c == chain)).map_or(Err(Kept::Unread), |(_, k)| *k),
        got => got,
    }
}

pub(super) fn remove_chain(shell: &mut Shell, chain: &str) -> Result<Spawned, Fault> {
    shell.may_save_settings()?;
    let c = chain.trim().parse::<u64>().map_err(|_| fault_of(&Refused::Whole(cs::CELL_CHAIN)))?;
    match shell.own_step(crate::house::action::Action::ChainRemove, vec![("chain", c.to_string())]) {
        Ok(_) => Ok(Spawned::Started),
        Err(why) => Err(Fault::known(Known::ReadOnly, crate::lang::both_of(|| why.clone()))),
    }
}

pub fn kept_of(said: &str) -> Option<Kept> {
    let (word, n) = said.split_once(' ').unwrap_or((said, "0"));
    let n = n.parse().unwrap_or(0);
    [Kept::NotAdded, Kept::TestMode, Kept::Only, Kept::Contracts(n), Kept::Offers(n), Kept::Owed, Kept::Former, Kept::Unread, Kept::Rotating, Kept::Records, Kept::Flowing, Kept::Approved].into_iter().find(|k| k.word() == word)
}

pub(crate) fn open_here(shell: &mut Shell, root: &str) -> Result<crate::lock::Mode, Fault> {
    open_home_at(shell, root, false)
}
