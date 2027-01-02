use miknah_amend::chain::{over, Chain, Link};
use miknah_galeed as k1;
use miknah_link::pack::Pack;
use miknah_link::payload::payload;
use miknah_link::receipt::{bind_receipt, receipt};
use miknah_literals::literals as lit;
use miknah_terms::doc::{Terms, Who};
use miknah_terms::form;

use crate::folder::{Folder, Unread};
use crate::index::{index, repeated, FileRef, Index, SeatRow, KEY_INDEX};
use crate::token::{keyed, within, Fault, Token};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Law(Fault),
    Refused(String),
}

impl From<Fault> for Stop {
    fn from(f: Fault) -> Stop {
        Stop::Law(f)
    }
}

#[derive(Clone, Debug)]
pub struct Dossier {
    pub index: Index,
    pub chain: Chain,
    pub envelopes: Vec<Vec<u8>>,
}

fn named(folder: &Folder, name: &str, key: &str) -> Result<Vec<u8>, Stop> {
    folder.read(name).map_err(|why| match why {
        Unread::NoSuchFile => Stop::Law(keyed(Token::FileUnreadable, key)),
        Unread::Refused => Stop::Refused(key.to_string()),
    })
}

fn referenced(folder: &Folder, r: &FileRef) -> Result<Vec<u8>, Stop> {
    let b = named(folder, &r.name, &r.key)?;
    if k1::hash::hex_encode(&k1::hash::sha256(&b)) != r.sha256 {
        return Err(keyed(Token::FileHash, &r.key).into());
    }
    Ok(b)
}

pub fn check(folder: &Folder) -> Result<Dossier, Stop> {
    let ix = index(&named(folder, lit::DOSSIER_INDEX_FILE, KEY_INDEX)?)?;
    let files = ix.files().map(|r| referenced(folder, r)).collect::<Result<Vec<_>, Stop>>()?;
    let (documents, rest) = files.split_at(2);
    let (envelopes, rest) = rest.split_at(ix.amendments.len());
    let entries = &rest[..ix.entries.len()];
    let p = payload(&documents[0]).map_err(within(Token::Payload))?;
    let r = receipt(&documents[1]).map_err(within(Token::Receipt))?;
    let bound = bind_receipt(&p, &r).map_err(within(Token::Bind))?;
    let same = ix.chain_id == p.chain_id
        && ix.logic == p.logic
        && ix.proxy_code_hash == p.proxy_code_hash
        && ix.instance == bound.instance
        && ix.contract_id == k1::hash::hex_encode(&bound.contract_id);
    if !same {
        return Err(Fault::new(Token::Mismatch).into());
    }
    let links: Vec<Link<'_>> = envelopes.iter().zip(&ix.amendments).map(|(e, l)| Link { envelope: e, serving_key: &l.serving_key, paying_key: &l.paying_key }).collect();
    let walked = &links[..];
    let chain = over(Pack { payload: p, receipt: r, bound }, walked).map_err(within(Token::Amendments))?;
    let terms = &chain.pack.payload.terms;
    texts(&ix, terms)?;
    claims(&ix, terms)?;
    seats(&ix, &chain.pack)?;
    entry_files(&ix, entries)?;
    let envelopes = envelopes.to_vec();
    Ok(Dossier { index: ix, chain, envelopes })
}

fn texts(ix: &Index, t: &Terms) -> Result<(), Fault> {
    let known = |h: &str| t.claim_types.iter().any(|c| c.class_hash == h) || t.annexes.iter().any(|a| a.sha256 == h);
    if let Some(r) = ix.texts.iter().find(|r| !known(&r.sha256)) {
        return Err(keyed(Token::Text, &r.key));
    }
    match repeated(ix.texts.iter().map(|r| &r.sha256)) {
        Some(j) => Err(keyed(Token::DupText, &ix.texts[j].key)),
        None => Ok(()),
    }
}

fn claims(ix: &Index, t: &Terms) -> Result<(), Fault> {
    for (i, c) in ix.claims.iter().enumerate() {
        let filed = usize::try_from(c.claim_type).ok().and_then(|n| t.claim_types.get(n)).ok_or(Fault::at(Token::ClaimOfNoType, i))?;
        if !(1..filed.ladder.len() as u64).contains(&c.rung) {
            return Err(Fault::at(Token::ClaimOfNoRung, i));
        }
    }
    Ok(())
}

fn seats(ix: &Index, k: &Pack) -> Result<(), Fault> {
    let picked = &k.payload.terms.candidates[k.receipt.pick as usize];
    let quote_hash = k1::hash::hex_encode(&picked.quote.hash());
    for (i, s) in ix.seats.iter().enumerate() {
        if s.amanah_hash != picked.amanah_hash || s.quote_hash != quote_hash {
            return Err(Fault::at(Token::SeatOfOtherPick, i));
        }
        if matches!(&picked.who, Who::Judge(a) if *a != s.judge) {
            return Err(Fault::at(Token::SeatOfOtherJudge, i));
        }
    }
    Ok(())
}

fn entry_files(ix: &Index, files: &[Vec<u8>]) -> Result<(), Fault> {
    let anchored: Vec<&SeatRow> = ix.seats.iter().filter(|s| s.entry_id.is_some()).collect();
    if !anchored.iter().map(|s| s.entry_id.as_ref()).eq(ix.entries.iter().map(|r| Some(&r.sha256))) {
        return Err(Fault::new(Token::Entries));
    }
    files.iter().zip(&ix.entries).zip(anchored).try_for_each(|((b, r), seat)| entry_file(ix, b, seat).map_err(|f| Fault { key: Some(r.key.clone()), ..f }))
}

fn entry_file(ix: &Index, b: &[u8], row: &SeatRow) -> Result<(), Fault> {
    let e = k1::entry::accept(b).map_err(|t| Fault::new(Token::Entry).with_inner(Fault::new(miknah_terms::token::Token::Canon(t).into())))?;
    let ruled = e.body_of_type(k1::body::JUDGMENT);
    let body = ruled.or_else(|| e.body_of_type(k1::body::RESIGNATION)).ok_or(Fault::new(Token::EntryType))?;
    let subject = body.get("subjectRef").ok_or(Fault::new(Token::EntrySubject))?;
    let text = |key: &str| subject.get(key).and_then(k1::Value::as_str);
    let same = text("kind") == Some("evm")
        && subject.get("chainId").and_then(form::as_int) == Some(ix.chain_id)
        && text("contract") == Some(ix.instance.as_str())
        && text("codeHash") == Some(ix.proxy_code_hash.as_str())
        && text("id") == Some(ix.contract_id.as_str());
    if !same {
        return Err(Fault::new(Token::EntrySubject));
    }
    let seated = match subject.get("seat") {
        Some(n) => form::as_int(n) == Some(row.seat),
        None => ruled.is_none(),
    };
    if seated { Ok(()) } else { Err(Fault::new(Token::EntrySeat)) }
}
