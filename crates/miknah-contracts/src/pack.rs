use miknah_link::compose;
use miknah_link::pack::Pack;
use miknah_link::receipt::receipt;
use miknah_link::token::Fault;
use miknah_standard::order::{hex_of, Init};

pub fn paired(p: &miknah_link::payload::Payload, paying_key: &str, paying_fund: &str, pick: u64, sig: &str) -> Result<Vec<u8>, Fault> {
    let r = compose::receipt_bytes(p, paying_key, paying_fund, pick, sig)?;
    compose::pack_bytes(p, &receipt(&r)?)
}

pub fn as_signed(held: &Pack, bytes: &[u8], init: &Init) -> Result<Vec<u8>, Fault> {
    if !held.receipt.sig.is_empty() || init.paying.is_empty() {
        return Ok(bytes.to_vec());
    }
    let r = &held.receipt;
    paired(&held.payload, &r.paying_key, &r.paying_fund, r.pick, &hex_of(&init.paying))
}
