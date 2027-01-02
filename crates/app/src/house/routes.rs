use super::{it, Group, Place, Role, Section, Step, HOME};
use crate::lang::Key;
use miknah_ui::icons::Glyph;

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord, Hash)]
pub enum View {
    Contracts,
    Papers,
    Dues,
    Cands,
    Wallet,
    Book,
    Export,
    Queue,
    Alerts,
}

impl View {
    pub const ALL: [View; 9] = [View::Contracts, View::Papers, View::Dues, View::Cands, View::Wallet, View::Book, View::Export, View::Queue, View::Alerts];

    pub fn as_str(self) -> &'static str {
        match self {
            View::Contracts => "Contracts",
            View::Papers => "Offers",
            View::Dues => "Dues",
            View::Cands => "Judges",
            View::Wallet => "Wallet",
            View::Book => "AddressBook",
            View::Export => "Export",
            View::Queue => "Queue",
            View::Alerts => "Notifications",
        }
    }
}

const CONTRACTS: super::Item = it(Place::View(View::Contracts, 0), Key::QueueColContract, Glyph::Receipt);
const BOOK: super::Item = it(Place::View(View::Book, 0), Key::NavAddrbook, Glyph::House(miknah_ui::page_marks::PageMark::People));
const PAPERS: super::Item = it(Place::View(View::Papers, 0), Key::NavOffers, Glyph::Kit);
const DUES: super::Item = it(Place::View(View::Dues, 0), Key::NavDues, Glyph::House(miknah_ui::page_marks::PageMark::Money));
const CANDS: super::Item = it(Place::View(View::Cands, 0), Key::NavCands, Glyph::House(miknah_ui::page_marks::PageMark::Scale));
const WALLET: super::Item = it(Place::View(View::Wallet, 0), Key::TaskWallet, Glyph::Vault);
const EXPORT: super::Item = it(Place::View(View::Export, 0), Key::IdExportGroup, Glyph::House(miknah_ui::page_marks::PageMark::Upload));
const QUEUE: super::Item = it(Place::View(View::Queue, 0), Key::NavQueue, Glyph::Queue);
const ALERTS: super::Item = it(Place::View(View::Alerts, 0), Key::NavAlerts, Glyph::Watch);

pub const AUTHOR: [Group; 1] = [Group { title: None, items: &[HOME, CONTRACTS, PAPERS, CANDS, WALLET, BOOK, EXPORT, QUEUE, ALERTS] }];
pub const GRANTEE: [Group; 1] = [Group { title: None, items: &[HOME, CONTRACTS, PAPERS, DUES, WALLET, BOOK, EXPORT, QUEUE, ALERTS] }];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Own {
    Company,
    Tokens,
    Zikaron,
}

impl Own {
    pub const ALL: [Own; 3] = [Own::Company, Own::Tokens, Own::Zikaron];

    pub const SHOWN: [Own; 2] = [Own::Tokens, Own::Zikaron];

    pub fn key(self) -> Key {
        match self {
            Own::Company => Key::SetCompanyMode,
            Own::Tokens => Key::SetSecTokens,
            Own::Zikaron => Key::SetSecZikaron,
        }
    }

    pub fn glyph(self) -> Glyph {
        match self {
            Own::Company => Glyph::House(miknah_ui::page_marks::PageMark::Building),
            Own::Tokens => Glyph::House(miknah_ui::page_marks::PageMark::Coin),
            Own::Zikaron => Glyph::House(miknah_ui::page_marks::PageMark::Stones),
        }
    }

    pub fn note(self) -> Key {
        self.key()
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Own::Company => "company",
            Own::Tokens => "tokens",
            Own::Zikaron => "zikaron",
        }
    }
}

pub fn sections(all: &[Section], role: Role) -> Vec<Section> {
    let _ = role;
    let own = Own::SHOWN.map(Section::House);
    all.iter().copied().flat_map(|s| if s == Section::About { [&own[..], &[s]].concat() } else { vec![s] }).collect()
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Detail {
    Sent(String),
    Cand(String),
    Member(String, String),
    Lapse(String, String, String),
    Paper(String),
    Claim(String, String),
    Doc(&'static str, String),
    Term(&'static str, String),
    Talks,
}

impl Detail {
    pub fn under(&self, up: &Detail) -> bool {
        match (self, up) {
            (Detail::Member(a, _), Detail::Cand(b)) | (Detail::Claim(a, _), Detail::Paper(b)) => a == b,
            (Detail::Lapse(a, m, _), Detail::Cand(b)) => a == b && m.is_empty(),
            (Detail::Lapse(a, m, _), Detail::Member(b, n)) => a == b && m == n,
            (Detail::Term(kind, id), Detail::Term("contract", up)) => *kind != "contract" && id.starts_with(up.as_str()),
            (Detail::Doc("sent", _), Detail::Doc("batch" | "draft", _)) | (Detail::Doc("draft" | "offer", _), Detail::Doc("imports", _)) => true,
            _ => false,
        }
    }

    pub fn name(&self) -> String {
        match self {
            Detail::Sent(_) => "Sent".to_string(),
            Detail::Cand(_) => "Judge".to_string(),
            Detail::Member(..) => "Member".to_string(),
            Detail::Lapse(..) => "WithoutJudge".to_string(),
            Detail::Paper(_) => "Template".to_string(),
            Detail::Claim(..) => "ClaimType".to_string(),
            Detail::Talks => "Messages".to_string(),
            Detail::Doc(kind, _) => match *kind {
                "draft" => "Draft",
                "offer" => "Offer",
                "sent" => "SentOffer",
                "batch" => "Batch",
                _ => "Imports",
            }
            .to_string(),
            Detail::Term(kind, _) => match *kind {
                "contract" => "Contract",
                "bench" => "Bench",
                "terms" => "Terms",
                "period" => "Period",
                "amend" => "Amendment",
                "file" => "FileClaim",
                _ => "DraftAmendment",
            }
            .to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SeatStep {
    Network,
    Role,
    Tail,
}

impl SeatStep {
    pub fn title(self) -> Key {
        match self {
            SeatStep::Network => Key::SetNetwork,
            SeatStep::Role => Key::FirstRole,
            SeatStep::Tail => Key::SetPayout,
        }
    }

    pub fn on(self, role: Role) -> bool {
        match self {
            SeatStep::Network | SeatStep::Role => true,
            SeatStep::Tail => role == Role::Author,
        }
    }


    pub fn deferrable(self, _role: Role) -> bool {
        match self {
            SeatStep::Network | SeatStep::Role => false,
            SeatStep::Tail => true,
        }
    }

    pub fn opens(self, _role: Role) -> bool {
        matches!(self, SeatStep::Role)
    }
}

impl Step {
    pub fn name(self) -> &'static str {
        match self {
            Step::Pin => "pin",
            Step::Key => "key",
            Step::Own(SeatStep::Network) => "network",
            Step::Own(SeatStep::Role) => "role",
            Step::Own(SeatStep::Tail) => "tail",
            Step::Backup => "backup",
        }
    }

    pub fn title_for(self, _role: Role) -> Key {
        self.title()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SeatDone {
    pub network: bool,
    pub role: bool,
    pub tail: bool,
    pub on: Role,
}

impl SeatDone {
    pub fn of(shell: &crate::shell::Shell) -> SeatDone {
        SeatDone { network: (shell.desk.ready.seat && !shell.desk.net_due) || shell.desk.wiz_chain_done, role: shell.desk.ready.seat, tail: shell.desk.ready.tail, on: shell.settings.role }
    }

    pub fn done(&self, s: SeatStep) -> bool {
        match s {
            SeatStep::Network => self.network,
            SeatStep::Role => self.role,
            SeatStep::Tail => self.tail,
        }
    }

    pub fn gate(&self, want: Step) -> Option<Step> {
        match want {
            Step::Own(s) if !s.on(self.on) => Some(Step::Backup),
            Step::Own(SeatStep::Tail) if !self.role => Some(Step::Own(SeatStep::Role)),
            _ => None,
        }
    }

    pub fn wants_wizard(&self, _role: Role) -> bool {
        !self.role
    }
}

#[cfg(test)]
mod shown_tests {
    use super::*;

    #[test]
    fn only_what_has_a_page_is_listed() {
        for role in [Role::Author, Role::Grantee] {
            let names: Vec<&str> = sections(&Section::ALL, role).iter().map(|s| s.as_str()).collect();
            assert_eq!(names, ["general", "look", "identity", "network", "notify", "data", "cli", "tokens", "zikaron", "about"], "{role:?}");
        }
        assert_eq!((AUTHOR[0].items.len(), GRANTEE[0].items.len()), (View::ALL.len(), View::ALL.len()), "a paying seat has no directory of its own, and a serving seat owes no dues");
    }
}
