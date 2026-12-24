use crate::form;
use crate::token::{Fault, Token};
use crate::u256::U256;

pub const WORDS: usize = 14;
pub const LEN: usize = WORDS * 32;

pub const FIELDS: [&str; WORDS] =
    ["token", "premiumBps", "feeUnit", "feedToken", "feedUnit", "maxStale", "feeFixed", "feeBps", "feeMin", "feeMax", "amountCap", "rulingWindow", "offerWindow", "autoAccept"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub token: String,
    pub premium_bps: u64,
    pub fee_unit: String,
    pub feed_token: String,
    pub feed_unit: String,
    pub max_stale: u64,
    pub fee_fixed: U256,
    pub fee_bps: u64,
    pub fee_min: U256,
    pub fee_max: U256,
    pub amount_cap: U256,
    pub ruling_window: u64,
    pub offer_window: u64,
    pub auto_accept: bool,
    pub bytes: Vec<u8>,
}

fn word(b: &[u8], i: usize) -> U256 {
    let mut w = [0u8; 32];
    w.copy_from_slice(&b[i * 32..i * 32 + 32]);
    U256::from_be(&w)
}

fn is_address_word(b: &[u8], i: usize) -> bool {
    b[i * 32..i * 32 + 12].iter().all(|x| *x == 0)
}

fn address_of(b: &[u8], i: usize) -> String {
    miknah_galeed::hash::hex_encode(&b[i * 32 + 12..i * 32 + 32])
}

fn at_most(b: &[u8], i: usize, bound: u64) -> bool {
    word(b, i).cmp_u(&U256::from_u64(bound)) != core::cmp::Ordering::Greater
}

fn word_ok(b: &[u8], i: usize) -> bool {
    match i {
        0 => is_address_word(b, 0) && !word(b, 0).is_zero(),
        2..=4 => is_address_word(b, i),
        1 | 7 => at_most(b, i, 10000),
        5 | 11 | 12 => at_most(b, i, form::U32_MAX),
        13 => at_most(b, 13, 1),
        _ => true,
    }
}

pub fn decode(b: &[u8]) -> Result<Quote, Fault> {
    if b.len() != LEN {
        return Err(Fault::new(Token::QuoteLen));
    }
    if let Some(i) = (0..WORDS).find(|i| !word_ok(b, *i)) {
        return Err(Fault::field(Token::QuoteField, i));
    }
    if word(b, 2).is_zero() && !(word(b, 3).is_zero() && word(b, 4).is_zero()) {
        return Err(Fault::new(Token::QuoteFeed));
    }
    Ok(Quote {
        token: address_of(b, 0),
        premium_bps: word(b, 1).0[0],
        fee_unit: address_of(b, 2),
        feed_token: address_of(b, 3),
        feed_unit: address_of(b, 4),
        max_stale: word(b, 5).0[0],
        fee_fixed: word(b, 6),
        fee_bps: word(b, 7).0[0],
        fee_min: word(b, 8),
        fee_max: word(b, 9),
        amount_cap: word(b, 10),
        ruling_window: word(b, 11).0[0],
        offer_window: word(b, 12).0[0],
        auto_accept: !word(b, 13).is_zero(),
        bytes: b.to_vec(),
    })
}

impl Quote {
    pub fn hash(&self) -> [u8; 32] {
        miknah_galeed::hash::keccak256(&self.bytes)
    }

    pub fn direct(&self) -> bool {
        form::is_zero_hex(&self.fee_unit)
    }

    pub fn to_value(&self) -> miknah_galeed::Value {
        use miknah_galeed::Value;
        let cells = [
            Value::Str(self.token.clone()),
            Value::Int(self.premium_bps),
            Value::Str(self.fee_unit.clone()),
            Value::Str(self.feed_token.clone()),
            Value::Str(self.feed_unit.clone()),
            Value::Int(self.max_stale),
            Value::Str(self.fee_fixed.to_dec()),
            Value::Int(self.fee_bps),
            Value::Str(self.fee_min.to_dec()),
            Value::Str(self.fee_max.to_dec()),
            Value::Str(self.amount_cap.to_dec()),
            Value::Int(self.ruling_window),
            Value::Int(self.offer_window),
            Value::Bool(self.auto_accept),
        ];
        Value::Obj(FIELDS.iter().map(|f| f.to_string()).zip(cells).collect())
    }
}
