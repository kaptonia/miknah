use miknah_casepost::outbox::{self as post, Staged, WHY_NO_JUDGE};
use miknah_casepost::refuse;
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

macro_rules! stuck {
    ($($at:ident => $why:expr, $name:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Stuck { $($at,)* }

        impl Stuck {
            pub const ALL: [Stuck; 11] = [$(Stuck::$at,)*];

            pub const fn why(self) -> &'static str {
                match self { $(Stuck::$at => $why,)* }
            }

            const fn name(self) -> Option<&'static str> {
                match self { $(Stuck::$at => $name,)* }
            }
        }
    };
}

stuck! {
    NotSetUp => post::WHY_JUDGE_NOT_SET_UP, None;
    Closed => post::WHY_JUDGE_CLOSED, None;
    Conflict => post::WHY_CONFLICT, None;
    Relay => post::WHY_RELAY_DOWN, None;
    Media => post::WHY_FILES_MEDIA, None;
    TooLarge => post::WHY_TOO_LARGE, None;
    FilesTooLarge => post::WHY_FILES_TOO_LARGE, None;
    FilesRefused => post::WHY_FILES_DOWN, Some(refuse::FILES_REFUSED);
    FilesDown => post::WHY_FILES_DOWN, None;
    NotMember => post::WHY_NOT_MEMBER, None;
    Reselect => post::WHY_RESELECT, None;
}

impl Stuck {
    pub fn read(why: &str, name: &str) -> Option<Stuck> {
        let same = |x: &Stuck| x.why() == why;
        Stuck::ALL.into_iter().find(|x| same(x) && x.name() == Some(name)).or_else(|| Stuck::ALL.into_iter().find(|x| same(x) && x.name().is_none()))
    }

    pub const fn resends(self) -> bool {
        !matches!(self, Stuck::NotSetUp | Stuck::Closed | Stuck::NotMember | Stuck::Reselect)
    }

    pub const fn settings(self) -> bool {
        matches!(self, Stuck::Media | Stuck::FilesTooLarge | Stuck::FilesRefused | Stuck::FilesDown)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Draw,
    Over,
    NoJudge,
    NoKey(No),
    ByHand,
    Exported,
    Going,
    Stuck(Stuck),
    Delivered,
    Received,
}

impl At {
    pub const fn word(self) -> &'static str {
        match self {
            At::Draw => DRAW,
            At::Over | At::NoJudge | At::NoKey(_) => UNSEALED,
            At::ByHand => BY_HAND,
            At::Exported => EXPORTED,
            At::Going | At::Stuck(_) => post::ON,
            At::Delivered => post::DELIVERED,
            At::Received => post::RECEIVED,
        }
    }

    pub const fn why(self) -> Option<&'static str> {
        match self {
            At::Draw | At::Over | At::NoJudge => Some(WHY_NO_JUDGE),
            At::NoKey(no) => Some(no.why()),
            At::Stuck(x) => Some(x.why()),
            At::ByHand | At::Exported | At::Going | At::Delivered | At::Received => None,
        }
    }

    pub const fn why_name(self) -> Option<&'static str> {
        match self {
            At::NoKey(no) => Some(no.word()),
            At::Stuck(x) => x.name(),
            _ => None,
        }
    }

    pub const fn can_seal(self) -> bool {
        matches!(self, At::ByHand | At::Exported | At::Going | At::Stuck(_) | At::Delivered | At::Received)
    }

    pub const fn sent(self) -> bool {
        matches!(self, At::Delivered | At::Received)
    }

    pub fn heard(state: &str, why: &str, why_name: &str) -> Option<At> {
        match state {
            post::DELIVERED => Some(At::Delivered),
            post::RECEIVED => Some(At::Received),
            post::ON => Some(Stuck::read(why, why_name).map_or(At::Going, At::Stuck)),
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

pub struct Post<'a> {
    pub staged: &'a Staged,
    pub judge: Option<&'a str>,
}

impl Post<'_> {
    pub fn at(&self) -> At {
        let s = self.staged;
        let here = self.judge.is_some_and(|j| j.eq_ignore_ascii_case(&s.judge));
        match s.state.as_str() {
            post::DELIVERED if here => At::Delivered,
            post::RECEIVED if here => At::Received,
            post::ON => match No::ALL.into_iter().find(|n| n.why() == s.why && n.word() == s.why_name) {
                Some(no) => At::NoKey(no),
                None => Stuck::read(&s.why, &s.why_name).map_or(At::Going, At::Stuck),
            },
            _ => At::Going,
        }
    }

    fn was(&self) -> Option<String> {
        Some(self.staged.was_judge.clone()).filter(|w| !w.is_empty())
    }
}

pub fn place(l: &Live, key: Option<&Key>, exported: Option<&str>, posted: Option<&Post<'_>>) -> Place {
    let Some(s) = seated(l) else {
        let at = if l.status.no_judge { At::NoJudge } else if l.status.phase == 3 { At::Over } else { At::Draw };
        return Place { at, judge: None, was: exported.map(str::to_string) };
    };
    let was = exported.filter(|j| !j.eq_ignore_ascii_case(&s.judge)).map(str::to_string);
    let here = exported.is_some() && was.is_none();
    let refused = key.and_then(|k| k.as_ref().err());
    let by_post = posted.map(Post::at);
    let at = match (by_post, here, refused) {
        (Some(at), ..) if at.sent() => at,
        (_, true, _) => At::Exported,
        (_, false, Some((no, _))) => At::NoKey(*no),
        (Some(at), ..) => at,
        (None, false, None) => At::ByHand,
    };
    let was = if at.sent() { posted.and_then(Post::was) } else { was };
    Place { at, judge: Some(s.judge), was }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_dossier_is_heard_as_the_same_thing() {
        let all = [At::Draw, At::NoJudge, At::ByHand, At::Exported, At::Going, At::Delivered, At::Received].into_iter().chain(No::ALL.map(At::NoKey)).chain(Stuck::ALL.map(At::Stuck));
        for at in all {
            assert_eq!(At::heard(at.word(), at.why().unwrap_or_default(), at.why_name().unwrap_or_default()), Some(at), "victim: one told a package waits for him where no package can be made");
        }
        assert_eq!(At::heard(NOT_SENT, "", ""), None, "one that never reached the chain is none of these");
    }
}
