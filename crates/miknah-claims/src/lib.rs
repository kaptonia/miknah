#![forbid(unsafe_code)]

pub mod audit;
pub mod evidence;
pub mod outbox;
pub mod recipient;
pub mod seal;

pub use miknah_watch::{why, Why};

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::E1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
