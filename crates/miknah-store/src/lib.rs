#![forbid(unsafe_code)]

pub mod annex;
pub mod archive;
pub mod atomic;
pub mod consents;
pub mod doc;
pub mod fault;
pub mod floor;
pub mod lock;
pub mod mirror;
pub mod parts;
pub mod record;
pub mod seam;
pub mod settings;
pub mod vault;
pub mod walk;
pub mod writer;

pub use miknah_glue::{codes, landing, layout, ledger, sealed, trace};
pub use codes::{Code, Trouble, Why};
pub use layout::{EntryName, Kind};
pub use ledger::{LedgerDir, Layout, Pile, Skip, Stored, Survey, Sweep, ENTRY_MAX};

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::A5;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
