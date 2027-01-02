use super::*;
use crate::nav::{Detail, View};
use miknah_ui::icons::Glyph;

impl Win {
    pub(in crate::window) fn house_body(&mut self, ui: &mut egui::Ui, route: &Route, now: f64) {
        let no_key = self.shell.desk.addr.is_empty() || self.shell.anchor.is_none();
        if no_key || self.shell.home.is_none() {
            self.page_empty(ui, no_key, now);
            return;
        }
        match route {
            Route::Root(Place::View(View::Contracts, _)) => self.contracts_page(ui),
            Route::Root(Place::View(View::Book, _)) => self.addresses_page(ui),
            Route::Root(Place::View(View::Wallet, _)) => self.wallet_page(ui),
            Route::Root(Place::View(View::Export, _)) => self.export_page(ui),
            Route::Root(Place::View(View::Alerts, _)) => self.alerts_page(ui, now),
            Route::House(Detail::Talks) => self.talks_page(ui),
            Route::Root(Place::View(View::Queue, _)) | Route::House(Detail::Sent(_)) => self.queue_page(ui, route),
            Route::Root(Place::View(View::Dues, _)) => self.dues_page(ui),
            Route::House(Detail::Term(..)) => self.term_page(ui),
            Route::Root(Place::View(View::Cands, _)) => self.cands_page(ui),
            Route::House(Detail::Cand(_) | Detail::Member(..) | Detail::Lapse(..)) => self.cand_page(ui),
            Route::Root(Place::View(View::Papers, _)) => self.papers_page(ui),
            Route::House(Detail::Paper(_)) => self.paper_page(ui),
            Route::House(Detail::Claim(..)) => self.claim_page(ui),
            Route::House(Detail::Doc(..)) => self.doc_page(ui),
            _ => self.home_page(ui),
        }
    }

    fn page_empty(&mut self, ui: &mut egui::Ui, no_key: bool, _now: f64) {
        let (glyph, said) = if no_key { (Glyph::Key, t(Key::ChipNoKey)) } else { (Glyph::Data, t(Key::FaultWhatNoHome)) };
        states::empty(ui, glyph, said);
        let press = ui.vertical_centered(|ui| no_key && key::key(ui, t(Key::PageFirstRun), Role::Secondary, true).clicked()).inner;
        if press {
            self.wizard_open(self.progress().first_open().unwrap_or(crate::nav::Step::Pin));
        }
    }

    pub(in crate::window) fn house_title(&self, route: &Route) -> String {
        match route {
            Route::Root(Place::View(View::Contracts, _)) => t(Key::QueueColContract).to_string(),
            Route::Root(Place::View(View::Book, _)) => t(Key::NavAddrbook).to_string(),
            Route::Root(Place::View(View::Wallet, _)) => t(Key::TaskWallet).to_string(),
            Route::Root(Place::View(View::Export, _)) => t(Key::IdExportGroup).to_string(),
            Route::Root(Place::View(View::Alerts, _)) => t(Key::NavAlerts).to_string(),
            Route::House(Detail::Talks) => t(Key::BoTabMessages).to_string(),
            Route::Root(Place::View(View::Queue, _)) => t(Key::NavQueue).to_string(),
            Route::House(Detail::Sent(tx)) => {
                let row = self.shell.desk.sh.queue.as_ref().and_then(|q| q.find(tx));
                row.map_or_else(|| t(Key::NavQueue).to_string(), |r| t(crate::house::queue::act_key(&r.what)).to_string())
            }
            Route::Root(Place::View(View::Dues, _)) => t(Key::NavDues).to_string(),
            Route::House(Detail::Term(..)) => self.term_title(),
            Route::Root(Place::View(View::Cands, _)) => t(Key::NavCands).to_string(),
            Route::Root(Place::View(View::Papers, _)) => t(Key::NavOffers).to_string(),
            Route::House(Detail::Cand(_) | Detail::Member(..) | Detail::Lapse(..)) => self.cand_title(),
            Route::House(Detail::Paper(_) | Detail::Claim(..)) => self.paper_title(),
            Route::House(Detail::Doc(..)) => self.doc_title(),
            _ => t(Key::NavHome).to_string(),
        }
    }

    pub(in crate::window) fn house_toolbar(&mut self, ui: &mut egui::Ui, route: &Route, _now: f64) {
        if self.shell.desk.addr.is_empty() || self.shell.anchor.is_none() || self.shell.home.is_none() {
            return;
        }
        match route {
            Route::Root(Place::View(View::Cands, _)) => self.cands_keys(ui),
            Route::Root(Place::View(View::Papers, _)) => self.papers_keys(ui),
            Route::Root(Place::View(View::Dues, _)) => self.dues_keys(ui),
            Route::Root(Place::View(View::Contracts, _)) => self.contracts_keys(ui),
            Route::Root(Place::View(View::Book, _)) => self.addrbook_add_key(ui),
            Route::Root(Place::View(View::Wallet, _)) => self.wallet_keys(ui),
            Route::Root(Place::View(View::Export, _)) => self.export_seg(ui),
            _ => {}
        }
    }

    fn house_paste(&mut self, ctx: &egui::Context) {
        if ctx.memory(|m| m.focused().is_some()) {
            return;
        }
        let said = ctx.input(|i| i.events.iter().find_map(|e| if let egui::Event::Paste(p) = e { Some(p.clone()) } else { None }));
        let Some(said) = said.filter(|s| miknah_import::came::ours(s)) else { return };
        self.text_see(&said);
    }

    pub(super) fn text_see(&mut self, said: &str) {
        match miknah_import::came::text(said) {
            Ok(miknah_import::came::Came::Release(_) | miknah_import::came::Came::Settle(_)) | Err(miknah_import::came::No::ContractLink) => self.step(Step::TextIn, &[("text", said.trim())]),
            Ok(_) => {
                self.card_open(Some(super::card_sheets::Card::PasteRcpt { text: said.trim().to_string() }));
                self.card_step(Step::TextIn, &[("text", said.trim().to_string())]);
            }
            Err(no) => {
                let (head, next) = crate::house::came::no_words(&no, self.shell.desk.seat());
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head, next, detail: None });
            }
        }
    }

    fn evidence_taking(&self) -> bool {
        use super::card_sheets::Card;
        match &self.hx.up.card {
            Some(Card::Commit(f)) => !f.only,
            Some(Card::Respond { how, .. }) => *how == super::claim_cards::How::Contest,
            Some(Card::Follow { .. }) => true,
            _ => false,
        }
    }

    pub(in crate::window) fn house_whole_drop(&mut self, ctx: &egui::Context, open: bool, now: f64) {
        if self.evidence_taking() {
            return;
        }
        if open && !self.sheet_up() {
            self.house_paste(ctx);
        }
        let takes = !self.sheet_up() && self.annex_taking();
        let proof = !self.sheet_up() && self.filing();
        miknah_ui::drop::veil(ctx, open && !self.sheet_up() && miknah_ui::drop::dragging(ctx), t(if takes { Key::TpDropAnnex } else if proof { Key::CmDrop } else { Key::ImDrop }), "");
        let dropped = if open || self.sheet_up() { miknah_ui::drop::take_dropped(ctx) } else { Vec::new() };
        if dropped.is_empty() {
            return;
        }
        if takes {
            self.annex_files(&dropped);
            return;
        }
        if proof {
            self.filing_takes(dropped);
            return;
        }
        if self.sheet_up() || menu_up(ctx) {
            self.toasts.say(t(Key::DropCloseFirst), Tone::Bad, now);
            return;
        }
        let given: Vec<(&str, &str)> = dropped.iter().map(|p| ("u", p.as_str())).collect();
        self.step(Step::OpenFile, &given);
    }
}
