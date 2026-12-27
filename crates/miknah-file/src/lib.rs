#![forbid(unsafe_code)]

pub mod class;
pub mod documents;
pub mod media;
pub mod names;
pub mod read;
pub mod refusal;
pub mod texts;

pub use read::{judge, open, Document, Kind, Opened};
pub use refusal::{Place, Refusal, Spot, Theirs};

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::A6;
}
