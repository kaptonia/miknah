#![forbid(unsafe_code)]

pub const V1: &str = "V1";

pub fn seam() {
    miknah::trace::mark(V1);
    miknah_chain::fault::name_contract_errors();
}

pub mod args;
pub mod codes;
pub mod codes_own;
pub mod desk;
pub mod mcp;
pub mod mcptools;
pub mod named;
pub mod out;
pub use miknah_send::sent;
pub mod verbs;
pub mod amends;
pub mod answer;
pub mod bench;
pub mod book;
pub mod cands;
pub mod chains;
pub mod claims;
pub mod contracts;
pub mod deskops;
pub mod deskport;
pub mod deskwire;
pub mod direct;
pub mod door;
pub mod doorverbs;
pub mod drafts;
pub mod evidence;
pub mod fault;
pub mod fees;
pub mod funds;
pub mod home;
pub mod labels;
pub mod loose;
pub mod offers;
pub mod said;
pub mod sealed;
pub mod schema;
pub mod settings;
pub mod seam;
pub mod seen;
pub mod standing;
pub mod send;
pub mod settles;
pub mod stop;
pub mod shared;
pub mod templates;
pub mod theirs;
pub mod vaultverbs;
pub mod verbwire;
pub mod verbs_own;
