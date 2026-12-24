use zikaron_anchor::node;
use zikaron_core::json::Value;

use miknah_literals::json::In;

use crate::form::{list, text};
use crate::nodes::Net;
use crate::said::{of_trouble, Fault, R};
use crate::seam;
use crate::view::{off_the_book, reading_of, Reading};

pub fn storage_proof(net: &Net, addr: &str, slot: &str, block: u64) -> R<(In, Reading)> {
    crate::seam();
    off_the_book(seam::M_GET_PROOF)?;
    seam::need_address(addr)?;
    crate::form::hash32(slot)?;
    let params = list(vec![text(addr), list(vec![text(slot)]), text(seam::quantity(block))]);
    let r = node::ask_named_within(&net.serving()?, seam::M_GET_PROOF, &params, &["accountProof", "storageHash", "storageProof"], None).map_err(|t| of_trouble(&t))?;
    if matches!(r.value, Value::Null) {
        return Err(Fault::Unread(format!("第 {block} 块的存储证明没有给出")));
    }
    let r = reading_of(r);
    Ok((r.value.clone(), r))
}
