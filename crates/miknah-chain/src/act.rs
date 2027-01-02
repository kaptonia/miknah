use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zikaron_anchor::action;
use zikaron_anchor::endpoints::{self, Each, Got};
use zikaron_anchor::node::{self, IndexTable};
use zikaron_anchor::rpc;
use zikaron_anchor::settled::Keep;
use zikaron_anchor::wire::{Body, W};

use crate::floor::{self, Floor};
use crate::nodes::{Net, NetSettings};
use crate::said::{Fault, R};
use crate::view::book;

pub struct Home {
    pub machine: PathBuf,
    pub keeper: Option<Arc<dyn Keep>>,
    floors: Mutex<Vec<Floor>>,
    indexes: Mutex<Vec<(u64, String)>>,
    _by: Option<Given>,
}

struct Given(Arc<dyn Keep>);

static WAYS: Mutex<Vec<(usize, zikaron_net::Choice)>> = Mutex::new(Vec::new());

fn mark_of(k: &Arc<dyn Keep>) -> usize {
    Arc::as_ptr(k).cast::<()>() as usize
}

impl Drop for Given {
    fn drop(&mut self) {
        let mark = mark_of(&self.0);
        WAYS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(m, _)| *m != mark);
    }
}

struct Nowhere;

impl Keep for Nowhere {
    fn load(&self, _: &str) -> Option<Vec<u8>> {
        None
    }

    fn save(&self, _: &str, _: &[u8]) -> Result<(), zikaron_anchor::settled::Unkept> {
        Ok(())
    }
}

pub(crate) fn way_of_this_action() -> Option<zikaron_net::Choice> {
    let mark = mark_of(&action::keeper()?);
    WAYS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(m, _)| *m == mark).map(|(_, c)| c.clone())
}

impl Home {
    pub fn new(machine: impl Into<PathBuf>, keeper: Option<Arc<dyn Keep>>, floors: Vec<Floor>) -> Home {
        Home { machine: machine.into(), keeper, floors: Mutex::new(floors), indexes: Mutex::default(), _by: None }
    }

    pub fn reading(self, settings: &NetSettings) -> Home {
        let rows = settings.chains.iter().flat_map(|c| c.indexes.iter().map(|i| (c.chain, i.clone()))).collect();
        Home { indexes: Mutex::new(rows), ..self }
    }

    fn index_table(&self, opened: &[Net]) -> Vec<(u64, String)> {
        let mut held = self.indexes.lock().unwrap_or_else(|e| e.into_inner());
        for net in opened {
            held.retain(|(chain, _)| *chain != net.chain());
            held.extend(net.index_nodes());
        }
        held.clone()
    }

    pub fn by(mut self, way: Option<zikaron_net::Choice>) -> Home {
        let Some(way) = way else { return self };
        let keeper = self.keeper.clone().unwrap_or_else(|| Arc::new(Nowhere));
        self.keeper = Some(keeper.clone());
        WAYS.lock().unwrap_or_else(|e| e.into_inner()).push((mark_of(&keeper), way));
        self._by = Some(Given(keeper));
        self
    }

    pub fn machine(&self) -> &Path {
        &self.machine
    }

    pub fn floors(&self) -> Vec<Floor> {
        self.floors.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn put_floor(&self, f: Floor) {
        let mut held = self.floors.lock().unwrap_or_else(|e| e.into_inner());
        held.retain(|h| h.chain != f.chain);
        held.push(f);
    }
}

static ASKED: Mutex<Vec<String>> = Mutex::new(Vec::new());

struct Silent(Vec<(String, Option<rpc::Trouble>)>);

impl Silent {
    fn here() -> Silent {
        let places = ASKED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Silent(places.into_iter().map(|p| (p.clone(), action::unnamed(&p))).collect())
    }

    fn goes_on(self) {
        for (place, said) in self.0 {
            match said {
                Some(t) => action::chain_asked(&place, &Err(t)),
                None if action::unnamed(&place).is_some() => action::chain_asked(&place, &Ok(W::of(Body::Null))),
                None => {}
            }
        }
    }
}

pub fn asks_again(net: &Net) {
    for place in net.urls().iter().map(|u| u.place()).filter(|p| action::unnamed(p).is_some()) {
        action::chain_asked(&place, &Ok(W::of(Body::Null)));
    }
}

pub struct Act {
    open: Option<action::Opened>,
}

impl Drop for Act {
    fn drop(&mut self) {
        let silent = Silent::here();
        drop(self.open.take());
        silent.goes_on();
    }
}

fn stand(home: &Home, nets: &[Net], begin: impl FnOnce() -> action::Opened) -> Act {
    let mut asked = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    for place in nets.iter().flat_map(Net::urls).map(|u| u.place()) {
        if !asked.contains(&place) {
            asked.push(place);
        }
    }
    drop(asked);
    let silent = Silent::here();
    let open = begin();
    silent.goes_on();
    node::read_index_table(IndexTable { nodes: home.index_table(nets), seeded: Vec::new() });
    for net in nets {
        floor::seed(home, net);
    }
    Act { open: Some(open) }
}

pub fn open(home: &Home, nets: &[Net]) -> Act {
    stand(home, nets, || action::open(home.keeper.clone()))
}

pub fn open_behind(home: &Home, nets: &[Net]) -> Act {
    stand(home, nets, || action::open_behind(home.keeper.clone()))
}

pub fn entry<X>(home: &Home, nets: &[Net], run: impl FnOnce() -> X) -> X {
    let _act = open(home, nets);
    run()
}

pub fn each_chain<P, X>(parts: Vec<(Net, P)>, within: Option<Duration>, work: impl Fn(Net, P) -> R<X> + Send + Sync + 'static, land: impl FnMut(u64, &Got<X, Fault>)) -> Vec<(u64, Got<X, Fault>)>
where
    P: Send + 'static,
    X: Send + 'static,
{
    each_number(parts.into_iter().map(|(net, p)| (net.chain(), (net, p))).collect(), within, move |_, (net, p)| work(net, p), land)
}

pub fn each_number<P, X>(parts: Vec<(u64, P)>, within: Option<Duration>, work: impl Fn(u64, P) -> R<X> + Send + Sync + 'static, land: impl FnMut(u64, &Got<X, Fault>)) -> Vec<(u64, Got<X, Fault>)>
where
    P: Send + 'static,
    X: Send + 'static,
{
    let scope = book::scope();
    let chains = parts.into_iter().map(|(chain, part)| Each { chain, part, within }).collect();
    endpoints::each_chain(chains, move |chain, p| book::within_all(&scope, || work(chain, p)), land)
}

pub fn side_by_side<I: Send + 'static, X: Send + 'static>(items: Vec<I>, work: impl Fn(I) -> X + Send + Sync + 'static) -> Vec<X> {
    let scope = book::scope();
    let work = Arc::new(move |i: I| book::within_all(&scope, || work(i)));
    let mut out: Vec<X> = Vec::with_capacity(items.len());
    let mut rest = items.into_iter().peekable();
    while rest.peek().is_some() {
        let part: Vec<I> = rest.by_ref().take(crate::seam::ITEMS_AT_ONCE).collect();
        let w = work.clone();
        let got = endpoints::until_enough(part, move |i| Some(w(i)), || None, endpoints::every, |_: &Option<X>| false);
        out.extend(got.into_iter().map(|x| x.flatten().expect("一项的读没做完就停了")));
    }
    out
}

pub fn both<A: Send + 'static, B: Send + 'static>(a: impl FnOnce() -> A + Send + 'static, b: impl FnOnce() -> B + Send + 'static) -> (A, B) {
    enum One<A, B> {
        A(A),
        B(B),
    }
    type Job<A, B> = Box<dyn FnOnce() -> One<A, B> + Send>;
    let jobs: Vec<Job<A, B>> = vec![Box::new(move || One::A(a())), Box::new(move || One::B(b()))];
    let mut ra = None;
    let mut rb = None;
    for got in side_by_side(jobs, |j| j()) {
        match got {
            One::A(x) => ra = Some(x),
            One::B(x) => rb = Some(x),
        }
    }
    (ra.expect("一项的读没做完就停了"), rb.expect("一项的读没做完就停了"))
}
