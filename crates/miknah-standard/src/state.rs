use miknah_literals::constants::SIDE_SERVING;
use miknah_terms::derive::Party;

use crate::chain::{Claim, Live, Seat, Type};
use crate::gate::Name;
use crate::ladder::due_at;
use crate::order::Deal;

macro_rules! words {
    ($($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Word { $($at,)* }

        impl Word {
            pub const ALL: [Word; 19] = [$(Word::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Word::$at => $word,)* }
            }
        }
    };
}

words! {
    Voided => "voided";
    Released => "released";
    AcceptOverdue => "acceptOverdue";
    DrawOverdue => "drawOverdue";
    ResponseOverdue => "responseOverdue";
    FollowUpOverdue => "followUpOverdue";
    RulingOverdue => "rulingOverdue";
    NoJudge => "noJudge";
    AwaitingDraw => "awaitingDraw";
    AwaitingAccept => "awaitingAccept";
    AwaitingResponse => "awaitingResponse";
    AwaitingFollowUp => "awaitingFollowUp";
    AwaitingRuling => "awaitingRuling";
    Releasable => "releasable";
    TermEnded => "termEnded";
    Overdue => "overdue";
    NoticeGiven => "noticeGiven";
    ToPay => "toPay";
    Active => "active";
}

pub const SEED_BLOCKS: u64 = 256;

pub const SEATS_TO_ACTIVATE: usize = 3;

pub const SEATS_BY_ROUTER: usize = 2_048;

pub fn draw_lapsed(l: &Live) -> bool {
    let s = &l.status;
    let after = l.now.block > s.draw_block.saturating_add(1);
    s.pending_draw && s.phase == 1 && after && (l.now.timestamp > s.draw_deadline || l.now.block > s.draw_block.saturating_add(SEED_BLOCKS))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Offer,
    Response(u64),
    FollowUp(u64),
    Ruling,
}

pub fn seat_due(l: &Live, seat: u64) -> Option<Due> {
    let s: &Seat = l.seats.get(usize::try_from(seat).ok()?)?;
    if s.state > 1 || s.window_end == 0 || l.now.timestamp <= s.window_end {
        return None;
    }
    let Some(i) = l.claims.iter().position(|c| c.seat == seat + 1) else { return Some(Due::Offer) };
    let step = l.claims[i].step;
    Some(match (s.state, step) {
        (1, _) => Due::Ruling,
        (_, 1) => Due::Response(i as u64),
        _ => Due::FollowUp(i as u64),
    })
}

pub fn claim_due(l: &Live, c: &Claim) -> bool {
    let now = l.now.timestamp;
    c.step == 1 && now > c.respond_by || c.step == 2 && now > c.follow_by || l.status.no_judge && matches!(c.step, 2 | 3)
}

pub fn claimant(l: &Live, c: &Claim) -> u64 {
    usize::try_from(c.ctype).ok().and_then(|t| l.types.get(t)).map_or(u64::from(SIDE_SERVING), |t| t.claimant)
}

pub fn releasable(l: &Live) -> bool {
    l.status.phase == 2 && l.stopped() && l.status.open_claims == 0 && (l.types.iter().all(|t| t.filed) || l.now.timestamp > release_from(l, l.status.t_stop))
}

pub fn release_from(l: &Live, stop: u64) -> u64 {
    l.types.iter().filter(|t| !t.filed).map(|t| stop.saturating_add(t.claim_window)).max().unwrap_or(stop)
}

pub fn period_open(d: &Deal, l: &Live) -> bool {
    crate::periods::begun(d, l, l.status.settled)
}

fn past_due(d: &Deal, l: &Live) -> bool {
    period_open(d, l) && crate::ladder::past_due(d, l, l.status.settled)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Other,
    Judge,
    Anyone,
    None,
}

impl Who {
    pub const fn word(self) -> &'static str {
        match self {
            Who::Me => "me",
            Who::Other => "other",
            Who::Judge => "judge",
            Who::Anyone => "anyone",
            Who::None => "none",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Turn {
    pub who: Who,
    pub acts: Vec<Name>,
    pub until: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Void,
    Redraw,
    LastDrawVoids,
    LastDrawLeavesNone,
    NoJudge,
    Executes { claim: u64, rung: u64 },
    Lapses { claim: u64 },
    Defaults { claim: u64, rung: u64 },
}

impl Then {
    pub const fn word(self) -> &'static str {
        match self {
            Then::Void => "void",
            Then::Redraw => "redraw",
            Then::LastDrawVoids => "lastDrawVoids",
            Then::LastDrawLeavesNone => "lastDrawLeavesNone",
            Then::NoJudge => "noJudge",
            Then::Executes { .. } => "execute",
            Then::Lapses { .. } => "lapse",
            Then::Defaults { .. } => "default",
        }
    }
}

impl Then {
    pub const fn ends_it(self) -> bool {
        matches!(self, Then::LastDrawVoids | Then::LastDrawLeavesNone | Then::NoJudge)
    }
}

pub fn spent(l: &Live) -> bool {
    let mut drawn: Vec<&str> = l.seats.iter().map(|s| s.judge.as_str()).collect();
    drawn.sort_unstable();
    drawn.dedup();
    drawn.len() as u64 >= l.panel.size
}

pub fn judge_goes(d: &Deal, l: &Live) -> Then {
    let routed = !crate::order::is_zero(&l.panel.router);
    let activating = l.status.phase == 1;
    let opened = l.seats.len();
    match (d.by_guild(), activating) {
        (false, true) => Then::Void,
        (false, false) => Then::NoJudge,
        (true, true) if opened >= SEATS_TO_ACTIVATE || !routed && opened as u64 >= l.panel.size => Then::Void,
        (true, true) if spent(l) => Then::LastDrawVoids,
        (true, false) if routed && opened >= SEATS_BY_ROUTER => Then::NoJudge,
        (true, false) if spent(l) => Then::LastDrawLeavesNone,
        (true, _) => Then::Redraw,
    }
}

pub fn then(d: &Deal, l: &Live, word: Word) -> Option<Then> {
    let first = |hit: &dyn Fn(&Claim) -> bool| l.claims.iter().position(hit).map(|i| (i as u64, &l.claims[i]));
    let now = l.now.timestamp;
    match word {
        Word::AcceptOverdue | Word::AwaitingAccept | Word::RulingOverdue | Word::AwaitingRuling => Some(judge_goes(d, l)),
        Word::DrawOverdue => Some(Then::Void),
        Word::AwaitingDraw => Some(match judge_goes(d, l) {
            Then::Redraw if l.status.phase == 1 => Then::Void,
            x => x,
        }),
        Word::ResponseOverdue => first(&|c| c.step == 1 && now > c.respond_by).map(|(claim, c)| Then::Executes { claim, rung: c.rung }),
        Word::FollowUpOverdue => first(&|c| c.step == 2 && now > c.follow_by).map(|(claim, _)| Then::Lapses { claim }),
        Word::NoJudge => first(&|c| matches!(c.step, 2 | 3)).and_then(|(claim, c)| Some(Then::Defaults { claim, rung: crate::ladder::default_rung(l, c.ctype, c.rung)? })),
        _ => None,
    }
}

fn turn(who: Who, acts: &[Name], until: Option<u64>) -> Turn {
    Turn { who, acts: acts.to_vec(), until }
}

pub fn whose(l: &Live, c: &Claim, me: Party) -> Who {
    let side = |s: u64| if s == me.number() { Who::Me } else { Who::Other };
    match c.step {
        1 => side(1 - claimant(l, c)),
        2 => side(claimant(l, c)),
        _ => Who::Judge,
    }
}

fn pressing<'a>(l: &'a Live, me: Party) -> Option<&'a Claim> {
    let order = |c: &&Claim| match whose(l, c, me) {
        Who::Me => 0,
        Who::Judge => 1,
        _ => 2,
    };
    l.claims.iter().filter(|c| matches!(c.step, 1..=3)).min_by_key(order)
}

pub fn window_of(l: &Live, c: &Claim) -> Option<u64> {
    match c.step {
        1 => Some(c.respond_by),
        2 => Some(c.follow_by),
        4 => None,
        _ => l.seats.get(usize::try_from(c.seat.checked_sub(1)?).ok()?).map(|s| s.window_end),
    }
}

pub fn filing_ends(l: &Live, t: &Type) -> u64 {
    l.status.t_stop.saturating_add(t.claim_window)
}

pub fn may_file_type(l: &Live, me: Party, t: &Type) -> bool {
    t.claimant == me.number() && !t.filed && !(l.stopped() && l.now.timestamp > filing_ends(l, t))
}

fn may_file(l: &Live, me: Party) -> bool {
    l.types.iter().any(|t| may_file_type(l, me, t))
}

pub fn last_after_window(d: &Deal, l: &Live) -> Option<u64> {
    let s = &l.status;
    if s.phase != 2 || !l.stopped() || d.offer().in_advance || s.settled > s.last_period {
        return None;
    }
    let of_unpaid = l.types.iter().filter(|t| may_file_type(l, Party::Serving, t) && t.ladder.iter().any(|g| g.unpaid_bps != 0));
    let ends = of_unpaid.map(|t| filing_ends(l, t)).max()?;
    (due_at(d, l, s.last_period) > u128::from(ends)).then_some(ends)
}

pub fn owes_at_release(d: &Deal, l: &Live) -> bool {
    let s = &l.status;
    releasable(l) && !s.no_judge && s.settled <= s.last_period && !crate::ladder::dues_of(d, l, s.settled, s.last_period).is_zero()
}

pub fn draw_may_fail(l: &Live) -> bool {
    l.status.phase == 2 && l.status.pending_draw && !crate::order::is_zero(&l.panel.router)
}

pub fn state(d: &Deal, l: &Live, me: Party) -> (Word, Turn) {
    let s = &l.status;
    if s.phase == 3 {
        let word = if s.terminal == 2 { Word::Voided } else { Word::Released };
        return (word, turn(Who::None, &[], None));
    }
    let anyone = |w: Word, a: Name| (w, turn(Who::Anyone, &[a], None));
    let offered = l.standing_seat().filter(|x| x.accepted == 0);
    if offered.is_some_and(|x| l.now.timestamp > x.window_end) {
        return anyone(Word::AcceptOverdue, Name::Advance);
    }
    if draw_lapsed(l) {
        return anyone(Word::DrawOverdue, Name::Advance);
    }
    let open = |step: u64| l.claims.iter().filter(move |c| c.step == step);
    if open(1).any(|c| l.now.timestamp > c.respond_by) {
        return anyone(Word::ResponseOverdue, Name::AdvanceClaim);
    }
    if open(2).any(|c| l.now.timestamp > c.follow_by) {
        return anyone(Word::FollowUpOverdue, Name::AdvanceClaim);
    }
    if open(3).any(|c| c.seat != 0 && window_of(l, c).is_some_and(|end| l.now.timestamp > end)) {
        return anyone(Word::RulingOverdue, Name::Advance);
    }
    if s.no_judge && l.claims.iter().any(|c| matches!(c.step, 2 | 3)) {
        return anyone(Word::NoJudge, Name::AdvanceClaim);
    }
    if s.pending_draw {
        return (Word::AwaitingDraw, turn(Who::Anyone, &[Name::Redraw], (s.draw_deadline != 0).then_some(s.draw_deadline)));
    }
    if let Some(x) = offered {
        return (Word::AwaitingAccept, turn(Who::Judge, &[], Some(x.window_end)));
    }
    if let Some(c) = pressing(l, me) {
        let who = whose(l, c, me);
        let (word, mine): (Word, &[Name]) = match c.step {
            1 => (Word::AwaitingResponse, &[Name::RespondPay, Name::Contest, Name::Settle]),
            2 => (Word::AwaitingFollowUp, &[Name::FollowUp, Name::Settle]),
            _ => (Word::AwaitingRuling, &[]),
        };
        let acts = match who {
            Who::Me => mine,
            Who::Judge => &[Name::Commit, Name::Settle],
            _ => &[Name::Settle],
        };
        return (word, turn(who, acts, window_of(l, c)));
    }
    if releasable(l) {
        return anyone(Word::Releasable, Name::Release);
    }
    let due_by = || u64::try_from(due_at(d, l, s.settled)).ok();
    if l.stopped() {
        let word = if s.no_judge { Word::NoJudge } else { Word::TermEnded };
        let from = l.types.iter().any(|t| !t.filed).then(|| release_from(l, s.t_stop));
        let owing = me == Party::Paying && period_open(d, l) && !(s.no_judge && past_due(d, l));
        return (word, match (owing, may_file(l, me)) {
            (true, _) => turn(Who::Me, &[Name::Pay], due_by()),
            (_, true) => turn(Who::Me, &[Name::FileClaim], from),
            _ => turn(Who::None, &[], from),
        });
    }
    let due = |w: Word, me_pays: bool| {
        let by = due_by();
        (w, if me_pays { turn(Who::Me, &[Name::Pay], by) } else { turn(Who::Other, if may_file(l, me) { &[Name::FileClaim] } else { &[] }, by) })
    };
    if past_due(d, l) {
        return due(Word::Overdue, me == Party::Paying);
    }
    if s.last_set {
        let owing = me == Party::Paying && period_open(d, l);
        return (Word::NoticeGiven, if owing { turn(Who::Me, &[Name::Pay], due_by()) } else { turn(Who::None, &[], Some(s.t_stop)) });
    }
    if me == Party::Paying && period_open(d, l) {
        return due(Word::ToPay, true);
    }
    (Word::Active, turn(Who::None, &[], None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ladder::tests::{claim, live};
    use crate::order::tests::deal;

    fn said(d: &Deal, l: &Live) -> [&'static str; 2] {
        Party::ALL.map(|p| state(d, l, p).0.word())
    }

    #[test]
    fn the_first_word_that_holds_is_the_one_said() {
        let d = deal(|_| {});
        let mut l = live(&d, 10_500);
        assert_eq!(said(&d, &l), ["active", "toPay"]);
        l.now.timestamp = 11_050;
        assert_eq!(said(&d, &l), ["active", "toPay"], "the last second to pay is not past it");
        l.now.timestamp = 11_051;
        assert_eq!(said(&d, &l), ["overdue", "overdue"]);
        l.status.last_set = true;
        l.status.last_period = 1;
        l.status.t_stop = 12_000;
        assert_eq!(said(&d, &l), ["overdue", "overdue"], "what is owed comes before the notice");
        l.now.timestamp = 11_040;
        let turn = state(&d, &l, Party::Paying).1;
        assert_eq!((turn.acts, turn.until), (vec![Name::Pay], Some(11_050)), "victim: one who reads the end of the term as the day his payment is due, and is sued");
        l.now.timestamp = 11_051;
        l.status.settled = 2;
        assert_eq!(said(&d, &l), ["noticeGiven", "noticeGiven"]);
        l.now.timestamp = 12_000;
        assert_eq!(said(&d, &l), ["termEnded", "termEnded"]);
        l.now.timestamp = 12_301;
        assert_eq!(said(&d, &l), ["releasable", "releasable"]);
        l.claims.push(claim(0, 1, 1, 5));
        l.status.open_claims = 1;
        l.claims[0].respond_by = 12_301;
        assert_eq!(said(&d, &l), ["awaitingResponse", "awaitingResponse"], "victim: one told the deposit can be released while a claim is open");
        assert_eq!((state(&d, &l, Party::Paying).1.who, state(&d, &l, Party::Serving).1.who), (Who::Me, Who::Other));
        l.now.timestamp = 12_302;
        assert_eq!(said(&d, &l), ["responseOverdue", "responseOverdue"]);
        l.status.phase = 3;
        assert_eq!(said(&d, &l), ["released", "released"]);
        l.status.terminal = 2;
        assert_eq!(said(&d, &l), ["voided", "voided"]);
    }

    #[test]
    fn the_claim_shown_is_mine_first_then_the_judges_then_the_others() {
        let d = deal(|_| {});
        let mut l = live(&d, 15_000);
        l.status.open_claims = 3;
        l.claims = vec![claim(1, 1, 1, 5), claim(0, 1, 3, 5), claim(0, 1, 1, 5)];
        l.seats.push(Seat { window_end: 40_000, state: 1, ..l.seats[0].clone() });
        assert_eq!(state(&d, &l, Party::Serving).1, Turn { who: Who::Me, acts: vec![Name::RespondPay, Name::Contest, Name::Settle], until: Some(20_000) });
        l.claims.remove(0);
        assert_eq!(state(&d, &l, Party::Serving).0, Word::AwaitingRuling);
        assert_eq!(state(&d, &l, Party::Paying).0, Word::AwaitingResponse);
    }

    #[test]
    fn a_draw_is_called_overdue_only_when_the_contract_will_void() {
        let d = deal(|_| {});
        let mut l = live(&d, 10_000);
        l.status.phase = 1;
        l.status.pending_draw = true;
        l.status.standing = 0;
        (l.status.draw_block, l.status.draw_deadline) = (1000, 9_000);
        for (block, now, lapsed) in [(1000, 9_001, false), (1001, 9_001, false), (1002, 9_000, false), (1002, 9_001, true), (1256, 8_000, false), (1257, 8_000, true)] {
            (l.now.block, l.now.timestamp) = (block, now);
            assert_eq!(draw_lapsed(&l), lapsed, "{block} {now}: victim: one who presses to close it and pays for a call that does nothing");
            assert_eq!(state(&d, &l, Party::Paying).0, if lapsed { Word::DrawOverdue } else { Word::AwaitingDraw });
        }
        l.status.phase = 2;
        assert!(!draw_lapsed(&l), "after activation a draw is armed again, never void");
    }

    #[test]
    fn losing_the_judge_is_said_at_two_places() {
        let d = deal(|_| {});
        let mut l = live(&d, 12_010);
        l.status = crate::chain::Status { no_judge: true, last_set: true, last_period: 2, t_stop: 12_000, standing: 0, settled: 3, ..l.status };
        assert_eq!(state(&d, &l, Party::Paying).0, Word::NoJudge);
        assert_eq!(state(&d, &l, Party::Paying).1.acts, [Name::FileClaim]);
        l.claims.push(crate::chain::Claim { seat: 0, ..claim(0, 1, 3, 5) });
        assert_eq!(state(&d, &l, Party::Paying), (Word::NoJudge, Turn { who: Who::Anyone, acts: vec![Name::AdvanceClaim], until: None }));
    }

    #[test]
    fn a_last_month_due_after_the_window_to_claim_is_told_to_the_provider_in_time() {
        let d = deal(|_| {});
        let mut l = live(&d, 12_010);
        l.status = crate::chain::Status { last_set: true, last_period: 2, t_stop: 12_000, settled: 2, ..l.status };
        assert_eq!(last_after_window(&d, &l), Some(12_300), "victim: a provider who waits for the due time and finds the window closed");
        l.now.timestamp = 12_301;
        assert_eq!(last_after_window(&d, &l), None, "past the window there is nothing left to file");
        l.now.timestamp = 12_010;
        l.status.settled = 3;
        assert_eq!(last_after_window(&d, &l), None);
        l.status.settled = 2;
        let wide = deal(|o| o.claim_types[0].claim_window = 1_050);
        let mut w = live(&wide, 12_010);
        w.status = l.status.clone();
        assert_eq!(last_after_window(&wide, &w), None);
        l.now.timestamp = 12_301;
        assert!(owes_at_release(&d, &l), "victim: a payer whose deposit pays the open months the day the judge leaves");
        l.status.settled = 3;
        assert!(!owes_at_release(&d, &l));
    }

    #[test]
    fn what_follows_a_judge_who_goes_is_what_the_contract_does() {
        let d = deal(|_| {});
        let mut l = live(&d, 10_000);
        let named = d.by_guild();
        assert!(!named);
        l.status.phase = 1;
        assert_eq!(judge_goes(&d, &l), Then::Void);
        l.status.phase = 2;
        assert_eq!(judge_goes(&d, &l), Then::NoJudge);
        let g = deal(|o| {
            let c = &mut o.candidates[0];
            c.guild = std::mem::replace(&mut c.judge, "0x0000000000000000000000000000000000000000".into());
        });
        assert!(g.by_guild());
        let seat = |n: u8| Seat { judge: format!("0x{n:040x}"), ..live(&d, 1).seats[0].clone() };
        let mut at = |phase: u64, seats: usize, size: u64, router: bool| {
            l.status.phase = phase;
            l.seats = (1..=seats).map(|n| seat(n as u8)).collect();
            l.panel.size = size;
            l.panel.router = format!("0x{:040x}", u8::from(router));
            judge_goes(&g, &l)
        };
        assert_eq!([at(1, 1, 5, false), at(1, 2, 2, false), at(1, 3, 9, true), at(1, 2, 2, true)], [Then::Redraw, Then::Void, Then::Void, Then::LastDrawVoids], "victim: one told that another judge follows when the contract is about to be void");
        assert_eq!([at(2, 1, 5, false), at(2, 2, 2, false), at(2, 2, 2, true)], [Then::Redraw, Then::LastDrawLeavesNone, Then::LastDrawLeavesNone]);
        assert_eq!(at(2, 2_048, 9_999, true), Then::NoJudge);
        let mut waits = |phase: u64, seats: usize, size: u64, router: bool| {
            l.status = crate::chain::Status { phase, pending_draw: true, standing: 0, ..l.status.clone() };
            l.seats = (1..=seats).map(|n| seat(n as u8)).collect();
            l.panel.size = size;
            l.panel.router = format!("0x{:040x}", u8::from(router));
            then(&g, &l, Word::AwaitingDraw)
        };
        assert_eq!([waits(1, 1, 5, false), waits(1, 2, 2, true)], [Some(Then::Void), Some(Then::LastDrawVoids)]);
        let live = [waits(2, 1, 3, false), waits(2, 2, 3, false), waits(2, 3, 3, false), waits(2, 3, 3, true)];
        assert_eq!(live, [Some(Then::Redraw), Some(Then::Redraw), Some(Then::LastDrawLeavesNone), Some(Then::LastDrawLeavesNone)], "victim: one who presses the draw for another judge and ends the contract's term instead");
    }

    #[test]
    fn the_nineteen_words_are_the_command_lines() {
        assert_eq!(Word::ALL.len(), 19);
        assert_eq!((Word::ALL[0].word(), Word::ALL[7].word(), Word::ALL[18].word()), ("voided", "noJudge", "active"));
    }
}
