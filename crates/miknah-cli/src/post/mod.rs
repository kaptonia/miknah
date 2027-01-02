pub mod evidence;
pub mod facts;
pub mod hidden;
pub mod host;
pub mod log;
pub mod ops;
pub mod rows;
pub mod settings;
pub mod verbs;

pub use verbs::run;

pub const JUDGE: &str = "judge";
pub const ALL: &str = "all";

pub mod mark {
    use miknah_literals::trace::Feature;

    pub const FEATURE: Feature = Feature::M1;

    #[inline]
    pub fn mark() {
        miknah_literals::trace::mark(FEATURE);
    }
}
