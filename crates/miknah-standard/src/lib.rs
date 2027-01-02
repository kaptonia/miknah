#![forbid(unsafe_code)]

pub mod abi;
pub mod call;
pub mod cctp;
pub mod chain;
pub mod company;
pub mod consent;
pub mod cow;
pub mod event;
pub mod fault;
pub mod feed;
pub mod fund;
pub mod gas;
pub mod gate;
pub mod ladder;
pub mod money;
pub mod named;
pub mod offered;
pub mod order;
pub mod periods;
pub mod precheck;
pub mod present;
pub mod proposal;
pub mod run;
pub mod sol;
pub mod state;
pub mod worth;

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::A1;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
