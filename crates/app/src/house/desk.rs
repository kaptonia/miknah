use std::collections::VecDeque;
use std::sync::atomic::AtomicUsize;
use std::sync::Arc;

use crate::house::shell::Seat;
use crate::task::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Page,
    Sheet(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flying {
    pub site: Site,
    pub act: bool,
    pub shown: bool,
    pub word: crate::house::i18n::Key,
}

pub struct DoorLocal {
    pub answer: std::sync::mpsc::Sender<miknah_cli::door::Reply>,
    pub asked: miknah_cli::deskport::Asked,
    pub kind: Kind,
    pub since: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Consent {
    pub identity: String,
    pub role: Option<usize>,
    pub pin: crate::secret::Secret,
    pub text: Option<String>,
    pub trouble: Option<crate::fault::Fault>,
}

pub struct Desk {
    pub post_listener: Option<crate::house::post::listen::Listener>,
    pub sh: crate::house::shell::Shell,
    pub tr: crate::house::steps::Trace,
    pub data: String,
    pub addr: String,
    pub addr_seat: Option<Seat>,
    pub session: miknah_vault::session::Session,
    pub clock: Option<u64>,
    pub door_held: VecDeque<crate::house::approve::Held>,
    pub door_cleared: bool,
    pub door_told: Vec<crate::house::approve::Told>,
    pub door_lines: VecDeque<crate::house::shell::Toast>,
    pub door_local: Option<DoorLocal>,
    pub first: Option<crate::house::first::First>,
    pub ready: crate::house::first::Ready,
    pub wizard_due: bool,
    pub wizard_asked: bool,
    pub wizard_up: Option<&'static str>,
    pub net_due: bool,
    pub wiz_role: Option<Seat>,
    pub wiz_chain: Option<miknah_vault::chains::Ground>,
    pub wiz_chain_done: bool,
    pub wiz_test: bool,
    pub wiz_custom: bool,
    pub new_chain: Option<u64>,
    pub new_test: Option<bool>,
    pub new_landing: Option<miknah_vault::onboard::Landing>,
    pub nodes_touched: Vec<u64>,
    pub chain_at: Arc<AtomicUsize>,
    pub pending: VecDeque<crate::house::openurl::Arrived>,
    pub consent: Option<Consent>,
    pub flying: Vec<(Kind, Flying)>,
    pub stops: Vec<(Kind, Option<String>, Arc<miknah_cli::stop::Stop>)>,
    pub sheets_left: Vec<Kind>,
    pub sheet_top: Option<String>,
    pub again: Option<crate::house::refresh::Cause>,
    pub role_landed: Option<String>,
    pub goto: Option<Option<crate::house::parts::Page>>,
    pub goto_section: Option<crate::nav::Section>,
    pub sync_asked: bool,
    pub sync_said_at: Option<u64>,
    pub sync_done_at: Option<u64>,
    pub reads_all: bool,
    pub measure_owed: bool,
    pub focused: bool,
    pub first_until: Option<std::time::Instant>,
    pub layered: bool,
    pub close_asked: bool,
    pub notices: crate::house::notice::log::Notices,
    pub rows_gen: u64,
    pub acting: Option<crate::house::action::Action>,
    pub held: crate::house::ours::Held,
    pub book_q: String,
    pub book_form: Option<crate::house::addrbook::Form>,
    pub book_bad: Option<(String, String, String)>,
}

impl Default for Desk {
    fn default() -> Self {
        Desk {
            sh: Default::default(),
            tr: Default::default(),
            data: String::new(),
            addr: String::new(),
            addr_seat: None,
            session: miknah_vault::session::Session::locked(""),
            clock: None,
            door_held: VecDeque::new(),
            door_cleared: false,
            door_told: Vec::new(),
            door_lines: VecDeque::new(),
            door_local: None,
            first: None,
            ready: Default::default(),
            wizard_due: false,
            wizard_asked: false,
            wizard_up: None,
            net_due: false,
            wiz_role: None,
            wiz_chain: None,
            wiz_chain_done: false,
            wiz_test: false,
            wiz_custom: false,
            new_chain: None,
            new_test: None,
            new_landing: None,
            nodes_touched: Vec::new(),
            chain_at: Arc::new(AtomicUsize::new(0)),
            pending: VecDeque::new(),
            consent: None,
            flying: Vec::new(),
            stops: Vec::new(),
            sheets_left: Vec::new(),
            sheet_top: None,
            again: None,
            role_landed: None,
            goto: None,
            goto_section: None,
            sync_asked: false,
            sync_said_at: None,
            sync_done_at: None,
            reads_all: false,
            measure_owed: false,
            focused: true,
            first_until: None,
            layered: false,
            close_asked: false,
            notices: Default::default(),
            rows_gen: 0,
            acting: None,
            held: Default::default(),
            book_q: String::new(),
            book_form: None,
            book_bad: None,
            post_listener: None,
        }
    }
}

impl Desk {
    pub fn seat(&self) -> Seat {
        self.sh.seat()
    }

    pub fn flying(&self, k: Kind) -> Option<Flying> {
        self.flying.iter().find(|(x, _)| *x == k).map(|(_, f)| *f)
    }

    pub fn flush(&mut self) {
        if !self.data.is_empty() {
            let _ = self.tr.save(&self.data);
        }
    }

    pub fn pace_now(&self) -> u64 {
        self.clock.unwrap_or_else(wall_now)
    }

    pub fn now(&self) -> u64 {
        self.pace_now()
    }

    pub fn busy_said(&mut self) {
        self.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head: crate::house::i18n::t(crate::house::i18n::Key::ErrBusy), next: String::new(), detail: None });
    }
}

pub fn wall_now() -> u64 {
    crate::house::now_secs()
}
