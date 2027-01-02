use miknah_ui::rail::Voice;

use crate::house::i18n::{Key, Lang};
use crate::house::shell::{Shell, Table};
use crate::task::Kind;

pub fn chains_of(data: &str, addr: &str) -> Vec<u64> {
    miknah_vault::store::home_settings(data, addr).ok().flatten().map(|h| h.chains.iter().map(|c| c.chain_id).collect()).unwrap_or_default()
}

pub fn forget(sh: &mut Shell, settings: &miknah_vault::settings::Settings) {
    let chains: Vec<u64> = settings.chains.iter().map(|c| c.chain_id).collect();
    sh.chains_are(&chains);
    for c in &settings.chains {
        let o = sh.on_mut(c.chain_id);
        *o = crate::house::shell::On { chain: c.chain_id, nodes: c.nodes.len(), table: if c.nodes.is_empty() { Table::Unset } else { Table::Unread }, ..Default::default() };
    }
}

pub fn land(sh: &mut Shell, h: &crate::house::refresh::Head, at: u64) {
    let o = sh.on_mut(h.chain);
    match &h.got {
        Ok((block, agreement)) => {
            o.table = Table::Ready;
            o.block = Some(*block);
            o.agreement = Some(agreement.clone());
            o.read_at = Some(at);
            o.failed = None;
        }
        Err((name, why)) => {
            o.table = match name.as_str() {
                "E_CHAIN_WRONG" => Table::WrongChain,
                "E_CHAIN_ENDPOINT" => Table::Bad,
                _ if o.table == Table::Ready => Table::Ready,
                _ => Table::Unread,
            };
            o.failed = Some((name.clone(), why.clone()));
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Say {
    Doing { kind: Kind, others: usize },
    Sending { word: Key, others: usize },
    Syncing,
    Done,
    NoNodes(String),
    WrongChain,
    BadTable,
    FailedOn(String),
    ReadAt { at: u64, now: u64 },
    Never,
}

pub fn task_key(k: Kind) -> Key {
    match k {
        Kind::SelfCheck => Key::TaskSelfCheck,
        Kind::Archive => Key::TaskArchive,
        Kind::Keystore => Key::TaskKeystore,
        Kind::Vault => Key::TaskVault,
        Kind::Backup => Key::WizBackupTitle,
        Kind::Path => Key::TaskPath,
        Kind::CliPath => Key::TaskCliPath,
        Kind::Sync => Key::TaskSync,
        Kind::Queue => Key::NavQueue,
        Kind::QueueAct => Key::TaskQueueAct,
        Kind::Settings => Key::NavSettings,
        Kind::Funds => Key::TaskWallet,
        Kind::Others => Key::TaskHome,
        Kind::Remind => Key::TaskRemind,
        Kind::First => Key::TaskFirst,
        Kind::Door => Key::TaskDoor,
        Kind::Card => Key::TaskCard,
        Kind::Seat => Key::TaskSeat,
        Kind::Keep => Key::TaskKeep,
        Kind::ChainCheck => Key::TaskChainCheck,
        Kind::ChainGas => Key::TaskChainGas,
        Kind::UpdateCheck => Key::TaskUpdateCheck,
        Kind::UpdateFetch => Key::TaskUpdateFetch,
        Kind::Migrate => Key::TaskMigrate,
        Kind::Cands => Key::TaskCands,
        Kind::Papers => Key::TaskPapers,
        Kind::Paper => Key::TaskPaper,
        Kind::Audit => Key::TaskAudit,
        Kind::Docs => Key::TaskDocs,
        Kind::Plan => Key::TaskPlan,
        Kind::Deal => Key::TaskDeal,
        Kind::Term => Key::TaskTerm,
        Kind::Dues => Key::TaskDues,
        Kind::Contracts => Key::TaskContracts,
        Kind::Draw => Key::TaskDraw,
        Kind::Addrbook => Key::NavAddrbook,
        Kind::Post => Key::MsgNet,
        Kind::PostRead => Key::TaskPostRead,
        Kind::PostLook => Key::TaskPostLook,
        Kind::PostFetch => Key::TaskPostFetch,
        Kind::Watch => Key::CgTitle,
        Kind::Keys => Key::IdRotate,
        Kind::Renew => Key::TpAutoResign,
        Kind::Wallet => Key::TaskBalances,
        Kind::Flows => Key::TaskFlows,
        Kind::Quote => Key::TaskQuote,
        Kind::Export => Key::TaskExport,
        Kind::Company => Key::TaskCompany,
    }
}

pub fn task_word(lang: Lang, k: Kind) -> String {
    crate::house::i18n::get(lang, task_key(k)).0
}

fn counted(lang: Lang, name: &str, others: usize) -> String {
    if others > 0 {
        crate::house::i18n::filln_in(lang, Key::SyncDoingMore, &[name, &(others + 1).to_string()])
    } else {
        crate::house::i18n::filln_in(lang, Key::SyncDoing, &[name])
    }
}

pub fn say_words_by(lang: Lang, s: &Say, named: &dyn Fn(Kind) -> String) -> (String, Voice) {
    let t = |k: Key| crate::house::i18n::get(lang, k).0;
    match s {
        Say::Doing { kind, others } => (counted(lang, &named(*kind), *others), Voice::Task),
        Say::Sending { word, others } => (counted(lang, &t(*word), *others), Voice::Task),
        Say::Syncing => (t(Key::SyncSyncing), Voice::Quiet),
        Say::Done => (t(Key::SyncDone), Voice::Quiet),
        Say::NoNodes(chain) => (crate::house::i18n::filln_in(lang, Key::SyncNoNodesOn, &[chain]), Voice::Bad),
        Say::BadTable => (t(Key::SyncBad), Voice::Bad),
        Say::WrongChain => (t(Key::SyncWrongChain), Voice::Bad),
        Say::FailedOn(name) => (crate::house::i18n::filln_in(lang, Key::SyncReadFailOn, &[name]), Voice::Bad),
        Say::ReadAt { at, now } => (crate::house::i18n::filln_in(lang, Key::SyncLastAt, &[&miknah_contracts::when::clock_or_day(*at, *now)]), Voice::Quiet),
        Say::Never => (t(Key::SyncNotYet), Voice::Quiet),
    }
}

pub fn next_of(name: &str) -> Key {
    match name {
        "E_CHAIN_ENDPOINT" => Key::SyncNextEndpoint,
        "E_CHAIN_DISAGREE" => Key::SyncNextDisagree,
        "E_CHAIN_UNREAD" => Key::SyncNextUnread,
        "E_CHAIN_ECHO" => Key::SyncNextEcho,
        "E_CHAIN_USAGE" => Key::SyncNextUsage,
        "E_CHAIN_LOG_INDEX" => Key::FaultNextLogIndex,
        "E_CHAIN_OVER_ASKS" => Key::FaultNextOverAsks,
        _ => Key::SyncNextTransport,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_the_status_row_is_said_in_both_languages() {
        let all = [Say::Doing { kind: Kind::Backup, others: 0 }, Say::Sending { word: Key::DoingPay, others: 2 }, Say::Syncing, Say::Done, Say::NoNodes("Base".into()), Say::BadTable, Say::WrongChain, Say::FailedOn("Base".into()), Say::ReadAt { at: 1_800_000_000, now: 1_800_000_060 }, Say::Never];
        for s in &all {
            let of = |l: Lang| say_words_by(l, s, &|k| task_word(l, k)).0;
            let (zh, en) = (of(Lang::Zh), of(Lang::En));
            assert!(zh != en && !zh.contains('{') && !en.contains('{'), "{s:?}: {zh} / {en}");
        }
        for k in Kind::ALL {
            let en = task_word(Lang::En, k);
            assert!(!en.is_empty() && en != k.as_str(), "victim: one who reads an inner name on the status row: {k:?}");
        }
    }

    #[test]
    fn a_chain_read_before_keeps_standing_when_one_read_fails_and_a_wrong_chain_does_not() {
        let mut sh = Shell::default();
        let head = |got| crate::house::refresh::Head { chain: 1, got };
        land(&mut sh, &head(Ok((9, "agreed".into()))), 5);
        land(&mut sh, &head(Err(("E_CHAIN_TRANSPORT".into(), "x".into()))), 6);
        assert_eq!((sh.table_on(1), sh.on(1).and_then(|o| o.read_at), sh.failed_any().is_some()), (Table::Ready, Some(5), true));
        land(&mut sh, &head(Err(("E_CHAIN_WRONG".into(), "x".into()))), 7);
        assert_eq!(sh.table_on(1), Table::WrongChain, "victim: one who pays on the chain his node is not on");
        land(&mut sh, &head(Ok((10, "agreed".into()))), 8);
        assert!(sh.failed_any().is_none());
    }
}
