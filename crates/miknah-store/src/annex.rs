use crate::fault::{Fault, R};
use crate::parts;
use crate::record::{Kind, Part, Record};

pub fn id_of(bytes: &[u8]) -> String {
    crate::archive::hex(&miknah::cryptox::sha256(bytes))
}

pub fn record(bytes: &[u8], salt: &str, now: u64, writer: &str) -> Record {
    Record {
        id: id_of(bytes),
        kind: Kind::Annex,
        created: now,
        updated: now,
        writer: writer.to_string(),
        fields: Vec::new(),
        salt: salt.to_string(),
        parts: vec![Part::of(parts::ANNEX, bytes)],
    }
}

pub fn same(id: &str, bytes: &[u8]) -> R<()> {
    let got = id_of(bytes);
    if got == id {
        return Ok(());
    }
    Err(Fault::Form(format!("附件的字节与它的摘要不符:记的是 {id},盘上的是 {got}")))
}
