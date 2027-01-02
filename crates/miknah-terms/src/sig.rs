use miknah_galeed as k1;

use crate::derive::{offer_digest, Action, Contract, Party};
use crate::doc::Terms;
use crate::token::{Fault, Token};
use crate::u256::U256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    Signed,
    ByCall,
}

impl Answer {
    pub const ALL: [Answer; 2] = [Answer::Signed, Answer::ByCall];

    pub const fn name(self) -> &'static str {
        match self {
            Answer::Signed => "SIG_SIGNED",
            Answer::ByCall => "SIG_BY_CALL",
        }
    }
}

pub fn is_slot(slot: &str) -> bool {
    slot.is_empty() || k1::hexform::is_hex65(slot)
}

pub fn verify(digest: &[u8; 32], slot: &str, key: &str) -> Result<Answer, Fault> {
    if slot.is_empty() {
        return Ok(Answer::ByCall);
    }
    let signer = signer(digest, slot)?;
    if signer != key {
        return Err(Fault::new(Token::SigSigner));
    }
    Ok(Answer::Signed)
}

pub fn signer(digest: &[u8; 32], slot: &str) -> Result<String, Fault> {
    if !k1::hexform::is_hex65(slot) {
        return Err(Fault::new(Token::SigForm));
    }
    let raw = k1::hexform::decode_form(slot);
    let (mut r, mut s) = ([0u8; 32], [0u8; 32]);
    r.copy_from_slice(&raw[..32]);
    s.copy_from_slice(&raw[32..64]);
    let v = raw[64];
    if v != 27 && v != 28 {
        return Err(Fault::new(Token::SigV));
    }
    if !k1::sign::scalar_in_range(&r) || !k1::sign::scalar_in_range(&s) {
        return Err(Fault::new(Token::SigRange));
    }
    if k1::sign::is_high_s(&s) {
        return Err(Fault::new(Token::SigHighS));
    }
    k1::sign::recover(digest, &r, &s, v - 27).map(|a| k1::hash::hex_encode(&a)).ok_or_else(|| Fault::new(Token::SigRecover))
}

const ORDER: U256 = U256([0xbfd2_5e8c_d036_4141, 0xbaae_dce6_af48_a03b, 0xffff_ffff_ffff_fffe, 0xffff_ffff_ffff_ffff]);

fn within_order(digest: &[u8; 32]) -> [u8; 32] {
    let (less, below) = U256::from_be(digest).overflowing_sub(&ORDER);
    if below { *digest } else { less.to_be() }
}

pub fn sign_secp256k1(privkey: &[u8; 32], digest: &[u8; 32]) -> Option<(String, String)> {
    let key = k1::sign::Privkey::from_bytes(privkey)?;
    let sig = k1::sign::sign_digest(&key, &within_order(digest));
    let mut raw = [0u8; 65];
    raw[..32].copy_from_slice(&sig.r);
    raw[32..64].copy_from_slice(&sig.s);
    raw[64] = sig.v;
    Some((k1::hash::hex_encode(&raw), k1::hash::hex_encode(&key.address())))
}

pub fn verify_offer(t: &Terms, slot: &str) -> Result<Answer, Fault> {
    verify(&offer_digest(t)?, slot, &t.serving_key)
}

pub fn verify_contract(k: &Contract<'_>, slot: &str) -> Result<Answer, Fault> {
    verify(&k.contract_digest, slot, &k.paying_key)
}

pub fn verify_action(k: &Contract<'_>, act: &Action, party: Party, key: &str, slot: &str) -> Result<Answer, Fault> {
    let digest = k.action_digest(act)?;
    if !act.admits(k.terms, party) {
        return Err(Fault::new(Token::ActionParty));
    }
    verify(&digest, slot, key)
}
