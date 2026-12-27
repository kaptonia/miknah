#![forbid(unsafe_code)]

pub mod amend;
pub mod end;
pub mod pay;
pub mod seen;

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const PERIODS: Feature = Feature::C3;
    pub const AMENDMENTS: Feature = Feature::C4;
    pub const ENDING: Feature = Feature::C7;

    #[inline]
    pub fn mark(feature: Feature) {
        miknah_literals::trace::mark(feature);
    }
}

pub type Told = miknah_standard::named::Told;

pub(crate) fn told(name: &'static str, why: impl Into<String>) -> Told {
    Told { name, why: why.into(), index: None }
}
