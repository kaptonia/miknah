#![forbid(unsafe_code)]

pub mod act;
pub mod attest;
pub mod block;
pub mod cow;
pub mod deploy;
pub mod fate;
pub mod floor;
mod form;
pub mod input;
pub mod kept;
pub mod logs;
pub mod multi;
pub mod nodes;
pub mod proof;
pub mod said;
pub mod seam;
pub mod send;
pub mod trace;
pub mod txs;
pub mod view;

pub use act::{Act, Home};
pub use nodes::{ChainSettings, Net, NetSettings};
pub use said::{Fault, R};
pub use view::{Agreement, Read, Reading};
pub use zikaron_anchor::{action, ahead, judge, oneread, patience, proofs, rest, revoke, rlp, rpc, scan, settled, trie, tx, wire};

pub fn seam() {
    mark::mark(mark::FEATURE);
}

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::A2;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}

pub mod json {
    pub use zikaron_core::json::*;
}

pub mod json_in {
    pub type In = miknah_literals::json::In;
}

pub mod fault {
    pub use crate::said::{contract_error_in, contract_of, contract_said, name_contract_errors, node_refusal, refusal, refusal_here, refusal_word, reverted, reverted_word, word, Contract, Fault, R, SAID_CONTRACT, SAID_NO_DATA};
}

pub mod endpoints {
    pub use crate::nodes::Net as Table;
    pub use zikaron_anchor::endpoints::*;
}

pub mod read {
    pub use crate::act::{both, side_by_side};
    pub use crate::block::{ahead_blocks, block_by_hash, block_by_number, block_receipts_proven, block_transactions_proven, block_transactions_whole, block_whole, HeaderForm, BESIDE_HEADER, HEADER_ALWAYS, HEADER_MEMBERS};
    pub use crate::logs::{instance_from, logs_asked, logs_asked_ahead, logs_asked_whole, records_from, Deployed, LogAsk, Subject};
    pub use crate::nodes::forget_checked;
    pub use crate::proof::storage_proof;
    pub use crate::txs::{ahead_anchors, ahead_receipts, ahead_transactions, proved_code, proved_time, proven_transaction, transaction};
    pub use crate::view::{ahead_balances, ahead_calls, ahead_codes, ahead_codes_by, ahead_reads, balance, call, call_from, chain_guard, code, height, holds_ahead, together, Agreement, Reading};
}

pub mod clock {
    pub use crate::view::{base_fee, now, window, Now, Window};
}

pub mod recall {
    pub use crate::view::book::{current, current_on, outside, read_again, scope, within, within_all, Kept, Recall, Store, Want};
}

pub mod gas {
    pub use crate::send::{gas_price as price, suggested_fees, Fees};
}

pub mod sending {
    pub use crate::txs::{receipt, Receipt};
}

pub mod task {
    pub use crate::act::entry;
}

pub mod transport {
    pub use crate::nodes::{choice_of, choice_word, follow_the_terminal, set_way, way_here};
    pub use zikaron_net::Choice;
}

pub mod ask {
    pub use crate::form::{core_from, core_of, core_value, in_of, value_of};
    pub use crate::nodes::host as asks_out;
}
