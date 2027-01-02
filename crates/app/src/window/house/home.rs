use super::cands::state_tone;
use super::contracts::{event_say, more_to_come, named_title};
use super::docs::dec;
use super::dues::named;
use super::*;
use crate::house::cands::state_word;
use crate::house::deals::party;
use crate::house::home::{Find, Other, Whole};
use crate::house::shell::Seat;
use crate::house::term::Of;
use miknah_cands::state::State;
use miknah_contracts::table::Row;
use miknah_home::cards::{self, Act as Event, Sums};
use miknah_home::notes::{Note, Tone as Hue};
use miknah_standard::offered::Word as Offered;
use miknah_terms::derive::Party;
use miknah_ui::house::{ALL_CLEAR_GAP, ALL_CLEAR_MARK, ALL_CLEAR_PAD_X, ALL_CLEAR_PAD_Y, COL_MARK, COL_PILL, COL_TIME, SKEL_FIG, SKEL_LONG, SKEL_MID, SKEL_SHORT};

pub(super) const NO_FIGURE: &str = "--";
const FEE_FITS_W: f32 = 640.0;

pub(in crate::window) fn money_tile(ui: &egui::Ui, title: &str, amounts: &[String]) -> (String, String, bool) {
    let room = ui.available_width() - 2.0 * tk::CARD_PAD_X;
    let fits = |s: &str| miknah_ui::width::elide_to(ui, s, Type::Figure.font(), room) == s;
    let every = amounts.join(" \u{b7} ");
    if fits(&every) {
        return (title.to_string(), every, true);
    }
    if let [one] = amounts
        && let Some((figure, unit)) = one.rsplit_once(' ')
    {
        return (format!("{title} \u{b7} {unit}"), figure.to_string(), fits(figure));
    }
    let shown = (1..amounts.len()).rev().map(|n| format!("{} \u{b7} \u{2026}", amounts[..n].join(" \u{b7} "))).find(|s| fits(s));
    (title.to_string(), shown.unwrap_or(every), false)
}

fn hue(n: &Note) -> Mark {
    match n.kind.tone() {
        Hue::Bad => Mark::Bad,
        Hue::Warn => Mark::Warn,
        Hue::Ok => Mark::Ok,
    }
}

fn all_clear(ui: &mut egui::Ui, s: &str) {
    let w = ui.available_width();
    let text = paint::galley(ui, s, Type::Body, c(C::Ink2));
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, ALL_CLEAR_MARK + ALL_CLEAR_GAP + text.size().y), egui::Sense::hover());
    mark::paint_mark(ui.ctx(), ui.painter(), egui::pos2(rect.center().x, rect.top() + ALL_CLEAR_MARK / 2.0), Mark::Ok, ALL_CLEAR_MARK);
    ui.painter().galley(egui::pos2(rect.center().x - text.size().x / 2.0, rect.top() + ALL_CLEAR_MARK + ALL_CLEAR_GAP), text, c(C::Ink2));
}

enum Go {
    Page(HPage),
    Contract(u64, String),
    Cand(String),
}

struct Figure {
    title: Key,
    amounts: Vec<String>,
    sub: String,
    to: HPage,
}

impl Win {
    fn not_whole(&self, w: Whole) -> Option<String> {
        match w {
            Whole::Yes => None,
            Whole::Reading => Some(t(Key::SyncSyncing).to_string()),
            Whole::NotYet => Some(t(Key::SyncNotYet).to_string()),
            Whole::Away(chains) => Some(fill1(Key::HmUnread, &chains.into_iter().map(|x| self.house_chain_name(x)).collect::<Vec<_>>().join(t(Key::ListJoin)))),
        }
    }

    fn sum_tile(&self, title: Key, s: &Sums, count: Key, to: HPage, told: bool) -> Figure {
        match self.not_whole(self.shell.read_whole(told)) {
            Some(said) => Figure { title, amounts: vec![NO_FIGURE.into()], sub: said, to },
            None => Figure { title, amounts: self.shell.sums_word(s), sub: fill1(count, &s.count.to_string()), to },
        }
    }

    fn balance_tile(&self) -> Figure {
        let (to, title) = (HPage::Wallet, Key::PlStepBalance);
        if let Some(sub) = self.not_whole(self.shell.wallet_whole()) {
            return Figure { title, amounts: vec![NO_FIGURE.into()], sub, to };
        }
        let Some(w) = self.shell.desk.held.purse.wallet().cloned() else { return Figure { title, amounts: vec![NO_FIGURE.into()], sub: String::new(), to } };
        let (total, unpriced) = super::wallet::whole(&w);
        Figure { title, amounts: vec![total], sub: if unpriced > 0 { fill1(Key::HmUnpriced, &unpriced.to_string()) } else { "USD".into() }, to }
    }

    fn figures(&mut self, live: usize) -> [Figure; 4] {
        let todo = miknah_home::notes::to_handle(&self.shell.desk.held.home.open);
        let rows = self.shell.read_whole(false) == Whole::Yes;
        let sub = self.not_whole(self.shell.notes_whole()).unwrap_or_else(|| fill1(Key::HmTodo, &todo.to_string()));
        let running = Figure { title: Key::KtLive, amounts: vec![if rows { live.to_string() } else { NO_FIGURE.into() }], sub, to: if todo > 0 { HPage::Alerts } else { HPage::Contracts } };
        if self.shell.desk.seat() == Seat::Serving {
            let l = &self.shell.desk.held.papers.lists;
            let open = l.offers.iter().filter(|x| matches!(x.word, Some(Offered::Open | Offered::NeedsResign | Offered::CandidatesMoved))).count();
            let read = l.sent.as_ref().is_some_and(Result::is_ok) && l.offers.iter().all(|x| x.word.is_some());
            let templates = l.templates.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.get("templates")).and_then(|v| v.as_arr()).map(|a| a.len());
            let waits = self.not_whole(self.shell.read_whole(false)).unwrap_or_else(|| t(if self.shell.house_in_flight(crate::task::Kind::Papers) || self.shell.asks_chains() { Key::SyncSyncing } else { Key::SyncNotYet }).to_string());
            let h = &self.shell.desk.held.cands;
            let rows = h.rows.as_ref().and_then(|r| r.as_ref().ok());
            let choosable = rows.filter(|r| r.iter().all(|r| !matches!(h.state(&r.row.address), State::Unread | State::Unreachable))).map(|r| r.iter().filter(|r| h.state(&r.row.address) == State::Selectable).count());
            let income = self.shell.income();
            return [
                running,
                self.sum_tile(Key::HmIncome, &income, Key::OsTxsN, HPage::Contracts, true),
                Figure { title: Key::NavOffers, amounts: vec![if read { open.to_string() } else { NO_FIGURE.into() }], sub: templates.map_or_else(|| waits.clone(), |n| fill1(Key::HmTemplates, &n.to_string())), to: HPage::Papers },
                Figure { title: Key::NavCands, amounts: vec![choosable.map_or_else(|| NO_FIGURE.into(), |n| n.to_string())], sub: if choosable.is_some() { t(Key::HomeChoosable).to_string() } else { waits }, to: HPage::Cands },
            ];
        }
        self.shell.wallet_turn();
        let (due, held) = (self.shell.due_this_month(), self.shell.escrowed());
        [running, self.sum_tile(Key::HmDue, &due, Key::TvPeriodsN, HPage::Dues, false), self.sum_tile(Key::WlEscrowed, &held, Key::HmContracts, HPage::Contracts, false), self.balance_tile()]
    }

    fn home_wait(ui: &mut egui::Ui, tiles: usize) {
        if tiles > 0 {
            miknah_ui::grid::tiles(ui, "home-tiles-wait", tiles, |ui, _| {
                card::card(ui, |ui| states::skeleton_lines(ui, &[SKEL_SHORT, SKEL_FIG, SKEL_SHORT]));
            });
        }
        card::card(ui, |ui| states::skeleton_lines(ui, &[SKEL_LONG, SKEL_LONG, SKEL_MID, SKEL_LONG]));
    }

    pub(super) fn home_page(&mut self, ui: &mut egui::Ui) {
        let table = match self.shell.desk.held.deals.table.clone() {
            None => return Self::home_wait(ui, 4),
            Some(Err(s)) => {
                states::err_box(ui, "home", &crate::house::docs::refused_line(&s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            Some(Ok(t)) => t,
        };
        if table.rows.is_empty() && !table.read.reading.is_empty() {
            return Self::home_wait(ui, 4);
        }
        let mut live: Vec<&Row> = table.rows.iter().filter(|r| !r.done()).collect();
        live.sort_by_key(|r| r.deadline().unwrap_or(u64::MAX));
        let figures = self.figures(live.len());
        live.truncate(cards::LISTED);
        let mut go: Option<Go> = None;
        stagger(ui, 0, |ui| {
            miknah_ui::grid::tiles(ui, "home-tiles", figures.len(), |ui, i| {
                let f = &figures[i];
                let (title, figure, whole) = money_tile(ui, t(f.title), &f.amounts);
                let r = card::tile(ui, &card::Tile { title: &title, figure: &figure, mark: None, figure_colour: None, sub: &f.sub, mono_figure: false, clickable: true });
                let r = if whole { r } else { miknah_ui::layer::tip(r, f.amounts.join("\n")) };
                if r.clicked() {
                    go = Some(Go::Page(f.to));
                }
            });
        });
        ui.add_space(tk::CARD_GAP - ui.spacing().item_spacing.y);
        stagger(ui, 1, |ui| {
            if self.shell.desk.seat() == Seat::Serving {
                card::two_cols(ui, tk::SIDE_W, tk::MAIN_MIN_W, |ui, side| match side {
                    card::Side::Main => self.home_contracts(ui, &live, &mut go),
                    card::Side::Side => self.home_cands(ui, &mut go),
                });
            } else {
                self.home_contracts(ui, &live, &mut go);
            }
        });
        ui.add_space(tk::CARD_GAP - ui.spacing().item_spacing.y);
        stagger(ui, 2, |ui| self.events_card(ui));
        match go {
            Some(Go::Page(p)) => self.house_go(Some(p)),
            Some(Go::Contract(chain, k)) => self.contract_go(chain, &k),
            Some(Go::Cand(a)) => {
                self.house_go(Some(HPage::Cands));
                self.step(Step::CandOpen, &[("a", &a)]);
            }
            None => {}
        }
    }

    fn home_contracts(&mut self, ui: &mut egui::Ui, live: &[&Row], go: &mut Option<Go>) {
        let me = party(self.shell.desk.seat());
        let serving = me == Party::Serving;
        let title = table::col(t(Key::QueueColContract), table::Col::Fr(1.4));
        let other = table::col(t(if serving { Key::IdSeatGrantee } else { Key::IdSeatAuthor }), table::Col::Fr(1.0));
        let due = table::col_c(t(Key::KtDue), table::Col::Auto { min: 104.0, max: 150.0 });
        let state = table::col(t(Key::SetZkState), table::Col::Auto { min: 112.0, max: 180.0 });
        let fee = table::col_r(t(Key::CardDues), table::Col::Auto { min: 120.0, max: 220.0 });
        let priced = !serving && ui.available_width() >= FEE_FITS_W;
        let cols: Vec<table::Column<'_>> = match (serving, priced) {
            (true, _) => vec![title, other, due, state],
            (false, true) => vec![other, title, due, state, fee],
            (false, false) => vec![other, title, due, state],
        };
        let words: Vec<_> = live.iter().map(|r| self.row_word(r, me)).collect();
        let make = |i: usize| {
            let (r, (word, tone, due)) = (live[i], &words[i]);
            let title = table::Cell::Text(named_title(r.title.as_deref()));
            let other = table::Cell::Text(if r.other.is_empty() { "\u{2014}".into() } else { self.shell.name_of(&r.other) });
            let due = table::Cell::Mono(due.map_or_else(|| "\u{2014}".to_string(), miknah_contracts::when::short));
            let state = table::Cell::Pill(word.clone(), *tone);
            let coin = self.coin(r.chain, &r.token);
            let mut cells = if serving { vec![title, other, due, state] } else { vec![other, title, due, state] };
            if priced {
                let fee = |d| if r.period == 0 { dec(d, &coin) } else { super::contracts::fee_line(d, r.period, &coin) };
                cells.push(table::Cell::Mono(r.dues.as_ref().map_or_else(|| "\u{2014}".to_string(), fee)));
            }
            table::Row { cells, click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("home{priced}{words:?}"));
        let none = match self.shell.read_whole(false) {
            Whole::Away(_) => t(Key::KtUnreadAll).to_string(),
            w => self.not_whole(w).unwrap_or_else(|| t(Key::HmNoContracts).to_string()),
        };
        let hit = card::section(ui, t(Key::QueueColContract), "", |ui| table::table_with(ui, "home-contracts", table::Spec::new(&cols, generation).head(true).empty(&none), live.len(), make).clicked);
        if let Some(r) = hit.and_then(|i| live.get(i)) {
            *go = Some(Go::Contract(r.chain, r.instance.clone()));
        }
    }

    fn home_cands(&mut self, ui: &mut egui::Ui, go: &mut Option<Go>) {
        let h = &self.shell.desk.held.cands;
        let rows = h.rows.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let hit = card::section(ui, t(Key::NavCands), "", |ui| {
            let Some(rows) = &rows else {
                more_to_come(ui);
                return None;
            };
            let cols = [table::col("", table::Col::Fr(1.0)), table::col_r("", table::Col::Auto { min: COL_PILL, max: 200.0 })];
            let make = |i: usize| {
                let (r, s) = (&rows[i], h.state(&rows[i].row.address));
                let kind = t(if r.row.kind == miknah_cands::table::Side::Guild.word() { Key::CandsGuild } else { Key::PlCands });
                table::Row { cells: vec![table::Cell::Text(format!("{} \u{b7} {kind}", r.row.label)), table::Cell::Pill(t(state_word(s)).to_string(), state_tone(s))], click: true, gone: false, on: false }
            };
            let generation = listed_gen(self.shell.desk.rows_gen, "home-cands");
            table::table_with(ui, "home-cands", table::Spec::new(&cols, generation).empty(t(Key::HmNoCands)), rows.len(), make).clicked.map(|i| rows[i].row.address.clone())
        });
        if let Some(a) = hit {
            *go = Some(Go::Cand(a));
        }
    }

    fn event_row(e: &Event) -> table::Row {
        let words = format!("{} \u{b7} {}", named(&e.title), event_say(&e.line.name));
        table::Row { cells: vec![table::Cell::Mark(Mark::Ok), table::Cell::Text(words), table::Cell::Mono(e.line.at.map(miknah_contracts::when::short).unwrap_or_default())], click: true, gone: false, on: false }
    }

    fn event_cols<'a>() -> [table::Column<'a>; 3] {
        [table::col("", table::Col::Px(COL_MARK)), table::col("", table::Col::Fr(1.0)), table::col_r("", table::Col::Px(COL_TIME))]
    }

    pub(super) fn events_card(&mut self, ui: &mut egui::Ui) {
        let none = self.not_whole(self.shell.read_whole(true));
        let all = self.shell.events();
        let more = all.len() > cards::ACTS;
        let shown = all.len().min(cards::ACTS);
        let make = |i: usize| match all.get(i).filter(|_| i < shown) {
            Some(e) => Self::event_row(e),
            None => table::Row { cells: vec![table::Cell::Empty, table::Cell::Text(t(Key::HmMore).to_string()), table::Cell::Chev], click: true, gone: false, on: false },
        };
        let generation = listed_gen(self.shell.desk.rows_gen, "home-acts");
        let hit = card::section(ui, t(Key::HmActs), "", |ui| {
            table::table_with(ui, "home-activity", table::Spec::new(&Self::event_cols(), generation).empty(none.as_deref().unwrap_or(t(Key::HmNoActs))), shown + usize::from(more), make).clicked
        });
        match hit {
            Some(i) if i < shown => self.event_open(&all[i]),
            Some(_) => {
                let now = self.shell.home_now();
                let from = miknah_contracts::when::day(now.saturating_sub(7 * miknah_home::notes::DAY));
                self.step(Step::HomeActs, &[("open", "true"), ("from", &from), ("to", &miknah_contracts::when::day(now))]);
            }
            None => {}
        }
    }

    fn event_open(&mut self, e: &Event) {
        self.card_open(Some(super::card_sheets::Card::Event { of: Of::new(e.chain, &e.contract), line: Box::new(e.line.clone()) }));
    }

    pub(super) fn acts_sheet(&mut self, ctx: &egui::Context) {
        let Some(was) = self.shell.desk.held.home.find.clone() else { return };
        if self.hx.up.card.is_some() {
            return;
        }
        let all = self.shell.events();
        let (mut q, mut range) = (was.q.clone(), (was.from.clone(), was.to.clone()));
        let good = |d: &str| d.trim().is_empty() || miknah_ui::datepick::parse(d.trim()).is_some();
        let bad = !good(&was.from) || !good(&was.to) || (!was.from.is_empty() && !was.to.is_empty() && was.from > was.to);
        let opt = |d: &str| Some(d.trim().to_string()).filter(|d| !d.is_empty());
        let (from, to) = (opt(&was.from), opt(&was.to));
        let said = |e: &Event| [named(&e.title), miknah_cli::book::number_of(e.chain, &e.contract), event_say(&e.line.name)];
        let hit = |e: &&Event| miknah_contracts::when::within(e.line.at.unwrap_or_default(), from.as_deref(), to.as_deref()) && miknah_contracts::table::hit(&was.q, &said(e).iter().map(String::as_str).collect::<Vec<_>>());
        let none = self.not_whole(self.shell.read_whole(true));
        let found: Vec<&Event> = if bad { Vec::new() } else { all.iter().filter(hit).take(cards::FOUND).collect() };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{was:?}"));
        let now = self.shell.home_now();
        let mut open = None;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("home-acts", PICK_WIDE_W),
            &mut (),
            |ui, ()| {
                sheet::title(ui, t(Key::HmMore), "");
                search_row(ui, "home-acts-search", &mut q, t(Key::HmActsHint), &mut range, now);
                if bad {
                    states::err_box(ui, "home-acts-dates", t(Key::HmDatesBad), t(Key::HmDatesNext), "", "");
                }
                open = table::table_with(ui, "home-acts-rows", table::Spec::new(&Self::event_cols(), generation).empty(none.as_deref().unwrap_or(t(Key::HmNoActs))), found.len(), |i| Self::event_row(found[i])).clicked;
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        let open = open.map(|i| found[i].clone());
        if let Some(e) = open {
            self.event_open(&e);
        } else if out.foot || out.esc {
            self.step(Step::HomeActs, &[("open", "false")]);
        } else if (Find { q: q.clone(), from: range.0.clone(), to: range.1.clone() }) != was {
            self.step(Step::HomeActs, &[("q", &q), ("from", &range.0), ("to", &range.1)]);
        }
    }

    pub(in crate::window) fn house_restored(&mut self) {
        self.card_open(Some(super::card_sheets::Card::Restored));
    }

    pub(super) fn restored_sheet(ctx: &egui::Context) -> Option<super::card_sheets::Go> {
        let out = sheet::show(
            ctx,
            sheet::Spec::new("restored", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                sheet::title(ui, t(Key::RsTitle), "");
                card::form(ui, |ui, f| {
                    for (m, say, sub) in [(Mark::Warn, Key::RsOffers, t(Key::RsOffersSay)), (Mark::Warn, Key::RsConsents, t(Key::RsConsentsSay)), (Mark::Ok, Key::RsChain, "")] {
                        let _ = f.line(ui, Some(card::Lead::Mark(m)), t(say), sub, false, false, c(C::Ink), |_| ());
                    }
                });
            },
            |ui, ()| foot_leave(ui, t(Key::WizFinish), true),
        );
        (out.foot || out.esc).then_some(super::card_sheets::Go::Close)
    }

    fn others_lines(ui: &mut egui::Ui, f: &mut card::Form, all: &[Other]) -> Option<String> {
        let mut go = None;
        for o in all {
            let words = fill2(Key::NtOther, &o.name, &o.count.to_string());
            if f.row_with(ui, Some(Mark::Warn), &words, "", card::Value::Nav, |_| ()).clicked() {
                go = Some(o.id.clone());
            }
        }
        go
    }

    pub(super) fn alerts_page(&mut self, ui: &mut egui::Ui, now: f64) {
        stagger(ui, 0, |ui| self.messages_card(ui));
        let (open, others) = (self.shell.desk.held.home.open.clone(), self.shell.desk.held.home.others.clone());
        let failed = self.shell.desk.held.deals.table.as_ref().and_then(|t| t.as_ref().err()).cloned();
        let whole = self.shell.notes_whole();
        let more = matches!(whole, Whole::Reading | Whole::NotYet) && failed.is_none();
        let still = if failed.is_some() { None } else { self.not_whole(whole) };
        let (mut jump, mut handled, mut switch) = (None, None, None);
        stagger(ui, 1, |ui| {
            if let Some(s) = &failed {
                states::err_box(ui, "alerts", &crate::house::docs::refused_line(s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
            }
            if open.is_empty() && others.is_empty() {
                if let Some(say) = &still {
                    return card::card_pad(ui, egui::vec2(ALL_CLEAR_PAD_X, ALL_CLEAR_PAD_Y), |ui| states::hint(ui, say));
                }
                if failed.is_some() {
                    return;
                }
                return card::card_pad(ui, egui::vec2(ALL_CLEAR_PAD_X, ALL_CLEAR_PAD_Y), |ui| all_clear(ui, t(Key::NtNone)));
            }
            card::form(ui, |ui, f| {
                for n in &open {
                    let line = self.shell.note_line(n);
                    let hit = f.row_with(ui, Some(hue(n)), &line.text, &line.sub, card::Value::Nav, |ui| {
                        if !n.kind.keeps() && key::key(ui, t(Key::QueueHandled), Role::Plain, true).clicked() {
                            handled = Some(n.key.clone());
                        }
                    });
                    if hit.clicked() && handled.is_none() {
                        jump = Some(n.key.clone());
                    }
                }
                switch = Self::others_lines(ui, f, &others);
            });
            if let Some(say) = still.as_ref().filter(|_| more) {
                states::hint(ui, say);
            }
        });
        stagger(ui, 2, |ui| self.events_card(ui));
        if let Some(k) = handled {
            self.step(Step::NoteHandle, &[("reminder", &k)]);
        } else if let Some(k) = jump {
            self.step(Step::NoteOpen, &[("reminder", &k)]);
        } else if let Some(id) = switch {
            if !matches!(self.act(crate::action::Action::SwitchIdentity { id }, now), crate::action::Applied::IdentityKept { .. } | crate::action::Applied::Trouble(_)) {
                self.house_go(Some(HPage::Alerts));
            }
        }
    }
}
