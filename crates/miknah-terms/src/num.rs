use crate::u256::U256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Signed {
    negative: bool,
    size: U256,
}

const HALF: U256 = U256([0, 0, 0, 1 << 63]);

impl Signed {
    pub const ZERO: Signed = Signed { negative: false, size: U256::ZERO };

    pub fn from_dec(s: &str) -> Option<Signed> {
        use core::cmp::Ordering::{Greater, Less};
        match s.strip_prefix('-') {
            Some(rest) => U256::from_dec(rest).filter(|x| !x.is_zero() && x.cmp_u(&HALF) != Greater).map(|size| Signed { negative: true, size }),
            None => U256::from_dec(s).filter(|x| x.cmp_u(&HALF) == Less).map(|size| Signed { negative: false, size }),
        }
    }

    pub fn from_word(w: &[u8; 32]) -> Signed {
        let x = U256::from_be(w);
        if w[0] & 0x80 == 0 { Signed { negative: false, size: x } } else { Signed { negative: true, size: U256::ZERO.overflowing_sub(&x).0 } }
    }

    pub fn to_dec(&self) -> String {
        if self.negative { format!("-{}", self.size.to_dec()) } else { self.size.to_dec() }
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub fn size(&self) -> U256 {
        self.size
    }

    pub fn word(&self) -> [u8; 32] {
        if self.negative { U256::ZERO.overflowing_sub(&self.size).0.to_be() } else { self.size.to_be() }
    }

    pub fn added_to(&self, x: &U256) -> Option<U256> {
        let (sum, past) = if self.negative { x.overflowing_sub(&self.size) } else { x.overflowing_add(&self.size) };
        (!past).then_some(sum)
    }
}

pub fn product(a: &U256, b: u64) -> Option<U256> {
    a.mul_wide(&U256::from_u64(b)).narrow()
}

pub fn sum(a: &U256, b: &U256) -> Option<U256> {
    let (s, past) = a.overflowing_add(b);
    (!past).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: &str = "57896044618658097711785492504343953926634992332820282019728792003956564819967";
    const BOTTOM: &str = "-57896044618658097711785492504343953926634992332820282019728792003956564819968";

    #[test]
    fn a_signed_amount_is_read_in_one_spelling_between_its_two_bounds() {
        for ok in ["0", "1", "-1", TOP, BOTTOM] {
            assert_eq!(Signed::from_dec(ok).map(|x| x.to_dec()).as_deref(), Some(ok));
        }
        let past_top = "57896044618658097711785492504343953926634992332820282019728792003956564819968";
        let past_bottom = "-57896044618658097711785492504343953926634992332820282019728792003956564819969";
        for bad in ["", "-", "-0", "+1", "01", "-01", "--1", " 1", past_top, past_bottom] {
            assert_eq!(Signed::from_dec(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_negative_amount_is_written_as_twos_complement() {
        assert_eq!(Signed::from_dec("-1").unwrap().word(), [0xff; 32]);
        let mut low = [0u8; 32];
        low[0] = 0x80;
        assert_eq!(Signed::from_dec(BOTTOM).unwrap().word(), low);
        assert_eq!(Signed::from_dec("5").unwrap().word()[31], 5);
        for x in ["0", "5", "-1", "-5", TOP, BOTTOM] {
            let s = Signed::from_dec(x).unwrap();
            assert_eq!(Signed::from_word(&s.word()), s, "{x}: read back from the word a call carries");
        }
    }

    #[test]
    fn a_sum_below_zero_or_past_the_word_has_no_value() {
        let ten = U256::from_u64(10);
        assert_eq!(Signed::from_dec("-10").unwrap().added_to(&ten), Some(U256::ZERO));
        assert_eq!(Signed::from_dec("-11").unwrap().added_to(&ten), None);
        assert_eq!(Signed::from_dec("1").unwrap().added_to(&U256::MAX), None);
    }
}
