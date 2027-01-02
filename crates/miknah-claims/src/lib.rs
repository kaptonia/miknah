#![forbid(unsafe_code)]

pub mod answer;
pub mod audit;
pub mod evidence;
pub mod file;
pub mod host;
pub mod outbox;
pub mod recipient;
pub mod seal;
pub mod settle;
pub mod tick;
pub mod view;

pub use miknah_watch::{why, Why};

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const FEATURE: Feature = Feature::E1;
    pub const CLAIMS: Feature = Feature::C5;

    #[inline]
    pub fn mark(feature: Feature) {
        miknah_literals::trace::mark(feature);
    }
}

pub type Told = miknah_term::Told;

pub(crate) fn told(name: &'static str, why: impl Into<String>) -> Told {
    Told { name, why: why.into(), index: None }
}
