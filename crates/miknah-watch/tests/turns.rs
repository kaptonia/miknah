#[path = "../../miknah-term/tests/common/mod.rs"]
mod common;

use common::{a, deal, live};
use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_terms::derive::{Party, Standing};
use miknah_watch::draw::{behind, by_itself, yields};

const ARMED: u64 = 1_000;
const BLOCKS: [(u64, u64); 3] = [(12_000, 8), (2_000, 45), (200, 64)];

fn armed(after: u64, block_ms: u64, left: u64) -> (Deal, Live) {
    let d = deal(|o| o.candidates = o.candidates.iter().map(|x| Standing { judge: a(0), guild: a(4), ..x.clone() }).collect());
    let mut l = live(&d, 50_000);
    l.now.block = ARMED + after;
    l.status.phase = 1;
    l.status.standing = 0;
    l.status.seats = 1;
    l.status.pending_draw = true;
    l.status.draw_block = ARMED;
    l.status.draw_deadline = l.now.timestamp + left;
    assert!(block_ms > 0 && d.by_guild());
    (d, l)
}

#[test]
fn the_serving_side_waits_as_many_blocks_as_the_ruling_wrote() {
    for (ms, blocks) in BLOCKS {
        assert_eq!(behind(ms), blocks, "victim: a payer whose window had no time to draw first, or two sides left too few blocks to draw in: {ms}");
    }
}

fn draws(seats: u64, me: Party, (ms, after): (u64, u64)) -> bool {
    let (d, mut l) = armed(after, ms, 86_400);
    l.status.seats = seats;
    by_itself(&d, &l, me, ms).is_some()
}

#[test]
fn after_a_judge_has_left_the_payer_draws_in_the_next_block_and_the_serving_side_once_his_blocks_have_gone_by() {
    for (ms, blocks) in BLOCKS {
        assert_eq!([0, 1, blocks].map(|n| draws(1, Party::Paying, (ms, n))), [false, true, true]);
        assert_eq!([0, 1, blocks, blocks + 1].map(|n| draws(1, Party::Serving, (ms, n))), [false, false, false, true], "victim: one whose window pays for a draw the payer's makes: {ms}");
    }
}

#[test]
fn the_first_draw_is_left_to_the_run_that_activated_then_to_the_payer_then_to_the_serving_side() {
    for (ms, blocks) in BLOCKS {
        assert_eq!([1, blocks, blocks + 1].map(|n| draws(0, Party::Paying, (ms, n))), [false, false, true], "victim: one whose window pays for the draw the other side's activation makes: {ms}");
        assert_eq!([blocks + 1, 2 * blocks, 2 * blocks + 1].map(|n| draws(0, Party::Serving, (ms, n))), [false, false, true], "victim: two whose windows both step in for an activation that was cut: {ms}");
        assert!(2 * blocks + 1 < miknah_standard::state::SEED_BLOCKS, "victim: two sides on a fast chain whose last to step in comes after the draw is lost: {ms}");
    }
}

#[test]
fn the_blocks_are_counted_anew_from_the_block_each_draw_is_armed_in() {
    let (d, mut l) = armed(60, 12_000, 86_400);
    assert!(by_itself(&d, &l, Party::Serving, 12_000).is_some());
    l.status.draw_block = l.now.block - 1;
    assert!(by_itself(&d, &l, Party::Serving, 12_000).is_none(), "victim: one who pays for the draw after the second judge declined");
}

#[test]
fn with_less_time_left_than_the_wait_nobody_waits() {
    for (ms, blocks) in BLOCKS {
        let span = (blocks * ms).div_ceil(1_000);
        for (seats, me) in [(1, Party::Serving), (0, Party::Serving), (0, Party::Paying)] {
            let draws = |left: u64| {
                let (d, mut l) = armed(1, ms, left);
                l.status.seats = seats;
                (by_itself(&d, &l, me, ms).is_some(), yields(&l, me, ms))
            };
            assert_eq!([draws(span), draws(span - 1)], [(false, true), (true, false)], "victim: two sides whose contract is voided while a window waits its turn: {ms} {seats}");
        }
    }
}
