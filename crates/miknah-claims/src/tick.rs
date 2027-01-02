use miknah_standard::chain::{Claim, Live};
use miknah_standard::gate::Act;
use miknah_standard::ladder::{self, Ending};
use miknah_standard::order::Deal;
use miknah_standard::state::{self, Word};

use crate::mark::{mark, CLAIMS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Seat,
    Claim(u64),
}

pub fn by(l: &Live, i: usize) -> Option<By> {
    let c = l.claims.get(i)?;
    match crate::view::word(l, c)? {
        Word::RulingOverdue => Some(By::Seat),
        Word::ResponseOverdue | Word::FollowUpOverdue | Word::NoJudge => Some(By::Claim(i as u64)),
        _ => None,
    }
}

pub fn advance(claim: u64) -> Act {
    Act::AdvanceClaim { claim }
}

pub fn ending(d: &Deal, l: &Live, c: &Claim) -> Option<Ending> {
    mark(CLAIMS);
    ladder::ending(d, l, c)
}

pub fn lapses_unpaid(d: &Deal, l: &Live, c: &Claim) -> bool {
    let half = c.follow_by.saturating_sub(d.offer().follow_up_window / 2);
    let unpaid = usize::try_from(c.ctype).ok().and_then(|t| l.types.get(t)).and_then(|t| t.ladder.get(usize::try_from(c.rung).ok()?)).is_some_and(|g| g.unpaid_bps != 0);
    c.step == 2 && unpaid && !l.status.no_judge && (half..=c.follow_by).contains(&l.now.timestamp)
}

pub fn pressing<'a>(l: &'a Live, word: Word, until: Option<u64>) -> Option<(usize, &'a Claim)> {
    let hit = |(_, c): &(usize, &Claim)| crate::view::word(l, c) == Some(word) && (until.is_none() || state::window_of(l, c) == until);
    l.claims.iter().enumerate().find(hit)
}
