use std::path::Path;

use miknah_file::read::{Document, Kind};
use miknah_file::refusal::Refusal;
use miknah_file::texts::Text;
use miknah_link::action::Release;
use miknah_link::receipt::Receipt;
use miknah_literals::literals as lit;
use miknah_terms::derive::Party;
use miknah_terms::doc::Terms;
use miknah_terms::form::is_zero_hex;

pub const AT_ONCE: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum To {
    Draft,
    Offer,
    Contract,
    Amendment,
    Receipt,
}

impl To {
    pub const ALL: [To; 5] = [To::Draft, To::Offer, To::Contract, To::Amendment, To::Receipt];

    pub const fn verb(self) -> &'static str {
        match self {
            To::Draft => "draft-import",
            To::Offer => "offer-import",
            To::Contract => "contract-import",
            To::Amendment => "amend-import",
            To::Receipt => "receipt-paste",
        }
    }

    pub const fn flag(self) -> &'static str {
        match self {
            To::Receipt => "receipt",
            _ => "file",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    Refused(Refusal),
    Backup,
    OtherSeat(Kind, Party),
    Names(Kind, String),
    NotParty(String),
    ByCommandLine(&'static str),
    ContractLink,
    Stranger,
}

pub struct Here<'a> {
    pub party: Party,
    pub keys: &'a [String],
}

impl Here<'_> {
    fn mine(&self, key: &str) -> bool {
        self.keys.iter().any(|k| k.eq_ignore_ascii_case(key))
    }
}

pub fn is_backup(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(lit::BACKUP_SUFFIX)
}

pub fn file(path: &Path) -> Result<(Document, u64), No> {
    crate::mark::mark(crate::mark::FEATURE);
    if path.file_name().and_then(|n| n.to_str()).is_some_and(is_backup) {
        return Err(No::Backup);
    }
    match miknah_file::read::open(path) {
        Ok(o) => Ok((o.document, o.bytes.len() as u64)),
        Err(Refusal::Instead("backup")) => Err(No::Backup),
        Err(r) => Err(No::Refused(r)),
    }
}

pub fn route(d: &Document, here: &Here<'_>) -> Result<To, No> {
    let named = |t: &Terms| (!is_zero_hex(&t.paying_key)).then(|| t.paying_key.clone());
    match d {
        Document::Payload(p) if p.terms.is_draft() => match here.party {
            _ if here.party == Party::Paying && p.terms.names_paying() && here.mine(&p.terms.paying_key) => Ok(To::Draft),
            Party::Paying => Err(No::OtherSeat(Kind::Draft, Party::Serving)),
            Party::Serving if here.mine(&p.terms.serving_key) => Ok(To::Draft),
            Party::Serving => Err(No::Names(Kind::Draft, p.terms.serving_key.clone())),
        },
        Document::Payload(p) => match (here.party, named(&p.terms)) {
            (Party::Serving, _) => Err(No::OtherSeat(Kind::Offer, Party::Paying)),
            (Party::Paying, Some(k)) if !here.mine(&k) => Err(No::Names(Kind::Offer, k)),
            (Party::Paying, _) => Ok(To::Offer),
        },
        Document::Pack(k) => {
            let (own, other) = if here.party == Party::Serving { (&k.payload.terms.serving_key, &k.receipt.paying_key) } else { (&k.receipt.paying_key, &k.payload.terms.serving_key) };
            if here.mine(own) {
                Ok(To::Contract)
            } else if here.mine(other) {
                Err(No::OtherSeat(Kind::Pack, if here.party == Party::Serving { Party::Paying } else { Party::Serving }))
            } else {
                Err(No::NotParty(own.clone()))
            }
        }
        Document::Amendment(_) => Ok(To::Amendment),
    }
}

#[derive(Clone, Debug)]
pub enum Came {
    Receipt(Receipt),
    Release(Release),
}

pub fn text(said: &str) -> Result<Came, No> {
    crate::mark::mark(crate::mark::FEATURE);
    let said = said.trim();
    match miknah_file::texts::read(said) {
        Ok(Text::Receipt(r)) => Ok(Came::Receipt(r)),
        Ok(Text::Release(r)) => Ok(Came::Release(r)),
        Ok(Text::Settle(_)) => Err(No::ByCommandLine("settle")),
        Err(Refusal::IsContract) => Err(No::ContractLink),
        Err(_) if !ours(said) => Err(No::Stranger),
        Err(r) => Err(No::Refused(r)),
    }
}

pub fn ours(said: &str) -> bool {
    let said = said.trim_start();
    said.starts_with(lit::URL_SCHEME) && said[lit::URL_SCHEME.len()..].starts_with(['-', ':'])
}

pub fn other_side(d: &Document, party: Party) -> Option<String> {
    let (serving, paying) = match d {
        Document::Payload(p) => (&p.terms.serving_key, &p.terms.paying_key),
        Document::Pack(k) => (&k.payload.terms.serving_key, &k.receipt.paying_key),
        Document::Amendment(_) => return None,
    };
    Some(if party == Party::Serving { paying } else { serving }).filter(|k| !is_zero_hex(k)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_goes_to_the_paper_it_answers_or_says_where_it_is_answered() {
        assert_eq!(text("hello").err(), Some(No::Stranger));
        assert_eq!(text(" miknah://contract?c=1&i=0x00 ").err(), Some(No::ContractLink));
        assert_eq!(text("miknah-offer:abc").err(), Some(No::Refused(Refusal::ByFile)), "victim: one told his paper is broken when it only travels as a file");
        assert!(matches!(text("miknah-receipt:abc").err(), Some(No::Refused(_))));
        assert!(ours("miknah-receipt:x") && ours("miknah://x") && !ours("miknahs") && !ours("see miknah-receipt:x"));
    }

    #[test]
    fn a_backup_is_known_by_its_name_before_it_is_opened() {
        assert_eq!(file(Path::new("/nowhere/one.miknah-backup")).err(), Some(No::Backup));
        assert!(matches!(file(Path::new("/nowhere/one.miknah")).err(), Some(No::Refused(Refusal::Unreadable(_)))));
    }

    #[test]
    fn none_of_the_places_signs_pays_or_activates() {
        assert!(To::ALL.iter().all(|t| t.verb().ends_with("-import") || t.verb() == "receipt-paste"));
    }
}
