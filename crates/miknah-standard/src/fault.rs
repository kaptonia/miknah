use miknah_chain::said::Revert;

use crate::gate::{Gate, Name};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Fix,
    Moved,
    Price,
    Missed,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Fix, Group::Moved, Group::Price, Group::Missed];

    pub const fn word(self) -> &'static str {
        match self {
            Group::Fix => "fix",
            Group::Moved => "moved",
            Group::Price => "price",
            Group::Missed => "missed",
        }
    }
}

const FIX: [&str; 15] = [
    "TransferFailed", "PullShort", "FundUnbound", "Expired", "OfferTaken", "RateStale", "PartyJudge", "BadConsent", "BadServingSig", "BadPayingSig", "SettleExpired", "Underfunded", "NoPanel", "PanelWord",
    "NoMembers",
];

const MOVED: [&str; 12] =
    ["AlreadyInitialized", "WrongPhase", "NotOpen", "WindowClosed", "NotPendingDraw", "DrawPending", "PanelMismatch", "TypeFiled", "NotYet", "BadPeriod", "NotParty", "NotCurrent"];

const PRICE: [&str; 2] = ["OverCap", "FeeOverflow"];

pub const PANIC: &str = "Panic";
pub const SILENT: &str = "Silent";
pub const NO_CODE: &str = "NoCode";
pub const UNKNOWN: &str = "Unknown";

pub const INSTANCE_STANDS: &str = "InstanceStands";
pub const STANDARD_ABSENT: &str = "StandardAbsent";
pub const FUND_STANDS: &str = "FundStands";
pub const FUND_IS_KEY: &str = "FundIsKey";
pub const ROTATION_OPEN: &str = "RotationOpen";
pub const FEE_SHORT: &str = "FeeShort";
pub const ROUTE_GAS_OTHER: &str = "RouteGasOther";

const OWN: [(&str, Group); 7] = [
    (INSTANCE_STANDS, Group::Moved),
    (STANDARD_ABSENT, Group::Missed),
    (FUND_STANDS, Group::Moved),
    (FUND_IS_KEY, Group::Missed),
    (ROTATION_OPEN, Group::Moved),
    (FEE_SHORT, Group::Fix),
    (ROUTE_GAS_OTHER, Group::Missed),
];

pub fn group_of(name: &str, arg: Option<u8>, act: Option<Name>) -> Group {
    if let Some((_, g)) = OWN.iter().find(|(n, _)| *n == name) {
        return *g;
    }
    match (name, arg, act) {
        ("BadAmendment", Some(1 | 2), _) => Group::Moved,
        ("BadAmendment", Some(8 | 9), _) => Group::Price,
        ("PanelMismatch", _, Some(Name::Redraw)) => Group::Missed,
        (NO_CODE, _, _) => Group::Moved,
        (n, _, _) if FIX.contains(&n) => Group::Fix,
        (n, _, _) if MOVED.contains(&n) => Group::Moved,
        (n, _, _) if PRICE.contains(&n) => Group::Price,
        _ => Group::Missed,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub name: &'static str,
    pub arg: Option<u8>,
    pub group: Group,
}

impl Refusal {
    pub fn new(name: &'static str, arg: Option<u8>, act: Option<Name>) -> Refusal {
        Refusal { name, arg, group: group_of(name, arg, act) }
    }

    pub fn by_contract(&self) -> bool {
        miknah_literals::contract::known(self.name).is_some()
    }

    pub fn of(r: &Revert, act: Option<Name>) -> Refusal {
        match r {
            Revert::Named { name, arg } => Refusal::new(name, *arg, act),
            Revert::Panic(n) => Refusal::new(PANIC, u8::try_from(*n).ok(), act),
            Revert::Silent => Refusal::new(SILENT, None, act),
            Revert::Text(_) | Revert::Unknown(_) => Refusal::new(UNKNOWN, None, act),
        }
    }

    pub fn said(&self) -> String {
        match self.arg {
            Some(n) => format!("{}({n})", self.name),
            None => self.name.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Form(String),
    Abi(String),
    CodeHash { want: String, got: String },
    Precheck { gate: Gate, refusal: Refusal, why: String },
    Chain { token: String, detail: String },
    Law { token: String, detail: String },
}

impl Fault {
    pub fn refused(name: &'static str, arg: Option<u8>, act: Option<Name>, why: impl Into<String>) -> Fault {
        let refusal = Refusal::new(name, arg, act);
        Fault::Precheck { gate: Gate::of(refusal.name), refusal, why: why.into() }
    }

    pub fn name(&self) -> String {
        match self {
            Fault::Form(_) => "E_A1_FORM".into(),
            Fault::Abi(_) => "E_A1_ABI".into(),
            Fault::CodeHash { .. } => "E_A1_CODEHASH".into(),
            Fault::Precheck { .. } => "E_V_PRECHECK".into(),
            Fault::Chain { token, .. } | Fault::Law { token, .. } => token.clone(),
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Form(s) | Fault::Abi(s) => s.clone(),
            Fault::CodeHash { want, got } => {
                format!("这个地址上的 codeHash 是 {got},标准那一枚是 {want}")
            }
            Fault::Precheck { refusal, why, .. } if why.is_empty() => refusal.said(),
            Fault::Precheck { refusal, why, .. } => format!("{}:{why}", refusal.said()),
            Fault::Chain { detail, .. } | Fault::Law { detail, .. } => detail.clone(),
        }
    }

    pub fn precheck_gate(&self) -> Option<Gate> {
        match self {
            Fault::Precheck { gate, .. } => Some(*gate),
            _ => None,
        }
    }

    pub fn refusal(&self) -> Option<&Refusal> {
        match self {
            Fault::Precheck { refusal, .. } => Some(refusal),
            _ => None,
        }
    }
}

impl From<miknah_chain::fault::Fault> for Fault {
    fn from(f: miknah_chain::fault::Fault) -> Fault {
        Fault::Chain { token: f.name().to_string(), detail: f.detail() }
    }
}

impl From<miknah_terms::token::Fault> for Fault {
    fn from(f: miknah_terms::token::Fault) -> Fault {
        Fault::Law { token: f.token.name().to_string(), detail: String::new() }
    }
}

pub type R<T> = Result<T, Fault>;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sol::src_abi::ITEMS;

    fn names() -> Vec<&'static str> {
        let own = ["MiknahStore", "MiknahVerifier", "MiknahPanelBook"];
        let mut v: Vec<&str> = ITEMS.iter().filter(|(c, k, _, _)| *k == "error" && own.contains(c)).map(|(_, _, s, _)| s.split('(').next().unwrap()).collect();
        v.sort_unstable();
        v.dedup();
        v
    }

    #[test]
    fn each_of_the_fifty_eight_refusals_falls_in_one_group_and_the_counts_are_the_papers() {
        let all = names();
        assert_eq!(all.len(), 58);
        for n in FIX.iter().chain(&MOVED).chain(&PRICE) {
            assert!(all.contains(n), "{n} is an error the contracts declare");
        }
        let count = |g: Group| all.iter().filter(|n| **n != "BadAmendment" && group_of(n, None, None) == g).count();
        assert_eq!(Group::ALL.map(count), [15, 12, 2, 28]);
        for (n, g) in [(1, Group::Moved), (2, Group::Moved), (3, Group::Missed), (7, Group::Missed), (8, Group::Price), (9, Group::Price)] {
            assert_eq!(group_of("BadAmendment", Some(n), None), g, "guard {n}: victim: one told to re-sign where the amount itself is out of range");
        }
        assert_eq!(group_of("PanelMismatch", None, Some(Name::Init)), Group::Moved);
        assert_eq!(group_of("PanelMismatch", None, Some(Name::Redraw)), Group::Missed, "a draw uses the panel frozen at activation, so a mismatch is this side's own");
    }

    #[test]
    fn what_the_contracts_do_not_name_is_told_apart() {
        let of = |r: Revert| Refusal::of(&r, None);
        assert_eq!((of(Revert::Panic(0x32)).said(), of(Revert::Panic(0x32)).group), ("Panic(50)".into(), Group::Missed));
        assert_eq!((of(Revert::Silent).name, of(Revert::Silent).group), (SILENT, Group::Missed));
        assert_eq!(Refusal::new(NO_CODE, None, None).group, Group::Moved, "no contract there yet: read again");
        let named = of(Revert::Named { name: "BadTerms", arg: Some(21) });
        assert_eq!((named.said().as_str(), named.by_contract()), ("BadTerms(21)", true));
        assert!(!Refusal::new(FEE_SHORT, None, None).by_contract());
    }
}
