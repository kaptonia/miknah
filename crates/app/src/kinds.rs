#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Kind {
    SelfCheck,
    Archive,
    Keystore,
    Vault,
    Backup,
    Path,
    CliPath,
    Sync,
    Queue,
    QueueAct,
    Settings,
    Funds,
    First,
    Door,
    Card,
    Seat,
    Keep,
    ChainCheck,
    ChainGas,
    UpdateCheck,
    UpdateFetch,
    Migrate,
    Cands,
    Papers,
    Paper,
    Audit,
    Docs,
    Plan,
    Deal,
    Term,
    Dues,
    Contracts,
    Draw,
    Addrbook,
}

impl Kind {
    pub const ALL: [Kind; 34] = [
        Kind::SelfCheck,
        Kind::Archive,
        Kind::Keystore,
        Kind::Vault,
        Kind::Backup,
        Kind::Path,
        Kind::CliPath,
        Kind::Sync,
        Kind::Queue,
        Kind::QueueAct,
        Kind::Settings,
        Kind::Funds,
        Kind::First,
        Kind::Door,
        Kind::Card,
        Kind::Seat,
        Kind::Keep,
        Kind::ChainCheck,
        Kind::ChainGas,
        Kind::UpdateCheck,
        Kind::UpdateFetch,
        Kind::Migrate,
        Kind::Cands,
        Kind::Papers,
        Kind::Paper,
        Kind::Audit,
        Kind::Docs,
        Kind::Plan,
        Kind::Deal,
        Kind::Term,
        Kind::Dues,
        Kind::Contracts,
        Kind::Draw,
        Kind::Addrbook,
    ];

    pub fn waited_at_quit(self) -> bool {
        matches!(self, Kind::Keystore | Kind::Vault | Kind::Backup | Kind::QueueAct | Kind::Settings | Kind::First | Kind::Door | Kind::Seat | Kind::Keep | Kind::Migrate | Kind::Paper | Kind::Deal | Kind::Draw)
    }

    pub fn writes_local(self) -> bool {
        matches!(self, Kind::Keystore | Kind::Sync | Kind::QueueAct | Kind::Settings | Kind::Door | Kind::Seat | Kind::Keep | Kind::ChainCheck | Kind::Paper | Kind::Deal | Kind::Draw)
    }

    pub fn reads_logs_by_index(self) -> bool {
        !matches!(self, Kind::UpdateCheck | Kind::UpdateFetch)
    }

    pub fn follows_source(self) -> bool {
        matches!(self, Kind::Archive | Kind::Sync | Kind::Queue | Kind::Settings | Kind::Funds | Kind::Card | Kind::Cands | Kind::Papers | Kind::Paper | Kind::Audit | Kind::Docs | Kind::Plan | Kind::Deal | Kind::Term | Kind::Dues | Kind::Contracts | Kind::Draw | Kind::Addrbook)
    }

    pub fn cut_when_dropped(self) -> bool {
        matches!(self, Kind::Sync | Kind::Queue | Kind::Funds | Kind::Card | Kind::Cands | Kind::Papers | Kind::Audit | Kind::Docs | Kind::Plan | Kind::Term | Kind::Dues | Kind::Contracts | Kind::Addrbook)
    }

    pub fn keeps_reads(self) -> bool {
        matches!(self, Kind::Queue | Kind::QueueAct | Kind::Settings | Kind::Funds | Kind::First | Kind::Door | Kind::Card | Kind::Cands | Kind::Papers | Kind::Paper | Kind::Audit | Kind::Docs | Kind::Plan | Kind::Deal | Kind::Term | Kind::Dues | Kind::Contracts | Kind::Draw | Kind::Addrbook)
    }

    pub fn reads_nodes(self) -> bool {
        false
    }

    pub fn keeper() -> Option<std::sync::Arc<dyn miknah_chain::settled::Keep>> {
        None
    }

    pub fn carries(self) -> bool {
        false
    }

    pub fn shown(self) -> Kind {
        self
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::SelfCheck => "selfcheck",
            Kind::Archive => "archive",
            Kind::Keystore => "keystore",
            Kind::Vault => "vault",
            Kind::Backup => "backup",
            Kind::Path => "path",
            Kind::CliPath => "clipath",
            Kind::Sync => "sync",
            Kind::Queue => "queue",
            Kind::QueueAct => "queue-act",
            Kind::Settings => "settings",
            Kind::Funds => "funds",
            Kind::First => "first",
            Kind::Door => "door",
            Kind::Card => "card",
            Kind::Seat => "seat",
            Kind::Keep => "keep",
            Kind::ChainCheck => "chain-check",
            Kind::ChainGas => "chain-gas",
            Kind::UpdateCheck => "update-check",
            Kind::UpdateFetch => "update-fetch",
            Kind::Migrate => "migrate",
            Kind::Cands => "cands",
            Kind::Papers => "papers",
            Kind::Paper => "paper",
            Kind::Audit => "audit",
            Kind::Docs => "docs",
            Kind::Plan => "plan",
            Kind::Deal => "deal",
            Kind::Term => "term",
            Kind::Dues => "dues",
            Kind::Contracts => "contracts",
            Kind::Draw => "draw",
            Kind::Addrbook => "addrbook",
        }
    }

    pub fn doing(self, writes: bool, _company: bool) -> crate::house::i18n::Key {
        use crate::house::i18n::Key as K;
        match self {
            Kind::SelfCheck => K::DoingSelfCheck,
            Kind::Archive => K::DoingArchive,
            Kind::Keystore => K::DoingKeystore,
            Kind::Vault => K::DoingVault,
            Kind::Backup => K::DoingBackup,
            Kind::Path => K::DoingPath,
            Kind::CliPath => K::DoingCliPath,
            Kind::Sync => K::DoingSync,
            Kind::Queue => K::DoingReadQueue,
            Kind::QueueAct => K::DoingDirect,
            Kind::Settings if writes => K::DoingSaveSettings,
            Kind::Settings => K::DoingReadSettings,
            Kind::Funds => K::DoingReadFunds,
            Kind::First => K::DoingFirst,
            Kind::Door => K::DoingDoor,
            Kind::Card => K::DoingCard,
            Kind::Seat => K::DoingSeat,
            Kind::Keep => K::DoingKeep,
            Kind::ChainCheck => K::DoingChainCheck,
            Kind::ChainGas => K::DoingChainGas,
            Kind::UpdateCheck => K::DoingUpdateCheck,
            Kind::UpdateFetch => K::DoingUpdateFetch,
            Kind::Migrate => K::DoingMigrate,
            Kind::Cands => K::DoingReadCands,
            Kind::Papers => K::DoingReadPapers,
            Kind::Paper => K::DoingPapers,
            Kind::Audit => K::DoingAudit,
            Kind::Docs => K::DoingReadDoc,
            Kind::Plan => K::DoingPlan,
            Kind::Deal => K::DoingDeal,
            Kind::Term => K::DoingTerm,
            Kind::Dues => K::DoingDues,
            Kind::Contracts => K::DoingContracts,
            Kind::Draw => K::DoingDraw,
            Kind::Addrbook => K::DoingBook,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;

    #[test]
    fn every_kind_is_named_once_and_a_quit_waits_for_what_is_writing() {
        let mut names: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n);
        for k in [Kind::QueueAct, Kind::Door, Kind::Backup, Kind::Keystore, Kind::Seat, Kind::Keep, Kind::Draw] {
            assert!(k.waited_at_quit(), "victim: one who closes the window while {k:?} is half way and finds his key or his payment half written");
        }
    }
}
