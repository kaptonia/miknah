use crate::house::parts::{Page, Tone};
use crate::house::seam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Serving,
    Paying,
}

impl Seat {
    pub const ALL: [Seat; 2] = [Seat::Serving, Seat::Paying];

    pub const fn name(self) -> &'static str {
        match self {
            Seat::Serving => miknah_cli::verbs_own::SERVING,
            Seat::Paying => miknah_cli::verbs_own::PAYING,
        }
    }

    pub fn of(s: &str) -> Option<Seat> {
        Seat::ALL.into_iter().find(|x| x.name() == s)
    }

    pub const fn store(self) -> miknah_store::vault::Seat {
        match self {
            Seat::Serving => miknah_store::vault::Seat::Serving,
            Seat::Paying => miknah_store::vault::Seat::Paying,
        }
    }

    pub const fn of_store(s: miknah_store::vault::Seat) -> Seat {
        match s {
            miknah_store::vault::Seat::Serving => Seat::Serving,
            miknah_store::vault::Seat::Paying => Seat::Paying,
        }
    }
}

pub fn current_key(data: &str, seat: Seat) -> Result<String, String> {
    miknah_vault::accounts::who(data, seat.store()).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub tone: Tone,
    pub head: String,
    pub next: String,
    pub detail: Option<String>,
}

impl Toast {
    pub fn refused(s: &crate::house::parts::Said) -> Toast {
        Toast { tone: Tone::Bad, head: crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail), next: String::new(), detail: Some(format!("{} \u{b7} {}", s.name, s.detail)) }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Table {
    #[default]
    Unread,
    Unset,
    Unreadable,
    Bad,
    Ready,
    WrongChain,
}

impl Table {
    pub const ALL: [Table; 6] = [Table::Unread, Table::Unset, Table::Unreadable, Table::Bad, Table::Ready, Table::WrongChain];

    pub const fn name(self) -> &'static str {
        match self {
            Table::Unread => "unread",
            Table::Unset => "unset",
            Table::Unreadable => "unreadable",
            Table::Bad => "bad",
            Table::Ready => "ready",
            Table::WrongChain => "wrong-chain",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct On {
    pub chain: u64,
    pub table: Table,
    pub nodes: usize,
    pub block: Option<u64>,
    pub agreement: Option<String>,
    pub read_at: Option<u64>,
    pub failed: Option<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct Shell {
    seat: Seat,
    page: Option<Page>,
    pub toasts: Vec<Toast>,
    pub toast_bumps: u64,
    pub clock: u64,
    pub toast_at: u64,
    pub last_input: u64,
    pub on: Vec<On>,
    pub taken: Vec<(&'static str, usize)>,
    pub words: Vec<(String, bool, String)>,
    pub queue: Option<crate::house::queue::View>,
    pub refreshes: Vec<crate::house::refresh::Seen>,
    pub refresh_at: Option<u64>,
    pub refresh_every: u64,
    pub win: Option<miknah_literals::json::Out>,
}

impl Default for Shell {
    fn default() -> Self {
        Shell {
            seat: Seat::Serving,
            page: None,
            toasts: Vec::new(),
            toast_bumps: 0,
            clock: 0,
            toast_at: 0,
            last_input: 0,
            on: Vec::new(),
            taken: Vec::new(),
            words: Vec::new(),
            queue: None,
            refreshes: Vec::new(),
            refresh_at: None,
            refresh_every: miknah_literals::constants::READ_REFRESH_SECS,
            win: None,
        }
    }
}

fn titled(t: Toast) -> Toast {
    if !t.head.trim().is_empty() {
        return t;
    }
    use crate::house::i18n::{get, Key};
    let lang = crate::lang::lang();
    let head = t.detail.as_deref().and_then(|n| crate::house::refusal::what(lang, n)).unwrap_or_else(|| get(lang, if t.tone == Tone::Bad { Key::FirstFailed } else { Key::Done }).0);
    Toast { head, ..t }
}

impl Shell {
    pub fn seat(&self) -> Seat {
        self.seat
    }

    pub fn page(&self) -> Option<Page> {
        self.page
    }

    pub fn set_seat(&mut self, s: Seat) {
        self.seat = s;
    }

    pub fn set_page(&mut self, p: Option<Page>) {
        self.page = p;
    }

    pub fn on(&self, chain: u64) -> Option<&On> {
        self.on.iter().find(|o| o.chain == chain)
    }

    pub fn on_mut(&mut self, chain: u64) -> &mut On {
        let i = self.on.iter().position(|o| o.chain == chain).unwrap_or_else(|| {
            self.on.push(On { chain, ..On::default() });
            self.on.len() - 1
        });
        &mut self.on[i]
    }

    pub fn chains_are(&mut self, chains: &[u64]) {
        self.on.retain(|o| chains.contains(&o.chain));
        for c in chains {
            let _ = self.on_mut(*c);
        }
        self.on.sort_by_key(|o| chains.iter().position(|c| *c == o.chain).unwrap_or(usize::MAX));
    }

    pub fn table_on(&self, chain: u64) -> Table {
        self.on(chain).map_or(Table::Unread, |o| o.table)
    }

    pub fn failed_any(&self) -> Option<&On> {
        self.on.iter().find(|o| o.failed.is_some())
    }

    pub fn read_at(&self) -> Option<u64> {
        self.on.iter().filter_map(|o| o.read_at).max()
    }

    pub fn lock_reads(&mut self) {
        self.on.clear();
        self.queue = None;
    }

    pub fn toast(&mut self, t: Toast) {
        let t = titled(t);
        if self.toasts.first().is_some_and(|x| x.head == t.head && x.next == t.next) {
            if t.tone != Tone::Bad {
                self.toast_bumps = self.toast_bumps.saturating_add(1);
                self.toast_at = self.clock;
            }
            return;
        }
        self.toasts = vec![t];
        self.toast_bumps = 0;
        self.toast_at = self.clock;
    }

    pub fn toast_done(&mut self) {
        self.toasts.clear();
        self.toast_bumps = 0;
    }

    pub fn at(&mut self, now: u64) {
        self.clock = now;
        let secs = |t: &Toast| if t.tone == Tone::Bad { miknah_ui::metrics::TOAST_BAD_LIFE_SECONDS } else { miknah_ui::metrics::TOAST_LIFE_SECONDS };
        let life = |t: &Toast| std::time::Duration::from_secs_f64(secs(t)).as_millis() as u64;
        if self.toasts.first().is_some_and(|t| now.saturating_sub(self.toast_at) >= life(t)) {
            self.toast_done();
        }
    }

    pub fn rows(&self) -> Vec<(&'static str, miknah_literals::json::Out)> {
        use miknah_literals::json::Out;
        let s = |x: &str| Out::S(x.to_string());
        let mut m = vec![
            ("page", s(self.page.map_or(seam::PAGE_HOME, Page::name))),
            ("seat", s(self.seat.name())),
            ("taken", Out::A(self.taken.iter().map(|(k, n)| Out::O(vec![("bytes", Out::N(*n as u64)), ("kind", s(k))])).collect())),
            ("words", Out::A(self.words.iter().map(|(k, got, t)| Out::O(vec![("got", Out::B(*got)), ("key", s(k)), ("text", s(t))])).collect())),
            ("refreshes", Out::A(self.refreshes.iter().map(crate::house::refresh::Seen::row).collect())),
            (
                "chains",
                Out::A(
                    self.on
                        .iter()
                        .map(|o| {
                            let mut m = vec![("chain", Out::N(o.chain)), ("nodes", Out::N(o.nodes as u64)), ("table", s(o.table.name()))];
                            m.extend(o.block.map(|b| ("block", Out::N(b))));
                            m.extend(o.read_at.map(|b| ("readAt", Out::N(b))));
                            m.extend(o.agreement.as_deref().map(|a| ("agreement", s(a))));
                            m.extend(o.failed.as_ref().map(|(n, d)| ("failed", Out::O(vec![("detail", s(d)), ("name", s(n))]))));
                            Out::O(m)
                        })
                        .collect(),
                ),
            ),
            (
                "toasts",
                Out::A(
                    self.toasts
                        .iter()
                        .map(|t| Out::O(vec![("detail", t.detail.as_deref().map_or(Out::Null, s)), ("head", s(&t.head)), ("next", s(&t.next)), ("tone", s(t.tone.word()))]))
                        .collect(),
                ),
            ),
        ];
        if let Some(q) = &self.queue {
            m.push(("queue", q.out()));
        }
        if let Some(w) = &self.win {
            m.push(("win", w.clone()));
        }
        m
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Write {
    Vault,
    Local,
    Chain(u64),
}

pub struct Stand {
    pub locked: bool,
    pub writer: Option<miknah_store::lock::Mode>,
    pub mark_unread: bool,
    pub unheld: bool,
    pub has_key: bool,
}

pub fn write_block(s: &Stand, table: Table, w: Write) -> Option<&'static str> {
    use miknah_store::lock::Mode;
    if s.locked {
        return Some("write.locked");
    }
    if s.unheld {
        return Some("write.unheld");
    }
    match s.writer {
        Some(Mode::OtherMachine) if s.mark_unread => return Some("write.markUnread"),
        Some(Mode::OtherMachine) => return Some("write.otherMachine"),
        Some(Mode::Reader) => return Some("write.reader"),
        _ => {}
    }
    if w == Write::Vault {
        return None;
    }
    if !s.has_key {
        return Some("write.noKey");
    }
    match (w, table) {
        (Write::Chain(_), Table::Unset) => Some("write.noChain"),
        (Write::Chain(_), Table::Unreadable | Table::Unread) => Some("write.unread"),
        (Write::Chain(_), Table::Bad) => Some("write.badChain"),
        (Write::Chain(_), Table::WrongChain) => Some("write.wrongChain"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_store::lock::Mode;

    fn stand() -> Stand {
        Stand { locked: false, writer: Some(Mode::Writer), mark_unread: false, unheld: false, has_key: true }
    }

    #[test]
    fn one_place_answers_why_nothing_can_be_written_here() {
        let say = |s: Stand, t: Table, w: Write| write_block(&s, t, w);
        assert_eq!(say(stand(), Table::Ready, Write::Chain(1)), None);
        assert_eq!(say(Stand { locked: true, writer: Some(Mode::OtherMachine), ..stand() }, Table::Ready, Write::Local), Some("write.locked"));
        assert_eq!(say(Stand { writer: Some(Mode::Reader), ..stand() }, Table::Ready, Write::Vault), Some("write.reader"), "victim: one whose second window sends while the first is writing the same folder");
        assert_eq!(say(Stand { writer: Some(Mode::OtherMachine), ..stand() }, Table::Ready, Write::Local), Some("write.otherMachine"));
        assert_eq!(say(Stand { writer: Some(Mode::OtherMachine), mark_unread: true, ..stand() }, Table::Ready, Write::Local), Some("write.markUnread"), "a mark that does not read is said apart");
        assert_eq!(say(Stand { has_key: false, ..stand() }, Table::Ready, Write::Local), Some("write.noKey"));
        assert_eq!(say(stand(), Table::Unread, Write::Chain(1)), Some("write.unread"));
        assert_eq!(say(stand(), Table::Unread, Write::Local), None, "a local write reads no chain");
        for w in ["write.locked", "write.unheld", "write.markUnread", "write.otherMachine", "write.reader", "write.noKey", "write.noChain", "write.unread", "write.badChain", "write.wrongChain"] {
            assert!(crate::house::i18n::key_of(w).is_some(), "{w} is said in words");
        }
    }

    #[test]
    fn the_same_notice_again_does_not_blink_and_an_empty_one_still_says_something() {
        let mut sh = Shell::default();
        let t = |head: &str| Toast { tone: Tone::Note, head: head.into(), next: String::new(), detail: None };
        sh.toast(t("a"));
        sh.toast(t("a"));
        assert_eq!((sh.toasts.len(), sh.toast_bumps), (1, 1));
        sh.toast(Toast { tone: Tone::Bad, head: String::new(), next: String::new(), detail: Some("E_NONCE_GAP".into()) });
        assert!(!sh.toasts[0].head.is_empty(), "victim: one shown an empty notice for a failure");
    }

    #[test]
    fn chains_keep_their_order_and_a_removed_one_is_forgotten() {
        let mut sh = Shell::default();
        sh.chains_are(&[1, 10]);
        sh.on_mut(10).table = Table::Ready;
        sh.chains_are(&[10, 8453]);
        assert_eq!(sh.on.iter().map(|o| (o.chain, o.table)).collect::<Vec<_>>(), vec![(10, Table::Ready), (8453, Table::Unread)]);
    }
}
