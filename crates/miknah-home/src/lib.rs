#![forbid(unsafe_code)]

pub mod cards;
pub mod facts;
pub mod notes;
#[cfg(test)]
mod sample;
pub mod words;

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const FEATURE: Feature = Feature::N1;

    #[inline]
    pub fn mark(feature: Feature) {
        miknah_literals::trace::mark(feature);
    }
}
