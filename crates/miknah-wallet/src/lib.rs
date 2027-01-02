#![forbid(unsafe_code)]

pub mod balance;
pub mod cross;
pub mod flows;
pub mod gasless;
pub mod purse;
pub mod send;
pub mod swap;
pub mod tx;
pub mod verbs;
pub mod withdraw;

pub use verbs::install;

pub mod mark {
    use miknah_literals::trace::{self, Feature};

    pub const WALLET: Feature = Feature::W1;
    pub const MOVES: Feature = Feature::W2;

    pub fn mark(feature: Feature) {
        trace::mark(feature);
    }
}
