use miknah_terms::u256::U256;

use crate::chain::Live;
use crate::event::Log;
use crate::ladder;
use crate::order::{amount, Deal};

macro_rules! words {
    ($($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Word { $($at,)* }

        impl Word {
            pub const ALL: [Word; 8] = [$(Word::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Word::$at => $word,)* }
            }
        }
    };
}

words! {
    Paid => "paid";
    ByDeposit => "byDeposit";
    ByClaim => "byClaim";
    WrittenOff => "writtenOff";
    Future => "future";
    Open => "open";
    Overdue => "overdue";
    Beyond => "beyond";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Period {
    pub n: u64,
    pub word: Word,
    pub starts: u64,
    pub due_at: u64,
    pub dues: U256,
    pub standby: Option<U256>,
}

struct Settled {
    word: Word,
    standby: Option<U256>,
}

fn settled_as(l: &Live, events: &[&Log], upto: u64) -> Vec<Settled> {
    let mut out: Vec<Settled> = Vec::new();
    let small = |e: &Log, i: usize| e.args.get(i).and_then(|v| v.small().ok());
    let mut last = l.status.last_period;
    let extend = |out: &mut Vec<Settled>, through: u64, word: Word, standby: Option<U256>| {
        while (out.len() as u64) <= through.min(upto) {
            out.push(Settled { word, standby });
        }
    };
    let collected = l.status.last_set && l.status.paid_through > l.status.last_period;
    for e in events {
        match e.name {
            "PeriodPaid" => extend(&mut out, small(e, 0).unwrap_or(0), Word::Paid, e.args.get(2).and_then(|v| amount(v).ok())),
            "OverduePaid" => extend(&mut out, small(e, 0).unwrap_or(0), Word::ByDeposit, Some(U256::ZERO)),
            "Noticed" | "TermStopped" => last = small(e, 1).unwrap_or(last),
            "ClaimEnded" => {
                let claim = small(e, 0).and_then(|n| usize::try_from(n).ok()).and_then(|n| l.claims.get(n));
                let ladder = claim.and_then(|c| usize::try_from(c.ctype).ok()).and_then(|t| l.types.get(t)).map(|t| t.ladder.as_slice()).unwrap_or(&[]);
                let bps = |r: Option<u64>| r.and_then(|r| usize::try_from(r).ok()).and_then(|r| ladder.get(r)).map_or(0, |g| g.unpaid_bps);
                if bps(claim.map(|c| c.rung)) != 0 || bps(small(e, 2)) != 0 {
                    extend(&mut out, last, if collected { Word::ByClaim } else { Word::WrittenOff }, Some(U256::ZERO));
                }
            }
            _ => {}
        }
    }
    out
}

pub fn of(d: &Deal, l: &Live, events: &[&Log]) -> Vec<Period> {
    let s = &l.status;
    let ended = s.phase == 3;
    if s.phase < 2 || s.t0 == 0 || ended && s.settled == 0 {
        return Vec::new();
    }
    let done = s.settled.saturating_sub(1);
    let end = match (ended, s.last_set) {
        (true, _) => done,
        (false, true) => s.last_period.max(done),
        (false, false) => ladder::period_at(d, l, l.now.timestamp).max(s.settled),
    };
    let end = end.min(s.settled.saturating_add(4_096));
    let settled = settled_as(l, events, s.settled.saturating_sub(1));
    let by_deposit = ladder::landing(d, l, false).overdue;
    (0..=end)
        .map(|n| {
            let due = ladder::due_at(d, l, n);
            let held = (n < s.settled).then(|| settled.get(usize::try_from(n).unwrap_or(usize::MAX)));
            let word = if let Some(held) = held {
                held.map_or(Word::Paid, |x| x.word)
            } else if s.last_set && n > s.last_period {
                Word::Beyond
            } else if by_deposit.as_ref().is_some_and(|o| (o.from..=o.through).contains(&n)) {
                Word::ByDeposit
            } else if u128::from(l.now.timestamp) < ladder::starts(d, l, n) {
                Word::Future
            } else if ladder::past_due(d, l, n) {
                Word::Overdue
            } else {
                Word::Open
            };
            let whole = |t: u128| u64::try_from(t).unwrap_or(u64::MAX);
            let dues = ladder::dues_of(d, l, n, n);
            let standby = match (held, word) {
                (Some(x), _) => x.and_then(|x| x.standby),
                (None, Word::ByDeposit) => Some(U256::ZERO),
                (None, _) => Some(ladder::standby(d, l, &dues)),
            };
            Period { n, word, starts: whole(ladder::starts(d, l, n)), due_at: whole(due), dues, standby }
        })
        .collect()
}

pub fn next_payable(d: &Deal, l: &Live) -> u64 {
    ladder::landing(d, l, false).live.status.settled
}

pub fn begun(d: &Deal, l: &Live, n: u64) -> bool {
    u128::from(l.now.timestamp) >= ladder::starts(d, l, n) && !(l.status.last_set && n > l.status.last_period)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ladder::tests::live;
    use crate::order::tests::deal;

    #[test]
    fn each_period_says_how_it_was_settled_or_where_it_stands() {
        let d = deal(|_| {});
        let mut l = live(&d, 10_500);
        l.status.settled = 2;
        let rows = of(&d, &l, &[]);
        assert!(rows[..2].iter().all(|p| p.word == Word::Paid));
        assert_eq!(rows.last().map(|p| (p.n, p.word)), Some((2, Word::Future)));
        l.status.settled = 1;
        l.status.last_set = true;
        l.status.last_period = 1;
        assert_eq!(of(&d, &l, &[]).iter().map(|p| p.n).max(), Some(1), "no period past the last is listed");
        l.status.settled = 2;
        (l.status.phase, l.now.timestamp) = (3, 90_000);
        assert_eq!(of(&d, &l, &[]).iter().map(|p| p.word).collect::<Vec<_>>(), [Word::Paid, Word::Paid], "victim: one shown a month overdue on a contract long released");
        l.status.last_period = 2;
        assert_eq!(of(&d, &l, &[]).len(), 2, "victim: one told a month left unpaid lay past the end of the term");
        (l.status.last_set, l.status.last_period) = (false, 0);
        assert_eq!(of(&d, &l, &[]).len(), 2, "released by both before any last period was set");
        l.status = crate::chain::Status { terminal: 2, t0: 0, settled: 0, ..l.status };
        assert!(of(&d, &l, &[]).is_empty(), "victim: one shown hundreds of months overdue on a contract that never began");
        assert_eq!(Word::ALL.map(Word::word), ["paid", "byDeposit", "byClaim", "writtenOff", "future", "open", "overdue", "beyond"]);
    }

    fn log(name: &'static str, args: &[u64]) -> Log {
        Log { name, args: args.iter().map(|n| crate::abi::Val::u64(*n)).collect() }
    }

    #[test]
    fn a_settled_period_says_what_the_contract_recorded_of_it() {
        let d = deal(|_| {});
        let mut l = live(&d, 40_000);
        l.claims.push(crate::chain::Claim { step: 4, outcome: 1, ..crate::ladder::tests::claim(0, 1, 4, 200) });
        l.status = crate::chain::Status { settled: 3, last_set: true, last_period: 2, paid_through: 3, t_stop: 12_500, standing: 0, no_judge: true, ..l.status };
        let events = [log("PeriodPaid", &[0, 100, 7, 0]), log("TermStopped", &[12_500, 2, 1]), log("ClaimEnded", &[0, 1, 1, 0])];
        let events: Vec<&Log> = events.iter().collect();
        let said = |l: &Live| of(&d, l, &events).iter().map(|p| (p.word, p.standby.map(|x| x.0[0]))).collect::<Vec<_>>();
        assert_eq!(said(&l), [(Word::Paid, Some(7)), (Word::ByClaim, Some(0)), (Word::ByClaim, Some(0))], "victim: one who paid the claim in full and is told the months were written off, or told the judge took nothing");
        l.status.paid_through = 1;
        assert_eq!(said(&l)[1..], [(Word::WrittenOff, Some(0)), (Word::WrittenOff, Some(0))], "part of the money is not the money");
    }
}
