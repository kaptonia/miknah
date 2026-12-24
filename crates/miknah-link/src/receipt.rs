use miknah_galeed as k1;
use miknah_literals::literals as lit;
use miknah_terms::derive::contract;
use miknah_terms::doc::Members;
use miknah_terms::sig::{verify_contract, Answer};

use crate::payload::Payload;
use crate::table::{read, slot};
use crate::token::{up, Fault, Token};

const MEMBERS: [&str; 6] = ["v", "termsHash", "pick", "payingKey", "payingFund", "sig"];

#[derive(Clone, Debug)]
pub struct Receipt {
    pub value: k1::Value,
    pub terms_hash: String,
    pub pick: u64,
    pub paying_key: String,
    pub paying_fund: String,
    pub sig: String,
}

pub fn receipt(b: &[u8]) -> Result<Receipt, Fault> {
    of_value(read(b)?)
}

pub fn of_value(value: k1::Value) -> Result<Receipt, Fault> {
    let m = Members::table(&value, &MEMBERS, &[], [Token::Receipt, Token::ReceiptMissing, Token::ReceiptClosed])?;
    if m.text("v") != Some(lit::DOC_RECEIPT) {
        return Err(Fault::new(Token::ReceiptV));
    }
    let terms_hash = m.hex32("termsHash").ok_or(Fault::new(Token::ReceiptTerms))?;
    let pick = m.int("pick").ok_or(Fault::new(Token::ReceiptPick))?;
    let paying_key = m.hex20("payingKey").ok_or(Fault::new(Token::ReceiptPaying))?;
    let paying_fund = m.hex20("payingFund").ok_or(Fault::new(Token::ReceiptFund))?;
    let sig = slot(&m, "sig");
    Ok(Receipt { terms_hash, pick, paying_key, paying_fund, sig: sig.ok_or(Fault::new(Token::ReceiptSig))?, value })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bound {
    pub contract_id: [u8; 32],
    pub instance: String,
    pub contract_digest: [u8; 32],
    pub offer_digest: [u8; 32],
    pub serving: Answer,
    pub paying: Answer,
}

pub fn bind_receipt(p: &Payload, r: &Receipt) -> Result<Bound, Fault> {
    let serving = p.serving.ok_or(Fault::new(Token::BindDraft))?;
    if r.terms_hash != k1::hash::hex_encode(&p.terms.terms_hash) {
        return Err(Fault::new(Token::BindTerms));
    }
    let k = contract(&p.terms, &r.paying_key, &r.paying_fund, r.pick).map_err(up)?;
    let paying = verify_contract(&k, &r.sig).map_err(up)?;
    Ok(Bound { contract_id: k.contract_id, contract_digest: k.contract_digest, offer_digest: k.offer_digest, instance: k.instance, serving, paying })
}
