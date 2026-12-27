use miknah_chain::Net;
use miknah_standard::order::hex_of;

use crate::fault::{Fault, R};

#[derive(Clone, Debug)]
pub struct Tx {
    pub hash: String,
    pub to: String,
    pub input: Vec<u8>,
    pub block: u64,
}

pub fn tx(net: &Net, hash: &str) -> R<Tx> {
    let t = miknah_chain::txs::proved(net, hash)?.ok_or_else(|| Fault::Form(format!("没有节点给得出交易 {hash}")))?;
    let block = t.block_number.ok_or_else(|| Fault::Form(format!("{hash} 还没有上链")))?;
    Ok(Tx { hash: hash.to_ascii_lowercase(), to: t.to.map(|a| hex_of(&a)).unwrap_or_default(), input: t.input, block })
}
