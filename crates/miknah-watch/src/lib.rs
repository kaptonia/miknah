#![forbid(unsafe_code)]

pub mod clock;
pub mod draw;
pub mod seat;
pub mod send;

pub type Why = (String, String);

pub fn why(name: &str, detail: impl Into<String>) -> Why {
    (name.to_string(), detail.into())
}

#[derive(Clone, Copy)]
pub struct Wire<'a> {
    pub net: &'a miknah_chain::Net,
    pub at: u64,
}

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const FEATURE: Feature = Feature::C6;
    pub const CLOCKS: Feature = Feature::C9;

    #[inline]
    pub fn mark(feature: Feature) {
        miknah_literals::trace::mark(feature);
    }
}
