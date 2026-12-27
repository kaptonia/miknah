use std::sync::Arc;

use miknah_cli::standing::ByChain;

use crate::house::landed::Landed;
use crate::house::parts::Said;

pub type Held<T> = Option<Result<Arc<T>, Said>>;

pub fn parts<T: ByChain>(land: impl Fn(Result<Arc<T>, Said>) -> Landed) -> impl FnMut(T) {
    move |t| {
        if !t.reads().reading.is_empty() {
            crate::task::land_part(crate::task::Done::House(Box::new(land(Ok(Arc::new(t))))));
        }
    }
}

pub fn over<T: ByChain>(held: &Held<T>, got: Result<Arc<T>, Said>) -> Result<Arc<T>, Said> {
    got.map(|t| match held {
        Some(Ok(was)) if !t.reads().reading.is_empty() => Arc::new(T::clone(&t).over(was)),
        _ => t,
    })
}

pub fn keep<T: ByChain>(held: &mut Held<T>, got: Result<Arc<T>, Said>) {
    if got.is_ok() || !matches!(held, Some(Ok(t)) if t.reads().reading.is_empty()) {
        *held = Some(got);
    }
}
