use miknah_casepost::outbox::{WHY_JUDGE_KEY_UNUSABLE, WHY_JUDGE_LEDGER_HOLES, WHY_JUDGE_LEDGER_UNREAD, WHY_JUDGE_NO_DOCUMENT, WHY_NO_RECEIVE_KEY};
use miknah_cands::fault::Absent;
use miknah_chain::Net;
use miknah_evidence::recipients::{self, Binding, Pick, Refused};
use miknah_scan::ledger::Ledger;

macro_rules! words {
    ($($at:ident => $word:literal, $why:expr;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum No { $($at,)* }

        impl No {
            pub const ALL: [No; 8] = [$(No::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(No::$at => $word,)* }
            }

            pub const fn why(self) -> &'static str {
                match self { $(No::$at => $why,)* }
            }
        }
    };
}

words! {
    Unread => "unread", WHY_JUDGE_LEDGER_UNREAD;
    NoDocument => "noDocument", WHY_JUDGE_NO_DOCUMENT;
    None => "none", WHY_NO_RECEIVE_KEY;
    OldForm => "oldForm", WHY_JUDGE_KEY_UNUSABLE;
    Unusable => "unusable", WHY_JUDGE_KEY_UNUSABLE;
    Fork => "fork", WHY_JUDGE_LEDGER_HOLES;
    Gap => "gap", WHY_JUDGE_LEDGER_HOLES;
    Broken => "broken", WHY_JUDGE_LEDGER_HOLES;
}

pub type Key = Result<Binding, (No, String)>;

pub fn of(p: Pick) -> Key {
    match p {
        Pick::Unread => Err((No::Unread, String::new())),
        Pick::None => Err((No::None, String::new())),
        Pick::Candidates { reason, list, .. } => {
            let no = match reason.name() {
                "fork" => No::Fork,
                "gap" => No::Gap,
                _ => No::Broken,
            };
            Err((no, list.len().to_string()))
        }
        Pick::One(b) => match recipients::usable(b.recipient()) {
            Ok(()) => Ok(b),
            Err(r) if r == Refused::RecipientForm => Err((No::OldForm, r.name().to_string())),
            Err(r) => Err((No::Unusable, r.name().to_string())),
        },
    }
}

pub fn in_ledger(l: &Ledger) -> Key {
    let input = l.audit_input().and_then(|b| miknah_galeed::canon::read(&b).ok());
    of(input.map_or(Pick::Unread, |v| recipients::pick(&v)))
}

pub fn whole(net: &Net, kin: &[Net], at: u64, judge: &str) -> Result<Ledger, (No, String)> {
    crate::mark::mark(crate::mark::FEATURE);
    let doc = miknah_cands::judge::document(net, at, judge).map_err(|a| match a {
        Absent::NoDocument | Absent::Succeeded { .. } | Absent::Retired => (No::NoDocument, a.name().to_string()),
        a => (No::Unread, format!("{}:{}", a.name(), a.detail())),
    })?;
    miknah_cands::judge::whole(net, kin, at, &doc.root, &doc.basis).map_err(|e| (No::Unread, e))
}

pub fn read(net: &Net, kin: &[Net], at: u64, judge: &str) -> Key {
    let l = whole(net, kin, at, judge)?;
    if let Some(chain) = l.unread.first() {
        return Err((No::Unread, format!("unread:{chain}")));
    }
    in_ledger(&l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_a_judge_cannot_be_sealed_to_has_its_own_word_and_a_place_in_the_delivery_list() {
        let mut words: Vec<&str> = No::ALL.iter().map(|n| n.word()).collect();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), No::ALL.len(), "victim: one told the judge has no key when the ledger was not read");
        assert!(No::ALL.iter().all(|n| miknah_casepost::outbox::JUDGE_WHYS.contains(&n.why())));
        assert_eq!((of(Pick::Unread).unwrap_err().0, of(Pick::None).unwrap_err().0), (No::Unread, No::None));
    }
}
