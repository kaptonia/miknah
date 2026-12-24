use miknah_literals::constants::SIDE_SERVING;
use miknah_terms::derive::Party;

use crate::chain::{Claim, Live, Seat};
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

fn turn(who: Who, acts: &[Name], until: Option<u64>) -> Turn {
    Turn { who, acts: acts.to_vec(), until }
}

fn whose(l: &Live, c: &Claim, me: Party) -> Who {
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

fn may_file(l: &Live, me: Party) -> bool {
    l.types.iter().any(|t| t.claimant == me.number() && !t.filed && !(l.stopped() && l.now.timestamp > l.status.t_stop.saturating_add(t.claim_window)))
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
    if l.stopped() {
        let word = if s.no_judge { Word::NoJudge } else { Word::TermEnded };
        let from = l.types.iter().any(|t| !t.filed).then(|| release_from(l, s.t_stop));
        let owing = me == Party::Paying && period_open(d, l) && !(s.no_judge && past_due(d, l));
        return (word, match (owing, may_file(l, me)) {
            (true, _) => turn(Who::Me, &[Name::Pay], from),
            (_, true) => turn(Who::Me, &[Name::FileClaim], from),
            _ => turn(Who::None, &[], from),
        });
    }
    let due = |w: Word, me_pays: bool| {
        let by = u64::try_from(due_at(d, l, s.settled)).ok();
        (w, if me_pays { turn(Who::Me, &[Name::Pay], by) } else { turn(Who::Other, if may_file(l, me) { &[Name::FileClaim] } else { &[] }, by) })
    };
    if past_due(d, l) {
        return due(Word::Overdue, me == Party::Paying);
    }
    if s.last_set {
        let owing = me == Party::Paying && period_open(d, l);
        return (Word::NoticeGiven, if owing { turn(Who::Me, &[Name::Pay], Some(s.t_stop)) } else { turn(Who::None, &[], Some(s.t_stop)) });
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
    fn the_nineteen_words_are_the_command_lines() {
        assert_eq!(Word::ALL.len(), 19);
        assert_eq!((Word::ALL[0].word(), Word::ALL[7].word(), Word::ALL[18].word()), ("voided", "noJudge", "active"));
    }
}
