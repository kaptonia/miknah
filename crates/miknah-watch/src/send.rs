use std::collections::BTreeSet;
use std::sync::Mutex;

pub const E_AFTER_SEND: &str = "E_LOCAL_AFTER_SEND";

static ROUNDS: Mutex<BTreeSet<(u64, String)>> = Mutex::new(BTreeSet::new());

#[derive(Debug)]
pub struct Turn {
    at: (u64, String),
}

fn rounds() -> std::sync::MutexGuard<'static, BTreeSet<(u64, String)>> {
    ROUNDS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn turn(chain: u64, instance: &str) -> Option<Turn> {
    let at = (chain, instance.to_ascii_lowercase());
    let taken = rounds().insert(at.clone());
    if taken { Some(Turn { at }) } else { None }
}

impl Drop for Turn {
    fn drop(&mut self) {
        rounds().remove(&self.at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_contract_has_one_round_at_a_time_and_another_chain_is_another_contract() {
        let first = turn(1, "0xAA").expect("the first");
        assert!(turn(1, "0xaa").is_none(), "victim: one whose window and command line both send the same draw");
        assert!(turn(1, "0xaa").is_none(), "the one turned away does not let the next one in");
        assert!(turn(10, "0xaa").is_some());
        drop(first);
        assert!(turn(1, "0xaa").is_some());
    }
}
