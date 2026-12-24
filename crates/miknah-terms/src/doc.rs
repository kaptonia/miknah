use miknah_galeed as k1;
use miknah_literals::constants::{ANNEXES_MAX, CANDIDATES_MAX, CLAIM_TYPES_MAX, LADDER_MAX_RUNGS, LADDER_MIN_RUNGS};
use miknah_literals::literals as lit;

use crate::form;
use crate::num::{product, Signed};
use crate::quote::{self, Quote};
use crate::token::{Fault, Token};
use crate::u256::U256;

#[derive(Clone, Debug)]
pub struct Terms {
    pub terms_hash: [u8; 32],
    pub block: k1::Value,
    pub chain_id: u64,
    pub logic: String,
    pub token: String,
    pub serving_key: String,
    pub serving_payout: String,
    pub serving_fund: String,
    pub paying_key: String,
    pub paying_fund: String,
    pub fee: U256,
    pub period: u64,
    pub in_advance: bool,
    pub due_offset: u64,
    pub deposit_periods: u64,
    pub deposit_extra: Signed,
    pub bond: U256,
    pub notice: u64,
    pub serving_row_by: u64,
    pub response_window: u64,
    pub follow_up_window: u64,
    pub claim_types: Vec<ClaimType>,
    pub candidates: Vec<Candidate>,
    pub annexes: Vec<Annex>,
    pub refs: Vec<Reference>,
    pub nonce: u64,
    pub expiry: u64,
}

impl Terms {
    pub fn is_draft(&self) -> bool {
        self.candidates.is_empty()
    }

    pub fn names_paying(&self) -> bool {
        !form::is_zero_hex(&self.paying_key)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rung {
    pub unpaid_bps: u64,
    pub notice_bps: u64,
    pub periods: u64,
    pub escrow_bps: u64,
    pub prepaid_bps: u64,
    pub fixed: U256,
    pub fee_bearer: u64,
    pub note: Option<String>,
}

impl Rung {
    pub fn is_empty(&self) -> bool {
        self.unpaid_bps == 0 && self.notice_bps == 0 && self.periods == 0 && self.escrow_bps == 0 && self.prepaid_bps == 0 && self.fixed.is_zero()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimType {
    pub claimant: u64,
    pub claim_window: u64,
    pub class_hash: String,
    pub ladder: Vec<Rung>,
    pub no_judge_rung: u64,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Who {
    Judge(String),
    Guild(String),
}

impl Who {
    pub fn address(&self) -> &str {
        match self {
            Who::Judge(a) | Who::Guild(a) => a,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub who: Who,
    pub amanah_hash: String,
    pub quote: Quote,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annex {
    pub name: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reference {
    pub kind: String,
    pub chain_id: u64,
    pub address: String,
    pub id: String,
    pub promise_hash: String,
}

const REQUIRED: [&str; 26] = [
    "v", "chainId", "logic", "token", "servingKey", "servingPayout", "servingFund", "payingKey", "payingFund", "fee", "period", "inAdvance", "dueOffset",
    "depositPeriods", "depositExtra", "bond", "notice", "servingRowBy", "responseWindow", "followUpWindow", "claimTypes", "candidates", "annexes", "refs", "nonce", "expiry",
];
const RUNG: [&str; 7] = ["unpaidBps", "noticeBps", "periods", "escrowBps", "prepaidBps", "fixed", "feeBearer"];
const CLAIM: [&str; 5] = ["claimant", "claimWindow", "classHash", "ladder", "noJudgeRung"];
const ANNEX: [&str; 2] = ["name_md", "sha256"];
const REFERENCE: [&str; 5] = ["kind", "chainId", "address", "id", "promiseHash"];

pub struct Members<'a>(&'a [(String, k1::Value)]);

static ABSENT: k1::Value = k1::Value::Null;

impl<'a> Members<'a> {
    pub fn of(v: &'a k1::Value) -> Option<Members<'a>> {
        form::as_obj(v).map(Members)
    }

    pub fn find(&self, key: &str) -> Option<&'a k1::Value> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    pub fn get(&self, key: &str) -> &'a k1::Value {
        self.find(key).unwrap_or(&ABSENT)
    }

    pub fn has_all(&self, keys: &[&str]) -> bool {
        keys.iter().all(|k| self.find(k).is_some())
    }

    pub fn has_only(&self, keys: &[&str], optional: &[&str]) -> bool {
        self.0.iter().all(|(k, _)| keys.contains(&k.as_str()) || optional.contains(&k.as_str()))
    }

    pub fn table<T: Copy>(v: &'a k1::Value, keys: &[&str], optional: &[&str], tokens: [T; 3]) -> Result<Members<'a>, Fault<T>> {
        let [not_object, missing, closed] = tokens;
        let m = Members::of(v).ok_or(Fault::new(not_object))?;
        if !m.has_all(keys) {
            return Err(Fault::new(missing));
        }
        if !m.has_only(keys, optional) {
            return Err(Fault::new(closed));
        }
        Ok(m)
    }

    pub fn u32(&self, key: &str) -> Option<u64> {
        form::as_int(self.get(key)).filter(|n| *n <= form::U32_MAX)
    }

    pub fn int_to(&self, key: &str, bound: u64) -> Option<u64> {
        form::as_int(self.get(key)).filter(|n| *n <= bound)
    }

    pub fn dec256(&self, key: &str) -> Option<U256> {
        form::as_str(self.get(key)).and_then(U256::from_dec)
    }

    pub fn sdec256(&self, key: &str) -> Option<Signed> {
        form::as_str(self.get(key)).and_then(Signed::from_dec)
    }

    pub fn int(&self, key: &str) -> Option<u64> {
        form::as_int(self.get(key))
    }

    pub fn text(&self, key: &str) -> Option<&'a str> {
        form::as_str(self.get(key))
    }

    pub fn hex32(&self, key: &str) -> Option<String> {
        self.text(key).filter(|s| k1::hexform::is_hex32(s)).map(str::to_string)
    }

    pub fn hex20(&self, key: &str) -> Option<String> {
        form::as_str(self.get(key)).filter(|s| k1::hexform::is_hex20(s)).map(str::to_string)
    }

    pub fn nonzero_hex20(&self, key: &str) -> Option<String> {
        self.hex20(key).filter(|s| !form::is_zero_hex(s))
    }

    pub fn nonzero_hex32(&self, key: &str) -> Option<String> {
        form::as_str(self.get(key)).filter(|_| form::is_nonzero_hex32(self.get(key))).map(str::to_string)
    }

    pub fn optional_text<T>(&self, key: &str, token: T) -> Result<Option<String>, Fault<T>> {
        match self.find(key) {
            None => Ok(None),
            Some(v) => form::as_str(v).map(|s| Some(s.to_string())).ok_or(Fault::new(token)),
        }
    }
}

pub fn block_of(b: &[u8], open_fence: &str) -> Result<Vec<u8>, Fault> {
    fenced(b, open_fence, [Token::TermsUtf8, Token::TermsBlock, Token::TermsFences, Token::TermsUnclosed])
}

pub fn fenced<T: Copy>(b: &[u8], open_fence: &str, tokens: [T; 4]) -> Result<Vec<u8>, Fault<T>> {
    cut(b, open_fence, tokens).map(|c| c.block)
}

pub struct Cut {
    pub before: Vec<u8>,
    pub block: Vec<u8>,
    pub after: Vec<u8>,
}

pub fn prose_of(document: &[u8], open_fence: &str) -> String {
    let said = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let Ok(c) = cut(document, open_fence, [(); 4]) else { return said(document).trim_end().to_string() };
    let (before, after) = (said(&c.before), said(&c.after));
    let parts = [before.trim_end(), after.trim_start_matches(['\n', '\r']).trim_end()];
    parts.into_iter().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join("\n\n")
}

pub fn cut<T: Copy>(b: &[u8], open_fence: &str, tokens: [T; 4]) -> Result<Cut, Fault<T>> {
    let [utf8, block, fences, unclosed] = tokens;
    if std::str::from_utf8(b).is_err() {
        return Err(Fault::new(utf8));
    }
    let lines: Vec<&[u8]> = b.split(|c| *c == b'\n').collect();
    let mut opens = lines.iter().enumerate().filter(|(_, l)| **l == open_fence.as_bytes()).map(|(i, _)| i);
    let from = opens.next().ok_or(Fault::new(block))?;
    if opens.next().is_some() {
        return Err(Fault::new(fences));
    }
    let inside = &lines[from + 1..];
    let to = inside.iter().position(|l| *l == lit::TERMS_FENCE_CLOSE.as_bytes()).ok_or(Fault::new(unclosed))?;
    Ok(Cut { before: lines[..from].join(&b'\n'), block: inside[..to].join(&b'\n'), after: inside[to + 1..].join(&b'\n') })
}

fn rung(v: &k1::Value, claimant: u64, in_advance: bool) -> Result<Rung, Fault> {
    let m = Members::table(v, &RUNG, &["note_md"], [Token::Rung, Token::RungMissing, Token::RungClosed])?;
    let bps = |key: &str, token: Token| m.int_to(key, 10000).ok_or(Fault::new(token));
    let r = Rung {
        unpaid_bps: bps("unpaidBps", Token::RungUnpaid)?,
        notice_bps: bps("noticeBps", Token::RungNotice)?,
        periods: m.u32("periods").ok_or(Fault::new(Token::RungPeriods))?,
        escrow_bps: bps("escrowBps", Token::RungEscrow)?,
        prepaid_bps: bps("prepaidBps", Token::RungPrepaid)?,
        fixed: m.dec256("fixed").ok_or(Fault::new(Token::RungFixed))?,
        fee_bearer: m.int_to("feeBearer", 1).ok_or(Fault::new(Token::RungBearer))?,
        note: m.optional_text("note_md", Token::RungNote)?,
    };
    let serving_only = r.unpaid_bps != 0 || r.notice_bps != 0;
    if (serving_only && claimant != 0) || (r.prepaid_bps != 0 && !(claimant == 1 && in_advance)) {
        return Err(Fault::new(Token::RungSide));
    }
    Ok(r)
}

fn ladder(v: &[k1::Value], claimant: u64, in_advance: bool) -> Result<Vec<Rung>, Fault> {
    let rungs = v.iter().enumerate().map(|(j, r)| rung(r, claimant, in_advance).map_err(|f| f.with_index(j))).collect::<Result<Vec<Rung>, Fault>>()?;
    if !rungs.first().is_some_and(Rung::is_empty) {
        return Err(Fault::new(Token::LadderFirst));
    }
    match rungs.iter().skip(1).position(Rung::is_empty) {
        Some(j) => Err(Fault::at(Token::LadderEmpty, j + 1)),
        None => Ok(rungs),
    }
}

fn claim_type(v: &k1::Value, in_advance: bool) -> Result<ClaimType, Fault> {
    let m = Members::table(v, &CLAIM, &["title_md"], [Token::Claim, Token::ClaimMissing, Token::ClaimClosed])?;
    let claimant = m.int_to("claimant", 1).ok_or(Fault::new(Token::ClaimClaimant))?;
    let claim_window = m.u32("claimWindow").ok_or(Fault::new(Token::ClaimWindow))?;
    let class_hash = m.nonzero_hex32("classHash").ok_or(Fault::new(Token::ClaimClass))?;
    let rungs = form::as_arr(m.get("ladder")).filter(|a| (LADDER_MIN_RUNGS..=LADDER_MAX_RUNGS).contains(&a.len())).ok_or(Fault::new(Token::ClaimLadder))?;
    let ladder = ladder(rungs, claimant, in_advance).map_err(|f| Fault::new(Token::ClaimRung).with_inner(f))?;
    let no_judge_rung = m.int_to("noJudgeRung", ladder.len() as u64 - 1).ok_or(Fault::new(Token::ClaimNoJudge))?;
    let title = m.optional_text("title_md", Token::ClaimTitle)?;
    Ok(ClaimType { claimant, claim_window, class_hash, ladder, no_judge_rung, title })
}

pub fn claim_types_of(v: &k1::Value, in_advance: bool) -> Result<Vec<ClaimType>, Fault> {
    elements(v, 1..=CLAIM_TYPES_MAX, Token::TermsClaims, |v| claim_type(v, in_advance))
}

fn candidate(v: &k1::Value, serving_key: &str, paying_key: &str, token: &str) -> Result<Candidate, Fault> {
    let m = Members::of(v).ok_or(Fault::new(Token::Candidate))?;
    let which = match (m.find("judge").is_some(), m.find("guild").is_some()) {
        (true, false) => "judge",
        (false, true) => "guild",
        _ => return Err(Fault::new(Token::CandidateForm)),
    };
    if !m.has_all(&["amanahHash", "quote"]) {
        return Err(Fault::new(Token::CandidateMissing));
    }
    if !m.has_only(&[which, "amanahHash", "quote"], &[]) {
        return Err(Fault::new(Token::CandidateClosed));
    }
    let is_party = |a: &str| which == "judge" && (a == serving_key || a == paying_key);
    let address = m.nonzero_hex20(which).filter(|a| !is_party(a)).ok_or(Fault::new(Token::CandidateAddress))?;
    let amanah_hash = m.nonzero_hex32("amanahHash").ok_or(Fault::new(Token::CandidateAmanah))?;
    let bytes = form::as_str(m.get("quote")).and_then(hexbytes).ok_or(Fault::new(Token::CandidateQuote))?;
    let quote = quote::decode(&bytes).map_err(|f| Fault::new(Token::CandidateQuote).with_inner(f))?;
    if quote.token != token {
        return Err(Fault::new(Token::CandidateToken));
    }
    Ok(Candidate { who: if which == "judge" { Who::Judge(address) } else { Who::Guild(address) }, amanah_hash, quote })
}

pub fn hexbytes(s: &str) -> Option<Vec<u8>> {
    s.strip_prefix("0x").and_then(lower_hex)
}

pub fn lower_hex(digits: &str) -> Option<Vec<u8>> {
    Some(digits.as_bytes()).filter(|d| !d.iter().any(u8::is_ascii_uppercase)).and_then(k1::hexform::decode_digits)
}

fn annex(v: &k1::Value) -> Result<Annex, Fault> {
    let m = Members::table(v, &ANNEX, &[], [Token::Annex, Token::AnnexMissing, Token::AnnexClosed])?;
    Ok(Annex {
        name: form::as_str(m.get("name_md")).filter(|s| !s.is_empty()).map(str::to_string).ok_or(Fault::new(Token::AnnexName))?,
        sha256: m.nonzero_hex32("sha256").ok_or(Fault::new(Token::AnnexHash))?,
    })
}

pub fn reference(v: &k1::Value) -> Result<Reference, Fault> {
    let m = Members::table(v, &REFERENCE, &[], [Token::Ref, Token::RefMissing, Token::RefClosed])?;
    Ok(Reference {
        kind: form::as_str(m.get("kind")).filter(|s| !s.is_empty()).map(str::to_string).ok_or(Fault::new(Token::RefKind))?,
        chain_id: form::as_int(m.get("chainId")).ok_or(Fault::new(Token::RefChain))?,
        address: m.nonzero_hex20("address").ok_or(Fault::new(Token::RefAddress))?,
        id: form::as_str(m.get("id")).map(str::to_string).ok_or(Fault::new(Token::RefId))?,
        promise_hash: m.nonzero_hex32("promiseHash").ok_or(Fault::new(Token::RefPromise))?,
    })
}

fn elements<E>(v: &k1::Value, count: std::ops::RangeInclusive<usize>, token: Token, one: impl Fn(&k1::Value) -> Result<E, Fault>) -> Result<Vec<E>, Fault> {
    let a = form::as_arr(v).filter(|a| count.contains(&a.len())).ok_or(Fault::new(token))?;
    a.iter().enumerate().map(|(i, x)| one(x).map_err(|f| f.with_index(i))).collect()
}

fn repeats<'a>(words: impl Iterator<Item = (usize, &'a str)>, token: Token, mut seen: Vec<&'a str>) -> Result<(), Fault> {
    for (i, w) in words {
        if seen.contains(&w) {
            return Err(Fault::at(token, i));
        }
        seen.push(w);
    }
    Ok(())
}

pub fn terms_hash(b: &[u8]) -> [u8; 32] {
    k1::hash::sha256(b)
}

pub fn terms(b: &[u8]) -> Result<Terms, Fault> {
    let block = k1::canon::accept(&block_of(b, lit::TERMS_FENCE_OPEN)?).map_err(|t| Fault::new(Token::Canon(t)))?;
    members(block, terms_hash(b))
}

fn members(block: k1::Value, terms_hash: [u8; 32]) -> Result<Terms, Fault> {
    let m = Members::table(&block, &REQUIRED, &["compliance_md"], [Token::Terms, Token::TermsMissing, Token::TermsClosed])?;
    let of = |ok: bool, token: Token| if ok { Ok(()) } else { Err(Fault::new(token)) };
    let address = |key: &str, token: Token| m.nonzero_hex20(key).ok_or(Fault::new(token));
    of(form::as_str(m.get("v")) == Some(lit::DOC_TERMS), Token::TermsV)?;
    let chain_id = form::as_int(m.get("chainId")).ok_or(Fault::new(Token::TermsChain))?;
    let logic = address("logic", Token::TermsLogic)?;
    let token = address("token", Token::TermsToken)?;
    let serving_key = address("servingKey", Token::TermsServing)?;
    let serving_payout = address("servingPayout", Token::TermsServingPayout)?;
    let serving_fund = address("servingFund", Token::TermsServingFund)?;
    let paying_key = m.hex20("payingKey").filter(|k| *k != serving_key).ok_or(Fault::new(Token::TermsPaying))?;
    let paying_fund = m.hex20("payingFund").filter(|f| form::is_zero_hex(f) == form::is_zero_hex(&paying_key)).ok_or(Fault::new(Token::TermsPayingFund))?;
    let fee = m.dec256("fee").filter(|x| !x.is_zero()).ok_or(Fault::new(Token::TermsFee))?;
    let period = m.u32("period").filter(|n| *n >= 1).ok_or(Fault::new(Token::TermsPeriod))?;
    let in_advance = form::as_bool(m.get("inAdvance")).ok_or(Fault::new(Token::TermsAdvance))?;
    let due_offset = m.u32("dueOffset").ok_or(Fault::new(Token::TermsDue))?;
    let deposit_periods = m.u32("depositPeriods").ok_or(Fault::new(Token::TermsDepositPeriods))?;
    let deposit_extra = m.sdec256("depositExtra").ok_or(Fault::new(Token::TermsDepositExtra))?;
    let deposit = product(&fee, deposit_periods).and_then(|part| deposit_extra.added_to(&part));
    of(deposit.is_some_and(|d| d.cmp_u(&fee) != core::cmp::Ordering::Less), Token::TermsDeposit)?;
    let bond = m.dec256("bond").filter(|x| !(in_advance && x.is_zero())).ok_or(Fault::new(Token::TermsBond))?;
    let notice = m.u32("notice").filter(|n| *n >= 1).ok_or(Fault::new(Token::TermsNotice))?;
    let serving_row_by = m.int_to("servingRowBy", 1).ok_or(Fault::new(Token::TermsRow))?;
    let response_window = m.u32("responseWindow").ok_or(Fault::new(Token::TermsResponse))?;
    let follow_up_window = m.u32("followUpWindow").ok_or(Fault::new(Token::TermsFollowUp))?;
    let claim_types = claim_types_of(m.get("claimTypes"), in_advance)?;
    let classes = || claim_types.iter().map(|c| c.class_hash.as_str());
    repeats(classes().enumerate(), Token::TermsDupClass, Vec::new())?;
    let candidates = elements(m.get("candidates"), 0..=CANDIDATES_MAX, Token::TermsCandidates, |v| candidate(v, &serving_key, &paying_key, &token))?;
    let judges = candidates.iter().enumerate().filter(|(_, c)| matches!(c.who, Who::Judge(_))).map(|(i, c)| (i, c.who.address()));
    repeats(judges, Token::TermsDupJudge, Vec::new())?;
    let guilds = candidates.iter().enumerate().filter(|(_, c)| matches!(c.who, Who::Guild(_))).map(|(i, c)| (i, c.who.address()));
    repeats(guilds, Token::TermsDupGuild, Vec::new())?;
    let annexes = elements(m.get("annexes"), 0..=ANNEXES_MAX, Token::TermsAnnexes, annex)?;
    repeats(annexes.iter().map(|a| a.sha256.as_str()).enumerate(), Token::TermsDupAnnex, classes().collect())?;
    let refs = elements(m.get("refs"), 0..=usize::MAX, Token::TermsRefs, reference)?;
    let nonce = form::as_int(m.get("nonce")).ok_or(Fault::new(Token::TermsNonce))?;
    let expiry = form::as_int(m.get("expiry")).ok_or(Fault::new(Token::TermsExpiry))?;
    of(m.find("compliance_md").is_none_or(|v| form::as_obj(v).is_some()), Token::TermsCompliance)?;
    Ok(Terms {
        terms_hash,
        block,
        chain_id,
        logic,
        token,
        serving_key,
        serving_payout,
        serving_fund,
        paying_key,
        paying_fund,
        fee,
        period,
        in_advance,
        due_offset,
        deposit_periods,
        deposit_extra,
        bond,
        notice,
        serving_row_by,
        response_window,
        follow_up_window,
        claim_types,
        candidates,
        annexes,
        refs,
        nonce,
        expiry,
    })
}
