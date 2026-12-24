use std::ffi::OsString;
use std::path::Path;

use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_terms::answer::{accepted, arg_file, hex, word, Misuse, Read};

use crate::check::{check, Dossier, Stop};
use crate::folder::Folder;
use crate::index::{index, Index};
use crate::token::Fault;

fn count(n: usize) -> Value {
    Value::Int(n as u64)
}

fn index_value(ix: &Index) -> Value {
    accepted(vec![("claims", count(ix.claims.len())), ("files", count(ix.files().count())), ("seats", count(ix.seats.len()))])
}

fn dossier_value(d: &Dossier) -> Value {
    let k = &d.chain.pack;
    accepted(vec![
        ("amendments", count(d.index.amendments.len())),
        ("claims", count(d.index.claims.len())),
        ("contractId", hex(&k.bound.contract_id)),
        ("entries", count(d.index.entries.len())),
        ("instance", word(&k.bound.instance)),
        ("paying", word(k.bound.paying.name())),
        ("pick", Value::Int(k.receipt.pick)),
        ("serving", word(k.bound.serving.name())),
        ("termsHash", hex(&k.payload.terms.terms_hash)),
        ("texts", count(d.index.texts.len())),
    ])
}

fn law(argv: &[OsString], read: Read<'_>) -> Result<Result<Value, Fault>, Misuse> {
    let (cmd, a) = argv.split_first().ok_or(Misuse::NoCommand)?;
    match (cmd.to_str().unwrap_or(""), a) {
        ("index", [file]) => Ok(index(&arg_file(file, read)?).map(|ix| index_value(&ix))),
        ("check", [directory]) => match check(&Folder::open(Path::new(directory)).ok_or(Misuse::Unreadable)?) {
            Ok(d) => Ok(Ok(dossier_value(&d))),
            Err(Stop::Law(f)) => Ok(Err(f)),
            Err(Stop::Refused(_)) => Err(Misuse::Unreadable),
        },
        ("index" | "check", _) => Err(Misuse::Count),
        _ => Err(Misuse::Command),
    }
}

pub fn answer(argv: &[OsString], read: Read<'_>) -> Result<Vec<u8>, Misuse> {
    let v = law(argv, read)?.unwrap_or_else(|f| f.to_value(|t| t.name()));
    let out = k1::schema::answer_bytes(&v);
    Ok(out)
}
