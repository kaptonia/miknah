#![forbid(unsafe_code)]

pub mod assemble;
pub mod landing;

pub use miknah_watch::{why, Why};

pub const E_NOT_WHOLE: &str = "E_S7_NOT_WHOLE";
pub const E_UNWRITABLE: &str = "E_S7_UNWRITABLE";

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::E1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
