#![forbid(unsafe_code)]

pub mod detail;
pub mod ended;
pub mod label;
pub mod near;
pub mod pack;
pub mod record;
pub mod table;
pub mod when;

pub use miknah_watch::{why, Why};

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const FEATURE: Feature = Feature::C2;
    pub const BOOK: Feature = Feature::H6;

    #[inline]
    pub fn mark(feature: Feature) {
        miknah_literals::trace::mark(feature);
    }
}

fn a5w(e: miknah_store::fault::Fault) -> Why {
    why(e.name(), e.detail())
}
