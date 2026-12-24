use miknah_literals::literals as lit;
use miknah_terms::derive::{Action, Party};
use miknah_terms::doc::Members;
use miknah_terms::sig::{verify, Answer};
use miknah_terms::u256::U256;

use crate::pack::Pack;
use crate::table::{read, slot};
use crate::token::{up, Fault, Token};

const SETTLE: [&str; 8] = ["v", "chainId", "instance", "by", "claim", "amount", "expiry", "sig"];
const RELEASE: [&str; 5] = ["v", "chainId", "instance", "by", "sig"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settle {
    pub chain_id: u64,
    pub instance: String,
    pub by: Party,
    pub claim: u64,
    pub amount: U256,
    pub expiry: u64,
    pub sig: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub chain_id: u64,
    pub instance: String,
    pub by: Party,
    pub sig: String,
}

fn by(m: &Members<'_>) -> Option<Party> {
    let n = m.int("by")?;
    Party::ALL.into_iter().find(|p| p.number() == n)
}

pub fn settle(b: &[u8]) -> Result<Settle, Fault> {
    let value = read(b)?;
    let m = Members::table(&value, &SETTLE, &[], [Token::Settle, Token::SettleMissing, Token::SettleClosed])?;
    if m.text("v") != Some(lit::DOC_SETTLE) {
        return Err(Fault::new(Token::SettleV));
    }
    Ok(Settle {
        chain_id: m.int("chainId").ok_or(Fault::new(Token::SettleChain))?,
        instance: m.hex20("instance").ok_or(Fault::new(Token::SettleInstance))?,
        by: by(&m).ok_or(Fault::new(Token::SettleBy))?,
        claim: m.int("claim").ok_or(Fault::new(Token::SettleClaim))?,
        amount: m.dec256("amount").ok_or(Fault::new(Token::SettleAmount))?,
        expiry: m.int("expiry").ok_or(Fault::new(Token::SettleExpiry))?,
        sig: slot(&m, "sig").ok_or(Fault::new(Token::SettleSig))?,
    })
}

pub fn release(b: &[u8]) -> Result<Release, Fault> {
    let value = read(b)?;
    let m = Members::table(&value, &RELEASE, &[], [Token::Release, Token::ReleaseMissing, Token::ReleaseClosed])?;
    if m.text("v") != Some(lit::DOC_RELEASE) {
        return Err(Fault::new(Token::ReleaseV));
    }
    Ok(Release {
        chain_id: m.int("chainId").ok_or(Fault::new(Token::ReleaseChain))?,
        instance: m.hex20("instance").ok_or(Fault::new(Token::ReleaseInstance))?,
        by: by(&m).ok_or(Fault::new(Token::ReleaseBy))?,
        sig: slot(&m, "sig").ok_or(Fault::new(Token::ReleaseSig))?,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Consent {
    pub answer: Answer,
    pub digest: [u8; 32],
}

fn consent(pack: &Pack, chain_id: u64, instance: &str, act: &Action, sig: &str, key: &str) -> Result<Consent, Fault> {
    if chain_id != pack.chain_id() || instance != pack.bound.instance  {
        return Err(Fault::new(Token::BindInstance));
    }
    let digest = pack.contract().action_digest(act).map_err(up)?;
    let answer = verify(&digest, sig, key).map_err(up)?;
    Ok(Consent { answer, digest })
}

pub fn bind_settle(pack: &Pack, s: &Settle, key: &str) -> Result<Consent, Fault> {
    consent(pack, s.chain_id, &s.instance, &Action::Settle { claim: s.claim, amount: s.amount, expiry: s.expiry }, &s.sig, key)
}

pub fn bind_release(pack: &Pack, r: &Release, key: &str) -> Result<Consent, Fault> {
    consent(pack, r.chain_id, &r.instance, &Action::Release, &r.sig, key)
}
