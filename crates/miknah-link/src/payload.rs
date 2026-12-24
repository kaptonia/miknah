use miknah_galeed as k1;
use miknah_literals::literals as lit;
use miknah_terms::derive::proxy_code_hash;
use miknah_terms::doc::{terms, Members, Terms};
use miknah_terms::form;
use miknah_terms::sig::{verify_offer, Answer};

use crate::b64;
use crate::table::{inline, read, slot};
use crate::token::{up, Fault, Token};

const REQUIRED: [&str; 6] = ["v", "chainId", "logic", "proxyCodeHash", "terms", "enclosures"];

#[derive(Clone, Debug)]
pub struct Payload {
    pub value: k1::Value,
    pub chain_id: u64,
    pub logic: String,
    pub proxy_code_hash: String,
    pub document: Vec<u8>,
    pub terms: Terms,
    pub uri: Option<String>,
    pub sig: Option<String>,
    pub serving: Option<Answer>,
    pub enclosures: Vec<Vec<u8>>,
}

pub fn payload(b: &[u8]) -> Result<Payload, Fault> {
    of_value(read(b)?)
}

pub fn of_value(value: k1::Value) -> Result<Payload, Fault> {
    let m = Members::table(&value, &REQUIRED, &["sig"], [Token::Link, Token::LinkMissing, Token::LinkClosed])?;
    if m.text("v") != Some(lit::DOC_LINK) {
        return Err(Fault::new(Token::LinkV));
    }
    let chain_id = m.int("chainId").ok_or(Fault::new(Token::LinkChain))?;
    let logic = m.nonzero_hex20("logic").ok_or(Fault::new(Token::LinkLogic))?;
    let derived = k1::hash::hex_encode(&proxy_code_hash(&logic));
    let proxy_code_hash = m.hex32("proxyCodeHash").filter(|h| *h == derived).ok_or(Fault::new(Token::LinkCodeHash))?;
    let doc = inline(m.get("terms"), &["uri"], Token::LinkTerms, Token::LinkHash)?;
    let terms = terms(&doc.bytes).map_err(|f| Fault::new(Token::LinkDoc).with_inner(f.lift()))?;
    if terms.chain_id != chain_id || terms.logic != logic {
        return Err(Fault::new(Token::LinkMismatch));
    }
    let (sig, serving) = consent(&m, &terms)?;
    let enclosures = enclosures(m.get("enclosures"), &terms)?;
    Ok(Payload { chain_id, logic, proxy_code_hash, document: doc.bytes, terms, uri: doc.uri, sig, serving, enclosures, value })
}

fn consent(m: &Members<'_>, terms: &Terms) -> Result<(Option<String>, Option<Answer>), Fault> {
    let signed = m.find("sig").is_some();
    if signed == terms.is_draft() {
        return Err(Fault::new(Token::LinkStage));
    }
    if !signed {
        return Ok((None, None));
    }
    let sig = slot(m, "sig").ok_or(Fault::new(Token::LinkSig))?;
    let serving = verify_offer(terms, &sig).map_err(up)?;
    Ok((Some(sig), Some(serving)))
}

fn enclosures(v: &k1::Value, terms: &Terms) -> Result<Vec<Vec<u8>>, Fault> {
    let named: Vec<&str> = terms.claim_types.iter().map(|c| c.class_hash.as_str()).chain(terms.annexes.iter().map(|a| a.sha256.as_str())).collect();
    let spelled = form::as_arr(v)
        .and_then(|a| a.iter().map(|e| form::as_str(e).and_then(|s| b64::spelled(s.as_bytes()).ok())).collect::<Option<Vec<_>>>())
        .filter(|files| files.len() == named.len())
        .ok_or(Fault::new(Token::LinkEnclosures))?;
    let differs = |(file, hash): (&Vec<u8>, &&str)| k1::hash::hex_encode(&k1::hash::sha256(file)) != *hash;
    match spelled.iter().zip(&named).position(differs) {
        Some(i) => Err(Fault::at(Token::LinkEnclosure, i)),
        None => Ok(spelled),
    }
}
