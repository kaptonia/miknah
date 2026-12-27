use std::cell::RefCell;
use std::sync::{Arc, Mutex};

use crate::fault::Fault;

pub const OUTCOME_LOST: &str = "E_OUTCOME_LOST";

#[derive(Debug, Default)]
pub struct Asker(Mutex<Vec<String>>);

impl Asker {
    fn with<T>(&self, f: impl FnOnce(&mut Vec<String>) -> T) -> T {
        f(&mut self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn last(&self) -> Option<String> {
        self.with(|h| h.last().cloned())
    }

    pub fn answered(&self) {
        self.with(Vec::clear);
    }
}

thread_local! {
    static HERE: RefCell<Option<Arc<Asker>>> = const { RefCell::new(None) };
}

pub fn under<T>(asker: Option<Arc<Asker>>, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Arc<Asker>>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|h| *h.borrow_mut() = self.0.take());
        }
    }
    let _back = Back(HERE.with(|h| std::mem::replace(&mut *h.borrow_mut(), asker)));
    f()
}

pub fn told_of(tx: &str) {
    if let Some(a) = HERE.with(|h| h.borrow().clone()) {
        a.with(|h| h.push(tx.to_ascii_lowercase()));
    }
}

pub fn said_with(f: Fault, asker: &Asker) -> Fault {
    match (f, asker.last()) {
        (Fault::Down { layer, token, why, index }, Some(tx)) if token == OUTCOME_LOST => Fault::Down { layer, token, why: with_tx(&why, &tx), index },
        (f, _) => f,
    }
}

pub fn with_tx(said: &str, tx: &str) -> String {
    format!("{said} (tx {tx})")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_whose_answer_was_lost_names_the_transaction_it_had_sent() {
        let asker = Arc::new(Asker::default());
        under(Some(asker.clone()), || told_of("0xAB"));
        told_of("0xcd");
        assert_eq!(asker.last().as_deref(), Some("0xab"), "only what this request sent");
        let lost = said_with(Fault::down("desk", OUTCOME_LOST, "pay"), &asker);
        assert_eq!(lost.detail(), "pay (tx 0xab)", "victim: one who cannot look the payment up and pays the period again");
        assert_eq!(said_with(Fault::down("desk", "E_LOCKED", "pay"), &asker).detail(), "pay");
        asker.answered();
        assert_eq!(asker.last(), None);
    }
}
