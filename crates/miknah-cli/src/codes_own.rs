use std::sync::OnceLock;

macro_rules! words {
    ($(#[$m:meta])* $name:ident $count:literal { $($at:ident => $word:literal,)* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name { $($at,)* }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $($name::$at => $word,)* }
            }

            pub const ALL: [$name; $count] = [$($name::$at,)*];
        }
    };
}

words! {
    Reason 23 {
        Args => "E_ARGS",
        Unreadable => "E_UNREADABLE",
        Key => "E_KEY",
        Queued => "E_QUEUED",
        TxStatus => "E_TX_STATUS",
        TxNotYet => "E_TX_NOT_YET",
        TxVoid => "E_TX_VOID",
        Unreachable => "E_UNREACHABLE",
        Desktop => "E_DESKTOP",
        OnDesktop => "E_ON_DESKTOP",
        OutcomeLost => "E_OUTCOME_LOST",
        CredentialExpired => "E_CREDENTIAL_EXPIRED",
        CredentialMissing => "E_CREDENTIAL_MISSING",
        CredentialShape => "E_CREDENTIAL_SHAPE",
        CredentialPassMissing => "E_CREDENTIAL_PASS_MISSING",
        CredentialPassUnknown => "E_CREDENTIAL_PASS_UNKNOWN",
        DoorUnread => "E_DOOR_UNREAD",
        DoorShut => "E_DOOR_SHUT",
        InFlight => "E_IN_FLIGHT",
        Rekeying => "E_REKEYING",
        Locked => "E_LOCKED",
        NoHome => "E_NO_HOME",
        Denied => "E_APP_DENIED",
    }
}

words! {
    Key 31 {
        Ok => "ok",
        Reason => "reason",
        Detail => "detail",
        Token => "token",
        Count => "count",
        State => "state",
        Tx => "tx",
        BlockNumber => "blockNumber",
        Dropped => "dropped",
        Entries => "entries",
        EntryId => "entryId",
        Files => "files",
        Held => "held",
        KitId => "kitId",
        Ledger => "ledger",
        Owed => "owed",
        Path => "path",
        Seq => "seq",
        Written => "written",
        Unkept => "unkept",
        Data => "data",
        HeldBy => "heldBy",
        HeldPid => "heldPid",
        MarkUnread => "markUnread",
        MirrorCutAt => "mirrorCutAt",
        MirrorFrom => "mirrorFrom",
        OtherMachine => "otherMachine",
        Stale => "stale",
        StaleSays => "staleSays",
        Writable => "writable",
        Theirs => "theirs",
    }
}

impl Reason {
    pub fn of_name(name: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.as_str() == name)
    }
}

pub fn desk_names() -> [&'static str; 0] {
    []
}

pub fn desk_reason(code: &str) -> Option<(Reason, Option<&'static str>)> {
    Reason::of_name(code).or_else(|| Reason::of_name(&format!("E_{}", code.to_ascii_uppercase()))).map(|r| (r, None))
}

pub fn law_names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = miknah_terms::token::Token::OWN.iter().map(|t| t.name()).collect();
    v.extend(miknah_link::token::Token::OWN.iter().map(|t| t.name()));
    v.extend(miknah_amend::token::Token::OWN.iter().map(|t| t.name()));
    v
}

pub fn down_names() -> &'static [&'static str] {
    static NAMES: OnceLock<Vec<&'static str>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let upper: Vec<&str> = Reason::ALL.iter().map(|r| r.as_str()).collect();
        let mut v: Vec<&'static str> = law_names().into_iter().chain(crate::said::names()).filter(|n| !upper.contains(n)).collect();
        v.sort_unstable();
        v.dedup();
        v
    })
}

pub fn credential(t: &miknah_seal::Trouble) -> Option<crate::fault::Fault> {
    use miknah_seal::Code as C;
    let said = match t.code {
        C::CredentialExpired => crate::out::Said::CredentialExpired,
        C::CredentialMissing => crate::out::Said::CredentialMissing,
        C::CredentialShape => crate::out::Said::CredentialShape,
        C::CredentialPassMissing => crate::out::Said::CredentialPassMissing,
        C::CredentialPassUnknown => crate::out::Said::CredentialPassUnknown,
        _ => return None,
    };
    let token = crate::sealed::word(t.code);
    let (reason, _) = desk_reason(&token)?;
    if let (C::CredentialMissing, Some(rest)) = (t.code, t.tail.strip_prefix(crate::sealed::UNFOUND)) {
        let (unread, detail) = rest.split_once('\u{0}').unwrap_or((rest, ""));
        return Some(crate::fault::Fault::named(reason.as_str(), format!("{}({unread} {detail})", crate::out::Said::NoMachine.text())));
    }
    Some(crate::fault::Fault::named(reason.as_str(), format!("{}({})", said.text(), t.tail)))
}
