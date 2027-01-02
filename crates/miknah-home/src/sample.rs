use miknah_chain::view::{Agreement, Now};
use miknah_standard::chain::{Claim, Escrow, Head, Items, Live, Panel, Seat, Status, Step, Type};
use miknah_standard::order::{hex_of, ContractTerms, Deal};
use miknah_terms::derive::{keccak, zero_address, Offer, Standing};
use miknah_terms::doc::{ClaimType, Rung};
use miknah_terms::num::Signed;
use miknah_terms::u256::U256;

pub const DAY: u64 = 86_400;
pub const BEGAN: u64 = 1_767_225_600;

pub fn a(n: u8) -> String {
    hex_of(&[n; 20])
}

fn n(x: u64) -> U256 {
    U256::from_u64(x)
}

pub fn deal(edit: impl Fn(&mut Offer)) -> Deal {
    let mut w = [[0u8; 32]; 14];
    w[0][12..].copy_from_slice(&[9; 20]);
    for (i, x) in [(1, 100), (7, 1000), (8, 5), (11, 1000), (12, 500), (13, 1)] {
        w[i] = n(x).to_be();
    }
    let quote = w.concat();
    let rung = |unpaid: u64, bearer: u64| Rung { unpaid_bps: unpaid, notice_bps: 0, periods: 0, escrow_bps: 0, prepaid_bps: 0, fixed: U256::ZERO, fee_bearer: bearer, note: None };
    let kind = |claimant: u64| ClaimType { claimant, claim_window: 30 * DAY, class_hash: hex_of(&[0xc0; 32]), no_judge_rung: 1, ladder: vec![rung(0, 1), rung(10_000, 1)], title: None };
    let mut offer = Offer {
        serving_key: a(1),
        serving_payout: a(1),
        serving_fund: a(1),
        paying_key: zero_address(),
        paying_fund: zero_address(),
        token: a(9),
        fee: n(100),
        period: 30 * DAY,
        in_advance: false,
        due_offset: 5 * DAY,
        deposit_periods: 3,
        deposit_extra: Signed::from_dec("0").expect("a number"),
        bond: n(60),
        notice: 1,
        serving_row_by: 0,
        response_window: 7 * DAY,
        follow_up_window: 7 * DAY,
        claim_types: vec![kind(0), kind(1)],
        candidates: vec![Standing { judge: a(3), guild: zero_address(), amanah_hash: [4; 32], quote_hash: keccak(&quote) }],
        nonce: 1,
        expiry: BEGAN * 2,
        terms_hash: [5; 32],
    };
    edit(&mut offer);
    Deal::of(31_337, ContractTerms { offer, paying_key: a(2), paying_fund: a(2), pick: 0 }, &quote).expect("a deal")
}

pub fn live(d: &Deal, now: u64) -> Live {
    let o = d.offer();
    Live {
        now: Now { block: 1000, timestamp: now },
        agreement: Agreement::Agreed,
        status: Status { phase: 2, terminal: 0, no_judge: false, t0: BEGAN, last_set: false, last_period: 0, t_stop: 0, settled: 0, open_claims: 0, standing: 1, seats: 1, claims: 0, pending_draw: false, draw_block: 0, draw_deadline: 0, paid_through: 0, held_period: 0 },
        escrow: Escrow { deposit: n(300), reserve: n(3), bond: n(60), row_paying: n(28), row_serving: n(28), lf: n(28), deposit_target: n(300), bond_target: n(60), locked: U256::ZERO, once_held: U256::ZERO, standby_held: U256::ZERO, unpaid: U256::ZERO },
        head: Head { hash: o.terms_hash, seq: 0, dues: o.fee, counted: o.fee, notice: o.notice },
        items: Items { own: vec![], steps: vec![Step { from: 0, dues: o.fee }], once: vec![] },
        types: o.claim_types.iter().map(|c| Type { claimant: c.claimant, claim_window: c.claim_window, no_judge_rung: c.no_judge_rung, filed: false, class_hash: [0; 32], ladder: c.ladder.clone() }).collect(),
        claims: vec![],
        seats: vec![Seat { judge: a(3), terms_hash: [0; 32], window_start: 0, window_end: 0, accepted: BEGAN, state: 0, amount: n(340), standby_credited: U256::ZERO, ruling_credited: U256::ZERO, parties: vec![] }],
        panel: Panel { root: a(0), index: 0, hash: [0; 32], size: 0, router: a(0) },
        paid_out: [U256::ZERO; 3],
        serving: a(1),
        paying: a(2),
        balance: n(400),
    }
}

pub fn claim(ctype: u64, step: u64, respond_by: u64, follow_by: u64) -> Claim {
    Claim { ctype, rung: 1, step, outcome: 0, ruled_rung: 0, seat: 1, respond_by, follow_by, demand: n(100), lf_respondent: U256::ZERO, lf_claimant: n(28), executed: U256::ZERO, standby: U256::ZERO, ruling: U256::ZERO }
}
