#![forbid(unsafe_code)]

pub mod bare;
pub mod codes;
pub mod consents;
pub mod evidence;
pub mod fast;
pub mod fault;
pub mod judged;
pub mod kit;
pub mod ledger;
pub mod log;
pub mod panel;
pub mod scan;
pub mod succession;
pub mod times;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::A3;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
