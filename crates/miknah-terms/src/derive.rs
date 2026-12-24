use std::sync::OnceLock;

use miknah_galeed as k1;
use miknah_literals::literals as lit;

use crate::doc::{ClaimType, Rung, Terms, Who};
use crate::form;
use crate::num::Signed;
use crate::quote::Quote;
use crate::token::{Fault, Token};
use crate::u256::U256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Party {
    Serving,
    Paying,
}

impl Party {
    pub const ALL: [Party; 2] = [Party::Serving, Party::Paying];

    pub const fn name(self) -> &'static str {
        match self {
            Party::Serving => lit::PARTIES[0],
            Party::Paying => lit::PARTIES[1],
        }
    }

    pub fn of(word: &str) -> Option<Party> {
        Party::ALL.into_iter().find(|p| p.name() == word)
    }

    pub const fn number(self) -> u64 {
        match self {
            Party::Serving => miknah_literals::constants::SIDE_SERVING as u64,
            Party::Paying => miknah_literals::constants::SIDE_PAYING as u64,
        }
    }
}

pub fn keccak(b: &[u8]) -> [u8; 32] {
    k1::hash::keccak256(b)
}

pub fn word_address(hex20: &str) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[12..].copy_from_slice(&k1::hexform::decode_form(hex20));
    w
}

pub fn word_int(x: u64) -> [u8; 32] {
    U256::from_u64(x).to_be()
}

pub fn hash32(hex32: &str) -> [u8; 32] {
    let mut h = [0u8; 32];
    h.copy_from_slice(&k1::hexform::decode_form(hex32));
    h
}

pub fn type_hash(own: &str) -> [u8; 32] {
    keccak(lit::encoded_type(own).as_bytes())
}

struct Types {
    rung: [u8; 32],
    claim_type: [u8; 32],
    candidate: [u8; 32],
    offer: [u8; 32],
    contract: [u8; 32],
    domain: [u8; 32],
}

fn types() -> &'static Types {
    static T: OnceLock<Types> = OnceLock::new();
    T.get_or_init(|| Types {
        rung: type_hash(lit::TYPE_RUNG),
        claim_type: type_hash(lit::TYPE_CLAIM_TYPE),
        candidate: type_hash(lit::TYPE_CANDIDATE),
        offer: type_hash(lit::TYPE_OFFER),
        contract: type_hash(lit::TYPE_CONTRACT_TERMS),
        domain: type_hash(lit::TYPE_EIP712_DOMAIN),
    })
}

pub fn hash_words(words: &[[u8; 32]]) -> [u8; 32] {
    keccak(words.as_flattened())
}

fn hash_all<E>(all: &[E], one: impl Fn(&E) -> [u8; 32]) -> [u8; 32] {
    hash_words(&all.iter().map(one).collect::<Vec<_>>())
}

pub fn zero_address() -> String {
    k1::hash::hex_encode(&[0u8; 20])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub judge: String,
    pub guild: String,
    pub amanah_hash: [u8; 32],
    pub quote_hash: [u8; 32],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub serving_key: String,
    pub serving_payout: String,
    pub serving_fund: String,
    pub paying_key: String,
    pub paying_fund: String,
    pub token: String,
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
    pub candidates: Vec<Standing>,
    pub nonce: u64,
    pub expiry: u64,
    pub terms_hash: [u8; 32],
}

pub fn rung_hash(r: &Rung) -> [u8; 32] {
    hash_words(&[types().rung, word_int(r.unpaid_bps), word_int(r.notice_bps), word_int(r.periods), word_int(r.escrow_bps), word_int(r.prepaid_bps), r.fixed.to_be(), word_int(r.fee_bearer)])
}

pub fn claim_type_hash(c: &ClaimType) -> [u8; 32] {
    hash_words(&[types().claim_type, word_int(c.claimant), word_int(c.claim_window), hash32(&c.class_hash), word_int(c.no_judge_rung), hash_all(&c.ladder, rung_hash)])
}

pub fn standing_hash(c: &Standing) -> [u8; 32] {
    hash_words(&[types().candidate, word_address(&c.judge), word_address(&c.guild), c.amanah_hash, c.quote_hash])
}

impl Offer {
    pub fn struct_hash(&self) -> [u8; 32] {
        hash_words(&[
            types().offer,
            word_address(&self.serving_key),
            word_address(&self.serving_payout),
            word_address(&self.serving_fund),
            word_address(&self.paying_key),
            word_address(&self.paying_fund),
            word_address(&self.token),
            self.fee.to_be(),
            word_int(self.period),
            word_int(u64::from(self.in_advance)),
            word_int(self.due_offset),
            word_int(self.deposit_periods),
            self.deposit_extra.word(),
            self.bond.to_be(),
            word_int(self.notice),
            word_int(self.serving_row_by),
            word_int(self.response_window),
            word_int(self.follow_up_window),
            hash_all(&self.claim_types, claim_type_hash),
            hash_all(&self.candidates, standing_hash),
            word_int(self.nonce),
            word_int(self.expiry),
            self.terms_hash,
        ])
    }

    pub fn digest(&self, chain_id: u64, logic: &str) -> [u8; 32] {
        digest(chain_id, logic, &self.struct_hash())
    }
}

pub fn offer(t: &Terms) -> Result<Offer, Fault> {
    if t.is_draft() {
        return Err(Fault::new(Token::OfferNoCandidate));
    }
    let candidates = t
        .candidates
        .iter()
        .map(|c| {
            let (judge, guild) = match &c.who {
                Who::Judge(a) => (a.clone(), zero_address()),
                Who::Guild(a) => (zero_address(), a.clone()),
            };
            Standing { judge, guild, amanah_hash: hash32(&c.amanah_hash), quote_hash: c.quote.hash() }
        })
        .collect();
    Ok(Offer {
        serving_key: t.serving_key.clone(),
        serving_payout: t.serving_payout.clone(),
        serving_fund: t.serving_fund.clone(),
        paying_key: t.paying_key.clone(),
        paying_fund: t.paying_fund.clone(),
        token: t.token.clone(),
        fee: t.fee,
        period: t.period,
        in_advance: t.in_advance,
        due_offset: t.due_offset,
        deposit_periods: t.deposit_periods,
        deposit_extra: t.deposit_extra,
        bond: t.bond,
        notice: t.notice,
        serving_row_by: t.serving_row_by,
        response_window: t.response_window,
        follow_up_window: t.follow_up_window,
        claim_types: t.claim_types.clone(),
        candidates,
        nonce: t.nonce,
        expiry: t.expiry,
        terms_hash: t.terms_hash,
    })
}

pub fn offer_digest(t: &Terms) -> Result<[u8; 32], Fault> {
    Ok(offer(t)?.digest(t.chain_id, &t.logic))
}

pub fn domain(chain_id: u64, verifying: &str) -> [u8; 32] {
    hash_words(&[types().domain, keccak(lit::DOMAIN_NAME.as_bytes()), keccak(lit::DOMAIN_VERSION.as_bytes()), word_int(chain_id), word_address(verifying)])
}

pub fn digest(chain_id: u64, verifying: &str, struct_hash: &[u8; 32]) -> [u8; 32] {
    let mut pre = k1::hexform::decode_form(lit::EIP712_DIGEST_PREFIX);
    pre.extend_from_slice(&domain(chain_id, verifying));
    pre.extend_from_slice(struct_hash);
    keccak(&pre)
}

pub fn initcode(logic: &str) -> Vec<u8> {
    [lit::PROXY_INITCODE_PREFIX, logic, lit::PROXY_INITCODE_SUFFIX].iter().flat_map(|s| k1::hexform::decode_form(s)).collect()
}

const CONSTRUCTOR_BYTES: usize = 10;

pub fn runtime(logic: &str) -> Vec<u8> {
    initcode(logic)[CONSTRUCTOR_BYTES..].to_vec()
}

pub fn proxy_code_hash(logic: &str) -> [u8; 32] {
    keccak(&runtime(logic))
}

pub fn create2(deployer: &str, salt: &[u8; 32], initcode_hash: &[u8; 32]) -> String {
    let mut pre = vec![0xff];
    pre.extend_from_slice(&k1::hexform::decode_form(deployer));
    pre.extend_from_slice(salt);
    pre.extend_from_slice(initcode_hash);
    k1::hash::hex_encode(&keccak(&pre)[12..])
}

pub fn deployer() -> String {
    miknah_literals::constants::PUBLIC_DEPLOYER.to_ascii_lowercase()
}

pub fn instance_of(logic: &str, contract_id: &[u8; 32]) -> String {
    create2(&deployer(), contract_id, &keccak(&initcode(logic)))
}

pub fn contract_id(offer_hash: &[u8; 32], paying_key: &str, paying_fund: &str, pick: u64) -> [u8; 32] {
    hash_words(&[types().contract, *offer_hash, word_address(paying_key), word_address(paying_fund), word_int(pick)])
}

#[derive(Clone, Debug)]
pub struct Contract<'a> {
    pub terms: &'a Terms,
    pub paying_key: String,
    pub paying_fund: String,
    pub pick: u64,
    pub contract_id: [u8; 32],
    pub instance: String,
    pub contract_digest: [u8; 32],
    pub offer_digest: [u8; 32],
    pub quote: &'a Quote,
}

pub fn contract<'a>(t: &'a Terms, paying_key: &str, paying_fund: &str, pick: u64) -> Result<Contract<'a>, Fault> {
    let refuse = |token: Token| Err(Fault::new(token));
    let offer_hash = offer(t)?.struct_hash();
    let Some(picked) = usize::try_from(pick).ok().and_then(|p| t.candidates.get(p)) else { return refuse(Token::ContractPick) };
    let is_judge = |c: &crate::doc::Candidate| matches!(&c.who, Who::Judge(a) if a == paying_key);
    if !k1::hexform::is_hex20(paying_key) || form::is_zero_hex(paying_key) || paying_key == t.serving_key || t.candidates.iter().any(is_judge) {
        return refuse(Token::ContractPaying);
    }
    if !k1::hexform::is_hex20(paying_fund) || form::is_zero_hex(paying_fund) {
        return refuse(Token::ContractFund);
    }
    if t.names_paying() && (paying_key != t.paying_key || paying_fund != t.paying_fund) {
        return refuse(Token::ContractNamed);
    }
    let q = &picked.quote;
    if q.direct() && !q.amount_cap.is_zero() && t.fee.cmp_u(&q.amount_cap) == core::cmp::Ordering::Greater {
        return refuse(Token::ContractCap);
    }
    let contract_id = contract_id(&offer_hash, paying_key, paying_fund, pick);
    let instance = instance_of(&t.logic, &contract_id);
    let contract_digest = digest(t.chain_id, &instance, &contract_id);
    Ok(Contract {
        terms: t,
        paying_key: paying_key.to_string(),
        paying_fund: paying_fund.to_string(),
        pick,
        contract_id,
        instance,
        contract_digest,
        offer_digest: digest(t.chain_id, &t.logic, &offer_hash),
        quote: q,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    FileClaim { claim_type: u64, rung: u64 },
    RespondPay { claim: u64 },
    Contest { claim: u64 },
    FollowUp { claim: u64 },
    Settle { claim: u64, amount: U256, expiry: u64 },
    Terminate,
    Release,
}

impl Action {
    pub fn type_string(&self) -> &'static str {
        match self {
            Action::FileClaim { .. } => lit::TYPE_FILE_CLAIM,
            Action::RespondPay { .. } => lit::TYPE_RESPOND_PAY,
            Action::Contest { .. } => lit::TYPE_CONTEST,
            Action::FollowUp { .. } => lit::TYPE_FOLLOW_UP,
            Action::Settle { .. } => lit::TYPE_SETTLE,
            Action::Terminate => lit::TYPE_TERMINATE,
            Action::Release => lit::TYPE_RELEASE,
        }
    }

    pub fn name(&self) -> &'static str {
        lit::type_name(self.type_string())
    }

    pub fn struct_hash(&self) -> [u8; 32] {
        let mut words = vec![type_hash(self.type_string())];
        match *self {
            Action::FileClaim { claim_type, rung } => words.extend([word_int(claim_type), word_int(rung)]),
            Action::RespondPay { claim } | Action::Contest { claim } | Action::FollowUp { claim } => words.push(word_int(claim)),
            Action::Settle { claim, amount, expiry } => words.extend([word_int(claim), amount.to_be(), word_int(expiry)]),
            Action::Terminate | Action::Release => {}
        }
        hash_words(&words)
    }

    pub fn checked(&self, t: &Terms) -> Result<[u8; 32], Fault> {
        if let Action::FileClaim { claim_type, rung } = *self {
            let filed = usize::try_from(claim_type).ok().and_then(|c| t.claim_types.get(c)).ok_or_else(|| Fault::new(Token::ActionType))?;
            if !(1..filed.ladder.len() as u64).contains(&rung) {
                return Err(Fault::new(Token::ActionRung));
            }
        }
        Ok(self.struct_hash())
    }

    pub fn admits(&self, t: &Terms, party: Party) -> bool {
        match *self {
            Action::FileClaim { claim_type, .. } => usize::try_from(claim_type).ok().and_then(|c| t.claim_types.get(c)).is_some_and(|c| c.claimant == party.number()),
            _ => true,
        }
    }
}

impl Contract<'_> {
    pub fn action_digest(&self, act: &Action) -> Result<[u8; 32], Fault> {
        Ok(digest(self.terms.chain_id, &self.instance, &act.checked(self.terms)?))
    }
}
