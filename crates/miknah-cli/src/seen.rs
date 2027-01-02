use miknah_literals::json::Out;
use miknah_term::seen::{Figures, E_MOVED};

use crate::answer::s;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;

pub const FLAG: &str = "--figures-seen";

pub fn told(f: &Figures) -> (&'static str, Out) {
    ("figuresDigest", s(f.digest()))
}

pub fn agreed(c: &Ctx, f: &Figures, now: impl FnOnce() -> Rows) -> R<()> {
    let moved = (c.flags.sends() || crate::company::exporting(c)) && c.flags.one(FLAG).is_some_and(|seen| !f.same(seen));
    if moved {
        let mut m = now();
        m.push(told(f));
        return Err(Fault::named(E_MOVED, "现在的数目与看过的不同").with(m));
    }
    Ok(())
}
