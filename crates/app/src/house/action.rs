macro_rules! actions {
    ($($act:ident => $name:literal $(locked $free:ident)?),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Action {
            $($act,)*
        }

        impl Action {
            pub const ALL: &[Action] = &[$(Action::$act,)*];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Action::$act => $name,)*
                }
            }

            pub const fn halts_when_locked(self) -> bool {
                match self {
                    $(Action::$act => true $(&& stringify!($free).is_empty())?,)*
                }
            }

            pub fn of(name: &str) -> Option<Action> {
                Action::ALL.iter().copied().find(|a| a.name() == name)
            }
        }
    };
}

actions!(
    Pin => "pin" locked ok,
    Unlock => "unlock" locked ok,
    Lock => "lock" locked ok,
    TakeOver => "take-over",
    Forget => "forget" locked ok,
    Aside => "aside" locked ok,
    Words => "words" locked ok,
    Recover => "recover" locked ok,
    RecoverCancel => "recover-cancel" locked ok,
    KeyFile => "key-file" locked ok,
    Route => "route" locked ok,
    Pick => "pick" locked ok,
    FilePass => "file-pass" locked ok,
    First => "first" locked ok,
    Network => "network" locked ok,
    Role => "role" locked ok,
    Payout => "payout" locked ok,
    Skip => "skip" locked ok,
    Seat => "seat",
    Page => "page",
    Refresh => "refresh",
    Url => "url" locked ok,
    OpenFile => "open-file" locked ok,
    Word => "word" locked ok,
    I18nMiss => "i18n-miss" locked ok,
    Input => "input" locked ok,
    Tick => "tick" locked ok,
    Selfcheck => "self-check" locked ok,
    DoorWait => "door-wait" locked ok,
    DoorApprove => "door-approve",
    DoorDecline => "door-decline",
    QueueOpen => "queue-open",
    QueueCheck => "queue-check",
    QueueVoid => "queue-void",
    QueueResend => "queue-resend",
    QueueRaise => "queue-raise",
    QueueHandled => "queue-handled",
    IdOpen => "id-open",
    IdClose => "id-close",
    IdMove => "id-move",
    IdEnter => "id-enter",
    SetSwitch => "set-switch",
    SetRename => "set-rename",
    SetRemove => "set-remove",
    SetPrimary => "set-primary",
    SetAutolock => "set-autolock",
    SetBackup => "set-backup",
    SetBackupRestore => "set-backup-restore",
    SetCliDesktop => "set-cli-desktop",
    SetCliAnchor => "set-cli-anchor",
    SetNew => "set-new",
    SetNewVerify => "set-new-verify",
    SetNewClose => "set-new-close",
    SetImport => "set-import",
    SetRestore => "set-restore",
    SetPasscode => "set-passcode",
    SetPhrase => "set-phrase",
    SetPhraseClose => "set-phrase-close",
    SetExport => "set-export",
    SetLang => "set-lang" locked ok,
    SetZone => "set-zone",
    SetEvery => "set-every",
    SetLook => "set-look",
    SetChainHome => "set-chain-home",
    SetEndpoints => "set-endpoints",
    ChainsRead => "chains-read",
    ChainDeploy => "chain-deploy",
    ChainRemove => "chain-remove",
    FundSet => "fund-set",
    PayoutSet => "payout-set",
    FundsRead => "funds-read",
    FundOpen => "fund-open",
    FundClose => "fund-close",
    FundBind => "fund-bind",
    FundAllow => "fund-allow",
    TokenAdd => "token-add",
    TokenRemove => "token-remove",
    TokenDecimals => "token-decimals",
    ZkRead => "zk-read",
    ZkLink => "zk-link",
    ZkDir => "zk-dir",
    SetNotifyAll => "set-notify-all",
    SetNotifyOthers => "set-notify-others",
    SetResetup => "set-resetup",
    CandsRead => "cands-read",
    CandOpen => "cand-open",
    CandAdd => "cand-add",
    CandRename => "cand-rename",
    CandRemove => "cand-remove",
    PapersRead => "papers-read",
    TplOpen => "template-open",
    TplNew => "template-new",
    TplCopy => "template-copy",
    TplSave => "template-save",
    TplCoin => "template-coin",
    TplPick => "template-pick",
    TplFile => "template-file",
    TplRemove => "template-remove",
    AnnexAdd => "annex-add",
    AnnexOpen => "annex-open",
    AnnexSave => "annex-save",
    TypeOpen => "type-open",
    TypeSave => "type-save",
    TypeRemove => "type-remove",
    DraftMake => "draft-make",
    DraftSave => "draft-save",
    CandAudit => "cand-audit",
    DocOpen => "doc-open",
    DocPick => "doc-pick",
    DocCand => "doc-cand",
    DocTemplate => "doc-template",
    TermsSave => "terms-save",
    DocImport => "doc-import",
    ImportRun => "import-run",
    OfferSign => "offer-sign",
    BatchHalt => "batch-halt",
    OfferSave => "offer-save",
    ReceiptSign => "receipt-sign",
    TextIn => "text-in",
    Activate => "activate",
    PackSave => "pack-save",
    EvidenceOpen => "evidence-open",
    EvidenceSend => "evidence-send",
    EvidenceSeal => "evidence-seal",
    TermOpen => "term-open",
    Pay => "pay",
    Credit => "contract-credit",
    ClaimOnce => "contract-claim-once",
    AmendMake => "amend-make",
    AmendSign => "amend-sign",
    AmendSave => "amend-save",
    AmendRegister => "amend-register",
    Terminate => "terminate",
    ReleaseSign => "release-sign",
    Release => "release",
    Sweep => "sweep",
    Advance => "advance",
    Redraw => "redraw",
    ContractsTab => "contracts-tab",
    BookAdd => "book-add",
    BookRename => "book-rename",
    BookReaddress => "book-readdress",
    BookRemove => "book-remove",
    ContractLabel => "contract-label",
    Consent => "consent",
    Win => "win" locked ok,
    WinPage => "win-page" locked ok,
    WinRail => "win-rail" locked ok,
    WinKeyPress => "win-press" locked ok,
    WinType => "win-type" locked ok,
    WinClick => "win-click" locked ok,
    WinIcon => "win-icon" locked ok,
    WinShot => "win-shot" locked ok,
    WinSize => "win-size" locked ok,
    WinLock => "win-lock" locked ok,
    WinUnlock => "win-unlock" locked ok,
    WinKey => "win-key" locked ok,
    WinVault => "win-vault" locked ok,
    WinAwait => "win-await" locked ok,
    WinRelease => "win-release" locked ok,
    WinJoin => "win-join" locked ok,
    WinFrame => "win-frame" locked ok,
    WinSettle => "win-settle" locked ok,
    WinPick => "win-pick" locked ok,
    WinSync => "win-sync" locked ok,
    WinPass => "win-pass" locked ok,
);

#[cfg(test)]
mod tests {
    use super::Action;

    #[test]
    fn every_step_has_one_name_and_is_found_by_it() {
        let mut names: Vec<&str> = Action::ALL.iter().map(|a| a.name()).collect();
        assert!(Action::ALL.iter().all(|a| Action::of(a.name()) == Some(*a)));
        let n = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), n);
    }

    #[test]
    fn what_reads_or_sends_waits_for_the_passcode() {
        for a in [Action::QueueVoid, Action::QueueResend, Action::QueueRaise, Action::DoorApprove, Action::Consent, Action::Page, Action::SetRemove] {
            assert!(a.halts_when_locked(), "victim: one whose locked machine still sends when a page behind the lock is pressed: {}", a.name());
        }
        assert!(!Action::Unlock.halts_when_locked() && !Action::Url.halts_when_locked(), "a link that comes while locked is kept, not refused");
    }
}
