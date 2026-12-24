use std::ffi::OsString;

use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_terms::answer::{accepted, arg_file, arg_hex20, hex, word, Misuse, Read};
use miknah_terms::sig::Answer;

use crate::action::{bind_release, bind_settle, release, settle, Consent};
use crate::pack::pack;
use crate::payload::payload;
use crate::receipt::{bind_receipt, receipt};
use crate::token::{up, Fault};
use crate::transport::{decode, encode, PREFIXES};

pub const RECEIPT_ANSWERS: [&str; 2] = ["RECEIPT_BOUND", "RECEIPT_BY_CALL"];
pub const SETTLE_ANSWERS: [&str; 2] = ["SETTLE_BOUND", "SETTLE_BY_CALL"];
pub const RELEASE_ANSWERS: [&str; 2] = ["RELEASE_BOUND", "RELEASE_BY_CALL"];

fn bound(words: [&str; 2], a: Answer) -> Value {
    word(match a {
        Answer::Signed => words[0],
        Answer::ByCall => words[1],
    })
}

fn consented(words: [&str; 2], c: Consent) -> Value {
    accepted(vec![("answer", bound(words, c.answer)), ("digest", hex(&c.digest))])
}

type Law<'a> = Box<dyn FnOnce() -> Result<Value, Fault> + 'a>;

fn law<'a>(argv: &'a [OsString], read: Read<'_>) -> Result<Law<'a>, Misuse> {
    let (cmd, a) = argv.split_first().ok_or(Misuse::NoCommand)?;
    match (cmd.to_str().unwrap_or(""), a) {
        ("payload", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let p = payload(&b)?;
                let stage = if p.serving.is_some() { "offer" } else { "draft" };
                let mut rows = vec![("candidates", Value::Int(p.terms.candidates.len() as u64)), ("stage", word(stage)), ("termsHash", hex(&p.terms.terms_hash))];
                if let Some(serving) = p.serving {
                    let digest = miknah_terms::derive::offer_digest(&p.terms).map_err(up)?;
                    rows.extend([("offerDigest", hex(&digest)), ("serving", word(serving.name()))]);
                }
                Ok(accepted(rows))
            }))
        }
        ("receipt", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || receipt(&b).map(|_| accepted(vec![]))))
        }
        ("settle", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || settle(&b).map(|_| accepted(vec![]))))
        }
        ("release", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || release(&b).map(|_| accepted(vec![]))))
        }
        ("bind-receipt", [p, r]) => {
            let (p, r) = (arg_file(p, read)?, arg_file(r, read)?);
            Ok(Box::new(move || {
                let k = bind_receipt(&payload(&p)?, &receipt(&r)?)?;
                Ok(accepted(vec![
                    ("answer", bound(RECEIPT_ANSWERS, k.paying)),
                    ("contractDigest", hex(&k.contract_digest)),
                    ("contractId", hex(&k.contract_id)),
                    ("instance", word(&k.instance)),
                    ("serving", word(k.serving.name())),
                ]))
            }))
        }
        ("pack", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let k = pack(&b)?;
                Ok(accepted(vec![
                    ("contractDigest", hex(&k.bound.contract_digest)),
                    ("contractId", hex(&k.bound.contract_id)),
                    ("instance", word(&k.bound.instance)),
                    ("paying", word(k.bound.paying.name())),
                    ("pick", Value::Int(k.receipt.pick)),
                    ("serving", word(k.bound.serving.name())),
                    ("termsHash", hex(&k.payload.terms.terms_hash)),
                ]))
            }))
        }
        ("bind-settle", [p, s, key]) => {
            let key = arg_hex20("key", key)?;
            let (p, s) = (arg_file(p, read)?, arg_file(s, read)?);
            Ok(Box::new(move || Ok(consented(SETTLE_ANSWERS, bind_settle(&pack(&p)?, &settle(&s)?, &key)?))))
        }
        ("bind-release", [p, r, key]) => {
            let key = arg_hex20("key", key)?;
            let (p, r) = (arg_file(p, read)?, arg_file(r, read)?);
            Ok(Box::new(move || Ok(consented(RELEASE_ANSWERS, bind_release(&pack(&p)?, &release(&r)?, &key)?))))
        }
        ("encode", [prefix, file]) => {
            let (prefix, _) = PREFIXES.into_iter().find(|(p, _)| prefix.to_str() == Some(p)).ok_or(Misuse::Argument("prefix"))?;
            let b = arg_file(file, read)?;
            Ok(Box::new(move || Ok(accepted(vec![("text", Value::Str(encode(prefix, &b)))]))))
        }
        ("decode", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let c = decode(&b)?;
                Ok(accepted(vec![
                    ("kind", word(c.kind.name())),
                    ("length", Value::Int(c.bytes.len() as u64)),
                    ("prefix", word(c.prefix)),
                    ("sha256", hex(&k1::hash::sha256(&c.bytes))),
                ]))
            }))
        }
        ("payload" | "receipt" | "bind-receipt" | "pack" | "settle" | "release" | "bind-settle" | "bind-release" | "encode" | "decode", _) => Err(Misuse::Count),
        _ => Err(Misuse::Command),
    }
}

pub fn answer(argv: &[OsString], read: Read<'_>) -> Result<Vec<u8>, Misuse> {
    let decide = law(argv, read)?;
    let v = decide().unwrap_or_else(|f| f.to_value(|t| t.name()));
    let out = k1::schema::answer_bytes(&v);
    Ok(out)
}
