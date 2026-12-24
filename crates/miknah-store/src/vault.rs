use crate::fault::{Fault, R};
use miknah_literals::literals::PARTIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityKind {
    Words,
    Existing,
}

impl IdentityKind {
    pub const fn word(self) -> &'static str {
        match self {
            IdentityKind::Words => "words",
            IdentityKind::Existing => "existing",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Serving,
    Paying,
}

impl Seat {
    pub const fn word(self) -> &'static str {
        match self {
            Seat::Serving => PARTIES[0],
            Seat::Paying => PARTIES[1],
        }
    }
    pub fn need(s: &str) -> R<Self> {
        [Seat::Serving, Seat::Paying].into_iter().find(|x| x.word() == s).ok_or_else(|| Fault::Form(format!("seat 只有 {} 与 {} 两种,档上是 {s:?}", PARTIES[0], PARTIES[1])))
    }
}
