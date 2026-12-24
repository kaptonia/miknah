#![forbid(unsafe_code)]

pub mod listing;
pub mod naming;
pub mod recipients;
pub mod sheet;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::K6;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
