#![forbid(unsafe_code)]

pub mod assemble;
pub mod complaint;
pub mod flow;
pub mod landing;
pub mod messages;
pub mod names;
pub mod num;
pub mod pdf;
pub mod transcript;
pub mod zip;

pub use miknah_watch::{why, Why};

pub const E_NOT_WHOLE: &str = "E_S7_NOT_WHOLE";
pub const E_TAKEN: &str = "E_S7_TAKEN";
pub const E_UNWRITABLE: &str = "E_S7_UNWRITABLE";

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::E1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
