use miknah_literals::constants::{FILE_MAX_BYTES, LADDER_MIN_RUNGS};
use miknah_standard::gas::fits;

pub const MEMBERS: &str = "members";
pub const RUNGS: &str = "rungs";
pub const TYPES: &str = "types";

pub fn too_heavy(types: u64, rungs: u64, members: u64) -> Option<&'static str> {
    if fits(types, rungs, members) {
        return None;
    }
    Some(if members > 1 && fits(types, rungs, 1) {
        MEMBERS
    } else if fits(types, types.saturating_mul(LADDER_MIN_RUNGS as u64), members) {
        RUNGS
    } else {
        TYPES
    })
}

const SIGNATURE: u64 = 2 + 2 * 65;

pub fn bytes_over(blank: u64, by_consent: bool) -> Option<u64> {
    let whole = blank.saturating_add(if by_consent { 0 } else { SIGNATURE });
    whole.checked_sub(FILE_MAX_BYTES).filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_go_in_one_transaction_is_said_by_the_part_that_would_make_it_fit() {
        assert_eq!(too_heavy(1, 2, 0), None);
        assert_eq!(too_heavy(1, 2, 2_000), Some(MEMBERS), "victim: one told to cut the terms when it is the guild that is too big");
        let many = (2..5_000).find(|r| !fits(1, *r, 0)).expect("a ladder too long");
        assert_eq!(too_heavy(1, many, 0), Some(RUNGS));
        let types = (1..5_000).find(|t| !fits(*t, t * LADDER_MIN_RUNGS as u64, 0)).expect("types too many");
        assert_eq!(too_heavy(types, types * 2, 0), Some(TYPES));
    }

    #[test]
    fn an_offer_of_the_very_limit_passes_and_a_byte_more_does_not() {
        assert_eq!(bytes_over(FILE_MAX_BYTES - SIGNATURE, false), None, "victim: one refused an offer his payer's app would take");
        assert_eq!(bytes_over(FILE_MAX_BYTES - SIGNATURE + 1, false), Some(1));
        assert_eq!((bytes_over(FILE_MAX_BYTES, true), bytes_over(FILE_MAX_BYTES + 3, true)), (None, Some(3)));
    }
}
