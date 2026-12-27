#![forbid(unsafe_code)]

pub mod dossier;
pub mod fault;
pub mod read;
pub mod rows;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::E1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
