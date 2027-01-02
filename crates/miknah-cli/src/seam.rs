use miknah_store::vault::Seat;
use miknah_terms::derive::Party;

pub use crate::verbs_own::{PAYING as SEAT_PAYING, SERVING as SEAT_SERVING};

pub fn seat_of(word: &str) -> Seat {
    if word == SEAT_PAYING { Seat::Paying } else { Seat::Serving }
}

pub fn party_of(seat: Seat) -> Party {
    match seat {
        Seat::Serving => Party::Serving,
        Seat::Paying => Party::Paying,
    }
}

pub fn other(p: Party) -> Party {
    match p {
        Party::Serving => Party::Paying,
        Party::Paying => Party::Serving,
    }
}

pub const fn other_seat(seat: Seat) -> Seat {
    match seat {
        Seat::Serving => Seat::Paying,
        Seat::Paying => Seat::Serving,
    }
}
