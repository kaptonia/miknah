use miknah_chain::said::Revert;
use miknah_literals::constants as k7;
use miknah_terms::u256::U256;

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
pub const FEE_SHORT: &str = "FeeShort";
pub const ROUTE_GAS_OTHER: &str = "RouteGasOther";

const OWN: [(&str, Group); 6] = [
    (INSTANCE_STANDS, Group::Moved),
    (STANDARD_ABSENT, Group::Missed),
    (FUND_STANDS, Group::Moved),
    (FUND_IS_KEY, Group::Missed),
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
pub struct Sum {
    pub chain: u64,
    pub token: String,
    pub raw: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    text: String,
    sums: Vec<Sum>,
}

impl Words {
    pub fn of(text: impl Into<String>, chain: u64, token: &str, sums: &[U256]) -> Words {
        Words { text: text.into(), sums: sums.iter().map(|x| Sum { chain, token: token.to_string(), raw: x.to_dec() }).collect() }
    }

    pub fn said(&self, one: &dyn Fn(&Sum) -> String) -> String {
        self.sums.iter().enumerate().fold(self.text.clone(), |t, (i, x)| t.replacen(&format!("{{{i}}}"), &one(x), 1))
    }

    pub fn plain(&self) -> String {
        self.said(&|x| miknah_literals::units::figure(&x.raw, None, miknah_literals::units::Form::Full, &k7::UNITS_ZH))
    }

    pub fn after(self, head: &str) -> Words {
        Words { text: format!("{head}{}", self.text), ..self }
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
}

impl From<String> for Words {
    fn from(text: String) -> Words {
        Words { text, sums: Vec::new() }
    }
}

impl From<&str> for Words {
    fn from(text: &str) -> Words {
        text.to_string().into()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Form(String),
    Abi(String),
    CodeHash { want: String, got: String },
    Precheck { gate: Gate, refusal: Refusal, why: Words },
    Chain { token: String, detail: String },
    Law { token: String, detail: String },
}

const ON_CHAIN: (&str, &str) = ("第 ", " 条链上 ");

pub fn fee_short_on(detail: &str) -> Option<u64> {
    let (_, rest) = detail.split_once(ON_CHAIN.0)?;
    rest.split_once(ON_CHAIN.1)?.0.parse().ok()
}

pub fn fee_short_by(detail: &str) -> Option<&str> {
    let (_, rest) = detail.split_once(ON_CHAIN.1)?;
    rest.split(' ').next().filter(|k| k.starts_with("0x"))
}

impl Fault {
    pub fn fee_short(chain: u64, who: &str, have: &str, need: &str, act: Option<Name>) -> Fault {
        Fault::refused(FEE_SHORT, None, act, format!("{}{chain}{}{who} 有 {},要 {}", ON_CHAIN.0, ON_CHAIN.1, k7::ether(have), k7::ether(need)))
    }

    pub fn refused(name: &'static str, arg: Option<u8>, act: Option<Name>, why: impl Into<Words>) -> Fault {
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
            Fault::CodeHash { got, .. } if !got.starts_with("0x") => got.clone(),
            Fault::CodeHash { want, got } => {
                format!("这个地址上的 codeHash 是 {got},标准那一枚是 {want}")
            }
            Fault::Precheck { .. } => self.words().plain(),
            Fault::Chain { detail, .. } | Fault::Law { detail, .. } => detail.clone(),
        }
    }

    pub fn words(&self) -> Words {
        match self {
            Fault::Precheck { refusal, why, .. } if why.is_empty() => refusal.said().into(),
            Fault::Precheck { refusal, why, .. } => why.clone().after(&format!("{}:", refusal.said())),
            f => f.detail().into(),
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
    fn a_sum_in_a_refusal_is_said_in_whole_coins_or_as_the_smallest_unit() {
        let short = Fault::fee_short(10, "0xb1", "1500000000000000", "21000000000000000", None).detail();
        assert!(short.contains("0xb1 有 0.0015 ETH,要 0.021 ETH"), "victim: one who counts eighteen digits to learn what he lacks: {short}");
        assert_eq!((fee_short_on(&short), fee_short_by(&short)), (Some(10), Some("0xb1")));
        let n = |x: u64| U256::from_u64(x);
        let f = Fault::refused("Underfunded", None, None, Words::of("账外余额 {0} 要 {1}", 10, "0xc0", &[n(0), n(101_000_000)]));
        assert_eq!(f.detail(), "Underfunded:账外余额 0 最小单位 要 101000000 最小单位", "with no one to ask what the coin is, the figure says what it counts");
        assert_eq!(f.words().said(&|x| format!("<{} {} {}>", x.chain, x.token, x.raw)), "Underfunded:账外余额 <10 0xc0 0> 要 <10 0xc0 101000000>");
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
