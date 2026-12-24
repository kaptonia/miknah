use miknah_galeed::canon::canonical;
use miknah_galeed::hash::hex_encode;
use miknah_galeed::Value;
use miknah_literals::constants as k7;
use miknah_literals::literals as lit;
use miknah_terms::derive::{digest, instance_of, proxy_code_hash, Action, Party};
use miknah_terms::doc::terms;
use miknah_terms::form;
use miknah_terms::sig::verify;
use miknah_terms::u256::U256;

use crate::action::{release, settle};
use crate::pack::{pack, Pack};
use crate::payload::{payload, Payload};
use crate::receipt::{bind_receipt, receipt, Receipt};
use crate::token::{canon, up, Fault, Token};

fn bytes(rows: Vec<(&str, Value)>) -> Result<Vec<u8>, Fault> {
    canonical(&Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).map_err(|t| Fault::new(canon(t)))
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

pub fn payload_bytes(document: &[u8], sig: Option<&str>, enclosures: &[Vec<u8>]) -> Result<Vec<u8>, Fault> {
    let within = |f: miknah_terms::token::Fault| Fault::new(Token::LinkDoc).with_inner(f.lift());
    let t = terms(document).map_err(within)?;
    let mut rows = vec![
        ("chainId", Value::Int(t.chain_id)),
        ("enclosures", Value::Arr(enclosures.iter().map(|e| Value::Str(form::b64url_encode(e))).collect())),
        ("logic", text(&t.logic)),
        ("proxyCodeHash", Value::Str(hex_encode(&proxy_code_hash(&t.logic)))),
        ("terms", Value::Obj(vec![("hash".into(), Value::Str(hex_encode(&t.terms_hash))), ("inline_md".into(), Value::Str(String::from_utf8_lossy(document).into_owned()))])),
        ("v", text(lit::DOC_LINK)),
    ];
    rows.extend(sig.map(|s| ("sig", text(s))));
    let b = bytes(rows)?;
    payload(&b).map(|_| b)
}

pub fn receipt_bytes(p: &Payload, paying_key: &str, paying_fund: &str, pick: u64, sig: &str) -> Result<Vec<u8>, Fault> {
    let b = bytes(vec![
        ("payingFund", text(paying_fund)),
        ("payingKey", text(paying_key)),
        ("pick", Value::Int(pick)),
        ("sig", text(sig)),
        ("termsHash", Value::Str(hex_encode(&p.terms.terms_hash))),
        ("v", text(lit::DOC_RECEIPT)),
    ])?;
    bind_receipt(p, &receipt(&b)?).map(|_| b)
}

pub fn pack_bytes(p: &Payload, r: &Receipt) -> Result<Vec<u8>, Fault> {
    let bound = bind_receipt(p, r)?;
    let b = bytes(vec![
        ("chainId", Value::Int(p.chain_id)),
        ("contractId", Value::Str(hex_encode(&bound.contract_id))),
        ("instance", text(&bound.instance)),
        ("payload", p.value.clone()),
        ("receipt", r.value.clone()),
        ("v", text(lit::DOC_PACK)),
    ])?;
    pack(&b).map(|_| b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    chain_id: u64,
    instance: String,
}

impl Site {
    pub fn of_pack(k: &Pack) -> Site {
        Site { chain_id: k.chain_id(), instance: k.bound.instance.clone() }
    }

    pub fn of_contract(chain_id: u64, contract_id: &[u8; 32]) -> Site {
        Site { chain_id, instance: instance_of(&k7::LOGIC.to_ascii_lowercase(), contract_id) }
    }

    fn rows(&self, v: &str, by: Party, sig: &str) -> Vec<(&'static str, Value)> {
        vec![("by", Value::Int(by.number())), ("chainId", Value::Int(self.chain_id)), ("instance", text(&self.instance)), ("sig", text(sig)), ("v", text(v))]
    }

    fn signed(&self, act: &Action, sig: &str, key: &str) -> Result<(), Fault> {
        verify(&digest(self.chain_id, &self.instance, &act.struct_hash()), sig, key).map(|_| ()).map_err(up)
    }
}

pub fn settle_bytes(at: &Site, by: Party, claim: u64, amount: &U256, expiry: u64, sig: &str, key: &str) -> Result<Vec<u8>, Fault> {
    let mut rows = at.rows(lit::DOC_SETTLE, by, sig);
    rows.extend([("amount", Value::Str(amount.to_dec())), ("claim", Value::Int(claim)), ("expiry", Value::Int(expiry))]);
    let b = bytes(rows)?;
    settle(&b)?;
    at.signed(&Action::Settle { claim, amount: *amount, expiry }, sig, key).map(|()| b)
}

pub fn release_bytes(at: &Site, by: Party, sig: &str, key: &str) -> Result<Vec<u8>, Fault> {
    let b = bytes(at.rows(lit::DOC_RELEASE, by, sig))?;
    release(&b)?;
    at.signed(&Action::Release, sig, key).map(|()| b)
}
