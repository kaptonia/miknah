use std::sync::Arc;

use miknah_claims::outbox::At;
use miknah_contracts::detail::Owed;
use miknah_contracts::ended::Past;
use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Awaits {
    Sign,
    Register,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Amend {
    pub seq: u64,
    pub made: u64,
    pub awaits: Awaits,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offered {
    pub claim: u64,
    pub amount: U256,
    pub expiry: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Dossier {
    pub handed: bool,
    pub judge_after: Option<u64>,
    pub current: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub manifest: String,
    pub dossier: bool,
    pub at: At,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct More {
    pub amends: Vec<Amend>,
    pub offers: Vec<Offered>,
    pub release_signed: bool,
    pub paying: Option<u64>,
    pub owed: Vec<Owed>,
    pub dossier: Dossier,
    pub dossiers: Vec<String>,
    pub past: std::sync::Arc<Past>,
    pub told: bool,
}

impl More {
    pub fn with_what_was_told(&self, was: &More) -> More {
        More { offers: self.offers.clone(), release_signed: self.release_signed, paying: self.paying, ..was.clone() }
    }
}

#[derive(Clone, Debug)]
pub struct Case<'a> {
    pub chain: u64,
    pub contract: &'a str,
    pub title: &'a str,
    pub token: &'a str,
    pub now: u64,
    pub stands: Option<(&'a Deal, Live)>,
    pub more: Arc<More>,
    pub packages: Vec<Package>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reg {
    pub chain: u64,
    pub digest: String,
    pub at: Option<u64>,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub chain: u64,
    pub id: String,
    pub title: String,
    pub from: String,
    pub came: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renew {
    pub why: String,
    pub address: String,
    pub guild: bool,
    pub count: u64,
    pub first_expiry: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Got {
    pub chain: u64,
    pub id: String,
    pub title: String,
    pub expiry: u64,
    pub now: u64,
    pub moved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub chain: u64,
    pub id: String,
    pub title: String,
    pub contract: String,
    pub by: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    Claim,
    Prove,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub flow: String,
    pub leg: Leg,
    pub to: u64,
    pub on_network_page: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub chain: u64,
    pub tx: String,
    pub what: String,
    pub period: Option<u64>,
    pub lost: bool,
}

#[derive(Clone, Debug)]
pub struct Facts<'a> {
    pub me: Party,
    pub address: &'a str,
    pub now: u64,
    pub unread: Vec<(u64, String)>,
    pub away: Vec<u64>,
    pub cases: Vec<Case<'a>>,
    pub regs: Vec<Reg>,
    pub drafts: Vec<Draft>,
    pub renews: Vec<Renew>,
    pub autos: Vec<Renew>,
    pub got: Vec<Got>,
    pub taken: Vec<Taken>,
    pub moves: Vec<Move>,
    pub sent: Vec<Sent>,
    pub backed_up: bool,
}

impl<'a> Facts<'a> {
    pub fn none(me: Party, address: &'a str, now: u64) -> Facts<'a> {
        Facts { me, address, now, unread: Vec::new(), away: Vec::new(), cases: Vec::new(), regs: Vec::new(), drafts: Vec::new(), renews: Vec::new(), autos: Vec::new(), got: Vec::new(), taken: Vec::new(), moves: Vec::new(), sent: Vec::new(), backed_up: true }
    }

    pub fn is_away(&self, chain: u64) -> bool {
        self.away.contains(&chain)
    }
}
