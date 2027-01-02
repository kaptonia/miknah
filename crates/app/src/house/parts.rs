use miknah_literals::json::Out;

use crate::house::seam;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Contracts,
    Papers,
    Dues,
    Cands,
    Wallet,
    Book,
    Export,
    Queue,
    Alerts,
    Settings,
}

impl Page {
    pub const ALL: [Page; 10] = [Page::Contracts, Page::Papers, Page::Dues, Page::Cands, Page::Wallet, Page::Book, Page::Export, Page::Queue, Page::Alerts, Page::Settings];

    pub const fn name(self) -> &'static str {
        match self {
            Page::Contracts => seam::PAGE_CONTRACTS,
            Page::Papers => seam::PAGE_PAPERS,
            Page::Dues => seam::PAGE_DUES,
            Page::Cands => seam::PAGE_CANDS,
            Page::Wallet => seam::PAGE_WALLET,
            Page::Book => seam::PAGE_BOOK,
            Page::Export => seam::PAGE_EXPORT,
            Page::Queue => seam::PAGE_QUEUE,
            Page::Alerts => seam::PAGE_ALERTS,
            Page::Settings => seam::PAGE_SETTINGS,
        }
    }

    pub fn of(s: &str) -> Option<Option<Page>> {
        if s == seam::PAGE_HOME {
            return Some(None);
        }
        Page::ALL.into_iter().find(|p| p.name() == s).map(Some)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Bad,
    Note,
}

impl Tone {
    pub const ALL: [Tone; 3] = [Tone::Ok, Tone::Bad, Tone::Note];

    pub const fn word(self) -> &'static str {
        match self {
            Tone::Ok => "ok",
            Tone::Bad => "bad",
            Tone::Note => "note",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub tone: Tone,
    pub name: String,
    pub detail: String,
}

impl Said {
    pub fn ok(detail: impl Into<String>) -> Said {
        Said { tone: Tone::Ok, name: "ok".into(), detail: detail.into() }
    }

    pub fn note(detail: impl Into<String>) -> Said {
        Said { tone: Tone::Note, name: "ok".into(), detail: detail.into() }
    }

    pub fn bad(name: &str, detail: impl Into<String>) -> Said {
        Said { tone: Tone::Bad, name: name.to_string(), detail: detail.into() }
    }

    pub fn unread(&self) -> bool {
        use miknah_literals::schema::{class, Exit};
        self.tone == Tone::Bad && class(&self.name) == Exit::Unanswered
    }

    pub fn out(&self) -> Out {
        Out::O(vec![("detail", Out::S(self.detail.clone())), ("name", Out::S(self.name.clone())), ("tone", Out::S(self.tone.word().to_string()))])
    }
}
