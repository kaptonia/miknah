use miknah_claims::outbox::{At, Stuck};
use miknah_claims::recipient::No;

use crate::house::i18n::{t, Key};

pub fn seat_word(seat: &str) -> String {
    match seat {
        "serving" => t(Key::IdSeatAuthor),
        "paying" => t(Key::IdSeatGrantee),
        "judge" => t(Key::PlCands),
        _ => String::new(),
    }
}

pub fn line_word(line: &str) -> String {
    t(if line == miknah_cli::post::JUDGE { Key::PlCands } else { Key::MsgLineAll })
}

pub fn counted(n: u64, one: Key, many: Key) -> String {
    if n == 1 { t(one) } else { crate::fill!(many; n.to_string()) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub words: String,
    pub hard: bool,
    pub resend: bool,
    pub settings: bool,
}

fn said(words: String, hard: bool, resend: bool, settings: bool) -> Option<Said> {
    Some(Said { words, hard, resend, settings })
}

pub fn delivery(state: &str, why: &str, seat: &str) -> Option<Said> {
    let role = seat_word(seat);
    let failed = |cause: String, settings: bool| said(crate::fill!(Key::MsgFailed; cause), true, true, settings);
    match state {
        "delivered" | "received" | "sending" | "waiting" | "" => None,
        "none" => said(format!("{role}{}", t(Key::MsgDNoneResend)), false, true, false),
        "off" | "closed" => said(format!("{role}{}", t(Key::MsgStateClosed)), false, false, false),
        "stopped" => said(t(Key::MsgJudgeSwap), false, false, false),
        "notCurrent" => said(t(Key::MsgDNotCurrent), true, false, false),
        "conflict" => said(t(Key::MsgWhyConflict), true, false, false),
        _ => match why {
            "filesMedia" => failed(t(Key::ErrEMSGFILESMEDIA), true),
            "tooLarge" => failed(t(Key::ErrEMSGTOOLARGE), true),
            "filesTooLarge" => failed(t(Key::MsgDBig), true),
            "filesRefused" => failed(t(Key::MsgDFilesRefused), true),
            "filesDown" => failed(t(Key::ErrEMSGFILESDOWN), true),
            "notMember" => said(crate::fill!(Key::MsgFailed; t(Key::MsgWhyNotMember)), true, false, false),
            "relayRefused" | "authRefused" => failed(crate::fill!(Key::MsgDRelayRefused; role), false),
            _ => failed(crate::fill!(Key::MsgDRelay; role), false),
        },
    }
}

pub fn delivery_line(state: &str, why: &str, mine: &str) -> String {
    let failed = |cause: String| crate::fill!(Key::MsgFailed; cause);
    match state {
        "delivered" => t(Key::MsgDelivered),
        "received" => t(Key::MsgGot),
        "sending" | "" => t(Key::MsgSending),
        "waiting" => t(if mine == miknah_terms::derive::Party::Serving.name() { Key::HideWaitsBuyer } else { Key::HideWaitsSeller }),
        "none" => t(Key::MsgDNoneResend),
        "off" | "closed" => t(Key::MsgStateClosed),
        _ => match why {
            "relayRefused" | "authRefused" => failed(t(Key::ErrEMSGRELAYREFUSED)),
            "relayDown" | "" => failed(t(Key::ErrEMSGRELAYDOWN)),
            w => delivery(state, w, "").map_or_else(|| failed(t(Key::ErrEMSGRELAYDOWN)), |x| x.words),
        },
    }
}

fn key_cause(no: No) -> String {
    t(match no {
        No::NoDocument => Key::MsgWhyNoDocument,
        No::Unread => Key::MsgWhyLedgerUnread,
        No::Gap | No::Fork => Key::MsgWhyLedgerHoles,
        No::None => Key::MsgWhyNoReceiveKey,
        No::OldForm | No::Unusable | No::Broken => Key::MsgWhyKeyUnusable,
    })
}

pub fn evidence(at: At, was: bool) -> Option<Said> {
    let judge = seat_word(miknah_cli::post::JUDGE);
    let failed = |cause: Key, settings: bool| said(crate::fill!(Key::MsgFailed; t(cause)), true, true, settings);
    match at {
        At::Delivered | At::Received if was => said(t(Key::MsgEvRedirected), false, false, false),
        At::Delivered | At::Received | At::Going | At::ByHand | At::Exported => None,
        At::Draw => said(t(Key::DvDrawAuto), true, false, false),
        At::NoJudge => said(t(Key::CdNoJudgeLeft), true, false, false),
        At::Over => said(t(Key::DvOver), true, false, false),
        At::NoKey(no) => said(crate::fill!(Key::MsgEvOn; key_cause(no)), true, true, false),
        At::Stuck(x) => match x {
            Stuck::NotSetUp => said(crate::fill!(Key::MsgDNone; judge), true, false, false),
            Stuck::Closed => said(format!("{judge}{}", t(Key::MsgStateClosed)), true, false, false),
            Stuck::Conflict => said(t(Key::MsgWhyConflict), true, true, false),
            Stuck::Relay => said(crate::fill!(Key::MsgFailed; crate::fill!(Key::MsgDRelay; judge)), true, true, false),
            Stuck::Media => failed(Key::ErrEMSGFILESMEDIA, true),
            Stuck::TooLarge => said(crate::fill!(Key::MsgFailed; t(Key::ErrEMSGTOOLARGE)), true, false, false),
            Stuck::FilesTooLarge => failed(Key::MsgDBig, true),
            Stuck::FilesRefused => failed(Key::MsgDFilesRefused, true),
            Stuck::FilesDown => failed(Key::ErrEMSGFILESDOWN, true),
            Stuck::NotMember => said(t(Key::MsgWhyNotMember), true, false, false),
            Stuck::Reselect => said(t(Key::MsgWhyReselect), true, false, false),
        },
    }
}

pub fn cause(at: At) -> String {
    let words = evidence(at, false).map(|x| x.words).unwrap_or_default();
    let heads = [crate::fill!(Key::MsgFailed; ""), crate::fill!(Key::MsgEvOn; "")];
    heads.iter().find_map(|h| words.strip_prefix(h.as_str())).unwrap_or(&words).to_string()
}

pub fn told(at: At, was: bool) -> String {
    match at {
        At::Delivered if !was => t(Key::MsgEvSent),
        At::Received if !was => t(Key::MsgEvReceived),
        At::Going => t(Key::MsgEvGoing),
        _ => evidence(at, was).map(|x| x.words).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_delivery_state_has_its_words_and_only_a_failure_offers_resend() {
        miknah_vault::testing::fresh();
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        assert!(delivery("delivered", "", "serving").is_none() && delivery("sending", "", "serving").is_none());
        let none = delivery("none", "", "judge").expect("words");
        assert_eq!((none.words.as_str(), none.resend), ("判官未开通 · 对方开通后可重投", true), "victim: a sender with no way to reach a member who set up after the letter went out");
        let down = delivery("failed", "relayDown", "serving").expect("words");
        assert!(down.words.contains("服务方的收件站无法连接") && down.resend && down.hard);
        let media = delivery("failed", "filesMedia", "judge").expect("words");
        assert!(media.settings && media.resend, "a file server that takes only media sends the person to settings");
        assert!(delivery("notCurrent", "", "paying").is_some_and(|x| x.words == "已不是现行钥,未发出" && !x.resend), "victim: one whose letter signed by a key handed over is shown as on its way");
    }

    #[test]
    fn evidence_that_did_not_reach_the_judge_says_which_of_the_reasons_it_was_and_what_can_be_done() {
        miknah_vault::testing::fresh();
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        let mut all: Vec<At> = Stuck::ALL.into_iter().map(At::Stuck).chain(No::ALL.into_iter().map(At::NoKey)).collect();
        all.extend([At::Draw, At::NoJudge, At::Over]);
        let words: Vec<Said> = all.iter().map(|a| evidence(*a, false).unwrap_or_else(|| panic!("{a:?} is not said"))).collect();
        assert!(words.iter().all(|w| w.hard && !w.words.is_empty()), "victim: one who believes the judge has what never arrived");
        let mut distinct: Vec<&str> = words.iter().map(|w| w.words.as_str()).collect();
        distinct.sort_unstable();
        distinct.dedup();
        assert_eq!(distinct.len(), 11 + 5 + 3, "{distinct:?}");
        let of = |x: Stuck| evidence(At::Stuck(x), false).expect("words");
        assert!(of(Stuck::Media).settings && of(Stuck::Media).resend && !of(Stuck::Closed).resend && of(Stuck::NotSetUp).words.contains("开通后自动补送"));
        assert!(evidence(At::Delivered, false).is_none() && evidence(At::Received, true).is_some_and(|w| !w.hard));
        assert_eq!(told(At::Draw, false), "待抽签 · 开席后自动送达");
    }
}
