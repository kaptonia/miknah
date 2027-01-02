use miknah_casepost::hexs;
use miknah_casepost::hidden::{Before, Hide, Of, Pairs, StandIn};
use miknah_casepost::post::Book;
use miknah_literals::json::Out;
use miknah_literals::misuse::{lang, Lang};
use miknah_vault::lang::{both_of, t, Key};

use super::facts::Facts;
use crate::answer::s;

pub fn word(k: Key) -> String {
    let w = both_of(|| t(k));
    if lang() == Lang::En { w.en } else { w.zh }
}

pub const fn of_kind(file: bool) -> Of {
    if file { Of::File } else { Of::Message }
}

pub fn says(of: Of) -> String {
    word(match of {
        Of::Address => Key::HideSentAddress,
        Of::File => Key::HideSentFile,
        Of::Message => Key::HideSentText,
    })
}

pub fn hide(of: Of) -> Hide {
    let before = if lang() == Lang::En { Before::default() } else { Before { sign: format!("{}({})", says(of), word(Key::HideOn)), print: word(Key::HidePrint) } };
    Hide { of, before }
}

pub fn pairs(b: &Book, f: Option<&Facts>) -> Pairs {
    let mine: Vec<&str> = b.entries.iter().filter(|e| e.mine).map(|e| e.from.as_str()).collect();
    Pairs::of(b, &|a| mine.contains(&a) || f.is_some_and(|f| !matches!(f.seat_of(a), "" | super::JUDGE)))
}

pub fn out(x: &StandIn) -> Out {
    Out::O(vec![("content", Out::B(x.content.is_some())), ("fingerprint", s(hexs::lower(&x.mark.print))), ("of", s(x.mark.of.word()))])
}

pub fn alone(x: &StandIn) -> String {
    format!("{} \u{b7} {}", says(x.mark.of), word(Key::HideNotCome))
}
