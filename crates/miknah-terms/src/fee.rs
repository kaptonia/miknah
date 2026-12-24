use core::cmp::Ordering::{Greater, Less};

use crate::doc::Terms;
use crate::num::{product, sum, Signed};
use crate::quote::Quote;
use crate::token::{Fault, Token};
use crate::u256::U256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fee {
    pub premium: U256,
    pub lf: Option<U256>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escrow {
    pub deposit: U256,
    pub reserve: U256,
    pub lf: Option<U256>,
    pub due_of: U256,
    pub paying_total: Option<U256>,
    pub serving_total: Option<U256>,
}

fn overflow() -> Fault {
    Fault::new(Token::Overflow)
}

pub fn premium_on(q: &Quote, amount: &U256) -> Result<U256, Fault> {
    amount.mul_div_small(q.premium_bps, 10000).ok_or_else(overflow)
}

pub fn fee(q: &Quote, amount: &U256) -> Result<Fee, Fault> {
    let premium = premium_on(q, amount)?;
    if !q.direct() {
        return Ok(Fee { premium, lf: None });
    }
    let part = amount.mul_div_small(q.fee_bps, 10000).ok_or_else(overflow)?;
    let raw = sum(&q.fee_fixed, &part).ok_or_else(overflow)?;
    Ok(Fee { premium, lf: Some(within(q, raw)) })
}

fn within(q: &Quote, raw: U256) -> U256 {
    let mut lf = raw;
    if !q.fee_min.is_zero() && lf.cmp_u(&q.fee_min) == Less {
        lf = q.fee_min;
    }
    if !q.fee_max.is_zero() && lf.cmp_u(&q.fee_max) == Greater {
        lf = q.fee_max;
    }
    lf
}

pub fn litigation(q: &Quote, amount: &U256) -> U256 {
    let part = amount.mul_div_small(q.fee_bps, 10000).unwrap_or(U256::MAX);
    within(q, sum(&q.fee_fixed, &part).unwrap_or(U256::MAX))
}

pub fn quote_of(t: &Terms, c: u64) -> Result<&Quote, Fault> {
    usize::try_from(c).ok().and_then(|c| t.candidates.get(c)).map(|c| &c.quote).ok_or_else(|| Fault::new(Token::EscrowCandidate))
}

pub struct Held<'a> {
    pub quote: &'a Quote,
    pub fee: &'a U256,
    pub counted: &'a U256,
    pub deposit_periods: u64,
    pub deposit_extra: &'a Signed,
    pub bond: &'a U256,
    pub serving_row_by: u64,
}

pub fn escrow_of(h: &Held<'_>) -> Result<Escrow, Fault> {
    let part = product(h.counted, h.deposit_periods).ok_or_else(overflow)?;
    let deposit = h.deposit_extra.added_to(&part).ok_or_else(overflow)?;
    let reserve = premium_on(h.quote, &part)?;
    let priced_on = if deposit.cmp_u(h.bond) != Less { deposit } else { *h.bond };
    let lf = fee(h.quote, &priced_on)?.lf;
    let due_of = sum(h.fee, &premium_on(h.quote, h.fee)?).ok_or_else(overflow)?;
    let (paying_total, serving_total) = match lf {
        None => (None, None),
        Some(lf) => {
            let (paying_rows, serving_rows) = if h.serving_row_by == 0 { (2, 0) } else { (1, 1) };
            let rows = |base: &U256, n: u64| product(&lf, n).and_then(|x| sum(base, &x)).ok_or_else(overflow);
            (Some(rows(&sum(&deposit, &reserve).ok_or_else(overflow)?, paying_rows)?), Some(rows(h.bond, serving_rows)?))
        }
    };
    Ok(Escrow { deposit, reserve, lf, due_of, paying_total, serving_total })
}

pub fn escrow(t: &Terms, c: u64) -> Result<Escrow, Fault> {
    escrow_of(&Held { quote: quote_of(t, c)?, fee: &t.fee, counted: &t.fee, deposit_periods: t.deposit_periods, deposit_extra: &t.deposit_extra, bond: &t.bond, serving_row_by: t.serving_row_by })
}

pub fn periodic(amount: &U256, own: u64, period: u64) -> Result<U256, Fault> {
    let whole = amount.mul_wide(&U256::from_u64(period));
    let down = whole.div_small(own).narrow().ok_or_else(overflow)?;
    if down.mul_wide(&U256::from_u64(own)) == whole {
        return Ok(down);
    }
    sum(&down, &U256::ONE).ok_or_else(overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(fixed: U256, bps: u64, min: u64, max: u64) -> Quote {
        let mut b = vec![0u8; crate::quote::LEN];
        b[31] = 1;
        let mut put = |i: usize, w: U256| b[i * 32..i * 32 + 32].copy_from_slice(&w.to_be());
        put(6, fixed);
        put(7, U256::from_u64(bps));
        put(8, U256::from_u64(min));
        put(9, U256::from_u64(max));
        crate::quote::decode(&b).expect("a quote")
    }

    #[test]
    fn a_fee_past_the_word_is_the_bound_and_then_the_quotes_own_maximum() {
        let big = U256::MAX;
        let past = quote(big, 10, 0, 0);
        assert_eq!(fee(&past, &U256::from_u64(1000)).unwrap_err().token, Token::Overflow);
        assert_eq!(litigation(&past, &U256::from_u64(1000)), U256::MAX, "the contract answers 2^256 - 1 where the sum passes it");
        assert_eq!(litigation(&quote(big, 10, 0, 500), &U256::from_u64(1000)), U256::from_u64(500), "victim: one told the contest cannot be priced while the contract takes 500");
        for (min, max, want) in [(0, 0, 107), (200, 0, 200), (0, 50, 50)] {
            let q = quote(U256::from_u64(7), 1000, min, max);
            assert_eq!((litigation(&q, &U256::from_u64(1000)), fee(&q, &U256::from_u64(1000)).unwrap().lf), (U256::from_u64(want), Some(U256::from_u64(want))));
        }
    }
}
