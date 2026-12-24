use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use zikaron_core::json::{canon_bytes, Value};

use miknah_literals::json::In;

use super::{Agreement, Reading};
use crate::nodes::Net;
use crate::said::{Fault, R};
use crate::seam::{self, quantity};

pub const HERE: &str = "@";

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub value: Result<In, Fault>,
    pub agreement: Agreement,
    pub endpoints: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Want {
    pub method: &'static str,
    pub params: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Store {
    pub chain: u64,
    pub head: u64,
    pub head_places: usize,
    pub read_at: u64,
    pub answers: BTreeMap<Want, Kept>,
}

#[derive(Debug)]
pub struct Recall {
    store: Arc<Store>,
    wanted: Mutex<Vec<Want>>,
}

impl Recall {
    pub fn over(store: Arc<Store>) -> Arc<Recall> {
        Arc::new(Recall { store, wanted: Mutex::new(Vec::new()) })
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn take_wanted(&self) -> Vec<Want> {
        std::mem::take(&mut *self.wanted.lock().unwrap_or_else(|e| e.into_inner()))
    }

    pub fn missed(&self) -> bool {
        !self.wanted.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
    }

    fn want(&self, w: Want) {
        let mut v = self.wanted.lock().unwrap_or_else(|e| e.into_inner());
        if !v.contains(&w) {
            v.push(w);
        }
    }
}

thread_local! {
    static SCOPE: RefCell<Vec<Arc<Recall>>> = const { RefCell::new(Vec::new()) };
}

pub fn within<X>(r: &Arc<Recall>, f: impl FnOnce() -> X) -> X {
    within_all(std::slice::from_ref(r), f)
}

pub fn within_all<X>(rs: &[Arc<Recall>], f: impl FnOnce() -> X) -> X {
    struct Back(Vec<Arc<Recall>>);
    impl Drop for Back {
        fn drop(&mut self) {
            let was = std::mem::take(&mut self.0);
            SCOPE.with(|s| *s.borrow_mut() = was);
        }
    }
    let was = SCOPE.with(|s| std::mem::replace(&mut *s.borrow_mut(), rs.to_vec()));
    let _back = Back(was);
    f()
}

pub fn outside<X>(f: impl FnOnce() -> X) -> X {
    within_all(&[], f)
}

pub fn scope() -> Vec<Arc<Recall>> {
    SCOPE.with(|s| s.borrow().clone())
}

pub fn current() -> Option<Arc<Recall>> {
    SCOPE.with(|s| s.borrow().first().cloned())
}

pub fn current_on(chain: u64) -> Option<Arc<Recall>> {
    let scope = scope();
    if scope.is_empty() {
        return None;
    }
    Some(scope.into_iter().find(|r| r.store.chain == chain).unwrap_or_else(|| Recall::over(Arc::new(Store { chain, ..Store::default() }))))
}

fn moved(params: &Value, from: &str, to: &str) -> Value {
    match params {
        Value::Arr(ps) => Value::Arr(ps.iter().map(|p| if p.as_str() == Some(from) { Value::Str(to.to_string()) } else { p.clone() }).collect()),
        other => other.clone(),
    }
}

fn unread(what: &str) -> Fault {
    Fault::Unread(format!("读数册里还没有这一问:{what}"))
}

pub(crate) fn head(chain: u64) -> Option<R<(u64, Reading)>> {
    let r = current_on(chain)?;
    let s = &r.store;
    Some(if s.head_places == 0 { Err(unread(seam::M_BLOCK_NUMBER)) } else { Ok((s.head, Reading::of(In::Str(quantity(s.head)), s.head_places))) })
}

pub(crate) fn answer(chain: u64, method: &'static str, params: &Value) -> Option<R<Reading>> {
    let r = current_on(chain)?;
    let params = String::from_utf8(canon_bytes(&moved(params, &quantity(r.store.head), HERE))).unwrap_or_default();
    let w = Want { method, params };
    Some(match r.store.answers.get(&w) {
        Some(Kept { value: Ok(v), agreement, endpoints }) => Ok(Reading { value: v.clone(), agreement: *agreement, endpoints: *endpoints, left: Vec::new() }),
        Some(Kept { value: Err(f), .. }) => Err(f.clone()),
        None => {
            let what = format!("{method} {}", w.params);
            r.want(w);
            Err(unread(&what))
        }
    })
}

pub fn read_again(net: &Net, wanted: &[Want], read_at: u64) -> R<Store> {
    outside(|| {
        let (head, r) = super::height(net)?;
        let asks: Vec<(Want, Value)> = wanted.iter().filter_map(|w| Some((w.clone(), moved(&zikaron_core::json::parse(w.params.as_bytes()).ok()?, HERE, &quantity(head))))).collect();
        super::ask_ahead(net, asks.iter().map(|(w, p)| (w.method, p.clone())).collect());
        let mut store = Store { chain: net.chain(), head, head_places: r.endpoints.max(1), read_at, answers: BTreeMap::new() };
        for (w, p) in asks {
            let kept = match super::from_nodes(net, w.method, &p) {
                Ok(r) => Kept { value: Ok(r.value), agreement: r.agreement, endpoints: r.endpoints },
                Err(f @ Fault::Execution(_)) => Kept { value: Err(f), agreement: Agreement::Agreed, endpoints: 2 },
                Err(f) => Kept { value: Err(f), agreement: Agreement::Single, endpoints: 0 },
            };
            store.answers.insert(w, kept);
        }
        Ok(store)
    })
}
