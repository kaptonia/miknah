use miknah_literals::literals as lit;
use miknah_link::table::{inline, read, slot};
use miknah_terms::doc::Members;

use crate::doc::{amendment, Amendment};
use crate::token::{Fault, Token};

const REQUIRED: [&str; 4] = ["v", "chainId", "instance", "amendment"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub document: Vec<u8>,
    pub amendment: Amendment,
    pub serving_sig: Option<String>,
    pub paying_sig: Option<String>,
}

impl Envelope {
    pub fn is_complete(&self) -> bool {
        self.serving_sig.is_some() && self.paying_sig.is_some()
    }
}

pub fn envelope(b: &[u8]) -> Result<Envelope, Fault> {
    let value = read(b)?;
    let m = Members::table(&value, &REQUIRED, &["servingSig", "payingSig"], [Token::Env, Token::EnvMissing, Token::EnvClosed])?;
    if m.text("v") != Some(lit::DOC_ENVELOPE) {
        return Err(Fault::new(Token::EnvV));
    }
    let chain_id = m.int("chainId").ok_or(Fault::new(Token::EnvChain))?;
    let instance = m.hex20("instance").ok_or(Fault::new(Token::EnvInstance))?;
    let doc = inline(m.get("amendment"), &[], Token::EnvAmendment, Token::EnvHash)?;
    let a = amendment(&doc.bytes).map_err(|f| Fault::new(Token::EnvDoc).with_inner(f))?;
    if a.chain_id != chain_id || a.instance != instance  {
        return Err(Fault::new(Token::EnvMismatch));
    }
    let side = |key: &str, token: Token| match m.find(key) {
        None => Ok(None),
        Some(_) => slot(&m, key).map(Some).ok_or(Fault::new(token)),
    };
    Ok(Envelope { serving_sig: side("servingSig", Token::EnvServingSig)?, paying_sig: side("payingSig", Token::EnvPayingSig)?, document: doc.bytes, amendment: a })
}
