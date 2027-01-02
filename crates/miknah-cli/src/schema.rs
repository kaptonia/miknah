use crate::verbs_own::{Kind, Row, BOOK};

const GOES_THROUGH: [&str; 2] = ["vault-rotate", "vault-lock"];

pub fn passcode_only(verb: &str) -> bool {
    !GOES_THROUGH.contains(&verb) && [crate::verbs_own::SERVING, crate::verbs_own::PAYING].iter().any(|seat| crate::mcptools::WITHHELD.contains(&format!("{seat}-{verb}").as_str()))
}

fn row(seat: &str, verb: &str) -> Option<&'static Row> {
    BOOK.iter().find(|r| r.verb == verb && r.name.strip_suffix(verb) == Some(&format!("{seat}-")))
}

const COMPLAINS: &str = "complaint-write";

fn on(args: &[(String, String)], flag: &str) -> bool {
    args.iter().any(|(k, v)| k == flag && v == "true")
}

pub fn signs(seat: &str, verb: &str, args: &[(String, String)]) -> bool {
    match row(seat, verb).map(|r| r.kind) {
        Some(Kind::Sign | Kind::Send) => on(args, "send"),
        Some(Kind::Write) => verb == COMPLAINS,
        Some(Kind::Post) => true,
        _ => false,
    }
}

pub fn consents(seat: &str, verb: &str) -> bool {
    row(seat, verb).is_some_and(|r| r.kind == Kind::Consent)
}

pub fn writes(seat: &str, verb: &str) -> bool {
    row(seat, verb).is_some_and(|r| matches!(r.kind, Kind::Write | Kind::Consent))
}

pub fn door_takes(seat: &str, verb: &str) -> bool {
    row(seat, verb).is_some_and(|r| r.own.contains(&crate::verbs::HOME_FLAG))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_left_to_people_and_what_signs_are_told_from_the_one_table() {
        let of = |f: &dyn Fn(&str) -> bool| BOOK.iter().filter(|r| f(r.verb) && r.name.starts_with("serving-")).map(|r| r.verb).collect::<Vec<_>>();
        let kept = of(&passcode_only);
        assert_eq!(kept.len(), 21, "{kept:?}");
        assert!(!passcode_only("vault-lock") && !passcode_only("vault-derive") && passcode_only("backup-restore") && passcode_only("payout-set") && passcode_only("fund-set"));
        let send = [("send".to_string(), "true".to_string())];
        assert!(signs("paying", "pay", &send) && !signs("paying", "pay", &[]) && !signs("serving", "pay", &send), "paying is the paying seat's");
        assert!(signs("paying", "complaint-write", &[]) && !signs("paying", "complaint-open", &[]), "victim: one whose assistant signs a complaint in his name unasked");
        assert!(signs("serving", "message-send", &[]) && !signs("serving", "message-list", &[]), "victim: one whose assistant writes to the other side without being asked");
        assert!(!signs("serving", "contract-list", &send) && consents("serving", "face-consent"));
        assert!(writes("serving", "template-new") && !writes("serving", "contract-list"));
        assert!(door_takes("serving", "contract-list") && !door_takes("serving", "terms-hash"));
    }
}
