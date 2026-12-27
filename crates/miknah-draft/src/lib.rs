#![forbid(unsafe_code)]

pub mod annex;
pub mod bad;
pub mod cells;
pub mod change;
pub mod fees;
pub mod form;
pub mod limits;
pub mod picks;
pub mod send;
pub mod trial;
pub mod warn;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::C1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
