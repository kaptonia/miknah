use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::openurl::Arrived;
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;

pub fn told(a: &Arrived) -> Result<&'static str, Said> {
    let refused = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
    match a {
        Arrived::File(p) => miknah_file::read::open(std::path::Path::new(p)).map(|o| o.document.kind().word()).map_err(|r| refused(r.into())),
        Arrived::Url(u) if u.starts_with(miknah_literals::literals::PREFIX_CONTRACT) => miknah_cli::loose::link_one(u).map(|_| "contract").map_err(refused),
        Arrived::Url(u) => miknah_file::texts::read(u).map(|t| t.kind().name()).map_err(|r| refused(r.into())),
    }
}

fn answers(u: &str) -> Option<&'static str> {
    match miknah_import::came::text(u).ok()? {
        miknah_import::came::Came::Release(_) => Some("release"),
        miknah_import::came::Came::Settle(_) => Some("settle"),
        _ => None,
    }
}

impl Shell {
    pub(crate) fn arrivals_wait(&self) -> bool {
        ((self.covered() || !self.unlocked() || self.desk.addr.is_empty())) || crate::house::approve::awaiting(self).is_some() || (self.desk.layered) || self.tasks.in_flight(crate::task::Kind::Deal)
    }

    fn take_files(&mut self, files: Vec<String>) {
        for p in &files {
            self.desk.sh.taken.push(("file", p.len()));
            self.desk.tr.push(Step::OpenFile, miknah_import::mark::FEATURE, "file".to_string());
        }
        let _ = self.doc_import(files);
        self.desk.flush();
    }

    pub(crate) fn take_arrived(&mut self, a: Arrived) {
        if self.arrivals_wait() {
            let head = t(if matches!(a, Arrived::Url(_)) { Key::ToastLinkQueued } else { Key::ToastFileQueued });
            self.desk.pending.push_back(a);
            self.desk.sh.toast(Toast { tone: Tone::Note, head, next: String::new(), detail: None });
            self.desk.flush();
            return;
        }
        let file = matches!(a, Arrived::File(_));
        if let Arrived::File(p) = &a && self.takes_papers() {
            self.take_files(vec![p.clone()]);
            return;
        }
        if let Arrived::Url(u) = &a && self.takes_papers() && let Some(word) = answers(u) {
            self.desk.sh.taken.push((word, u.len()));
            self.desk.tr.push(Step::Url, miknah_import::mark::FEATURE, word.to_string());
            if let Err(head) = self.text_in(u) {
                self.desk.sh.toast(Toast { tone: Tone::Bad, head, next: String::new(), detail: None });
            }
            self.desk.flush();
            return;
        }
        if let Arrived::Url(u) = &a && self.takes_papers() && u.starts_with(miknah_literals::literals::PREFIX_CONTRACT) {
            self.desk.sh.taken.push(("contract", u.len()));
            self.desk.tr.push(Step::Url, miknah_import::mark::FEATURE, "contract".to_string());
            let _ = self.contract_link(u);
            self.desk.flush();
            return;
        }
        let (word, toast) = match told(&a) {
            Ok(kind) => (kind, Toast { tone: Tone::Note, head: t(if file { Key::ToastFileNoPage } else { Key::ToastLinkNoPage }), next: t(Key::ToastByCommandLine), detail: None }),
            Err(s) => ("unknown", Toast::refused(&s)),
        };
        self.desk.sh.taken.push((word, a.what().len()));
        self.desk.sh.toast(toast);
        self.desk.tr.push(if file { Step::OpenFile } else { Step::Url }, crate::house::mark::FEATURE, word.to_string());
        self.desk.flush();
    }

    fn seat_of_contract(&self, chain: u64, contract: &str) -> Option<Seat> {
        let holds = |seat: Seat| {
            let session = self.desk.session.fork().ok()?;
            let me = if seat == self.desk.seat() { self.desk.addr.clone() } else { crate::house::shell::current_key(&self.desk.data, seat).ok()? };
            let c = crate::house::refresh::ctx_of(session, &self.desk.data, &me, seat, self.desk.pace_now()).ok()?;
            miknah_cli::book::get(&c, miknah_store::record::Kind::Contract, &miknah_cli::book::contract_record(chain, contract)).ok().map(|_| seat)
        };
        let here = self.desk.seat();
        holds(here).or_else(|| Seat::ALL.into_iter().filter(|s| *s != here).find_map(holds))
    }

    pub(crate) fn contract_link(&mut self, link: &str) -> crate::house::act::Said {
        let refuse = |sh: &mut Shell, head: String, next: String| {
            sh.desk.sh.toast(Toast { tone: Tone::Bad, head: head.clone(), next, detail: None });
            Err(head)
        };
        let p = match miknah_cli::loose::place_of(link) {
            Ok(p) => p,
            Err(f) => {
                let s = Said::bad(f.token(), f.detail());
                self.desk.sh.toast(Toast::refused(&s));
                return Err(s.name);
            }
        };
        if self.settings.chain(p.chain).is_none() {
            return refuse(self, t(Key::KlNoChain), t(Key::KlAddChain));
        }
        let want = p.seat.as_deref().and_then(Seat::of).or_else(|| self.seat_of_contract(p.chain, &p.instance));
        if let Some(seat) = want.filter(|s| *s != self.desk.seat()) {
            if let Err(why) = crate::house::act::apply(self, crate::house::act::Act::with(Step::Seat, &[("to", seat.name())])) {
                return refuse(self, why, String::new());
            }
        }
        let k = crate::house::term::Of::new(p.chain, &p.instance);
        self.term().wish = Some(k.clone());
        self.contract_open(k, crate::house::term::Tab::of(p.tab));
        Ok("contract".into())
    }

    pub(crate) fn takes_papers(&self) -> bool {
        self.unlocked() && !self.desk.addr.is_empty() && self.home.is_some()
    }

    pub(crate) fn arrivals_turn(&mut self) {
        for a in crate::house::openurl::drain() {
            if self.arrivals_wait() { self.take_arrived(a) } else { self.desk.pending.push_back(a) }
        }
        if self.arrivals_wait() {
            return;
        }
        let mut files = Vec::new();
        while self.takes_papers() && let Some(Arrived::File(p)) = self.desk.pending.front() {
            files.push(p.clone());
            drop(self.desk.pending.pop_front());
        }
        if !files.is_empty() {
            self.take_files(files);
        } else if let Some(a) = self.desk.pending.pop_front() {
            self.take_arrived(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell() -> Shell {
        let mut sh = Shell::boot(miknah_ui::skin::Dressed { found: miknah_ui::fonts::Found::none(), missing: Vec::new() });
        (sh.vault, sh.desk.addr) = (crate::shell::Vault::Read(crate::keybox::State::Open), "0x00000000000000000000000000000000000000aa".into());
        sh
    }

    #[test]
    fn what_opened_the_app_for_the_first_time_waits_until_there_is_a_key() {
        let mut sh = shell();
        (sh.vault, sh.desk.addr) = (crate::shell::Vault::Read(crate::keybox::State::Absent), String::new());
        sh.desk.pending.push_back(Arrived::File("/tmp/first.miknah".into()));
        sh.arrivals_turn();
        assert_eq!((sh.desk.pending.len(), sh.desk.sh.taken.len()), (1, 0), "victim: one who installs the app to open the contract he was sent, sets it up, and finds the contract gone");
    }

    #[test]
    fn what_comes_while_covered_or_under_a_sheet_waits_and_none_is_dropped() {
        let _alone = crate::house::openurl::INBOX_ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let mut sh = shell();
        let link = |n: u8| Arrived::Url(format!("miknah://contract?c=1&i=0x00000000000000000000000000000000000000{n:02x}"));
        sh.desk.layered = true;
        for n in 1..=5 {
            sh.take_arrived(link(n));
        }
        assert_eq!((sh.desk.pending.len(), sh.desk.sh.taken.len()), (5, 0), "victim: one whose link closes the sheet he is signing in, or is lost: {:?}", sh.desk.pending);
        assert_eq!(sh.desk.sh.toasts.first().map(|t| t.head.clone()), Some(t(Key::ToastLinkQueued)));
        sh.desk.layered = false;
        sh.desk.wizard_up = Some("pin");
        sh.arrivals_turn();
        assert_eq!(sh.desk.pending.len(), 5, "still covered");
        sh.desk.wizard_up = None;
        for _ in 0..5 {
            sh.arrivals_turn();
        }
        assert_eq!((sh.desk.pending.len(), sh.desk.sh.taken.len()), (0, 5));
        assert!(sh.desk.sh.taken.iter().all(|(k, _)| *k == "contract"), "{:?}", sh.desk.sh.taken);
    }

    #[test]
    fn a_file_that_is_not_ours_is_refused_with_its_reason() {
        let at = std::env::temp_dir().join(format!("miknah-arrive-{}.miknah", std::process::id()));
        std::fs::write(&at, b"not a paper").expect("a file");
        let mut sh = shell();
        sh.take_arrived(Arrived::File(at.display().to_string()));
        let toast = sh.desk.sh.toasts.first().cloned().expect("said");
        assert!(toast.tone == Tone::Bad && toast.detail.is_some_and(|d| d.starts_with("E_FILE_KIND")), "victim: one who opens the wrong file and sees nothing happen");
        let _ = std::fs::remove_file(&at);
    }
}
