use std::sync::OnceLock;

use miknah_literals::json::Out;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub type Wallet = fn(&str, &Ctx, &Flags) -> R<Out>;

pub const VERBS: [&str; 12] = [
    "wallet-balance",
    "wallet-tx",
    "wallet-send",
    "wallet-quote",
    "wallet-swap",
    "wallet-swap-cancel",
    "wallet-wrap",
    "wallet-unwrap",
    "wallet-allowance-revoke",
    "wallet-bridge",
    "wallet-bridge-next",
    "wallet-flows",
];

static WALLET: OnceLock<Wallet> = OnceLock::new();

pub fn install(w: Wallet) {
    let _ = WALLET.set(w);
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    if !VERBS.contains(&verb) {
        return None;
    }
    Some(WALLET.get().map_or_else(|| Err(Fault::State(format!("{verb} 没有接上"))), |w| w(verb, c, f)))
}
