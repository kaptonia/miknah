#![forbid(unsafe_code)]

pub mod bound;
pub mod fault;
pub mod fit;
pub mod guild;
pub mod judge;
pub mod lapse;
pub mod quote;
pub mod registry;
pub mod state;
pub mod table;
pub mod view;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::C8;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
