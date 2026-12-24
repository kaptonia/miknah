use miknah_amend::doc::Amendment;
use miknah_chain::send::Again;
use miknah_literals::constants as k7;
use miknah_terms::derive::{Action, Party};
use miknah_terms::u256::U256;

use crate::call;
use crate::fault::{Fault, R};
use crate::fault as why;
use crate::order::{Deal, Init};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Current,
    Rotation,
    Fee,
    Route,
    Verifier,
    Company,
    Holder,
    Time,
}

impl Gate {
    pub const ALL: [Gate; 8] = [Gate::Current, Gate::Rotation, Gate::Fee, Gate::Route, Gate::Verifier, Gate::Company, Gate::Holder, Gate::Time];

    pub const fn word(self) -> &'static str {
        match self {
            Gate::Current => "current",
            Gate::Rotation => "rotation",
            Gate::Fee => "fee",
            Gate::Route => "route",
            Gate::Verifier => "verifier",
            Gate::Company => "company",
            Gate::Holder => "holder",
            Gate::Time => "time",
        }
    }

    pub fn of(refusal: &str) -> Gate {
        match refusal {
            "NotCurrent" | "NotParty" => Gate::Current,
            "RouterGas" | why::ROUTE_GAS_OTHER => Gate::Route,
            why::ROTATION_OPEN => Gate::Rotation,
            why::FEE_SHORT => Gate::Fee,
            _ => Gate::Verifier,
        }
    }
}

macro_rules! acts {
    ($($at:ident => $word:literal, $again:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Name { $($at,)* }

        impl Name {
            pub const ALL: [Name; 20] = [$(Name::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Name::$at => $word,)* }
            }

            pub const fn again(self) -> Again {
                match self { $(Name::$at => Again::$again,)* }
            }
        }
    };
}

acts! {
    Consent => "consent", Same;
    AcceptFunding => "acceptFunding", Same;
    Deploy => "deploy", Same;
    Init => "init", Same;
    Redraw => "redraw", Another;
    Pay => "pay", Same;
    Credit => "credit", Same;
    Register => "register", Same;
    ClaimOnce => "claimOnce", Same;
    FileClaim => "fileClaim", Same;
    RespondPay => "respondPay", Same;
    Contest => "contest", Same;
    FollowUp => "followUp", Same;
    Settle => "settle", Same;
    AdvanceClaim => "advanceClaim", Same;
    Advance => "advance", Another;
    Terminate => "terminate", Same;
    Release => "release", Same;
    Sweep => "sweep", Another;
    Commit => "commit", Same;
}

pub type Slot = Vec<u8>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filing {
    pub claim_type: u64,
    pub rung: u64,
    pub sig: Slot,
}

#[derive(Clone, Debug)]
pub enum Act {
    Consent { party: String, digest: [u8; 32] },
    AcceptFunding { key: String },
    Deploy,
    Init(Box<Init>),
    Redraw { members: Vec<String>, amanah_hashes: Vec<[u8; 32]> },
    Pay { period: u64 },
    Credit { period: u64 },
    Register { amendment: Box<Amendment>, serving: Slot, paying: Slot },
    ClaimOnce { index: u64 },
    FileClaim { filings: Vec<Filing> },
    RespondPay { claim: u64, sig: Slot },
    Contest { claim: u64, sig: Slot },
    FollowUp { claim: u64, sig: Slot },
    Settle { claim: u64, amount: U256, expiry: u64, serving: Slot, paying: Slot },
    AdvanceClaim { claim: u64 },
    Advance { seat: u64 },
    Terminate { by: Party, sig: Slot },
    Release { serving: Slot, paying: Slot },
    Sweep { who: String, token: String },
    Commit { manifest: [u8; 32] },
}

impl Act {
    pub fn name(&self) -> Name {
        match self {
            Act::Consent { .. } => Name::Consent,
            Act::AcceptFunding { .. } => Name::AcceptFunding,
            Act::Deploy => Name::Deploy,
            Act::Init(_) => Name::Init,
            Act::Redraw { .. } => Name::Redraw,
            Act::Pay { .. } => Name::Pay,
            Act::Credit { .. } => Name::Credit,
            Act::Register { .. } => Name::Register,
            Act::ClaimOnce { .. } => Name::ClaimOnce,
            Act::FileClaim { .. } => Name::FileClaim,
            Act::RespondPay { .. } => Name::RespondPay,
            Act::Contest { .. } => Name::Contest,
            Act::FollowUp { .. } => Name::FollowUp,
            Act::Settle { .. } => Name::Settle,
            Act::AdvanceClaim { .. } => Name::AdvanceClaim,
            Act::Advance { .. } => Name::Advance,
            Act::Terminate { .. } => Name::Terminate,
            Act::Release { .. } => Name::Release,
            Act::Sweep { .. } => Name::Sweep,
            Act::Commit { .. } => Name::Commit,
        }
    }

    pub fn to(&self, deal: &Deal) -> String {
        match self {
            Act::Consent { .. } | Act::AcceptFunding { .. } => k7::LOGIC.to_ascii_lowercase(),
            Act::Deploy => miknah_terms::derive::deployer(),
            _ => deal.instance.clone(),
        }
    }

    pub fn data(&self, deal: &Deal) -> R<Vec<u8>> {
        call::of(self, deal)
    }

    pub fn paper(&self, party: Party) -> Option<Action> {
        Some(match self {
            Act::RespondPay { claim, .. } => Action::RespondPay { claim: *claim },
            Act::Contest { claim, .. } => Action::Contest { claim: *claim },
            Act::FollowUp { claim, .. } => Action::FollowUp { claim: *claim },
            Act::Settle { claim, amount, expiry, .. } => Action::Settle { claim: *claim, amount: *amount, expiry: *expiry },
            Act::Terminate { by, .. } if *by == party => Action::Terminate,
            Act::Release { .. } => Action::Release,
            _ => return None,
        })
    }
}

pub fn refuse<T>(act: Name, name: &'static str, why: impl Into<String>) -> R<T> {
    Err(Fault::refused(name, None, Some(act), why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_twenty_actions_are_named_as_the_contracts_name_them() {
        let names: Vec<&str> = Name::ALL.iter().map(|n| n.word()).collect();
        for n in &names {
            assert!(*n == "deploy" || crate::sol::src_abi::ITEMS.iter().any(|(_, k, s, _)| *k == "function" && s.split('(').next() == Some(n)), "{n}");
        }
        for judge in ["accept", "rule", "resign", "setPayout", "withdraw", "engage"] {
            assert!(!names.contains(&judge), "{judge} belongs to the judge or the guild");
        }
        let another: Vec<&str> = Name::ALL.iter().filter(|n| n.again() == Again::Another).map(|n| n.word()).collect();
        assert_eq!(another, ["redraw", "advance", "sweep"], "victim: one whose due step is answered by an earlier one that did nothing");
    }

    #[test]
    fn a_refusal_names_the_gate_that_stopped_it() {
        assert_eq!(Gate::ALL.map(Gate::word), ["current", "rotation", "fee", "route", "verifier", "company", "holder", "time"]);
        for (name, g) in [("NotCurrent", Gate::Current), ("NotParty", Gate::Current), (why::ROTATION_OPEN, Gate::Rotation), (why::FEE_SHORT, Gate::Fee), ("RouterGas", Gate::Route), ("WindowClosed", Gate::Verifier)] {
            assert_eq!(Gate::of(name), g);
        }
    }
}
