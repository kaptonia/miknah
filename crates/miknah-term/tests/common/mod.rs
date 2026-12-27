#![allow(dead_code)]

use miknah_chain::view::{Agreement, Now};
use miknah_standard::chain::{Claim, Escrow, Head, Items, Live, Panel, Seat, Status, Step, Type};
use miknah_standard::order::{hex_of, ContractTerms, Deal};
use miknah_terms::derive::{Offer, Standing};
use miknah_terms::doc::{ClaimType, Rung};
use miknah_terms::num::Signed;
use miknah_terms::u256::U256;

pub fn n(x: u64) -> U256 {
    U256::from_u64(x)
}

pub fn a(x: u8) -> String {
    hex_of(&[x; 20])
}

fn rung(unpaid: u64, periods: u64) -> Rung {
    Rung { unpaid_bps: unpaid, notice_bps: 0, periods, escrow_bps: 0, prepaid_bps: 0, fixed: U256::ZERO, fee_bearer: 1, note: None }
}

pub fn deal(edit: impl Fn(&mut Offer)) -> Deal {
    let mut w = [[0u8; 32]; 14];
    w[0][12..].copy_from_slice(&[9; 20]);
    for (i, x) in [(1, 100), (7, 1000), (8, 5), (11, 1000), (12, 500), (13, 1)] {
        w[i] = n(x).to_be();
    }
    let quote = w.concat();
    let types = |claimant, class: u8, ladder| ClaimType { claimant, claim_window: 300, class_hash: hex_of(&[class; 32]), no_judge_rung: 0, ladder, title: None };
    let mut offer = Offer {
        serving_key: a(1),
        serving_payout: a(1),
        serving_fund: a(1),
        paying_key: a(0),
        paying_fund: a(0),
        token: a(9),
        fee: n(100),
        period: 1000,
        in_advance: false,
        due_offset: 50,
        deposit_periods: 3,
        deposit_extra: Signed::from_dec("-20").expect("a sum"),
        bond: n(60),
        notice: 1,
        serving_row_by: 0,
        response_window: 100,
        follow_up_window: 100,
        claim_types: vec![types(0, 0xc0, vec![rung(0, 0), rung(10_000, 0)]), types(1, 0xc1, vec![rung(0, 0), rung(0, 1)])],
        candidates: vec![Standing { judge: a(3), guild: a(0), amanah_hash: [4; 32], quote_hash: miknah_terms::derive::keccak(&quote) }],
        nonce: 1,
        expiry: 5_000_000,
        terms_hash: [5; 32],
    };
    edit(&mut offer);
    Deal::of(31_337, ContractTerms { offer, paying_key: a(2), paying_fund: a(2), pick: 0 }, &quote).expect("a deal")
}

pub fn live(d: &Deal, now: u64) -> Live {
    let o = d.offer();
    let zero = U256::ZERO;
    Live {
        now: Now { block: 1000, timestamp: now },
        agreement: Agreement::Agreed,
        status: Status { phase: 2, terminal: 0, no_judge: false, t0: 10_000, last_set: false, last_period: 0, t_stop: 0, settled: 0, open_claims: 0, standing: 1, seats: 1, claims: 0, pending_draw: false, draw_block: 0, draw_deadline: 0, paid_through: 0, held_period: 0 },
        escrow: Escrow { deposit: n(280), reserve: n(3), bond: n(60), row_paying: n(28), row_serving: n(28), lf: n(28), deposit_target: n(280), bond_target: n(60), locked: zero, once_held: zero, standby_held: zero, unpaid: zero },
        head: Head { hash: o.terms_hash, seq: 0, dues: o.fee, counted: o.fee, notice: o.notice },
        items: Items { own: vec![], steps: vec![Step { from: 0, dues: o.fee }], once: vec![] },
        types: o.claim_types.iter().map(|c| Type { claimant: c.claimant, claim_window: c.claim_window, no_judge_rung: c.no_judge_rung, filed: false, class_hash: [0; 32], ladder: c.ladder.clone() }).collect(),
        claims: vec![],
        seats: vec![Seat { judge: a(3), terms_hash: [0; 32], window_start: 0, window_end: 0, accepted: 10_000, state: 0, amount: n(340), standby_credited: zero, ruling_credited: zero, parties: vec![] }],
        panel: Panel { root: a(0), index: 0, hash: [0; 32], size: 0, router: a(0) },
        paid_out: [zero; 3],
        serving: a(1),
        paying: a(2),
        balance: n(399),
    }
}

pub fn claim(ctype: u64, step: u64) -> Claim {
    let zero = U256::ZERO;
    Claim { ctype, rung: 1, step, outcome: 0, ruled_rung: 0, seat: 2, respond_by: 20_000, follow_by: 30_000, demand: n(5), lf_respondent: zero, lf_claimant: zero, executed: zero, standby: zero, ruling: zero }
}
