#![forbid(unsafe_code)]

pub mod adapter;
pub mod book;
pub mod gate;
pub mod pool;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::K5;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
