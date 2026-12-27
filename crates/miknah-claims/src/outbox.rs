use miknah_casepost::outbox::WHY_NO_JUDGE;
use miknah_standard::chain::Live;

use crate::recipient::{Key, No};

pub const DRAW: &str = "draw";
pub const BY_HAND: &str = "byHand";
pub const EXPORTED: &str = "exported";
pub const UNSEALED: &str = "unsealed";
pub const NOT_SENT: &str = "notSent";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    pub judge: String,
    pub accepted: bool,
}

pub fn seated(l: &Live) -> Option<Seated> {
    let s = l.standing_seat().filter(|_| !l.status.pending_draw && !l.status.no_judge)?;
    Some(Seated { judge: s.judge.to_ascii_lowercase(), accepted: s.accepted != 0 })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Draw,
    Over,
    NoJudge,
    NoKey(No),
    ByHand,
    Exported,
}

impl At {
    pub const fn word(self) -> &'static str {
        match self {
            At::Draw => DRAW,
            At::Over | At::NoJudge | At::NoKey(_) => UNSEALED,
            At::ByHand => BY_HAND,
            At::Exported => EXPORTED,
        }
    }

    pub const fn why(self) -> Option<&'static str> {
        match self {
            At::Draw | At::Over | At::NoJudge => Some(WHY_NO_JUDGE),
            At::NoKey(no) => Some(no.why()),
            At::ByHand | At::Exported => None,
        }
    }

    pub const fn why_name(self) -> Option<&'static str> {
        match self {
            At::NoKey(no) => Some(no.word()),
            _ => None,
        }
    }

    pub const fn can_seal(self) -> bool {
        matches!(self, At::ByHand | At::Exported)
    }

    pub fn heard(state: &str, why_name: &str) -> Option<At> {
        match state {
            DRAW => Some(At::Draw),
            BY_HAND => Some(At::ByHand),
            EXPORTED => Some(At::Exported),
            UNSEALED => Some(No::ALL.into_iter().find(|n| n.word() == why_name).map_or(At::NoJudge, At::NoKey)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub at: At,
    pub judge: Option<String>,
    pub was: Option<String>,
}

pub fn place(l: &Live, key: Option<&Key>, exported: Option<&str>) -> Place {
    let Some(s) = seated(l) else {
        let at = if l.status.no_judge { At::NoJudge } else if l.status.phase == 3 { At::Over } else { At::Draw };
        return Place { at, judge: None, was: exported.map(str::to_string) };
    };
    let was = exported.filter(|j| !j.eq_ignore_ascii_case(&s.judge)).map(str::to_string);
    let here = exported.is_some() && was.is_none();
    let refused = key.and_then(|k| k.as_ref().err());
    let at = match (here, refused) {
        (true, _) => At::Exported,
        (false, Some((no, _))) => At::NoKey(*no),
        (false, None) => At::ByHand,
    };
    Place { at, judge: Some(s.judge), was }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_dossier_is_heard_as_the_same_thing() {
        let all = [At::Draw, At::NoJudge, At::ByHand, At::Exported].into_iter().chain(No::ALL.map(At::NoKey));
        for at in all {
            assert_eq!(At::heard(at.word(), at.why_name().unwrap_or_default()), Some(at), "victim: one told a package waits for him where no package can be made");
        }
        assert_eq!(At::heard(NOT_SENT, ""), None, "one that never reached the chain is none of these");
    }
}
