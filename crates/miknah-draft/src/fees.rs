use miknah_galeed::hash::{hex_encode, sha256};
use miknah_galeed::Value;
use miknah_terms::doc::Terms;
use miknah_terms::fee::escrow;
use miknah_terms::u256::U256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fee {
    pub address: String,
    pub quote: Vec<u8>,
    pub quote_hash: [u8; 32],
    pub due_of: Option<U256>,
    pub lf: Option<U256>,
    pub paying: Option<U256>,
    pub serving: Option<U256>,
}

pub fn of(t: &Terms, only: Option<u64>) -> Vec<Fee> {
    let one = |i: usize| {
        let x = &t.candidates[i];
        let e = escrow(t, i as u64).ok();
        Fee {
            address: x.who.address().to_ascii_lowercase(),
            quote: x.quote.bytes.to_vec(),
            quote_hash: x.quote.hash(),
            due_of: e.as_ref().map(|e| e.due_of),
            lf: e.as_ref().and_then(|e| e.lf),
            paying: e.as_ref().and_then(|e| e.paying_total),
            serving: e.and_then(|e| e.serving_total),
        }
    };
    (0..t.candidates.len()).filter(|i| only.is_none_or(|n| n == *i as u64)).map(one).collect()
}

pub fn digest(chain: u64, token: &str, fees: &[Fee]) -> String {
    let text = |s: &str| Value::Str(s.to_string());
    let money = |x: Option<U256>| x.map_or(Value::Null, |x| Value::Str(x.to_dec()));
    let row = |f: &Fee| {
        let mut m = vec![("address".to_string(), text(&f.address)), ("paying".into(), money(f.paying)), ("serving".into(), money(f.serving))];
        m.push(("quote".into(), Value::Str(hex_encode(&f.quote))));
        Value::Obj(m)
    };
    let all = Value::Obj(vec![("chainId".into(), Value::Int(chain)), ("fees".into(), Value::Arr(fees.iter().map(row).collect())), ("token".into(), text(&token.to_ascii_lowercase()))]);
    hex_encode(&sha256(&miknah_galeed::schema::answer_bytes(&all)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fee(quote: u8, paying: u64) -> Fee {
        Fee { address: "0xa1".into(), quote: vec![quote], quote_hash: [quote; 32], due_of: None, lf: None, paying: Some(U256::from_u64(paying)), serving: None }
    }

    #[test]
    fn any_byte_of_a_quote_and_any_sum_of_either_side_changes_what_was_seen() {
        let seen = digest(1, "0xAA", &[fee(1, 5)]);
        assert_eq!(seen, digest(1, "0xaa", &[fee(1, 5)]));
        for other in [digest(1, "0xaa", &[fee(2, 5)]), digest(1, "0xaa", &[fee(1, 6)]), digest(2, "0xaa", &[fee(1, 5)]), digest(1, "0xab", &[fee(1, 5)]), digest(1, "0xaa", &[fee(1, 5), fee(1, 5)])] {
            assert_ne!(seen, other, "victim: one who signs a quote whose sums stayed the same and whose windows did not");
        }
    }
}
