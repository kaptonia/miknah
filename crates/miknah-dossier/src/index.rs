use std::collections::BTreeSet;

use miknah_galeed as k1;
use miknah_link::table::read;
use miknah_literals::literals as lit;
use miknah_terms::doc::Members;
use miknah_terms::form;

use crate::token::{keyed, Fault, Token};

const REQUIRED: [&str; 10] = ["v", "chainId", "instance", "contractId", "logic", "proxyCodeHash", "files", "claims", "seats", "transactions"];

pub const KEY_INDEX: &str = "index";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRef {
    pub key: String,
    pub name: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRef {
    pub file: FileRef,
    pub serving_key: String,
    pub paying_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimRow {
    pub claim: u64,
    pub claim_type: u64,
    pub rung: u64,
    pub outcome: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatRow {
    pub seat: u64,
    pub judge: String,
    pub amanah_hash: String,
    pub quote_hash: String,
    pub claim: Option<u64>,
    pub entry_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Index {
    pub value: k1::Value,
    pub chain_id: u64,
    pub instance: String,
    pub contract_id: String,
    pub logic: String,
    pub proxy_code_hash: String,
    pub payload: FileRef,
    pub receipt: FileRef,
    pub amendments: Vec<LinkRef>,
    pub entries: Vec<FileRef>,
    pub texts: Vec<FileRef>,
    pub claims: Vec<ClaimRow>,
    pub seats: Vec<SeatRow>,
}

impl Index {
    pub fn files(&self) -> impl Iterator<Item = &FileRef> {
        [&self.payload, &self.receipt].into_iter().chain(self.amendments.iter().map(|l| &l.file)).chain(&self.entries).chain(&self.texts)
    }
}

pub fn is_file_name(s: &str) -> bool {
    !s.is_empty() && !s.contains('/') && s != "." && s != ".."
}

fn file_of(m: &Members<'_>, key: &str) -> Option<FileRef> {
    let name = m.text("name").filter(|s| is_file_name(s))?.to_string();
    Some(FileRef { key: key.to_string(), name, sha256: m.hex32("sha256")? })
}

fn exactly<'a>(v: &'a k1::Value, keys: &[&str]) -> Option<Members<'a>> {
    Members::of(v).filter(|m| m.has_all(keys) && m.has_only(keys, &[]))
}

fn file_ref(v: &k1::Value, key: &str) -> Result<FileRef, Fault> {
    exactly(v, &["name", "sha256"]).and_then(|m| file_of(&m, key)).ok_or_else(|| keyed(Token::DossierFile, key))
}

fn link_ref(v: &k1::Value, key: &str) -> Result<LinkRef, Fault> {
    let read = |m: Members<'_>| Some(LinkRef { file: file_of(&m, key)?, serving_key: m.hex20("servingKey")?, paying_key: m.hex20("payingKey")? });
    exactly(v, &["name", "sha256", "servingKey", "payingKey"]).and_then(read).ok_or_else(|| keyed(Token::DossierFile, key))
}

fn each<E>(word: &str, all: &[k1::Value], one: impl Fn(&k1::Value, &str) -> Result<E, Fault>) -> Result<Vec<E>, Fault> {
    all.iter().enumerate().map(|(j, v)| one(v, &format!("{word}:{j}"))).collect()
}

fn rows<E>(v: &k1::Value, token: Token, one: impl Fn(&k1::Value) -> Result<E, Fault>) -> Result<Vec<E>, Fault> {
    form::as_arr(v).ok_or(Fault::new(token))?.iter().enumerate().map(|(i, r)| one(r).map_err(|f| f.with_index(i))).collect()
}

fn optional<E>(m: &Members<'_>, key: &str, read: Option<E>, token: Token) -> Result<Option<E>, Fault> {
    if m.find(key).is_some() && read.is_none() { Err(Fault::new(token)) } else { Ok(read) }
}

fn claim_row(v: &k1::Value) -> Result<ClaimRow, Fault> {
    let m = Members::table(v, &["claim", "claimType", "rung"], &["outcome"], [Token::ClaimRow, Token::ClaimRowMissing, Token::ClaimRowClosed])?;
    Ok(ClaimRow {
        claim: m.int("claim").ok_or(Fault::new(Token::ClaimRowClaim))?,
        claim_type: m.int("claimType").ok_or(Fault::new(Token::ClaimRowType))?,
        rung: m.int("rung").ok_or(Fault::new(Token::ClaimRowRung))?,
        outcome: optional(&m, "outcome", m.text("outcome").filter(|s| lit::CLAIM_OUTCOMES.contains(s)).map(str::to_string), Token::ClaimRowOutcome)?,
    })
}

fn seat_row(v: &k1::Value) -> Result<SeatRow, Fault> {
    let m = Members::table(v, &["seat", "judge", "amanahHash", "quoteHash"], &["claim", "entryId"], [Token::Seat, Token::SeatMissing, Token::SeatClosed])?;
    Ok(SeatRow {
        seat: m.int("seat").ok_or(Fault::new(Token::SeatSeat))?,
        judge: m.nonzero_hex20("judge").ok_or(Fault::new(Token::SeatJudge))?,
        amanah_hash: m.nonzero_hex32("amanahHash").ok_or(Fault::new(Token::SeatAmanah))?,
        quote_hash: m.hex32("quoteHash").ok_or(Fault::new(Token::SeatQuote))?,
        claim: optional(&m, "claim", m.int("claim"), Token::SeatClaim)?,
        entry_id: optional(&m, "entryId", m.hex32("entryId"), Token::SeatEntry)?,
    })
}

fn transaction_row(v: &k1::Value) -> Result<(), Fault> {
    let m = Members::table(v, &["kind", "tx", "block", "timestamp"], &["note_md"], [Token::Tx, Token::TxMissing, Token::TxClosed])?;
    m.text("kind").filter(|s| !s.is_empty() && !s.contains(' ')).ok_or(Fault::new(Token::TxKind))?;
    m.hex32("tx").ok_or(Fault::new(Token::TxHash))?;
    m.int("block").ok_or(Fault::new(Token::TxBlock))?;
    m.int("timestamp").ok_or(Fault::new(Token::TxTime))?;
    m.optional_text("note_md", Token::TxNote).map(|_| ())
}

fn is_terminal(v: &k1::Value) -> bool {
    exactly(v, &["name", "servingPaid", "payingPaid", "judgePaid"])
        .is_some_and(|m| m.text("name").is_some_and(|n| lit::TERMINAL_NAMES.contains(&n)) && ["servingPaid", "payingPaid", "judgePaid"].iter().all(|k| m.dec256(k).is_some()))
}

fn is_conversion(v: &k1::Value) -> bool {
    exactly(v, &["tx", "at", "unit", "rate", "source"]).is_some_and(|m| m.hex32("tx").is_some() && m.int("at").is_some() && ["unit", "rate", "source"].iter().all(|k| m.text(k).is_some()))
}

fn is_compliance(v: &k1::Value) -> bool {
    Members::of(v).filter(|m| m.has_only(&[], &["serving_md", "paying_md", "serial", "conversions"])).is_some_and(|m| {
        let text = |k: &str| m.find(k).is_none_or(|v| form::as_str(v).is_some());
        ["serving_md", "paying_md", "serial"].iter().all(|k| text(k)) && m.find("conversions").is_none_or(|v| form::as_arr(v).is_some_and(|a| a.iter().all(is_conversion)))
    })
}

pub fn repeated<K: Ord>(keys: impl Iterator<Item = K>) -> Option<usize> {
    let mut seen = BTreeSet::new();
    keys.enumerate().find_map(|(i, k)| (!seen.insert(k)).then_some(i))
}

fn once<K: Ord>(keys: impl Iterator<Item = K>, token: Token) -> Result<(), Fault> {
    repeated(keys).map_or(Ok(()), |i| Err(Fault::at(token, i)))
}

pub fn index(b: &[u8]) -> Result<Index, Fault> {
    let value = read(b)?;
    let m = Members::table(&value, &REQUIRED, &["terminal", "compliance"], [Token::Dossier, Token::DossierMissing, Token::DossierClosed])?;
    if m.text("v") != Some(lit::DOC_DOSSIER) {
        return Err(Fault::new(Token::DossierV));
    }
    let chain_id = m.int("chainId").ok_or(Fault::new(Token::DossierChain))?;
    let instance = m.hex20("instance").ok_or(Fault::new(Token::DossierInstance))?;
    let contract_id = m.hex32("contractId").ok_or(Fault::new(Token::DossierId))?;
    let logic = m.hex20("logic").ok_or(Fault::new(Token::DossierLogic))?;
    let proxy_code_hash = m.hex32("proxyCodeHash").ok_or(Fault::new(Token::DossierCodeHash))?;
    let files = exactly(m.get("files"), &["payload", "receipt", "amendments", "entries", "texts"]).ok_or(Fault::new(Token::DossierFiles))?;
    let list = |key: &str| form::as_arr(files.get(key)).ok_or(Fault::new(Token::DossierFiles));
    let (amendments, entries, texts) = (list("amendments")?, list("entries")?, list("texts")?);
    let payload = file_ref(files.get("payload"), "payload")?;
    let receipt = file_ref(files.get("receipt"), "receipt")?;
    let amendments = each("amendment", amendments, link_ref)?;
    let entries = each("entry", entries, file_ref)?;
    let texts = each("text", texts, file_ref)?;
    let claims = rows(m.get("claims"), Token::DossierClaims, claim_row)?;
    once(claims.iter().map(|c| c.claim), Token::DupClaim)?;
    once(claims.iter().map(|c| c.claim_type), Token::DupType)?;
    let seats = rows(m.get("seats"), Token::DossierSeats, seat_row)?;
    once(seats.iter().map(|s| s.seat), Token::DupSeat)?;
    let filed: BTreeSet<u64> = claims.iter().map(|c| c.claim).collect();
    let named = |s: &SeatRow| s.claim.is_none_or(|n| filed.contains(&n));
    if let Some(i) = seats.iter().position(|s| !named(s)) {
        return Err(Fault::at(Token::SeatNamesNoClaim, i));
    }
    rows(m.get("transactions"), Token::DossierTransactions, transaction_row)?;
    if !m.find("terminal").is_none_or(is_terminal) {
        return Err(Fault::new(Token::DossierTerminal));
    }
    if !m.find("compliance").is_none_or(is_compliance) {
        return Err(Fault::new(Token::DossierCompliance));
    }
    Ok(Index { chain_id, instance, contract_id, logic, proxy_code_hash, payload, receipt, amendments, entries, texts, claims, seats, value })
}
