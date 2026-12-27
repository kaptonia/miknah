use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::Arc;

pub const E_SEND_STOPPED: &str = "E_SEND_STOPPED";

const FREE: u8 = 0;
const LEFT: u8 = 1;
const STOPPED: u8 = 2;

#[derive(Debug, Default)]
pub struct Stop {
    at: AtomicU8,
    halt: AtomicBool,
    sent: AtomicBool,
    done: AtomicU32,
}

impl Stop {
    pub fn ask(&self) -> bool {
        self.at.compare_exchange(FREE, STOPPED, Ordering::SeqCst, Ordering::SeqCst).map_or_else(|at| at == STOPPED, |_| true)
    }

    pub fn halt(&self) {
        self.halt.store(true, Ordering::SeqCst);
    }

    pub fn halted(&self) -> bool {
        self.halt.load(Ordering::SeqCst)
    }

    pub fn done(&self) -> u32 {
        self.done.load(Ordering::SeqCst)
    }

    pub fn left(&self) -> bool {
        self.at.load(Ordering::SeqCst) == LEFT
    }

    pub fn stopped(&self) -> bool {
        self.at.load(Ordering::SeqCst) == STOPPED
    }

    pub fn sent(&self) -> bool {
        self.sent.load(Ordering::SeqCst)
    }
}

thread_local! {
    static HERE: RefCell<Option<Arc<Stop>>> = const { RefCell::new(None) };
}

pub fn under<T>(stop: Arc<Stop>, f: impl FnOnce() -> T) -> T {
    struct Back(Option<Arc<Stop>>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.with(|h| *h.borrow_mut() = self.0.take());
        }
    }
    let _back = Back(HERE.with(|h| h.borrow_mut().replace(stop)));
    f()
}

fn here() -> Option<Arc<Stop>> {
    HERE.with(|h| h.borrow().clone())
}

pub fn between() -> Result<(), crate::fault::Fault> {
    match here().filter(|s| s.halted()) {
        Some(_) => Err(crate::fault::Fault::named(E_SEND_STOPPED, "已停止,余下的没有签署")),
        None => Ok(()),
    }
}

pub fn one_done() {
    if let Some(s) = here() {
        s.done.fetch_add(1, Ordering::SeqCst);
    }
}

pub fn cancelled() -> crate::fault::Fault {
    crate::fault::Fault::named(E_SEND_STOPPED, "交出之前已取消,没有发送")
}

pub fn stopped() -> bool {
    here().is_some_and(|s| s.stopped())
}

pub fn may() -> Result<(), crate::fault::Fault> {
    if stopped() { Err(cancelled()) } else { Ok(()) }
}

pub fn signs() -> Result<(), crate::fault::Fault> {
    let Some(s) = here() else { return Ok(()) };
    match s.at.compare_exchange(FREE, LEFT, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) | Err(LEFT) => Ok(()),
        Err(_) => Err(cancelled()),
    }
}

pub fn leave() -> Result<(), crate::fault::Fault> {
    signs()?;
    if let Some(s) = here() {
        s.sent.store(true, Ordering::SeqCst);
    }
    Ok(())
}

pub fn cuts_reads() {
    if let Some(s) = here() {
        miknah_chain::action::unwanted_when(Arc::new(move || s.stopped()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_told_to_stop_ends_between_two_of_its_papers_and_never_inside_one() {
        let s = Arc::new(Stop::default());
        under(s.clone(), || {
            assert!(between().is_ok());
            one_done();
            s.halt();
            assert!(leave().is_ok(), "victim: one whose third offer was signed and never kept");
            assert!(between().is_err_and(|f| f.name() == E_SEND_STOPPED));
        });
        assert_eq!(s.done(), 1);
        assert!(between().is_ok());
    }

    #[test]
    fn a_step_cancelled_before_its_first_send_sends_nothing_and_one_that_began_is_carried_through() {
        let early = Arc::new(Stop::default());
        under(early.clone(), || {
            assert!(!early.left() && early.ask() && early.ask());
            assert!(leave().is_err_and(|f| f.name() == E_SEND_STOPPED), "victim: one who pressed Cancel and paid for the period all the same");
            assert!(!early.left());
        });
        let late = Arc::new(Stop::default());
        under(late.clone(), || {
            assert!(leave().is_ok() && late.left() && !late.ask(), "victim: one told a send was cancelled when it had left");
            assert!(leave().is_ok(), "victim: one whose approval went out and whose payment is dropped by closing the sheet");
        });
        assert!(leave().is_ok(), "a command of its own has nothing to stop it");
        assert!(late.sent() && !early.sent(), "victim: one refused before anything went out and told that a transaction is on its way");
        let signed = Arc::new(Stop::default());
        under(signed.clone(), || {
            assert!(may().is_ok() && !signed.left(), "a rehearsal's own signature goes nowhere, so the step can still be stopped");
            assert!(signs().is_ok() && signed.left() && !signed.sent() && !signed.ask());
        });
        under(early, || assert!(stopped() && may().is_err() && signs().is_err(), "victim: one who cancelled and whose paper was signed all the same"));
    }
}
