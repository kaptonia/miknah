use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use miknah_chain::view::Now;
use miknah_literals::constants::READ_STALE_SECS;
use miknah_standard::chain::Live;
use miknah_standard::ladder;
use miknah_standard::order::Deal;
use miknah_standard::periods;
use miknah_standard::state::{self, Word, SEED_BLOCKS};

use crate::mark::{mark, CLOCKS};

static BEGAN: OnceLock<Instant> = OnceLock::new();
static LET_PASS: AtomicU64 = AtomicU64::new(0);

pub fn beat() -> u64 {
    let run = BEGAN.get_or_init(Instant::now).elapsed();
    let ms = u64::try_from(run.as_millis()).unwrap_or(u64::MAX);
    ms.saturating_add(LET_PASS.load(Ordering::Relaxed))
}

pub fn let_pass(d: Duration) {
    LET_PASS.fetch_add(u64::try_from(d.as_millis()).unwrap_or(0), Ordering::Relaxed);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Read {
    pub beat: u64,
    pub wall: u64,
    pub block_ms: u64,
    pub single: bool,
}

const SLEPT_SECS: u64 = 30;

impl Read {
    pub fn here(wall: u64, block_ms: u64, single: bool) -> Read {
        Read { beat: beat(), wall, block_ms: block_ms.max(1), single }
    }

    pub fn since(&self) -> u64 {
        beat().saturating_sub(self.beat) / 1_000
    }

    pub fn now(&self, at: &Now) -> Now {
        let gone = self.since();
        Now { timestamp: at.timestamp.saturating_add(gone), ..*at }
    }

    pub fn live(&self, l: &Live) -> Live {
        Live { now: self.now(&l.now), ..l.clone() }
    }

    pub fn stale(&self) -> bool {
        self.since() >= READ_STALE_SECS
    }

    pub fn slept(&self, wall: u64) -> bool {
        wall.abs_diff(self.wall.saturating_add(self.since())) > SLEPT_SECS
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Accept,
    Draw,
    Seed,
    Begins(u64),
    Due(u64),
    Stops,
    Filing(u64),
    Release,
    Response(u64),
    FollowUp(u64),
    Ruling(u64),
    Once(u64),
}

impl Kind {
    pub const fn word(self) -> &'static str {
        match self {
            Kind::Accept => "accept",
            Kind::Draw => "draw",
            Kind::Seed => "seed",
            Kind::Begins(_) => "begins",
            Kind::Due(_) => "due",
            Kind::Stops => "stops",
            Kind::Filing(_) => "filing",
            Kind::Release => "release",
            Kind::Response(_) => "response",
            Kind::FollowUp(_) => "followUp",
            Kind::Ruling(_) => "ruling",
            Kind::Once(_) => "once",
        }
    }

    pub const fn nth(self) -> Option<u64> {
        match self {
            Kind::Begins(n) | Kind::Due(n) | Kind::Filing(n) | Kind::Response(n) | Kind::FollowUp(n) | Kind::Ruling(n) | Kind::Once(n) => Some(n),
            _ => None,
        }
    }

    const fn a_deadline(self) -> bool {
        !matches!(self, Kind::Begins(_) | Kind::Filing(_) | Kind::Once(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub kind: Kind,
    pub at: u64,
    pub block: Option<u64>,
}

pub fn block_time(now: &Now, block: u64, block_ms: u64) -> u64 {
    let ms = u128::from(block.saturating_sub(now.block)) * u128::from(block_ms);
    now.timestamp.saturating_add(u64::try_from(ms.div_ceil(1_000)).unwrap_or(u64::MAX))
}

fn whole(x: u128) -> Option<u64> {
    u64::try_from(x).ok().filter(|t| *t < u64::MAX)
}

pub fn of(d: &Deal, l: &Live, block_ms: u64) -> Vec<Clock> {
    mark(CLOCKS);
    let s = &l.status;
    let mut out: Vec<Clock> = Vec::new();
    let mut on = |kind: Kind, at: Option<u64>| out.extend(at.map(|at| Clock { kind, at, block: None }));
    if s.phase == 3 {
        for (i, o) in l.items.once.iter().enumerate().filter(|(_, o)| !o.amount.is_zero()) {
            on(Kind::Once(i as u64), Some(o.at));
        }
        return out;
    }
    on(Kind::Accept, l.standing_seat().filter(|x| x.accepted == 0).map(|x| x.window_end));
    for (i, c) in l.claims.iter().enumerate() {
        let kind = match c.step {
            1 => Kind::Response(i as u64),
            2 => Kind::FollowUp(i as u64),
            3 => Kind::Ruling(i as u64),
            _ => continue,
        };
        on(kind, state::window_of(l, c));
    }
    if s.phase == 2 {
        let n = periods::next_payable(d, l);
        let runs = !(s.last_set && n > s.last_period);
        on(Kind::Begins(n), whole(ladder::starts(d, l, n)).filter(|_| runs && !periods::begun(d, l, n)));
        on(Kind::Due(n), whole(ladder::due_at(d, l, n)).filter(|_| runs));
        on(Kind::Stops, Some(s.t_stop).filter(|t| s.last_set && *t < u64::MAX));
        if s.last_set && s.t_stop < u64::MAX {
            for (i, t) in l.types.iter().enumerate().filter(|(_, t)| !t.filed) {
                on(Kind::Filing(i as u64), Some(s.t_stop.saturating_add(t.claim_window)));
            }
            on(Kind::Release, Some(state::release_from(l, s.t_stop)).filter(|_| s.open_claims == 0));
        }
        for (i, o) in l.items.once.iter().enumerate().filter(|(_, o)| !o.amount.is_zero()) {
            on(Kind::Once(i as u64), Some(o.at));
        }
    }
    if s.pending_draw {
        on(Kind::Draw, Some(s.draw_deadline).filter(|t| s.phase == 1 && *t != 0));
        let block = s.draw_block.saturating_add(SEED_BLOCKS);
        out.push(Clock { kind: Kind::Seed, at: block_time(&l.now, block, block_ms), block: Some(block) });
    }
    out
}

pub fn deadline(d: &Deal, l: &Live, block_ms: u64) -> Option<u64> {
    let all = of(d, l, block_ms);
    let shown = |k: &Kind| k.a_deadline() && !(l.status.phase == 2 && *k == Kind::Seed);
    let now = l.now.timestamp;
    let of_kind = |k: fn(&Kind) -> bool| all.iter().filter(|c| k(&c.kind)).map(|c| c.at).min();
    let passed = match state::state(d, l, miknah_terms::derive::Party::Paying).0 {
        Word::AcceptOverdue => of_kind(|k| *k == Kind::Accept),
        Word::DrawOverdue => of_kind(|k| matches!(k, Kind::Draw | Kind::Seed)),
        Word::ResponseOverdue => of_kind(|k| matches!(k, Kind::Response(_))),
        Word::FollowUpOverdue => of_kind(|k| matches!(k, Kind::FollowUp(_))),
        Word::RulingOverdue => of_kind(|k| matches!(k, Kind::Ruling(_))),
        _ => None,
    };
    let times = || all.iter().filter(|c| shown(&c.kind)).map(|c| c.at);
    passed.or_else(|| times().filter(|t| *t >= now).min()).or_else(|| times().min())
}

pub fn draw_by(l: &Live, block_ms: u64) -> Option<u64> {
    let s = &l.status;
    let seed = block_time(&l.now, s.draw_block.saturating_add(SEED_BLOCKS), block_ms);
    (s.pending_draw && s.phase == 1).then(|| if s.draw_deadline == 0 { seed } else { seed.min(s.draw_deadline) })
}

pub fn rung(d: &Deal, was: &Live, r: &Read) -> bool {
    let (then, now) = (was.now.timestamp, r.now(&was.now).timestamp);
    of(d, was, r.block_ms).iter().any(|c| c.at >= then && c.at < now)
}

pub fn next_ring(d: &Deal, l: &Live, r: &Read) -> Option<u64> {
    let now = r.now(&l.now).timestamp;
    of(d, l, r.block_ms).iter().map(|c| c.at).filter(|t| *t >= now).min().map(|t| t - now + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_ahead_is_timed_by_the_chains_own_pace() {
        let now = Now { block: 1_000, timestamp: 5_000 };
        assert_eq!([block_time(&now, 1_256, 200), block_time(&now, 1_256, 12_000), block_time(&now, 900, 200)], [5_052, 8_072, 5_000], "victim: one shown a deadline of the offer window on a chain whose draw is lost within a minute");
    }

    #[test]
    fn what_was_read_runs_on_by_the_time_passed_and_not_by_the_wall() {
        let at = Now { block: 7, timestamp: 1_000 };
        let r = Read::here(500_000, 200, false);
        assert_eq!(r.now(&at).timestamp, 1_000);
        assert!(!r.slept(500_010) && r.slept(500_000 + 86_400) && r.slept(500_000 - 86_400), "a wall clock moved, or a night slept through, only asks for a fresh read");
        assert_eq!(r.now(&at).timestamp, 1_000, "victim: one whose key greys out because the clock of the computer was set a day ahead");
        let_pass(Duration::from_secs(700));
        assert_eq!((r.now(&at).timestamp, r.now(&at).block, r.stale()), (1_700, 7, true));
        assert!(!r.slept(500_700));
    }
}
