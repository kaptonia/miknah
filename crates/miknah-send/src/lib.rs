#![forbid(unsafe_code)]

pub mod behind;
pub mod fingerprint;
pub mod node;

pub use zikaron_send::{agree, batch, node_said, one, said, sent, Bare, Code, Note, Trouble, Why};

pub mod checked {
    pub use miknah_chain::kept::*;

    pub fn audit_file(key: &crate::behind::Key) -> String {
        format!("audit-{}.json", key.hex())
    }
}
