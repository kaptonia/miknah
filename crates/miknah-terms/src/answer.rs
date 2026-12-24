use std::ffi::{OsStr, OsString};

use miknah_galeed as k1;
use miknah_galeed::Value;

use crate::derive::{contract, offer, offer_digest, Action, Party};
use crate::doc::{hexbytes, lower_hex, terms, Terms};
use crate::fee::{escrow, fee, periodic, quote_of};
use crate::form;
use crate::quote;
use crate::sig::{sign_secp256k1, verify_action, verify_contract, verify_offer, Answer};
use crate::token::Fault;
use crate::u256::U256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Misuse {
    NoCommand,
    Command,
    Count,
    Argument(&'static str),
    Unreadable,
}

pub type Read<'a> = &'a dyn Fn(&OsStr) -> Option<Vec<u8>>;

const NOT_TEXT: &str = "\u{0}";

fn text(a: &OsStr) -> &str {
    a.to_str().unwrap_or(NOT_TEXT)
}

pub fn arg_int(name: &'static str, a: &OsStr) -> Result<u64, Misuse> {
    form::int_spelling(text(a)).ok_or(Misuse::Argument(name))
}

pub fn arg_u32_positive(name: &'static str, a: &OsStr) -> Result<u64, Misuse> {
    arg_int(name, a).ok().filter(|n| (1..=form::U32_MAX).contains(n)).ok_or(Misuse::Argument(name))
}

pub fn arg_dec(name: &'static str, a: &OsStr) -> Result<U256, Misuse> {
    U256::from_dec(text(a)).ok_or(Misuse::Argument(name))
}

pub fn arg_hex20(name: &'static str, a: &OsStr) -> Result<String, Misuse> {
    Some(text(a)).filter(|s| k1::hexform::is_hex20(s)).map(str::to_string).ok_or(Misuse::Argument(name))
}

fn arg_hex32(name: &'static str, a: &OsStr) -> Result<[u8; 32], Misuse> {
    Some(text(a)).filter(|s| k1::hexform::is_hex32(s)).map(crate::derive::hash32).ok_or(Misuse::Argument(name))
}

fn arg_privkey(a: &OsStr) -> Result<[u8; 32], Misuse> {
    let bytes = lower_hex(text(a)).and_then(|b| <[u8; 32]>::try_from(b).ok());
    bytes.filter(k1::sign::scalar_in_range).ok_or(Misuse::Argument("privkey"))
}

pub fn arg_file(a: &OsStr, read: Read<'_>) -> Result<Vec<u8>, Misuse> {
    read(a).ok_or(Misuse::Unreadable)
}

fn arg_action(rest: &[OsString]) -> Result<Action, Misuse> {
    let (name, args) = rest.split_first().ok_or(Misuse::Count)?;
    let claim = |a: &OsStr| arg_int("claim", a);
    match (text(name), args) {
        ("FileClaim", [c, r]) => Ok(Action::FileClaim { claim_type: arg_int("claimType", c)?, rung: arg_int("rung", r)? }),
        ("RespondPay", [c]) => Ok(Action::RespondPay { claim: claim(c)? }),
        ("Contest", [c]) => Ok(Action::Contest { claim: claim(c)? }),
        ("FollowUp", [c]) => Ok(Action::FollowUp { claim: claim(c)? }),
        ("Settle", [c, a, e]) => Ok(Action::Settle { claim: claim(c)?, amount: arg_dec("amount", a)?, expiry: arg_int("expiry", e)? }),
        ("Terminate", []) => Ok(Action::Terminate),
        ("Release", []) => Ok(Action::Release),
        ("FileClaim" | "RespondPay" | "Contest" | "FollowUp" | "Settle" | "Terminate" | "Release", _) => Err(Misuse::Count),
        _ => Err(Misuse::Argument("name")),
    }
}

pub fn accepted(rows: Vec<(&str, Value)>) -> Value {
    Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).chain([("ok".to_string(), Value::Bool(true))]).collect())
}

pub fn hex(b: &[u8]) -> Value {
    Value::Str(k1::hash::hex_encode(b))
}

pub fn figure(x: Option<U256>) -> Value {
    x.map_or(Value::Null, |x| Value::Str(x.to_dec()))
}

pub fn word(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn slot_answer(a: Answer) -> Value {
    accepted(vec![("answer", word(a.name()))])
}

type Law<'a> = Box<dyn FnOnce() -> Result<Value, Fault> + 'a>;

struct Parties {
    file: Vec<u8>,
    paying_key: String,
    paying_fund: String,
    pick: u64,
}

fn parties(a: &[OsString; 4], read: Read<'_>) -> Result<Parties, Misuse> {
    Ok(Parties { file: arg_file(&a[0], read)?, paying_key: arg_hex20("payingKey", &a[1])?, paying_fund: arg_hex20("payingFund", &a[2])?, pick: arg_int("pick", &a[3])? })
}

impl Parties {
    fn terms(&self) -> Result<Terms, Fault> {
        terms(&self.file)
    }

    fn contract<'t>(&self, t: &'t Terms) -> Result<crate::derive::Contract<'t>, Fault> {
        contract(t, &self.paying_key, &self.paying_fund, self.pick)
    }
}

fn law<'a>(argv: &'a [OsString], read: Read<'_>) -> Result<Law<'a>, Misuse> {
    let (cmd, a) = argv.split_first().ok_or(Misuse::NoCommand)?;
    match (text(cmd), a) {
        ("check", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let t = terms(&b)?;
                Ok(accepted(vec![
                    ("annexes", Value::Int(t.annexes.len() as u64)),
                    ("candidates", Value::Int(t.candidates.len() as u64)),
                    ("stage", word(if t.is_draft() { "draft" } else { "offer" })),
                    ("termsHash", hex(&t.terms_hash)),
                ]))
            }))
        }
        ("quote", [bytes]) => {
            let b = hexbytes(text(bytes)).ok_or(Misuse::Argument("quote"))?;
            Ok(Box::new(move || {
                let q = quote::decode(&b)?;
                Ok(accepted(vec![("quote", q.to_value()), ("quoteHash", hex(&q.hash()))]))
            }))
        }
        ("offer", [file]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || {
                let t = terms(&b)?;
                Ok(accepted(vec![("digest", hex(&offer_digest(&t)?)), ("structHash", hex(&offer(&t)?.struct_hash()))]))
            }))
        }
        ("contract", [f, k, p, c]) => {
            let who = parties(&[f.clone(), k.clone(), p.clone(), c.clone()], read)?;
            Ok(Box::new(move || {
                let t = who.terms()?;
                let k = who.contract(&t)?;
                Ok(accepted(vec![("contractDigest", hex(&k.contract_digest)), ("contractId", hex(&k.contract_id)), ("instance", Value::Str(k.instance)), ("offerDigest", hex(&k.offer_digest))]))
            }))
        }
        ("action", [f, k, p, c, rest @ ..]) => {
            let who = parties(&[f.clone(), k.clone(), p.clone(), c.clone()], read)?;
            let act = arg_action(rest)?;
            Ok(Box::new(move || {
                let t = who.terms()?;
                let k = who.contract(&t)?;
                Ok(accepted(vec![("digest", hex(&k.action_digest(&act)?)), ("structHash", hex(&act.struct_hash())), ("instance", Value::Str(k.instance))]))
            }))
        }
        ("verify-offer", [file, slot]) => {
            let b = arg_file(file, read)?;
            Ok(Box::new(move || Ok(slot_answer(verify_offer(&terms(&b)?, text(slot))?))))
        }
        ("verify-contract", [f, k, p, c, slot]) => {
            let who = parties(&[f.clone(), k.clone(), p.clone(), c.clone()], read)?;
            Ok(Box::new(move || {
                let t = who.terms()?;
                Ok(slot_answer(verify_contract(&who.contract(&t)?, text(slot))?))
            }))
        }
        ("verify-action", [f, k, p, c, party, key, slot, rest @ ..]) => {
            let who = parties(&[f.clone(), k.clone(), p.clone(), c.clone()], read)?;
            let party = Party::of(text(party)).ok_or(Misuse::Argument("party"))?;
            let key = arg_hex20("key", key)?;
            let act = arg_action(rest)?;
            Ok(Box::new(move || {
                let t = who.terms()?;
                Ok(slot_answer(verify_action(&who.contract(&t)?, &act, party, &key, text(slot))?))
            }))
        }
        ("sign", [key, digest]) => {
            let (sig, signer) = sign_secp256k1(&arg_privkey(key)?, &arg_hex32("digest", digest)?).ok_or(Misuse::Argument("privkey"))?;
            Ok(Box::new(move || Ok(accepted(vec![("sig", Value::Str(sig)), ("signer", Value::Str(signer))]))))
        }
        ("fee", [file, c, amount]) => {
            let b = arg_file(file, read)?;
            let (c, amount) = (arg_int("c", c)?, arg_dec("amount", amount)?);
            Ok(Box::new(move || {
                let t = terms(&b)?;
                let f = fee(quote_of(&t, c)?, &amount)?;
                Ok(accepted(vec![("lf", figure(f.lf)), ("premium", figure(Some(f.premium)))]))
            }))
        }
        ("escrow", [file, c]) => {
            let b = arg_file(file, read)?;
            let c = arg_int("c", c)?;
            Ok(Box::new(move || {
                let e = escrow(&terms(&b)?, c)?;
                Ok(accepted(vec![
                    ("deposit", figure(Some(e.deposit))),
                    ("dueOf", figure(Some(e.due_of))),
                    ("lf", figure(e.lf)),
                    ("payingTotal", figure(e.paying_total)),
                    ("reserve", figure(Some(e.reserve))),
                    ("servingTotal", figure(e.serving_total)),
                ]))
            }))
        }
        ("periodic", [amount, own, period]) => {
            let (amount, own, period) = (arg_dec("amount", amount)?, arg_u32_positive("own", own)?, arg_u32_positive("period", period)?);
            Ok(Box::new(move || Ok(accepted(vec![("perPeriod", figure(Some(periodic(&amount, own, period)?)))]))))
        }
        ("check" | "quote" | "offer" | "contract" | "action" | "verify-offer" | "verify-contract" | "verify-action" | "sign" | "fee" | "escrow" | "periodic", _) => Err(Misuse::Count),
        _ => Err(Misuse::Command),
    }
}

pub fn answer(argv: &[OsString], read: Read<'_>) -> Result<Vec<u8>, Misuse> {
    let decide = law(argv, read)?;
    let v = decide().unwrap_or_else(|f| f.answer());
    let out = k1::schema::answer_bytes(&v);
    Ok(out)
}
