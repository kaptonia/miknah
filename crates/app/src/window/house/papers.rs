use super::card_sheets::Card;
use super::cands::state_tone;
use super::paper::*;
use super::*;
use crate::house::cands::state_word;
use crate::house::papers::{fault_words, lack_words, number, resigns, rows, text, Editor, File, Sort};
use crate::house::shell::Seat;
use miknah_cands::state::State;
use miknah_draft::form::{self, SPANS};
use miknah_draft::{picks, trial, warn};
use miknah_literals::json::In;
use miknah_terms::compose;

const FIELD_NAME: f32 = 240.0;
const FIELD_MONEY: f32 = 184.0;
const FIELD_ADDR: f32 = 380.0;
const FIELD_DAYS: f32 = 80.0;
const EDITOR_H: f32 = 300.0;
const SAVE_AFTER: f64 = 0.6;
const BODY_MAX_H: f32 = 420.0;

const TABS: [Key; 6] = [Key::GoodsBasics, Key::TpBody, Key::TpPeriodTab, Key::TpEscrow, Key::CardClaim, Key::PlCands];

fn at_word(secs: u64) -> String {
    miknah_contracts::when::short(secs)
}

pub(in crate::window) fn file_glyph(_s: Sort) -> Glyph {
    Glyph::File
}

impl Win {
    fn serving(&self) -> bool {
        self.shell.desk.seat() == Seat::Serving
    }

    pub(super) fn papers_keys(&mut self, ui: &mut egui::Ui) {
        let live = self.shell.write_why(crate::house::shell::Write::Local).is_none();
        let import = key::key(ui, t(if self.serving() { Key::ImKeyDraft } else { Key::ImKeyOffer }), Role::Primary, live && !self.shell.tasks.in_flight(crate::task::Kind::Deal)).clicked();
        if let Some(p) = path_answer(ui.ctx(), egui::Id::new("doc-import"), import, crate::platform::Pick::File) {
            self.step(Step::DocImport, &[("file", &p)]);
        }
        if key::key(ui, t(Key::PpNew), Role::Secondary, live).clicked() {
            self.step(Step::TplNew, &[]);
        }
        let h = self.shell.papers();
        let count = |r: &Option<Result<In, crate::house::parts::Said>>, k: &str| r.as_ref().and_then(|r| r.as_ref().ok()).map(|v| rows(v, k).len());
        let (tpl, a, b, seg_at) = (count(&h.lists.templates, "templates"), &h.lists.sent, &h.lists.received, h.seg);
        let any = |r| count(r, "offers").filter(|n| *n > 0).or_else(|| count(r, "drafts"));
        let cells = [seg::Cell { text: t(Key::PpTemplates), count: tpl }, seg::Cell { text: t(Key::PhoneOrdersNoteSentWaiting), count: any(a) }, seg::Cell { text: t(Key::PpReceived), count: any(b) }];
        if let Some(i) = seg::seg(ui, "papers-seg", &cells, seg_at) {
            self.shell.papers().seg = i;
            self.shell.desk.rows_gen += 1;
        }
    }

    pub(super) fn papers_page(&mut self, ui: &mut egui::Ui) {
        let serving = self.serving();
        let h = self.shell.papers();
        let (seg_at, lists) = (h.seg, h.lists.clone());
        let (got, name) = match (seg_at, serving) {
            (0, _) => (&lists.templates, "templates"),
            (1, true) => (&lists.sent, "offers"),
            (1, false) => (&lists.sent, "drafts"),
            (_, true) => (&lists.received, "drafts"),
            (_, false) => (&lists.received, "offers"),
        };
        let v = match got {
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
            Some(Err(s)) => {
                states::err_box(ui, "papers", &crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail), t(Key::CdListBadNext), t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            Some(Ok(v)) => rows(v, name),
        };
        let open = if seg_at == 0 { self.template_table(ui, v) } else { self.paper_table(ui, v, name, serving) };
        let Some(id) = open else { return };
        match (seg_at, serving) {
            (0, _) => self.step(Step::TplOpen, &[("id", &id), ("draft", "false")]),
            (1, false) => self.step(Step::TplOpen, &[("id", &id), ("draft", "true")]),
            (1, true) => self.step(Step::DocOpen, &[("kind", "sent"), ("id", &id)]),
            (_, true) => self.step(Step::DocOpen, &[("kind", "draft"), ("id", &id)]),
            (_, false) => self.step(Step::DocOpen, &[("kind", "offer"), ("id", &id)]),
        }
    }

    fn template_table(&mut self, ui: &mut egui::Ui, v: &[In]) -> Option<String> {
        let cols = [
            table::col(t(Key::PpTemplates), table::Col::Fr(1.4)),
            table::col_r(t(Key::CardDues), table::Col::Auto { min: 120.0, max: 230.0 }),
            table::col(t(Key::PpCands), table::Col::Fr(1.0)),
            table::col(t(Key::PpEdited), table::Col::Auto { min: 96.0, max: 160.0 }),
            table::CHEV,
        ];
        let make = |i: usize| {
            let r = &v[i];
            let coin = self.coin(number(r, "chainId"), &text(r, "token"));
            let fee = text(r, "fee");
            let days = lasts(number(r, "period"));
            let fee = if fee.is_empty() { "\u{2014}".to_string() } else { format!("{} / {days}", amount(&fee, &coin)) };
            let title = Some(text(r, "title")).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| t(Key::Unnamed).to_string());
            let n = number(r, "candidates");
            let who = if n == 0 { "\u{2014}".to_string() } else { self.names_of(r, n) };
            table::Row { cells: vec![table::Cell::Text(title), table::Cell::Mono(fee), table::Cell::Text(who), table::Cell::Note(at_word(number(r, "updatedAt"))), table::Cell::Chev], click: true, gone: false, on: false }
        };
        let hit = table::table_with(ui, "templates", table::Spec::new(&cols, listed_gen(self.shell.desk.rows_gen, "tpl")).head(true).empty(t(Key::PpNoTemplates)), v.len(), make).clicked;
        hit.and_then(|i| v.get(i)).map(|r| text(r, "id"))
    }

    fn names_of(&self, r: &In, n: u64) -> String {
        let h = &self.shell.desk.held.cands;
        let known = h.rows.as_ref().and_then(|r| r.as_ref().ok());
        let named: Vec<String> = rows(r, "who").iter().filter_map(In::as_str).map(|a| known.and_then(|k| k.iter().find(|x| x.row.address.eq_ignore_ascii_case(a))).map_or_else(|| self.shell.name_of(a), |x| x.row.label.clone())).collect();
        if named.is_empty() { n.to_string() } else { named.join(t(Key::ListJoin)) }
    }

    fn paper_table(&mut self, ui: &mut egui::Ui, v: &[In], name: &str, serving: bool) -> Option<String> {
        let drafts = name == "drafts";
        let sent = drafts != serving;
        let when = match (drafts, sent) {
            (false, _) => Key::BoExpiry,
            (true, true) => Key::PpSentAt,
            (true, false) => Key::PpGotAt,
        };
        let cols = [
            table::col(t(if drafts { Key::PpDraft } else { Key::NavOffers }), table::Col::Fr(1.4)),
            table::col(t(if serving { Key::IdSeatGrantee } else { Key::IdSeatAuthor }), table::Col::Fr(1.0)),
            table::col_r(t(Key::CardDues), table::Col::Auto { min: 110.0, max: 200.0 }),
            table::col(t(when), table::Col::Auto { min: 110.0, max: 180.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 112.0, max: 240.0 }),
            table::CHEV,
        ];
        let make = |i: usize| {
            let r = &v[i];
            let chain = number(r, "chainId");
            let coin = self.coin(chain, &text(r, "token"));
            let theirs = r.get("theirs").and_then(|x| x.get("text")).map(|x| text(x, "title")).unwrap_or_default();
            let title = [text(r, "title"), theirs].into_iter().find(|x| !x.trim().is_empty()).unwrap_or_else(|| t(Key::Unnamed).to_string());
            let who = if drafts { text(r, if serving { "from" } else { "to" }) } else { text(r, "other") };
            let who = if who.is_empty() { t(Key::PpAnyone).to_string() } else { self.shell.name_of(&who) };
            let (word, tone) = paper_state(&text(r, "state"), drafts, serving);
            let at = number(r, if drafts { "at" } else { "expiry" });
            let batch = text(r, "batch");
            let mates = if batch.is_empty() { 0 } else { v.iter().filter(|o| text(o, "batch") == batch).count() };
            let under = if mates > 1 { format!("{} \u{b7} {}", self.house_chain_name(chain), fill1(Key::PpBatchN, &mates.to_string())) } else { self.house_chain_name(chain) };
            let mut cells = vec![table::Cell::Two(title, under), table::Cell::Text(who), table::Cell::Mono(amount(&text(r, "fee"), &coin)), table::Cell::Note(at_word(at)), table::Cell::Pill(word, tone)];
            cells.push(table::Cell::Chev);
            table::Row { cells, click: true, gone: false, on: false }
        };
        let none = match (drafts, sent) {
            (false, true) => Key::PpNoSent,
            (true, true) => Key::PpNoDrafts,
            (true, false) => Key::PpNoInDrafts,
            (false, false) => Key::PpNoInOffers,
        };
        let hit = table::table_with(ui, name, table::Spec::new(&cols, listed_gen(self.shell.desk.rows_gen, name)).head(true).empty(t(none)), v.len(), make).clicked;
        hit.and_then(|i| v.get(i)).map(|r| text(r, "id"))
    }

    pub(super) fn paper_title(&self) -> String {
        let named = self.shell.desk.held.papers.ed.as_ref().map(|e| e.form.title.trim().to_string()).filter(|x| !x.is_empty());
        named.unwrap_or_else(|| t(if self.shell.desk.held.papers.ed.is_some() { Key::Unnamed } else { Key::PpTemplates }).to_string())
    }

    fn paper_keys(&mut self, ui: &mut egui::Ui, e: &Editor) {
        let id = e.held.id.clone();
        if e.held.is_sent() {
            let saved = e.held.sent.as_ref().is_some_and(|s| s.saved);
            let asked = key::key(ui, t(Key::TpSaveFile), if saved { Role::Secondary } else { Role::Primary }, !self.shell.tasks.in_flight(crate::task::Kind::Paper)).clicked();
            if let Some(dir) = path_answer(ui.ctx(), egui::Id::new("draft-save"), asked, crate::platform::Pick::Folder) {
                self.step(Step::DraftSave, &[("id", &id), ("out", &dir)]);
            }
            return;
        }
        let items = [menu::row(t(Key::TpDuplicate)), menu::row(t(Key::TpAsDraft)), menu::Item::Sep, menu::row(t(Key::TpDelete))];
        let hit = menu::menu_key(ui, "tpl-more", t(Key::WlMore), false, 180.0, &items);
        let file = path_answer(ui.ctx(), egui::Id::new("template-file"), hit == Some(1) && self.draft_ready(e), crate::platform::Pick::Folder);
        match hit {
            Some(0) => {
                let name = Some(e.form.title.trim()).filter(|x| !x.is_empty()).unwrap_or(t(Key::Unnamed)).to_string();
                self.step(Step::TplCopy, &[("id", &id), ("title", &fill1(Key::TpCopyOf, &name))]);
            }
            Some(3) => {
                let title = Some(e.form.title.trim()).filter(|x| !x.is_empty()).unwrap_or(t(Key::Unnamed)).to_string();
                self.card_open(Some(Card::TplDel { id: id.clone(), title }));
            }
            _ => {}
        }
        if let Some(dir) = file {
            self.step(Step::TplFile, &[("id", &id), ("out", &dir)]);
        }
    }

    fn draft_ready(&mut self, e: &Editor) -> bool {
        let mut lack = e.missing(Seat::Paying);
        if !self.serving() && compose::text_in(e.cells(), "servingKey").is_none() {
            lack.push("servingKey");
        }
        let why = if let Err(b) = &e.now { fault_words(b, e.cells()) } else if lack.is_empty() { return true } else { fill1(Key::GoodsPublishMissing, &lack_words(&lack).join(t(Key::ListJoin))) };
        self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: why, next: String::new(), detail: None });
        false
    }

    pub(in crate::window) fn annex_taking(&self) -> bool {
        self.shell.desk.sh.page() == Some(HPage::Papers) && self.shell.desk.held.papers.ed.as_ref().is_some_and(|e| !e.held.is_sent() && e.tab == 1 && e.kind.is_none())
    }

    pub(in crate::window) fn annex_files(&mut self, files: &[String]) {
        let given: Vec<(&str, &str)> = files.iter().map(|f| ("file", f.as_str())).collect();
        self.step(Step::AnnexAdd, &given);
    }

    pub(super) fn paper_page(&mut self, ui: &mut egui::Ui) {
        if let Some(s) = self.shell.desk.held.papers.lost.clone() {
            let gone = s.name == "E_V_MISSING";
            if gone {
                card::card(ui, |ui| states::empty(ui, Glyph::Kit, t(Key::PpDeletedPage)));
            } else {
                states::err_box(ui, "paper-lost", &crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
            }
            return;
        }
        let Some(mut e) = self.shell.desk.held.papers.ed.take() else {
            card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
            return;
        };
        let was = e.form.clone();
        let serving = self.serving();
        let count = if serving { TABS.len() } else { TABS.len() - 1 };
        let labels: Vec<&str> = TABS[..count].iter().map(|k| t(*k)).collect();
        e.tab = e.tab.min(count - 1);
        if let Some(i) = seg::tabs(ui, "paper-tabs", &labels, e.tab) {
            e.tab = i;
            if i == 5 {
                self.shell.cands_read(false);
            }
        }
        let press = self.paper_banner(ui, &e, serving);
        let ro = e.held.is_sent();
        let mut acts = Acts::default();
        ui.add_enabled_ui(!ro || e.tab == 1, |ui| match e.tab {
            0 => self.tab_basics(ui, &mut e, serving, ro, &mut acts),
            1 => self.tab_body(ui, &mut e, ro, &mut acts),
            2 => tab_period(ui, &mut e, ro),
            3 => self.tab_escrow(ui, &mut e, serving, ro),
            4 => self.tab_claims(ui, &mut e, ro, &mut acts),
            _ => self.tab_judges(ui, &e, ro, &mut acts),
        });
        if e.form != was {
            e.typed_at = self.ux.now;
            e.weigh_up();
        }
        let send = self.paper_foot(ui, &e, serving);
        let due = e.dirty && e.now.is_ok() && e.tried.as_ref() != Some(&e.form);
        let pressed = ui.input(|i| i.pointer.any_pressed());
        let typing = self.ux.now - e.typed_at < SAVE_AFTER && !pressed;
        let id = e.held.id.clone();
        self.shell.desk.held.papers.ed = Some(e);
        if due && !typing {
            let _ = self.shell.paper_flush();
        }
        if due {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        self.paper_acts(acts);
        if let Some(tpl) = press {
            self.step(Step::TplOpen, &[("id", &tpl)]);
        }
        if send && serving {
            let f = self.shell.desk.held.papers.ed.as_ref().map(|e| {
                let payer = miknah_draft::cells::payer(e.cells()).map(|(k, v)| (k.to_string(), v.to_string()));
                let rows = vec![payer.clone().map_or_else(|| (String::new(), None), |(k, v)| if v == k { (k, None) } else { (k, Some(v)) })];
                (super::doc_sheets::SignForm { template: Some(id.clone()), title: e.form.title.trim().to_string(), named: payer.is_some(), rows, ..Default::default() }, e.chain(), e.token().to_string(), compose::text_in(e.cells(), "fee").unwrap_or_default().to_string())
            });
            if let Some((f, chain, token, fee)) = f {
                self.sign_open(f, chain, &token, fee);
            }
            return;
        }
        if send {
            let given = self.shell.desk.held.papers.ed.as_ref().map(|e| e.form.serving_key.clone()).unwrap_or_default();
            self.card_open(Some(Card::DraftSend { id, title: self.paper_title(), rows: vec![given] }));
        }
    }

    fn paper_acts(&mut self, a: Acts) {
        for (step, args) in a.steps {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(step, &args);
        }
        if !a.files.is_empty() {
            self.annex_files(&a.files);
        }
    }

    fn paper_banner(&mut self, ui: &mut egui::Ui, e: &Editor, serving: bool) -> Option<String> {
        if let Some(s) = &e.held.sent {
            if s.signed {
                states::banner(ui, states::Banner::Ok, t(Key::TpSignedBanner), |_| ());
                return None;
            }
            let there = s.template.clone().filter(|id| self.shell.desk.held.papers.lists.templates.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|v| rows(v, "templates").iter().any(|r| text(r, "id") == *id)));
            let hit = states::banner(ui, states::Banner::Ok, t(Key::TpSentBanner), |ui| there.is_some() && key::key(ui, t(Key::TpOpenTemplate), Role::Secondary, true).clicked());
            return there.filter(|_| hit);
        }
        if let Err(b) = &e.now {
            states::banner(ui, states::Banner::Bad, &fault_words(b, e.cells()), |_| ());
            return None;
        }
        let lack = e.missing(if serving { Seat::Serving } else { Seat::Paying });
        if !lack.is_empty() {
            states::note_box(ui, &fill1(Key::TpLacks, &lack_words(&lack).join(t(Key::ListJoin))));
            return None;
        }
        let said = self.cand_faults(e);
        if serving && !said.is_empty() {
            states::banner(ui, states::Banner::Warn, &said.join(if crate::lang::lang() == crate::lang::Lang::Zh { ";" } else { "; " }), |_| ());
        }
        None
    }

    pub(super) fn cand_name(&self, address: &str) -> String {
        crate::house::deals::judge_name(&self.shell, address)
    }

    fn cand_faults(&self, e: &Editor) -> Vec<String> {
        let mut out = Vec::new();
        let coin = (e.coin.clone(), e.decimals);
        let fee = compose::text_in(e.cells(), "fee").and_then(miknah_terms::u256::U256::from_dec);
        for p in picks::all(e.cells()) {
            let name = self.cand_name(&p.address);
            if let Ok(q) = miknah_cands::quote::decode(&p.quote, e.token()) {
                let cap = q.amount_cap.to_dec();
                if cap != "0" && fee.as_ref().is_some_and(|f| f.cmp_u(&q.amount_cap).is_gt()) {
                    out.push(fill2(Key::FtCandCap, &name, &amount(&cap, &coin)));
                }
            }
            let now = self.shell.desk.held.cands.seen(&p.address).and_then(|x| x.here(e.chain())).and_then(|g| g.as_ref().ok());
            if now.is_some_and(|d| !d.amanah().eq_ignore_ascii_case(&p.amanah) || d.quote_in(e.token()).is_none_or(|q| !q.spelling.eq_ignore_ascii_case(&p.quote))) {
                out.push(fill1(Key::FtCandMoved, &name));
            }
        }
        out
    }

    fn paper_foot(&mut self, ui: &mut egui::Ui, e: &Editor, serving: bool) -> bool {
        let said = match &e.held.sent {
            Some(s) => fill1(Key::TpSentWhen, &at_word(s.at)),
            None if e.dirty => t(Key::TpUnsaved).to_string(),
            None => fill1(Key::TpSavedAt, &at_word(e.held.at)),
        };
        let lack = e.missing(Seat::Paying);
        let why = match &e.now {
            Err(b) => fault_words(b, e.cells()),
            Ok(_) if !lack.is_empty() => fill1(Key::GoodsPublishMissing, &lack_words(&lack).join(t(Key::ListJoin))),
            Ok(_) => String::new(),
        };
        let lack = if serving { e.missing(Seat::Serving) } else { lack };
        let why = if why.is_empty() && !lack.is_empty() { fill1(Key::GoodsPublishMissing, &lack_words(&lack).join(t(Key::ListJoin))) } else { why };
        let sends = !e.held.is_sent();
        miknah_ui::formparts::page_bar(ui, |ui| {
            let hit = sends && key::show(ui, key::Key::new(t(if serving { Key::OsTitle } else { Key::TpSendDraft }), Role::Primary).enabled(why.is_empty() && !e.dirty).why(if why.is_empty() { t(Key::TpUnsaved) } else { &why })).clicked();
            self.paper_keys(ui, e);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, &said, false));
            hit
        })
    }

    fn tab_basics(&mut self, ui: &mut egui::Ui, e: &mut Editor, serving: bool, ro: bool, acts: &mut Acts) {
        let bad = |c: &str| e.now.as_ref().err().is_some_and(|b| b.cell == c);
        let (fee_bad, key_bad, fund_bad, prov_bad) = (bad("fee"), bad("payingKey"), bad("payingFund"), bad("servingKey"));
        let chains = miknah_vault::chains::trade_chains(&self.shell.settings);
        let names: Vec<String> = chains.iter().map(|c| self.house_chain_name(*c)).collect();
        let here = e.chain();
        let coins: Vec<(String, String)> = miknah_vault::tokens::list(&self.shell.desk.data).into_iter().filter(|x| x.chain == here).map(|x| (x.label.clone(), x.address.to_ascii_lowercase())).collect();
        let chain_name = self.house_chain_name(here);
        let (coin, token) = (e.coin.clone(), e.token().to_string());
        let f0 = &mut e.form;
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                f.with(ui, t(Key::GoodsName), "", |ui| fields::small(ui, &mut f0.title, t(Key::TpNameHint), FIELD_NAME, false));
                let items: Vec<menu::Item> = names.iter().zip(&chains).map(|(n, ch)| menu::Item::Row(menu::Row { label: n, check: Some(*ch == here), ..Default::default() })).collect();
                let hit = f.with(ui, t(Key::SetChain), "", |ui| if ro { paint::text(ui, &chain_name, Type::Note, c(C::Ink2)); None } else { menu::menu_key(ui, "ed-chain", &chain_name, false, 180.0, &items) });
                if let Some(ch) = hit.and_then(|i| chains.get(i)).filter(|ch| **ch != here) {
                    acts.steps.push((Step::TplCoin, vec![("chain", ch.to_string())]));
                }
                let items: Vec<menu::Item> = coins.iter().map(|(n, a)| menu::Item::Row(menu::Row { label: n, check: Some(a.eq_ignore_ascii_case(&token)), ..Default::default() })).collect();
                let hit = f.with(ui, t(Key::SetSecTokens), "", |ui| if ro { paint::text(ui, &coin, Type::Note, c(C::Ink2)); None } else { menu::menu_key(ui, "ed-token", if coin.is_empty() { t(Key::SetNone) } else { &coin }, false, 160.0, &items) });
                if let Some((_, a)) = hit.and_then(|i| coins.get(i)).filter(|(_, a)| !a.eq_ignore_ascii_case(&token)) {
                    acts.steps.push((Step::TplCoin, vec![("token", a.clone())]));
                }
                f.with(ui, t(Key::CardDues), "", |ui| small_unit(ui, &mut f0.fee, "0", FIELD_MONEY, &coin, fee_bad));
            });
        });
        if !serving {
            card::section(ui, t(Key::IdSeatAuthor), "", |ui| {
                card::form(ui, |ui, f| f.with(ui, t(Key::TpProviderAddr), "", |ui| fields::small(ui, &mut f0.serving_key, "0x\u{2026}", FIELD_ADDR, prov_bad)));
            });
            return;
        }
        card::section(ui, t(Key::IdSeatGrantee), "", |ui| {
            card::form(ui, |ui, f| {
                let cells = [seg::Cell { text: t(Key::PpAnyone), count: None }, seg::Cell { text: t(Key::PpNamed), count: None }];
                let hit = f.with(ui, t(Key::IdSeatGrantee), t(if f0.named { Key::TpOnlyThis } else { Key::TpAnyHolder }), |ui| seg::seg(ui, "ed-counter", &cells, usize::from(f0.named)));
                if let Some(i) = hit {
                    f0.named = i == 1;
                }
                if f0.named {
                    f.with(ui, t(Key::TpPayerAddr), "", |ui| fields::small(ui, &mut f0.paying_key, "0x\u{2026}", FIELD_ADDR, key_bad));
                    f.with(ui, t(Key::TpPayerVault), t(Key::TpVaultSame), |ui| fields::small(ui, &mut f0.paying_fund, t(Key::ProxyCellOptional), FIELD_ADDR, fund_bad));
                }
            });
        });
        if ro {
            return;
        }
        let auto = resigns(e.cells());
        card::form(ui, |ui, f| {
            if f.switch(ui, t(Key::TpAutoResign), t(Key::TpAutoResignSay), auto, !self.shell.tasks.in_flight(crate::task::Kind::Paper)) {
                acts.steps.push((Step::TplSave, vec![("set", format!("autoResign={}", !auto))]));
            }
        });
    }

    fn tab_body(&mut self, ui: &mut egui::Ui, e: &mut Editor, ro: bool, acts: &mut Acts) {
        if ro {
            card::section(ui, t(Key::TpBody), "", |ui| {
                if e.form.body.trim().is_empty() {
                    card::form(ui, |ui, f| f.note(ui, t(Key::TpNoBody)));
                } else {
                    text_box(ui, "paper-body", &e.form.body, BODY_MAX_H);
                }
            });
        } else {
            self.body_editor(ui, e);
        }
        if ro && e.form.annexes.is_empty() {
            return;
        }
        let title = if ro { fill1(Key::TpAnnexesN, &e.form.annexes.len().to_string()) } else { t(Key::TpAnnexes).to_string() };
        let files: Vec<File> = e.held.files.clone();
        let blank = e.now.as_ref().err().is_some_and(|b| b.cell == "annexes");
        let weight = e.held.weight;
        let mut gone = None;
        let mut asked = false;
        card::section(ui, &title, "", |ui| {
            card::form(ui, |ui, f| {
                for (i, a) in e.form.annexes.iter_mut().enumerate() {
                    let known = files.iter().find(|x| x.sha.eq_ignore_ascii_case(&a.sha256));
                    let name = known.map(|x| x.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| a.name.clone());
                    let sub = known.map_or_else(|| miknah_contracts::table::short(&a.sha256), |x| format!("{} \u{b7} {}", crate::house::shown::figure::size_say(x.bytes), miknah_contracts::table::short(&a.sha256)));
                    let opens = known.is_some_and(|x| x.sort != Sort::Other);
                    f.key(("annex", &a.sha256));
                    let mut hit = None;
                    let _ = f.line(ui, Some(card::Lead::Glyph(file_glyph(Sort::Other))), &name, &sub, false, false, c(C::Ink), |ui| {
                        let mut items = Vec::new();
                        if opens {
                            items.push(menu::row(t(Key::TpOpenFile)));
                        }
                        items.push(menu::row(t(Key::TpSaveAs)));
                        if !ro {
                            items.extend([menu::Item::Sep, menu::row(t(Key::KitRemove))]);
                        }
                        let id = ui.id().with(("annex-more", &a.sha256));
                        let r = key::icon_key(ui, Glyph::More, 28.0, true, t(Key::WlMore));
                        if r.clicked() {
                            menu::toggle(ui.ctx(), id);
                        }
                        hit = menu::show_from(ui.ctx(), Some(ui.layer_id()), id, r.rect, ui.clip_rect(), false, 140.0, &items).map(|k| if opens { k } else { k + 1 });
                        if ro {
                            let _ = paint::text(ui, &a.name, Type::Note, c(C::Ink2));
                        } else {
                            let empty = blank && a.name.trim().is_empty();
                            let _ = fields::small(ui, &mut a.name, t(Key::TpNoteName), 220.0, empty);
                        }
                    });
                    let save = path_answer(ui.ctx(), egui::Id::new(("annex-save", &a.sha256)), hit == Some(1), crate::platform::Pick::Folder);
                    match hit {
                        Some(0) => acts.steps.push((Step::AnnexOpen, vec![("sha", a.sha256.clone())])),
                        Some(3) => gone = Some(i),
                        _ => {}
                    }
                    if let Some(dir) = save {
                        acts.steps.push((Step::AnnexSave, vec![("sha", a.sha256.clone()), ("out", dir)]));
                    }
                }
                if !ro && e.form.annexes.len() < miknah_literals::constants::ANNEXES_MAX {
                    asked = f.add_row(ui, t(Key::TpAddAnnex)).clicked();
                }
                if !e.form.annexes.is_empty() {
                    let most = miknah_literals::constants::FILE_MAX_BYTES;
                    let said = format!("{} / 16 MB", crate::house::shown::figure::size_say(weight));
                    let _ = f.info(ui, t(Key::TpOfferFile), if weight > most { card::Show::Mark(Mark::Bad, &said) } else { card::Show::Mono(&said) });
                }
            });
        });
        if let Some(p) = path_answer(ui.ctx(), egui::Id::new("annex-pick"), asked, crate::platform::Pick::File) {
            acts.files.push(p);
        }
        if let Some(i) = gone {
            e.form.annexes.remove(i);
        }
    }

    fn body_editor(&mut self, ui: &mut egui::Ui, e: &mut Editor) {
        let tools = [Key::MdHeading, Key::MdBold, Key::MdItalic, Key::MdList, Key::MdNumbered, Key::MdQuote, Key::MdCode].map(t);
        let bad = e.now.as_ref().err().filter(|b| b.cell == "body").map(|b| fault_words(b, e.cells()));
        let mut import = false;
        card::section(ui, t(Key::TpBody), "", |ui| {
            card::card_pad(ui, egui::vec2(0.0, 0.0), |ui| {
                miknah_ui::mdedit::md_editor_hinted(ui, &format!("paper.{}", e.held.id), &mut e.form.body, tools, EDITOR_H, t(Key::TpBodyHint), |ui| {
                    import = key::key(ui, t(Key::MdImport), Role::Plain, true).clicked();
                });
                paint::rule(ui, 0.0);
                egui::Frame::new().inner_margin(egui::Margin::symmetric(16, 8)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        paint::text(ui, &fill1(Key::MdChars, &e.form.body.chars().count().to_string()), Type::Tiny, c(C::Ink3));
                        if let Some(b) = &bad {
                            paint::text(ui, b, Type::Tiny, c(C::BadInk));
                        }
                    });
                });
            });
        });
        if let Some(p) = path_answer(ui.ctx(), egui::Id::new("body-import"), import, crate::platform::Pick::File) {
            let got = miknah_cli::book::read_file(&p, miknah_literals::constants::FILE_MAX_BYTES).map_err(|f| crate::house::refusal::line(crate::lang::lang(), f.token(), &f.detail())).and_then(|b| String::from_utf8(b).map_err(|_| crate::house::refusal::line(crate::lang::lang(), "E_TERMS_UTF8", "")));
            match got {
                Ok(s) => e.form.body = s.replace("\r\n", "\n"),
                Err(why) => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: why, next: String::new(), detail: None }),
            }
        }
    }

    fn tab_escrow(&mut self, ui: &mut egui::Ui, e: &mut Editor, serving: bool, ro: bool) {
        let bad = |c: &str| e.now.as_ref().err().is_some_and(|b| b.cell == c || (c == "depositPeriods" && b.token.as_deref() == Some("E_TERMS_DEPOSIT")));
        let (dep, extra, bond) = (bad("depositPeriods"), bad("depositExtra"), bad("bond"));
        let coin = e.coin.clone();
        let own = e.form.deposit_own;
        let f0 = &mut e.form;
        card::section(ui, t(Key::TpEscrow), "", |ui| {
            card::form(ui, |ui, f| {
                let typed = f.with(ui, t(Key::TpDepositPeriods), "", |ui| small_unit(ui, &mut f0.deposit_periods, "0", FIELD_DAYS, t(Key::TpPeriodsUnit), dep));
                f0.deposit_own = own || typed;
                f.with(ui, t(Key::TpDepositExtra), t(Key::TpMayNegative), |ui| small_unit(ui, &mut f0.deposit_extra, "0", FIELD_MONEY, &coin, extra));
                f.with(ui, t(Key::TpBond), t(if f0.in_advance { Key::TpBondNeeded } else { Key::TpBondZero }), |ui| small_unit(ui, &mut f0.bond, "0", FIELD_MONEY, &coin, bond));
                let cells = [seg::Cell { text: t(Key::TpByPayer), count: None }, seg::Cell { text: t(Key::TpByProvider), count: None }];
                let hit = f.with(ui, t(Key::TpRowBy), t(if f0.row_by == 1 { Key::TpRowProvider } else { Key::TpRowPayer }), |ui| seg::seg(ui, "ed-row", &cells, usize::from(f0.row_by == 1)));
                if let Some(i) = hit.filter(|_| !ro) {
                    f0.row_by = i as u64;
                }
            });
        });
        if !serving {
            return;
        }
        let rows = trial::escrows(e.cells());
        let coin = (e.coin.clone(), e.decimals);
        let names: Vec<String> = rows.iter().map(|(a, _)| self.cand_name(a)).collect();
        let fig = |x: Option<&miknah_terms::u256::U256>| x.map_or(table::Cell::Note("\u{2014}".into()), |x| table::Cell::Mono(amount(&x.to_dec(), &coin)));
        let make = |i: usize| {
            let name = table::Cell::Text(names[i].clone());
            let cells = match &rows[i].1 {
                Ok(x) => vec![name, fig(x.paying_total.as_ref()), fig(x.serving_total.as_ref()), fig(Some(&x.due_of))],
                Err(f) => vec![name, table::Cell::Note(crate::house::refusal::line(crate::lang::lang(), f.token.name(), "")), table::Cell::Empty, table::Cell::Empty],
            };
            table::Row { cells, click: false, gone: false, on: false }
        };
        let money = table::Col::Auto { min: 150.0, max: 220.0 };
        let cols = [table::col(t(Key::PpCands), table::Col::Fr(1.0)), table::col_r(t(Key::CardPayingEscrow), money), table::col_r(t(Key::CardServingEscrow), money), table::col_r(t(Key::TpPerPeriod), money)];
        let none = if picks::all(e.cells()).is_empty() { t(Key::TpPickFirst).to_string() } else { fill1(Key::TpLacks, &lack_words(&e.missing(Seat::Paying)).join(t(Key::ListJoin))) };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{:?}{}", rows.iter().map(|(a, r)| (a.clone(), r.as_ref().ok().map(|x| x.due_of.to_dec()))).collect::<Vec<_>>(), e.typed_at));
        card::section(ui, t(Key::TpByQuote), "", |ui| table::table_with(ui, "paper-escrow", table::Spec::new(&cols, generation).head(true).empty(&none), rows.len(), make));
    }

    fn tab_claims(&mut self, ui: &mut egui::Ui, e: &mut Editor, ro: bool, acts: &mut Acts) {
        let types = compose::claim_types(e.cells()).unwrap_or_default();
        let side = |c: u64| t(if c == 0 { Key::IdSeatAuthor } else { Key::IdSeatGrantee });
        let make = |i: usize| {
            let x = &types[i];
            let title = x.title.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| t(Key::Unnamed).to_string());
            let sub = format!("{} \u{b7} {}", side(x.claimant), fill1(Key::TpRungsN, &x.ladder.len().to_string()));
            let cells = vec![table::Cell::Two(title, sub), table::Cell::Text(fill1(Key::TpAfterTerm, &lasts(x.claim_window))), table::Cell::Text(fill1(Key::TpRungN, &x.no_judge_rung.to_string())), if ro { table::Cell::Empty } else { table::Cell::Chev }];
            table::Row { cells, click: !ro, gone: false, on: false }
        };
        let cols = [table::col(t(Key::U3RawType), table::Col::Fr(1.2)), table::col(t(Key::TpClaimWindow), table::Col::Fr(1.0)), table::col(t(Key::CdNoJudge), table::Col::Fr(1.0)), table::CHEV];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("claims{}", e.held.at));
        let mut open = None;
        card::section(ui, t(Key::CardClaimType), "", |ui| {
            open = table::table_with(ui, "paper-claims", table::Spec::new(&cols, generation).head(true).empty(t(Key::TpNoTypes)), types.len(), make).clicked.map(|i| i.to_string());
        });
        ui.scope(|ui| {
            if !ro && types.len() < miknah_literals::constants::CLAIM_TYPES_MAX && card::form(ui, |ui, f| f.add_row(ui, t(Key::TpAddType)).clicked()) {
                open = Some("new".into());
            }
        });
        card::group_foot(ui, t(Key::TpDefaultNote));
        if types.iter().any(|x| x.ladder.iter().any(|g| g.unpaid_bps > 0)) {
            card::group_foot(ui, t(Key::TpLastNote));
        }
        if let Some(i) = open.filter(|_| !ro) {
            acts.steps.push((Step::TypeOpen, vec![("i", i)]));
        }
        let cells = e.cells().clone();
        let warns = if ro { Vec::new() } else { warn::of(&types, compose::text_in(&cells, "bond").is_none_or(|b| b == "0"), &warn::Times::of(&cells)) };
        if !warns.is_empty() {
            let title = |k: usize| types.get(k).and_then(|x| x.title.clone()).unwrap_or_default();
            card::form(ui, |ui, f| {
                for w in &warns {
                    let (head, sub) = match w {
                        warn::Warn::LowerUnpaid { kind, low, high } => (title(*kind), fill2(Key::WnLower, &low.to_string(), &high.to_string())),
                        warn::Warn::DefaultRung { kind, rung } => (title(*kind), fill1(Key::WnDefault, &rung.to_string())),
                        warn::Warn::NoClaimWindow { kind } => (title(*kind), t(Key::WnNoWindow).to_string()),
                        warn::Warn::LastUnpaid { kind, window, needs } => (title(*kind), fill2(Key::WnLast, &lasts(*window), &lasts(*needs))),
                        warn::Warn::NoBond => (t(Key::WnNoBond).to_string(), t(Key::WnNoBondSay).to_string()),
                        warn::Warn::NoResponse => (t(Key::WnNoResp).to_string(), t(Key::WnNoRespSay).to_string()),
                        warn::Warn::NoFollowUp => (t(Key::WnNoFollow).to_string(), t(Key::WnNoFollowSay).to_string()),
                    };
                    let _ = f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &head, &sub, false, false, c(C::Ink), |_| ());
                }
            });
        }
        let bad = |c: &str| e.now.as_ref().err().is_some_and(|b| b.cell == c);
        let (resp, follow) = (bad("responseWindow"), bad("followUpWindow"));
        let f0 = &mut e.form;
        card::section(ui, t(Key::ActContest), t(Key::TpNoRemind), |ui| {
            card::form(ui, |ui, f| {
                f.with(ui, t(Key::TpRespWindow), "", |ui| small_unit(ui, &mut f0.respond, "0", FIELD_DAYS, t(Key::TpDaysUnit), resp));
                f.with(ui, t(Key::TpFollowWindow), "", |ui| small_unit(ui, &mut f0.follow, "0", FIELD_DAYS, t(Key::TpDaysUnit), follow));
            });
        });
    }

    fn tab_judges(&mut self, ui: &mut egui::Ui, e: &Editor, ro: bool, acts: &mut Acts) {
        let h = self.shell.desk.held.cands.clone();
        let held = picks::all(e.cells());
        let mut all: Vec<(String, String, bool)> = h.rows.as_ref().and_then(|r| r.as_ref().ok()).map(|r| r.iter().map(|x| (x.row.address.clone(), x.row.label.clone(), x.row.kind == "guild")).collect()).unwrap_or_default();
        for p in &held {
            if !all.iter().any(|(a, ..)| a.eq_ignore_ascii_case(&p.address)) {
                all.push((p.address.clone(), short(&p.address), p.guild));
            }
        }
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Paper) || e.now.is_err();
        let info: Vec<(table::Row, bool)> = all
            .iter()
            .map(|(address, label, guild)| {
                let pick = held.iter().find(|p| p.address.eq_ignore_ascii_case(address));
                let got = h.seen(address).and_then(|x| x.here(e.chain()));
                let state = h.seen(address).map_or(State::Unread, |x| got.map_or(State::Unread, |g| miknah_cands::state::standing(x.flaw.is_some(), g)));
                let detail = got.and_then(|g| g.as_ref().ok());
                let quote = detail.and_then(|d| d.quote_in(e.token())).and_then(|q| q.quote.as_ref().ok());
                let can = state == State::Selectable && quote.is_some();
                let kind = match detail {
                    Some(miknah_cands::view::Detail::Guild(g)) => fill1(Key::TpGuildMembers, &g.members.len().to_string()),
                    _ => t(if *guild { Key::CandsGuild } else { Key::PlCands }).to_string(),
                };
                let mut cells = vec![table::Cell::Switch(pick.is_some(), (can || pick.is_some()) && !busy && !ro), table::Cell::Two(label.clone(), kind)];
                let moved = pick.zip(detail).is_some_and(|(p, d)| !d.amanah().eq_ignore_ascii_case(&p.amanah) || d.quote_in(e.token()).is_none_or(|q| !q.spelling.eq_ignore_ascii_case(&p.quote)));
                match quote {
                    _ if !can && state != State::Selectable => cells.extend([table::Cell::Text(t(state_word(state)).to_string()), table::Cell::Empty, table::Cell::Empty]),
                    None => cells.extend([table::Cell::Text(t(Key::TpNoQuoteHere).to_string()), table::Cell::Empty, table::Cell::Empty]),
                    Some(q) => {
                        cells.push(table::Cell::Two(fill1(Key::TpStandbyN, &percent(q.premium_bps)), fee_formula(q, e.chain(), &self.shell.desk.data)));
                        cells.push(table::Cell::Two(fill1(Key::TpRulingN, &lasts(q.ruling_window)), if q.auto_accept { String::new() } else { fill1(Key::TpAcceptN, &lasts(q.offer_window)) }));
                        cells.push(if moved { table::Cell::Key(t(Key::LeftRefresh).to_string()) } else if q.auto_accept { table::Cell::Pill(t(Key::TpAutoAccept).into(), state_tone(State::Selectable)) } else { table::Cell::Pill(t(Key::TpManual).into(), PillTone::Grey) });
                    }
                }
                (table::Row { cells, click: (can || pick.is_some()) && !busy && !ro, gone: false, on: false }, pick.is_some())
            })
            .collect();
        let cols = [table::col("", table::Col::Px(46.0)), table::col(t(Key::PpCands), table::Col::Fr(1.0)), table::col(t(Key::CandsTabQuotes), table::Col::Fr(1.3)), table::col("", table::Col::Auto { min: 120.0, max: 200.0 }), table::col("", table::Col::Auto { min: 110.0, max: 180.0 })];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{}{busy}{}", e.held.at, held.len()));
        let mut hit = table::Hit::default();
        card::section(ui, t(Key::PpCands), "", |ui| {
            hit = table::table_with(ui, "paper-judges", table::Spec::new(&cols, generation).head(true).empty(t(Key::TpDirEmpty)), info.len(), |i| info[i].0.clone());
        });
        if ro || busy {
            return;
        }
        if let Some((i, _)) = hit.key {
            acts.steps.push((Step::TplPick, vec![("candidate", all[i].0.clone())]));
        } else if let Some(i) = hit.clicked.filter(|i| info[*i].0.click) {
            let on = !info[i].1;
            if on && held.len() >= miknah_literals::constants::CANDIDATES_MAX {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: t(Key::TpMostCands).into(), next: String::new(), detail: None });
                return;
            }
            acts.steps.push((Step::TplPick, vec![("candidate", all[i].0.clone()), ("on", on.to_string())]));
        }
    }
}

#[derive(Default)]
struct Acts {
    steps: Vec<(Step, Vec<(&'static str, String)>)>,
    files: Vec<String>,
}

pub(super) fn paper_state(word: &str, drafts: bool, serving: bool) -> (String, PillTone) {
    let (k, tone) = match (word, drafts) {
        ("signed", true) => (Key::PpSignedInto, PillTone::Ok),
        ("superseded", _) => (Key::PpSuperseded, PillTone::Grey),
        (_, true) if serving => (Key::PpToReview, PillTone::Blue),
        (_, true) => (Key::PpAwaiting, PillTone::Blue),
        ("activated", _) if !serving => (Key::PpActivated, PillTone::Ok),
        ("activated" | "taken", _) => (Key::PpAccepted, PillTone::Ok),
        ("resigned", _) => (Key::PpResigned, PillTone::Grey),
        ("expired", _) => (Key::OrdersStateExpired, PillTone::Grey),
        ("needsResign", _) => (Key::PpNeedsResign, PillTone::Bad),
        ("candidatesMoved", _) => (Key::PpMoved, PillTone::Warn),
        ("unregistered", _) => (Key::PpUnregistered, PillTone::Warn),
        ("voided", _) => (Key::QueueVoided, PillTone::Grey),
        ("open", _) => (Key::PpOpen, PillTone::Blue),
        _ => (Key::SetNotRead, PillTone::Grey),
    };
    (t(k).to_string(), tone)
}

fn tab_period(ui: &mut egui::Ui, e: &mut Editor, ro: bool) {
    let bad = |c: &str| e.now.as_ref().err().is_some_and(|b| b.cell == c);
    let (due, notice, period) = (bad("dueOffset"), bad("notice"), bad("period"));
    let days: Vec<String> = SPANS.iter().map(|d| fill1(Key::LastsDays, &d.to_string())).collect();
    let f0 = &mut e.form;
    let was = f0.days();
    card::section(ui, t(Key::TpPeriodTab), "", |ui| {
        card::form(ui, |ui, f| {
            let mut cells: Vec<seg::Cell> = days.iter().map(|d| seg::Cell { text: d, count: None }).collect();
            cells.push(seg::Cell { text: t(Key::SetTokensCustom), count: None });
            if let Some(i) = f.with(ui, t(Key::CardPeriodLong), "", |ui| seg::seg(ui, "ed-period", &cells, f0.span)).filter(|_| !ro) {
                f0.span = i;
            }
            if f0.span == form::CUSTOM {
                f.with(ui, t(Key::TpDayCount), "", |ui| small_unit(ui, &mut f0.custom, "0", FIELD_DAYS, t(Key::TpDaysUnit), period));
            }
            let cells = [seg::Cell { text: t(Key::TpArrears), count: None }, seg::Cell { text: t(Key::TpAdvance), count: None }];
            if let Some(i) = f.with(ui, t(Key::TpTiming), if f0.in_advance { t(Key::TpNeedsBond) } else { "" }, |ui| seg::seg(ui, "ed-advance", &cells, usize::from(f0.in_advance))).filter(|_| !ro) {
                f0.in_advance = i == 1;
            }
            f.with(ui, t(Key::TpDue), t(if f0.in_advance { Key::TpDueAdvance } else { Key::TpDueArrears }), |ui| small_unit(ui, &mut f0.due, "0", FIELD_DAYS, t(Key::TpDaysUnit), due));
            f.with(ui, t(Key::CardNotice), "", |ui| small_unit(ui, &mut f0.notice, "1", FIELD_DAYS, t(Key::TpPeriodsUnit), notice));
        });
    });
    if f0.days() != was {
        f0.follow_period();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_payer_reads_one_word_for_the_offer_he_opened_and_another_for_the_one_somebody_else_took() {
        assert_ne!(paper_state("activated", false, false).0, paper_state("taken", false, false).0, "victim: one who believes the contract is his and pays into nothing");
        assert_eq!(paper_state("taken", false, true).0, t(Key::PpAccepted));
    }

    #[test]
    fn a_state_the_list_does_not_know_is_never_said_as_accepted() {
        assert_eq!(paper_state("signed", true, false).1, PillTone::Ok);
        assert!([("unread", true), ("open", true), ("", false)].iter().all(|(w, s)| paper_state(w, false, *s).1 != PillTone::Ok), "victim: one who believes his offer was taken");
    }
}
