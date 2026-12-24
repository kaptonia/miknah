use miknah_galeed as k1;
use miknah_literals::literals as lit;
use miknah_terms::derive::Contract;
use miknah_terms::doc::Members;
use miknah_terms::quote::Quote;

use crate::payload::{self, Payload};
use crate::receipt::{self, bind_receipt, Bound, Receipt};
use crate::table::read;
use crate::token::{Fault, Token};

const MEMBERS: [&str; 6] = ["v", "chainId", "instance", "contractId", "payload", "receipt"];

#[derive(Clone, Debug)]
pub struct Pack {
    pub payload: Payload,
    pub receipt: Receipt,
    pub bound: Bound,
}

impl Pack {
    pub fn chain_id(&self) -> u64 {
        self.payload.chain_id
    }

    pub fn quote(&self) -> &Quote {
        &self.payload.terms.candidates[self.receipt.pick as usize].quote
    }

    pub fn contract(&self) -> Contract<'_> {
        Contract {
            terms: &self.payload.terms,
            paying_key: self.receipt.paying_key.clone(),
            paying_fund: self.receipt.paying_fund.clone(),
            pick: self.receipt.pick,
            contract_id: self.bound.contract_id,
            instance: self.bound.instance.clone(),
            contract_digest: self.bound.contract_digest,
            offer_digest: self.bound.offer_digest,
            quote: self.quote(),
        }
    }
}

pub fn pack(b: &[u8]) -> Result<Pack, Fault> {
    let value = read(b)?;
    let m = Members::table(&value, &MEMBERS, &[], [Token::Pack, Token::PackMissing, Token::PackClosed])?;
    if m.text("v") != Some(lit::DOC_PACK) {
        return Err(Fault::new(Token::PackV));
    }
    let chain_id = m.int("chainId").ok_or(Fault::new(Token::PackChain))?;
    let instance = m.hex20("instance").ok_or(Fault::new(Token::PackInstance))?;
    let contract_id = m.hex32("contractId").ok_or(Fault::new(Token::PackId))?;
    let within = |token: Token| move |f: Fault| Fault::new(token).with_inner(f);
    let payload = payload::of_value(m.get("payload").clone()).map_err(within(Token::PackPayload))?;
    let receipt = receipt::of_value(m.get("receipt").clone()).map_err(within(Token::PackReceipt))?;
    let bound = bind_receipt(&payload, &receipt).map_err(within(Token::PackBind))?;
    if chain_id != payload.chain_id || instance != bound.instance || contract_id != k1::hash::hex_encode(&bound.contract_id)  {
        return Err(Fault::new(Token::PackMismatch));
    }
    Ok(Pack { payload, receipt, bound })
}
