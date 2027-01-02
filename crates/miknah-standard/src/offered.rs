use miknah_terms::derive::{Offer, Party};

use crate::chain::Asked;
use crate::consent::signed_by;
use crate::fault::R;

macro_rules! words {
    ($($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word { $($at,)* }

        impl Word {
            pub const ALL: [Word; 10] = [$(Word::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Word::$at => $word,)* }
            }
        }
    };
}

words! {
    Activated => "activated";
    Superseded => "superseded";
    Taken => "taken";
    Resigned => "resigned";
    Voided => "voided";
    Expired => "expired";
    Unregistered => "unregistered";
    NeedsResign => "needsResign";
    CandidatesMoved => "candidatesMoved";
    Open => "open";
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub activated: bool,
    pub superseded: bool,
    pub taken: bool,
    pub resigned: bool,
    pub voided: bool,
    pub expired: bool,
    pub unregistered: bool,
    pub needs_resign: bool,
    pub candidates_moved: bool,
}

pub fn state(f: &Facts, seat: Party) -> Word {
    let paying = seat == Party::Paying;
    for (holds, w) in [
        (paying && f.activated, Word::Activated),
        (paying && f.superseded, Word::Superseded),
        (f.taken, Word::Taken),
        (f.resigned, Word::Resigned),
        (f.voided, Word::Voided),
        (f.expired, Word::Expired),
        (f.unregistered, Word::Unregistered),
        (f.needs_resign, Word::NeedsResign),
        (f.candidates_moved, Word::CandidatesMoved),
    ] {
        if holds {
            return w;
        }
    }
    Word::Open
}

pub fn expired(now: u64, expiry: u64) -> bool {
    now > expiry
}

pub fn agreed(asked: &Asked<'_>, chain: u64, logic: &str, o: &Offer, sig: Option<&[u8]>) -> R<bool> {
    let digest = o.digest(chain, logic);
    let signed = sig.is_some_and(|s| signed_by(&digest, s, &o.serving_key));
    if signed && asked.current(&o.serving_key)?.eq_ignore_ascii_case(&o.serving_key) {
        return Ok(true);
    }
    asked.consented(&o.serving_key, &digest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_that_holds_is_said_and_two_are_the_paying_sides_alone() {
        let f = Facts { activated: true, superseded: true, taken: true, expired: true, ..Facts::default() };
        assert_eq!((state(&f, Party::Paying), state(&f, Party::Serving)), (Word::Activated, Word::Taken));
        assert_eq!(state(&Facts { voided: true, expired: true, ..Facts::default() }, Party::Serving), Word::Voided);
        assert_eq!(state(&Facts::default(), Party::Paying), Word::Open);
        assert_eq!(Word::ALL.map(Word::word)[2..], ["taken", "resigned", "voided", "expired", "unregistered", "needsResign", "candidatesMoved", "open"]);
    }
}
