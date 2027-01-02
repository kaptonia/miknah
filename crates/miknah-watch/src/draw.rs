use std::time::Duration;

use miknah_standard::chain::{Live, Status};
use miknah_standard::order::Deal;
use miknah_standard::state::{self, SEED_BLOCKS};
use miknah_terms::derive::Party;

use crate::clock;
use crate::mark::{mark, FEATURE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Auto {
    chain: u64,
    instance: String,
    draw_block: u64,
}

impl Auto {
    pub fn chain(&self) -> u64 {
        self.chain
    }

    pub fn instance(&self) -> &str {
        &self.instance
    }

    pub fn block(&self) -> u64 {
        self.draw_block
    }
}

pub fn by_itself(d: &Deal, l: &Live, me: Party, block_ms: u64) -> Option<Auto> {
    mark(FEATURE);
    let s = &l.status;
    let due = watched(d.by_guild(), s) && s.pending_draw && !state::draw_lapsed(l) && l.now.block > s.draw_block && !yields(l, me, block_ms);
    due.then(|| Auto { chain: d.chain, instance: d.instance.clone(), draw_block: s.draw_block })
}

pub fn watched(by_guild: bool, s: &Status) -> bool {
    by_guild && (s.phase == 1)
}

const LOOKS: u64 = 8;
const MOST_MS: u64 = 60_000;
const PAYER_MS: u64 = 30_000;
const MOST_BEHIND: u64 = SEED_BLOCKS / 4;

pub fn behind(block_ms: u64) -> u64 {
    let looked = u64::try_from(pace(false, block_ms).as_millis()).unwrap_or(MOST_MS);
    (looked + PAYER_MS).div_ceil(block_ms.max(1)).min(MOST_BEHIND)
}

fn places(s: &Status, me: Party) -> u64 {
    u64::from(s.seats == 0) + u64::from(me == Party::Serving)
}

pub fn yields(l: &Live, me: Party, block_ms: u64) -> bool {
    let (s, each) = (&l.status, behind(block_ms));
    let first = s.draw_block.saturating_add(each.saturating_mul(places(s, me)));
    let short = clock::draw_by(l, block_ms).is_some_and(|by| by < clock::block_time(&l.now, l.now.block.saturating_add(each), block_ms));
    first > s.draw_block && l.now.block <= first && !short
}

pub fn pace(pending: bool, block_ms: u64) -> Duration {
    let each = block_ms.max(1);
    let ms = if pending { each } else { (each * SEED_BLOCKS / LOOKS).min(MOST_MS) };
    Duration::from_millis(ms.max(1_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fast_chain_is_looked_at_often_enough_to_draw_within_its_blocks() {
        for ms in [200, 250, 2_000, 12_000] {
            let window = Duration::from_millis(ms * SEED_BLOCKS);
            assert!(pace(false, ms) * 5 < window && pace(true, ms) * 5 < window, "victim: one whose judge declined and whose contract is voided while his app is open: {ms}");
        }
        assert_eq!(pace(true, 200), Duration::from_secs(1));
    }
}
