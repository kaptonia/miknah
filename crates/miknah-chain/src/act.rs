use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use zikaron_anchor::action;
use zikaron_anchor::endpoints::{self, Each, Got};
use zikaron_anchor::node::{self, IndexTable};
use zikaron_anchor::settled::Keep;

use crate::floor::{self, Floor};
use crate::nodes::Net;
use crate::said::{Fault, R};
use crate::view::book;

pub struct Home {
    pub machine: PathBuf,
    pub keeper: Option<Arc<dyn Keep>>,
    floors: Mutex<Vec<Floor>>,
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
        Home { machine: machine.into(), keeper, floors: Mutex::new(floors), _by: None }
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

pub struct Act {
    _open: action::Opened,
}

fn stand(home: &Home, nets: &[Net], indexes: bool, open: action::Opened) -> Act {
    let nodes = if indexes { nets.iter().flat_map(Net::index_nodes).collect() } else { Vec::new() };
    node::read_index_table(IndexTable { nodes, seeded: Vec::new() });
    for net in nets {
        floor::seed(home, net);
    }
    Act { _open: open }
}

pub fn open(home: &Home, nets: &[Net]) -> Act {
    stand(home, nets, true, action::open(home.keeper.clone()))
}

pub fn open_behind(home: &Home, nets: &[Net]) -> Act {
    stand(home, nets, true, action::open_behind(home.keeper.clone()))
}

pub(crate) fn open_without_index(home: &Home, net: &Net) -> Act {
    stand(home, std::slice::from_ref(net), false, action::open(home.keeper.clone()))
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
    let scope = book::scope();
    let chains = parts.into_iter().map(|(net, p)| Each { chain: net.chain(), part: (net, p), within }).collect();
    endpoints::each_chain(chains, move |_, (net, p)| book::within_all(&scope, || work(net, p)), land)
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
