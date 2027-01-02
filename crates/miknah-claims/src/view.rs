use miknah_standard::chain::{Claim, Live};
use miknah_standard::state::{self, Who, Word};
use miknah_terms::derive::Party;

pub fn word(l: &Live, c: &Claim) -> Option<Word> {
    let past = state::window_of(l, c).is_some_and(|t| l.now.timestamp > t);
    Some(match c.step {
        1 if past => Word::ResponseOverdue,
        1 => Word::AwaitingResponse,
        2 if past => Word::FollowUpOverdue,
        3 if past => Word::RulingOverdue,
        2 | 3 if l.status.no_judge => Word::NoJudge,
        2 => Word::AwaitingFollowUp,
        3 => Word::AwaitingRuling,
        _ => return None,
    })
}

pub fn who(l: &Live, c: &Claim, me: Party) -> Who {
    match word(l, c) {
        None => Who::None,
        Some(Word::ResponseOverdue | Word::FollowUpOverdue | Word::RulingOverdue | Word::NoJudge) => Who::Anyone,
        Some(_) => state::whose(l, c, me),
    }
}

pub fn mine(l: &Live, c: &Claim, me: Party) -> bool {
    state::claimant(l, c) == me.number()
}
