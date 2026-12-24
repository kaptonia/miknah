use std::ffi::OsString;

use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_terms::answer::{accepted, arg_file, arg_hex20, figure, hex, word, Misuse, Read};
use miknah_terms::sig::Answer;

use crate::chain::{chain, Link, Row};
use crate::doc::amendment;
use crate::envelope::envelope;
use crate::token::{Fault, CHAIN_BOUND};
use crate::wide::Wide;

type Law<'a> = Box<dyn FnOnce() -> Result<Value, Fault> + 'a>;

fn hash(h: Option<[u8; 32]>) -> Value {
    h.map_or(Value::Null, |h| hex(&h))
}

fn consent(a: Option<Answer>) -> Value {
    a.map_or(Value::Null, |a| word(a.name()))
}

fn net(x: Option<Wide>) -> Value {
    x.map_or(Value::Null, |x| Value::Str(x.to_dec()))
}

pub fn row_value(r: &Row) -> Value {
    let f = &r.figures;
    let cells = [
        ("amendDigest", hash(r.digest)),
        ("amendmentHash", hash(r.hash)),
        ("counted", figure(Some(f.counted))),
        ("deposit", figure(Some(f.escrow.deposit))),
        ("dueOf", figure(Some(f.escrow.due_of))),
        ("dues", figure(Some(f.dues))),
        ("lf", figure(f.escrow.lf)),
        ("paying", consent(r.paying)),
        ("payingNet", net(f.paying_net)),
        ("refs", Value::Int(r.refs)),
        ("reserve", figure(Some(f.escrow.reserve))),
        ("seq", Value::Int(r.seq)),
        ("serving", consent(r.serving)),
        ("servingNet", net(f.serving_net)),
    ];
    Value::Obj(cells.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn law<'a>(argv: &'a [OsString], read: Read<'_>) -> Result<Law<'a>, Misuse> {
    let (cmd, a) = argv.split_first().ok_or(Misuse::NoCommand)?;
    match (cmd.to_str().unwrap_or(""), a) {
        ("check", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let a = amendment(&b)?;
                Ok(accepted(vec![("amendDigest", hex(&a.digest())), ("amendmentHash", hex(&a.hash)), ("seq", Value::Int(a.seq))]))
            }))
        }
        ("envelope", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let e = envelope(&b)?;
                Ok(accepted(vec![
                    ("amendDigest", hex(&e.amendment.digest())),
                    ("amendmentHash", hex(&e.amendment.hash)),
                    ("payingSig", Value::Bool(e.paying_sig.is_some())),
                    ("seq", Value::Int(e.amendment.seq)),
                    ("servingSig", Value::Bool(e.serving_sig.is_some())),
                ]))
            }))
        }
        ("chain", [pack, links @ ..]) if links.len().is_multiple_of(3) => {
            let keys = links.chunks(3).map(|l| Ok((arg_hex20("servingKey", &l[1])?, arg_hex20("payingKey", &l[2])?))).collect::<Result<Vec<_>, Misuse>>()?;
            let pack = arg_file(pack, read)?;
            let envelopes = links.chunks(3).map(|l| arg_file(&l[0], read)).collect::<Result<Vec<_>, Misuse>>()?;
            Ok(Box::new(move || {
                let links: Vec<Link<'_>> = envelopes.iter().zip(&keys).map(|(e, (s, p))| Link { envelope: e, serving_key: s, paying_key: p }).collect();
                let c = chain(&pack, &links)?;
                Ok(accepted(vec![("rows", Value::Arr(c.rows.iter().map(row_value).collect())), ("verdict", word(CHAIN_BOUND))]))
            }))
        }
        ("check" | "envelope" | "chain", _) => Err(Misuse::Count),
        _ => Err(Misuse::Command),
    }
}

pub fn answer(argv: &[OsString], read: Read<'_>) -> Result<Vec<u8>, Misuse> {
    let decide = law(argv, read)?;
    let v = decide().unwrap_or_else(|f| f.to_value(|t| t.name()));
    let out = k1::schema::answer_bytes(&v);
    Ok(out)
}
