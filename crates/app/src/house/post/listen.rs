use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use miknah_casepost::host::Host as _;
use miknah_casepost::{book, halt, post, relay};
use miknah_cli::post::facts;
use miknah_cli::post::host::{as_set, directory, look_up, Home, Voice};
use miknah_store::settings::PostSet;
use miknah_vault::session::Session;

pub const RETRY_FIRST: Duration = Duration::from_secs(1);
pub const RETRY_MOST: Duration = Duration::from_secs(60);
pub const TURN_EVERY: Duration = Duration::from_secs(60);
pub const TAKE_SLICE: Duration = Duration::from_millis(250);
pub const FINISH: Duration = Duration::from_secs(2);

static GEN: AtomicU64 = AtomicU64::new(0);

type Wake = Arc<dyn Fn() + Send + Sync>;

pub fn generation() -> u64 {
    GEN.load(Ordering::SeqCst)
}

pub fn bump() -> u64 {
    GEN.fetch_add(1, Ordering::SeqCst) + 1
}

struct Ctx {
    session: Session,
    data: String,
    clock: Option<(u64, Instant)>,
    halt: Arc<AtomicBool>,
    sending: Arc<AtomicBool>,
    wake: Option<Wake>,
}

impl Ctx {
    fn now(&self) -> u64 {
        self.clock.map_or_else(crate::house::now_secs, |(at, since)| at + since.elapsed().as_secs())
    }

    fn home(&self) -> Home<'_> {
        Home::all(&self.data, crate::house::WRITER, self.now(), &self.session)
    }

    fn halted(&self) -> bool {
        self.halt.load(Ordering::SeqCst) || halt::on()
    }

    fn rest(&self, d: Duration) {
        let until = Instant::now() + d;
        while Instant::now() < until && !self.halted() {
            std::thread::sleep(miknah_net::SLICE);
        }
    }

    fn moved(&self) {
        bump();
        if let Some(w) = &self.wake {
            w();
        }
    }
}

fn keys_here(h: &Home<'_>) -> Vec<[u8; 32]> {
    let mut v: Vec<[u8; 32]> = h.locals().iter().filter_map(|(o, _)| post::Ring::of(h, o).ok().map(|r| r.comms())).flatten().collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn station(c: &Ctx, url: &str) {
    let mut retry = RETRY_FIRST;
    while !c.halted() {
        let h = c.home();
        let comms = keys_here(&h);
        if comms.is_empty() {
            return;
        }
        let since = h.locals().iter().map(|(o, _)| post::since(&h, o, url)).min().unwrap_or(0);
        let Ok(mut live) = relay::Live::open(url, post::live_filter(&comms, since), comms, c.now()) else {
            c.rest(retry);
            retry = (retry * 2).min(RETRY_MOST);
            continue;
        };
        retry = RETRY_FIRST;
        while !c.halted() {
            let Ok(heard) = live.take(TAKE_SLICE) else { break };
            let mut wraps = Vec::new();
            for x in heard {
                match x {
                    relay::Heard::Wrap(e) => wraps.push(e),
                    relay::Heard::CaughtUp => {
                        post::caught_up(&c.home(), url);
                    }
                }
            }
            if !wraps.is_empty() {
                let took = post::take_pushed(&c.home(), wraps);
                facts::ring();
                if took.is_ok_and(|n| n > 0) {
                    c.moved();
                }
            }
        }
        live.close();
        c.rest(retry);
    }
}

fn marks(h: &Home<'_>) -> Vec<(String, usize, usize)> {
    let of = |(owner, _): (String, String)| {
        let books = post::books(h, &owner).unwrap_or_default();
        let staged = miknah_casepost::outbox::list(h, &owner).unwrap_or_default();
        let landed = |b: &post::Book| b.out.iter().flat_map(|(_, ds)| ds).filter(|d| d.state != post::SENDING).count();
        let each = books.iter().map(|b| (b.id.clone(), landed(b), b.entries.len())).collect::<Vec<_>>();
        each.into_iter().chain(staged.into_iter().map(|s| (format!("{}{}{}{}", s.id, s.state, s.why, s.judge), 0, 0))).collect::<Vec<_>>()
    };
    h.locals().into_iter().flat_map(of).collect()
}

fn turn(c: &Ctx) {
    let (mut round, mut first) = (Instant::now(), true);
    while !c.halted() {
        let due = first || round.elapsed() >= TURN_EVERY;
        if !facts::rung(Duration::from_millis(250)) && !due {
            continue;
        }
        if due {
            round = Instant::now();
        }
        let v = Voice::of_the_desktop(c.home().after_the_last());
        let h: &Home<'_> = &v;
        let Some(set) = h.set().filter(|s| s.on) else { return };
        let before = marks(h);
        for (owner, _) in h.locals() {
            if due && !c.halted() {
                let _ = post::publish(h, &owner, &set, first);
            }
        }
        if let Some(now) = h.set().filter(|now| due && *now != set) {
            let _ = post::publish_every(&c.home().after_the_last(), &now, true);
        }
        first = false;
        look_up(h);
        post::rejudge(h);
        for (owner, _) in h.locals() {
            if c.halted() {
                return;
            }
            c.sending.store(true, Ordering::SeqCst);
            miknah_cli::post::ops::round(&v, &owner);
            c.sending.store(false, Ordering::SeqCst);
        }
        if marks(h) != before {
            c.moved();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub data: String,
    pub set: PostSet,
}

pub struct Listener {
    pub wanted: Wanted,
    stop: Arc<AtomicBool>,
    sending: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Listener {
    pub fn start(session: Session, wanted: Wanted, clock: Option<u64>, wake: Option<Wake>) -> Listener {
        let (stop, sending) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let set = as_set(&wanted.set);
        let ctx = |s: Session| Ctx { session: s, data: wanted.data.clone(), clock: clock.map(|t| (t, Instant::now())), halt: stop.clone(), sending: sending.clone(), wake: wake.clone() };
        let mut threads = Vec::new();
        for url in book::targets(&directory(), &set.inbox) {
            let Ok(fork) = session.fork() else { continue };
            let c = ctx(fork);
            threads.extend(crate::task::start_named("post-live", move || station(&c, &url)));
        }
        let c = ctx(session);
        threads.extend(crate::task::start_named("post-turn", move || turn(&c)));
        Listener { wanted, stop, sending, threads }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let until = Instant::now() + FINISH;
        while self.sending.load(Ordering::SeqCst) && Instant::now() < until {
            std::thread::sleep(miknah_net::SLICE);
        }
        halt::set(true);
        facts::ring();
        for h in self.threads.drain(..) {
            let _ = h.join();
        }
        halt::set(false);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

static LOCKED: Mutex<Option<u64>> = Mutex::new(None);

pub fn locked(now: u64) {
    *LOCKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
}

pub fn unlocked() -> Option<u64> {
    LOCKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}
