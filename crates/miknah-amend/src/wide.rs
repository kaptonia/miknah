use miknah_terms::num::Signed;
use miknah_terms::u256::U256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Wide([u64; 5]);

impl Wide {
    pub const ZERO: Wide = Wide([0; 5]);

    pub fn of(x: &U256) -> Wide {
        let [a, b, c, d] = x.0;
        Wide([a, b, c, d, 0])
    }

    pub fn signed(x: &Signed) -> Wide {
        let size = Wide::of(&x.size());
        if x.is_negative() { size.negated() } else { size }
    }

    pub fn plus(&self, o: &Wide) -> Wide {
        let mut sum = [0u64; 5];
        let mut carry = 0u128;
        for (s, (a, b)) in sum.iter_mut().zip(self.0.iter().zip(&o.0)) {
            let x = u128::from(*a) + u128::from(*b) + carry;
            *s = x as u64;
            carry = x >> 64;
        }
        Wide(sum)
    }

    pub fn negated(&self) -> Wide {
        Wide(self.0.map(|limb| !limb)).plus(&Wide([1, 0, 0, 0, 0]))
    }

    pub fn less(&self, o: &Wide) -> Wide {
        self.plus(&o.negated())
    }

    pub fn is_negative(&self) -> bool {
        self.0[4] >> 63 == 1
    }

    pub fn or_zero(&self) -> Wide {
        if self.is_negative() { Wide::ZERO } else { *self }
    }

    pub fn narrow(&self) -> Option<U256> {
        let [a, b, c, d, over] = self.0;
        (over == 0).then_some(U256([a, b, c, d]))
    }

    pub fn is_int256(&self) -> bool {
        let sign = if self.is_negative() { u64::MAX } else { 0 };
        self.0[4] == sign && self.0[3] >> 63 == sign & 1
    }

    pub fn to_dec(&self) -> String {
        let mut size = if self.is_negative() { self.negated().0 } else { self.0 };
        let mut digits = Vec::new();
        while size != [0; 5] || digits.is_empty() {
            let mut rest = 0u128;
            for limb in size.iter_mut().rev() {
                let x = (rest << 64) | u128::from(*limb);
                *limb = (x / 10) as u64;
                rest = x % 10;
            }
            digits.push(char::from(b'0' + rest as u8));
        }
        digits.extend(self.is_negative().then_some('-'));
        digits.iter().rev().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: &str = "57896044618658097711785492504343953926634992332820282019728792003956564819967";
    const BOTTOM: &str = "-57896044618658097711785492504343953926634992332820282019728792003956564819968";

    fn s(x: &str) -> Wide {
        Wide::signed(&Signed::from_dec(x).expect("an sdec256"))
    }

    #[test]
    fn a_sum_of_signed_amounts_is_exact_past_two_words() {
        let mut up = Wide::ZERO;
        let mut down = Wide::ZERO;
        for _ in 0..1000 {
            up = up.plus(&s(TOP));
            down = down.plus(&s(BOTTOM));
        }
        assert_eq!(up.to_dec(), "57896044618658097711785492504343953926634992332820282019728792003956564819967000");
        assert_eq!(down.to_dec(), "-57896044618658097711785492504343953926634992332820282019728792003956564819968000");
        assert_eq!(up.plus(&down).to_dec(), "-1000");
        assert_eq!((up.narrow(), down.is_negative(), down.or_zero()), (None, true, Wide::ZERO));
    }

    #[test]
    fn the_signed_range_ends_where_a_word_of_the_contract_does() {
        for (x, within) in [(s(TOP), true), (s(TOP).plus(&s("1")), false), (s(BOTTOM), true), (s(BOTTOM).plus(&s("-1")), false), (s("0"), true), (s("-1"), true)] {
            assert_eq!(x.is_int256(), within, "{}", x.to_dec());
        }
        assert_eq!(Wide::of(&U256::MAX).narrow(), Some(U256::MAX));
        assert_eq!(Wide::of(&U256::MAX).plus(&s("1")).narrow(), None);
        assert_eq!(s("0").to_dec(), "0");
        assert_eq!(s("5").less(&s("7")).to_dec(), "-2");
    }
}
