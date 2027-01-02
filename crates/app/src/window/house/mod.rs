use super::*;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::parts::Page as HPage;

pub(in crate::window) mod addrbook;
mod amend;
mod bench;
mod cands;
mod chat;
mod chatcard;
mod card_sheets;
mod claim;
mod claims;
mod claim_cards;
mod door_card;
mod company;
mod complaint;
mod consent;
mod contracts;
mod doc_sheets;
mod docs;
mod dues;
mod evidence_sheets;
mod export;
pub(in crate::window) mod keyring;
mod renew;
pub(in crate::window) mod first_run;
mod foot;
mod home;
mod pages;
mod paper;
mod paper_sheets;
mod papers;
mod queue;
mod settings;
mod term_cards;
mod wallet;
mod wallet_sheets;
mod widgets;
mod shot;
pub(crate) mod windrive;
use foot::Keys;
use widgets::*;

fn menu_up(ctx: &egui::Context) -> bool {
    menu::is_open(ctx, egui::Id::new("miknah-id-menu"))
}

#[derive(Default)]
pub(super) struct Hx {
    pub(super) hush: miknah_ui::hush::Hush,
    pub(super) toast_fed: Option<(String, String, u64)>,
    pub(super) route_was: Option<Route>,
    pub(super) rail_landing: bool,
    pub(super) opens: bool,
    pub(super) home_seen: String,
    pub(super) woke: bool,
    pub(super) every: fields::SavedEdit,
    pub(super) gas_asked: Vec<u64>,
    up: card_sheets::CardUp,
    filing: claims::Watched,
}

const SHEET_ACTING: &str = "sheet-acting";
const FEE_HOME: &str = "fee-way-home";
const FEE_ON: &str = "fee-way-on";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Acting {
    #[default]
    No,
    Yes,
    Gone,
}

fn sheet_acting(ctx: &egui::Context) -> Acting {
    if send_left(ctx) {
        return Acting::Gone;
    }
    if ctx.data(|d| d.get_temp::<bool>(egui::Id::new(SHEET_ACTING)).unwrap_or(false)) { Acting::Yes } else { Acting::No }
}

fn folded(text: &str, most: usize) -> String {
    let most = most.max(8);
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        let mut left: Vec<char> = line.chars().collect();
        while left.len() > most {
            let at = left[..most].iter().rposition(|c| matches!(c, '-' | ' ' | '/' | ',')).map(|i| i + 1).filter(|i| *i > most / 2).unwrap_or(most);
            out.push(left.drain(..at).collect());
        }
        out.push(left.into_iter().collect());
    }
    out.join("\n")
}

fn whole_val(ui: &egui::Ui, text: &str) -> Val {
    let wide = |s: &str, f: egui::FontId| ui.painter().layout_no_wrap(s.to_string(), f, egui::Color32::BLACK).size().x;
    let one = wide(&"0".repeat(20), miknah_ui::tokens::Type::MonoSmall.font()) / 20.0;
    let label = crate::house::i18n::t(crate::house::i18n::Key::DoorAskFlags);
    let labels = [Some(label.as_str()), crate::lang::twin(&label)].into_iter().flatten().map(|l| wide(l, miknah_ui::tokens::Type::Note.font())).fold(0.0, f32::max);
    let room = ui.available_width() - labels - 32.0;
    let fits = |w: f32| (w / one.max(1.0)).floor() as usize;
    if text.split('\n').all(|l| l.chars().count() <= fits(room - 56.0)) {
        return Val::mono(text.to_string());
    }
    Val::figure(folded(text, fits(room)))
}

impl Win {
    pub(super) fn house(&mut self, a: Act) -> crate::house::act::Said {
        match apply(&mut self.shell, Action::House(a)) {
            Applied::House(said) => said,
            Applied::Trouble(f) => Err(f.said().to_string()),
            _ => Ok(String::new()),
        }
    }

    pub(super) fn step(&mut self, step: Step, args: &[(&str, &str)]) {
        let _ = self.stepped(step, args);
    }

    pub(super) fn stepped(&mut self, step: Step, args: &[(&str, &str)]) -> bool {
        let before = self.shell.desk.sh.toasts.clone();
        let Err(e) = self.house(Act::with(step, args)) else { return true };
        if let Some(t) = crate::house::notice::step_fallback(&before, &self.shell.desk.sh.toasts, &e) {
            self.shell.desk.sh.toast(t);
        }
        false
    }

    pub(super) fn house_go(&mut self, p: Option<HPage>) {
        let to = p.map_or(crate::house::seam::PAGE_HOME, |p| p.name());
        self.step(Step::Page, &[("to", to)]);
    }

    pub(super) fn place_of(p: Option<HPage>) -> Place {
        crate::house::routing::place_of(p)
    }

    pub(super) fn page_of(place: Place) -> Option<Option<HPage>> {
        crate::house::routing::page_of(place)
    }

    pub(super) fn house_detail(&self) -> Option<Route> {
        crate::house::routing::detail(&self.shell)
    }

    pub(super) fn house_detail_open(&mut self, d: &crate::nav::Detail) {
        let (step, args) = crate::house::routing::open_step(d);
        let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.step(step, &args);
    }

    pub(super) fn house_rail_root(&mut self) -> bool {
        self.house_closes(crate::house::routing::back_step);
        true
    }

    fn house_closes(&mut self, step: fn(&Route) -> Option<crate::house::routing::Closing>) {
        if let Some((step, args)) = self.house_detail().and_then(|r| step(&r)) {
            let args: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(step, &args);
        }
    }

    pub(super) fn house_turn_to(&mut self, route: &Route) {
        use crate::house::routing::{back_step, details, turned, up_step, Turned};
        match turned(&details(&self.shell), route) {
            Turned::Up => self.house_closes(up_step),
            Turned::Down => {}
            Turned::Across => self.house_closes(back_step),
        }
    }

    pub(super) fn house_follow(&mut self, now: f64) {
        if let Some(p) = self.shell.desk.goto.take() {
            let place = Self::place_of(p);
            let on_section = matches!(self.route(), Route::Section(_)) && p == Some(HPage::Settings);
            if !on_section && (self.ux.nav.place != Some(place) || !self.route().is_root()) {
                self.go(place, now);
            }
        }
        if let Some(sec) = self.shell.desk.goto_section.take() {
            self.go(Place::Settings(sec), now);
        }
        let route = self.route();
        let mut layers = crate::house::routing::details(&self.shell);
        match layers.pop() {
            Some(r) if route.is_root() || matches!(route, Route::House(_)) => {
                let under: Vec<Route> = std::iter::once(self.hist().bottom().clone()).chain(layers).collect();
                if r == route {
                    self.hist_mut().back = under;
                } else if under.last() != Some(&route) && self.hist().back.last() == Some(&r) {
                    self.back(now);
                } else if crate::house::routing::nested(&r, &route) || route.is_root() {
                    self.push(r, now);
                    self.hist_mut().back = under;
                } else {
                    let h = self.hist_mut();
                    (h.back, h.cur) = (under, r);
                }
            }
            None if matches!(route, Route::House(_)) => {
                if let Route::Root(p) = self.hist().bottom().clone() {
                    self.go(p, now);
                }
            }
            _ => {}
        }
        self.hx.route_was = Some(self.route());
        self.house_toasts(now);
    }

    fn house_toasts(&mut self, now: f64) {
        self.hx.hush.set(&mut self.toasts, self.shell.covered(), now);
        let ms = std::time::Duration::from_secs_f64(now.max(0.0)).as_millis() as u64;
        self.shell.desk.sh.at(ms);
        match crate::house::notice::toast_key(&self.shell.desk.sh) {
            None => self.hx.toast_fed = None,
            Some(key) => {
                if self.hx.toast_fed.as_ref() != Some(&key) {
                    if let Some(t) = self.shell.desk.sh.toasts.first() {
                        let n = crate::house::notice::of_toast(crate::lang::lang(), t);
                        self.hx.hush.say_keys(&mut self.toasts, n.head, &n.next, &n.detail, notice_tone(n.tone), now, Vec::new());
                    }
                    self.hx.toast_fed = Some(key);
                }
            }
        }
        if self.toast_gone() {
            self.shell.desk.sh.toast_done();
            self.hx.toast_fed = None;
        }
    }

    fn toast_gone(&self) -> bool {
        self.hx.toast_fed.is_some() && self.toasts.live() == 0 && self.hx.hush.held() == 0
    }

    pub(super) fn sheet_said(ui: &mut egui::Ui, id: &str, said: Option<&crate::house::parts::Said>) {
        if let Some((line, raw)) = crate::house::shown::said::sheet_line(crate::lang::lang(), said) {
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::err_box(ui, id, &line, "", &crate::house::i18n::t(crate::house::i18n::Key::U3RawError), &raw);
        }
        if let Some(chain) = said.filter(|s| s.name == crate::house::refusal::NO_FEE).and_then(|s| miknah_standard::fault::fee_short_on(&s.detail)) {
            Self::fee_way(ui, chain);
        }
    }

    pub(super) fn fee_way(ui: &mut egui::Ui, chain: u64) {
        let home = ui.ctx().data(|d| d.get_temp::<Vec<u64>>(egui::Id::new(FEE_HOME))).unwrap_or_default();
        let Some(on) = crate::house::purse::gasless_on(&home, chain) else { return };
        ui.add_space(tk::S2);
        if on != chain {
            let name = |c: u64| crate::house::coin::chain_name(c, None);
            states::hint(ui, &crate::fill!(crate::house::i18n::Key::GlEthRoute; name(on), name(chain)));
        }
        if key::key(ui, &crate::house::i18n::t(crate::house::i18n::Key::GlGetEth), Role::Secondary, true).clicked() {
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new(FEE_ON), on));
        }
    }

    fn fee_way_turn(&mut self, ctx: &egui::Context) {
        let home = if self.shell.settings.test_mode() { Vec::new() } else { self.home_chains() };
        let on = ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(FEE_HOME), home);
            d.remove_temp::<u64>(egui::Id::new(FEE_ON))
        });
        if let Some(on) = on {
            self.shell.desk.held.said = None;
            self.house_go(Some(HPage::Wallet));
            self.card_open(Some(card_sheets::Card::Swap(Box::new(wallet_sheets::SwapForm::gas_free(on)))));
        }
    }

    pub(super) fn sheet_head(ui: &mut egui::Ui, title: &str, sub: &str) {
        sheet::title(ui, title, sub);
    }

    pub(super) fn sheet_pick<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        Self::sheet_pick_as(ctx, sheet::Spec::new(id, width), body)
    }

    pub(super) fn sheet_with<B>(ctx: &egui::Context, id: &str, width: f32, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, bool, bool) {
        let (b, hit, back) = Self::sheet_pick(ctx, id, width, body);
        (b, hit == Some(0), back)
    }

    pub(super) fn hero_beside(ui: &mut egui::Ui, title: &str, sub: &str, pills: &[card::HeroPill], right: impl FnOnce(&mut egui::Ui)) {
        let w = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::right_to_left(egui::Align::Min), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 0, top: HERO_TOP, bottom: 0 }).show(ui, |ui| {
                ui.allocate_ui_with_layout(egui::vec2(0.0, HERO_TITLE_H), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = tk::S2;
                    right(ui);
                    for p in pills {
                        if p.live {
                            mark::pill_live(ui, &p.words, p.tone);
                        } else {
                            mark::pill(ui, &p.words, p.tone);
                        }
                    }
                });
            });
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                card::hero(ui, title, sub, false, &[])
            });
        });
    }

    fn own_sheet_up(&self) -> bool {
        self.any_sheet() || self.hx.up.card.is_some() || self.shell.desk.book_form.is_some() || !self.shell.desk.held.papers.made.is_empty() || self.shell.desk.consent.is_some() || self.shell.desk.sh.queue.as_ref().is_some_and(|q| q.ask.is_some())
    }

    pub(super) fn sheet_up(&self) -> bool {
        self.own_sheet_up() || crate::house::approve::awaiting(&self.shell).is_some()
    }

    pub(super) fn house_layers(&mut self, ctx: &egui::Context) {
        self.shell.desk.focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        self.shell.desk.layered = self.own_sheet_up() || menu_up(ctx);
        if let Some(id) = miknah_ui::probe::take_left(ctx) {
            self.shell.sheet_left(&id);
        }
        let (acting, gone) = (self.shell.sheet_acting(), self.shell.steps_gone());
        ctx.data_mut(|d| {
            d.insert_temp(egui::Id::new(SHEET_ACTING), acting);
            d.insert_temp(egui::Id::new(SHEET_GONE), gone);
        });
        self.shell.ours();
        self.house_consent(ctx, motion::now(ctx));
        self.queue_sheets(ctx);
        self.acts_sheet(ctx);
        self.docs_sheet_turn();
        let leaving = match &self.ux.id_modal {
            Some(IdModal::Delete(id)) => Some(id.clone()),
            _ => None,
        };
        self.shell.leaves_turn(leaving.as_deref());
        let over = self.term_over();
        self.shell.term().over = over;
        self.card_sheets(ctx);
        self.book_sheet(ctx);
        self.door_card(ctx);
    }
}

pub fn form_answer() -> miknah_literals::json::Out {
    use miknah_literals::json::Out;
    use miknah_ui::report;
    let num = |v: f32| Out::S(if (v - v.round()).abs() < f32::EPSILON { format!("{}", v as i64) } else { format!("{v}") });
    let rows = |t: Vec<(&'static str, f32)>| {
        Out::O(t.into_iter().map(|(k, v)| (k, num(v))).collect::<Vec<_>>())
    };
    let ctx = egui::Context::default();
    miknah_ui::skin::apply(&ctx);
    Out::O(vec![
        ("floorOk", Out::B(report::floor_ok(&ctx))),
        ("form", rows(report::metrics_rows())),
        (
            "frames",
            Out::O(
                miknah_ui::frames::read_all()
                    .into_iter()
                    .map(|(k, r)| {
                        let v = match r {
                            miknah_ui::frames::Reading::Nums(v) => Out::A(v.into_iter().map(num).collect()),
                            miknah_ui::frames::Reading::Words(v) => Out::A(v.into_iter().map(Out::S).collect()),
                            miknah_ui::frames::Reading::Flags(v) => Out::O(v.into_iter().map(|(k, b)| (k, Out::B(b))).collect()),
                        };
                        (k, v)
                    })
                    .collect::<Vec<_>>(),
            ),
        ),
        ("installed", rows(report::installed_rows(&ctx))),
        ("ok", Out::B(true)),
    ])
}

pub fn shell_headless() -> crate::shell::Shell {
    let ctx = egui::Context::default();
    crate::shell::Shell::boot(miknah_ui::skin::dress(&ctx))
}

const HERO_TOP: i8 = 2;
const HERO_TITLE_H: f32 = tk::S6;

pub(in crate::window) fn notice_tone(t: crate::house::parts::Tone) -> Tone {
    match t {
        crate::house::parts::Tone::Bad => Tone::Bad,
        crate::house::parts::Tone::Ok | crate::house::parts::Tone::Note => Tone::Note,
    }
}

pub(in crate::window) fn cli_anchor_say(machine: &crate::machine::Machine) -> &'static str {
    if miknah_cli::home::anchor_live(machine) { "" } else { t(Key::SetCliAnchorGrey) }
}

fn in_force(machine: &crate::machine::Machine) -> Option<usize> {
    let now = miknah_cli::home::anchor_now(machine);
    crate::machine::CliAnchor::ALL.iter().position(|x| *x == now)
}

pub(in crate::window) fn cli_anchor_seg(ui: &mut egui::Ui, machine: &crate::machine::Machine, cells: &[seg::Cell], cur: usize) -> Option<usize> {
    let live = miknah_cli::home::anchor_live(machine);
    let shown = in_force(machine).unwrap_or(cur);
    ui.add_enabled_ui(live, |ui| seg::seg(ui, "set-cli-anchor", cells, shown)).inner.filter(|_| live)
}

#[cfg(test)]
mod whole_tests {
    #[test]
    fn with_a_credential_the_lit_cell_is_the_one_in_force_and_the_line_says_so() {
        use crate::machine::{CliAnchor, Lasts, Machine};
        let at = |x: CliAnchor| CliAnchor::ALL.iter().position(|y| *y == x);
        let mut m = Machine::default();
        (m.cli_anchor, m.cli_desktop, m.cli_alone) = (CliAnchor::Queue, true, None);
        assert_eq!((super::in_force(&m), super::cli_anchor_say(&m)), (at(CliAnchor::Queue), ""));
        m.cli_alone = Some(Lasts::Never);
        assert_eq!(super::in_force(&m), at(CliAnchor::Send), "victim: one who reads that a program only queues, and whose program sends by itself");
        assert!(!super::cli_anchor_say(&m).is_empty());
    }

    #[test]
    fn a_long_command_on_the_card_is_folded_and_loses_no_letter() {
        let verb = "serving-settings-post-station-default-everywhere";
        let f = super::folded(verb, 20);
        assert!(f.lines().count() > 1 && f.lines().all(|l| l.chars().count() <= 20), "{f}");
        assert_eq!(f.replace('\n', ""), verb, "victim: one who approves a signing whose name was cut in the middle");
        assert_eq!(super::folded("--to 0x01\n--amount 5", 20), "--to 0x01\n--amount 5", "short lines stay");
    }
}
