use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard, PoisonError};

use miknah_store::fault::R;

static TURN: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<(usize, Option<MutexGuard<'static, ()>>)> = const { RefCell::new((0, None)) };
}

pub struct Turn(());

pub fn take() -> Turn {
    HELD.with(|h| {
        if h.borrow().1.is_none() {
            let g = TURN.lock().unwrap_or_else(PoisonError::into_inner);
            h.borrow_mut().1 = Some(g);
        }
        h.borrow_mut().0 += 1;
    });
    Turn(())
}

impl Drop for Turn {
    fn drop(&mut self) {
        HELD.with(|h| {
            let mut h = h.borrow_mut();
            h.0 = h.0.saturating_sub(1);
            if h.0 == 0 {
                h.1 = None;
            }
        });
    }
}

pub fn change<T: Clone + PartialEq, X>(data: &str, read: impl FnOnce() -> R<T>, apply: impl FnOnce(&mut T) -> R<X>, write: impl FnOnce(&T) -> R<()>) -> R<(T, X)> {
    let _turn = take();
    crate::store::write_gate(data)?;
    let mut now = read()?;
    let before = now.clone();
    let got = apply(&mut now)?;
    if now != before {
        write(&now)?;
    }
    Ok((now, got))
}
