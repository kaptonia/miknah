use super::card_sheets::{Card, Go};
use super::docs::{anyone, at_word, dec};
use super::*;
use crate::house::docs::At;
use crate::house::papers::{number, rows, text};
use miknah_cli::renew::{Cause, Line, Stage, View, Why};
use miknah_literals::json::{read, In, Out};
use miknah_terms::u256::U256;

const DAYS_W: f32 = 80.0;

fn as_in(rows: &[Out]) -> Vec<In> {
    read(&miknah_literals::json::write(&Out::A(rows.to_vec()))).ok().and_then(|v| if let In::Arr(a) = v { Some(a) } else { None }).unwrap_or_default()
}

fn can(l: &Line, register: bool) -> bool {
    l.now.is_none() && (register && l.void || l.stage != Stage::NoCandidate)
}

pub(super) fn cause_of(id: &str) -> Cause {
    Cause::read(id).unwrap_or_else(|| Cause::plain(Why::Expiry))
}

impl Win {
    pub(super) fn cause_word(&self, w: &Cause) -> String {
        self.shell.cause_word(w)
    }

    pub(super) fn updates_page(&mut self, ui: &mut egui::Ui, id: &str) {
        let w = cause_of(id);
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        if !busy {
            self.shell.updates_look(&w);
        }
        let u = self.shell.desk.held.keys.updates.clone();
        let got = u.got.as_ref().and_then(|g| g.as_ref().ok()).cloned();
        let shown = got.as_ref().and_then(|v| v.cause.clone()).unwrap_or(w.clone());
        let _ = card::hero(ui, t(Key::UpTitle), &self.cause_word(&shown), false, &[]);
        if let Some(Err(s)) = &u.got {
            states::err_box(ui, "updates-unread", &why_line(&s.name, &s.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
        }
        let Some(v) = got else {
            if !matches!(u.got, Some(Err(_))) {
                card::form(ui, |ui, f| f.line(ui, Some(card::Lead::Mark(Mark::Work)), t(Key::UpReading), "", false, false, c(C::Ink), |_| ()));
            }
            miknah_ui::formparts::page_bar(ui, |ui| self.updates_back(ui, false));
            return;
        };
        let register = u.register && shown.why == Why::Key;
        let todo = v.lines.iter().filter(|l| l.now.is_none()).count();
        if shown.why == Why::Key && todo > 0 {
            card::form(ui, |ui, f| {
                let cells = [seg::Cell { text: t(Key::UpRegister), count: None }, seg::Cell { text: t(Key::UpResign), count: None }];
                let sub = t(if register { Key::UpRegisterSay } else { Key::UpResignSay });
                if let Some(i) = f.with(ui, t(Key::UpHow), sub, |ui| seg::seg(ui, "updates-how", &cells, usize::from(!register))) {
                    self.shell.keys().updates.register = i == 0;
                }
            });
        }
        let mut open = None;
        if v.lines.is_empty() {
            card::card(ui, |ui| states::empty(ui, Glyph::Kit, t(Key::UpNone)));
        } else {
            card::section(ui, &fill1(Key::UpOffersN, &v.lines.len().to_string()), "", |ui| {
                let tabled = |l: &Line| !l.new.is_empty() && !register;
                let (mut from, mut first) = (0, true);
                while from < v.lines.len() {
                    let upto = v.lines[from..].iter().position(tabled).map_or(v.lines.len(), |n| from + n + 1);
                    if !std::mem::take(&mut first) {
                        ui.add_space(miknah_ui::metrics::CARD_GAP);
                    }
                    card::form(ui, |ui, f| {
                        for l in &v.lines[from..upto] {
                            if self.update_line(ui, f, l, register, busy) {
                                open = Some(l.now.clone().unwrap_or_else(|| l.id.clone()));
                            }
                        }
                    });
                    if let Some(l) = v.lines[from..upto].last().filter(|l| tabled(l)) {
                        let coin = self.coin(l.chain, &l.token);
                        ui.add_space(miknah_ui::metrics::CARD_GAP);
                        self.fee_table(ui, &format!("update-fees-{}", l.id), &as_in(&l.new), &as_in(&l.was), &coin, &l.fee, t(Key::OsNoCands));
                    }
                    from = upto;
                }
            });
        }
        for (chain, name, detail) in &v.unread {
            card::form(ui, |ui, f| f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &self.house_chain_name(*chain), &why_line(name, detail), false, false, c(C::Ink2), |_| ()));
        }
        if !busy && todo > 0 && !register && std::mem::take(&mut self.shell.keys().updates.ask) && v.lines.iter().any(|l| can(l, false)) {
            self.card_open(Some(Card::Resign { days: String::new() }));
        }
        let unsaved: Vec<String> = v.lines.iter().filter(|l| !l.saved).filter_map(|l| l.now.clone()).collect();
        let ready: Vec<&Line> = v.lines.iter().filter(|l| can(l, register)).collect();
        let (mut go, mut save) = (false, false);
        miknah_ui::formparts::page_bar(ui, |ui| {
            if !ready.is_empty() {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let word = fill1(if register { Key::UpRegisterN } else { Key::UpResignN }, &ready.len().to_string());
                go = key::show(ui, key::Key::new(&word, Role::Primary).enabled(!busy).phase(phase)).clicked();
            }
            if !unsaved.is_empty() {
                save = key::key(ui, t(Key::DrSavedAll), if ready.is_empty() { Role::Primary } else { Role::Secondary }, !busy).clicked();
            }
            if let Some(s) = self.shell.deal_stop().filter(|_| busy) {
                let _ = paint::text(ui, &fill2(Key::UpRunning, &s.done().to_string(), &ready.len().to_string()), Type::Note, c(C::Ink2));
            }
            self.updates_back(ui, busy);
        });
        if let Some(dir) = path_answer(ui.ctx(), egui::Id::new("updates-save"), save, crate::platform::Pick::Folder) {
            let args: Vec<(&str, &str)> = unsaved.iter().map(|x| ("id", x.as_str())).chain([("out", dir.as_str())]).collect();
            self.step(Step::OfferSave, &args);
        }
        if let Some(x) = open {
            self.step(Step::DocOpen, &[("kind", "sent"), ("id", &x)]);
        }
        if go && register {
            let args: Vec<(&str, &str)> = ready.iter().map(|l| ("id", l.id.as_str())).chain([("by", "consent")]).collect();
            self.step(Step::OfferResign, &args);
        } else if go {
            self.card_open(Some(Card::Resign { days: String::new() }));
        }
    }

    fn update_line(&self, ui: &mut egui::Ui, f: &mut card::Form, l: &Line, register: bool, busy: bool) -> bool {
        let (m, word) = match (&l.now, l.stage) {
            (Some(_), _) if l.saved => (Mark::Ok, Key::PpResigned),
            (Some(_), _) => (Mark::Warn, Key::UpUnsaved),
            (None, _) if busy => (Mark::Work, Key::BtNow),
            (None, Stage::NoCandidate) if !(register && l.void) => (Mark::Bad, Key::UpNoCand),
            (None, Stage::FeesMoved) if !register => (Mark::Warn, Key::UpFeesMoved),
            _ => (Mark::Todo, Key::UpToSign),
        };
        let who = l.paying.as_deref().map_or_else(anyone, |a| self.party(a));
        let title = if l.title.trim().is_empty() { t(Key::Unnamed) } else { &l.title };
        let until = fill1(if l.now.is_some() { Key::UpOldUntil } else { Key::SnUntil }, &at_word(l.until));
        f.key(("update", &l.id));
        f.line(ui, None, &format!("{title} \u{b7} {who}"), &until, false, true, c(C::Ink), |ui| drop(mark::mark_line(ui, m, t(word), Type::Note, c(C::Ink2)))).0.clicked()
    }

    fn updates_back(&mut self, ui: &mut egui::Ui, busy: bool) {
        if key::key(ui, t(Key::ImBack), Role::Secondary, !busy).clicked() {
            self.step(Step::DocOpen, &[("open", "false"), ("all", "true")]);
        }
    }

    pub(super) fn resign_sheet(&mut self, ctx: &egui::Context, was: String) -> Option<Go> {
        let mut days = was.clone();
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let Some(Ok(v)) = self.shell.desk.held.keys.updates.got.clone() else { return Some(Go::Close) };
        let v: std::sync::Arc<View> = v;
        let list: Vec<&Line> = v.lines.iter().filter(|l| can(l, false)).collect();
        let n = list.len().to_string();
        let given = days.trim().parse::<u64>().ok().filter(|d| (1..=365).contains(d));
        let bad = !days.trim().is_empty() && given.is_none();
        let mut args: Vec<(&'static str, String)> = list.iter().map(|l| ("id", l.id.clone())).collect();
        args.extend(given.map(|d| ("valid-days", d.to_string())));
        if !bad && !busy && !list.is_empty() {
            self.shell.plan("offer-resign", &args);
        }
        let plan = self.shell.planned_for("offer-resign", &args).cloned();
        let ok = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        let first = list.first().map(|l| self.coin(l.chain, &l.token)).unwrap_or_default();
        let lack = plan.as_ref().and_then(|p| p.lack(&first, ""));
        let gas = ok.iter().flat_map(|v| rows(v, "chains")).filter(|x| super::doc_sheets::gas_word(x).1).map(|x| self.house_chain_name(number(x, "chainId"))).next();
        let regs = list.iter().filter(|l| l.by_consent).count();
        let grants = ok.as_ref().map_or(0, |v| rows(v, "approvals").len());
        let last = list.iter().map(|l| l.until).max().unwrap_or_default();
        let title = fill1(Key::UpResignN, &n);
        let why = match () {
            () if bad => t(Key::OsDaysSay).to_string(),
            () if lack.is_some() => lack.clone().unwrap_or_default(),
            () if ok.is_none() => t(Key::OfReading).to_string(),
            () if gas.is_some() => fill1(Key::OsNoGas, &(regs + grants).to_string()),
            () => String::new(),
        };
        let stakes: Vec<(u64, String, U256, U256, U256)> = v.promised.iter().map(|(chain, token, sum, held)| {
            let mine = list.iter().filter(|l| l.chain == *chain && l.token.eq_ignore_ascii_case(token)).fold(U256::ZERO, |x, l| miknah_standard::ladder::plus(&x, &l.stake));
            (*chain, token.clone(), mine, miknah_standard::ladder::plus(sum, &mine), *held)
        }).filter(|(_, _, mine, ..)| !mine.is_zero()).collect();
        let note = if !list.is_empty() && list.iter().all(|l| l.void) { Key::UpKeyGone } else if stakes.is_empty() { Key::UpStillOpen } else { Key::UpStillOpenAllow };
        let ((), go, back) = Self::sheet_go(ctx, "resign", tk::SHEET_WIDE, (self.co_word(self.shell.acts_for(None), &title), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, &title, "");
            fields::stack(ui, |ui, st| {
                let line = bad.then(|| (t(Key::OsDaysSay), true));
                st.field(ui, t(Key::U3Window), None, line, |ui, _| {
                    let look = fields::Look { mono: true, bad, ..Default::default() };
                    let unit = |ui: &mut egui::Ui| {
                        ui.add_space(tk::S2);
                        let _ = paint::text(ui, t(Key::CliLastsDays), Type::Note, c(C::Ink2));
                        ui.add_space(tk::S1);
                    };
                    let _ = fields::joined(ui, &mut days, t(Key::UpKeepTerm), DAYS_W * 3.0, look, Some(unit));
                });
            });
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::UpOld), card::Show::Mark(Mark::Warn, &fill1(Key::UpLastExpires, &at_word(last))));
                for (chain, token, _, all, held) in &stakes {
                    let coin = self.coin(*chain, token);
                    let _ = f.info(ui, t(Key::OsAll), card::Show::Mono(&dec(all, &coin)));
                    let short = held.cmp_u(all).is_lt();
                    let shown = dec(held, &coin);
                    let _ = f.info(ui, t(Key::OsHeld), if short { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Mono(&shown) });
                }
                if regs + grants > 0 {
                    let count = (regs + grants).to_string();
                    let (word, short) = if gas.is_some() { (fill1(Key::OsNoGas, &count), true) } else { (fill1(Key::OsTxsN, &count), false) };
                    let _ = f.info(ui, t(Key::FlowTxs), if short { card::Show::Mark(Mark::Warn, &word) } else { card::Show::Text(&word) });
                    for x in ok.iter().flat_map(|v| rows(v, "chains")) {
                        let _ = f.info(ui, &format!("{} \u{b7} {}", t(Key::WlFee), self.house_chain_name(number(x, "chainId"))), card::Show::Mono(&super::doc_sheets::gas_word(x).0));
                    }
                }
            });
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::note_box(ui, t(note));
            Self::sheet_said(ui, "resign-said", said.as_ref());
        });
        if days != was {
            self.hx.up.card = Some(Card::Resign { days: days.clone() });
        }
        if go {
            args.push(("fees-seen", text(ok.as_ref()?, "feesDigest")));
            return Some(Go::Step(Step::OfferResign, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn resign_after(&mut self, ctx: &egui::Context, payout: bool, n: u64) -> Option<Go> {
        let (title, row) = if payout { (Key::UpPayout, Key::UpOldPayout) } else { (Key::UpFund, Key::UpOldFund) };
        let word = fill1(Key::UpResignN, &n.to_string());
        let out = sheet::show(ctx, sheet::Spec::new("resign-after", tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, t(title), "");
            fields::rows(ui, |ui, f| f.info(ui, t(row), card::Show::Text(&fill1(Key::RoCopiesN, &n.to_string()))));
        }, |ui, ()| (key::key(ui, &word, Role::Primary, true).clicked(), foot_leave(ui, t(Key::UpLater), true)));
        let (go, back) = out.foot;
        if go {
            let w = Cause::plain(if payout { Why::Payout } else { Why::Fund });
            self.step(Step::DocOpen, &[("kind", At::Updates(String::new()).word()), ("id", &w.kept())]);
            self.shell.updates_ask(&w);
            return Some(Go::Close);
        }
        (back || out.esc).then_some(Go::Close)
    }

    pub(super) fn keys_sheet_turn(&mut self) {
        if self.hx.up.taken() || self.hx.up.card.is_some() {
            return;
        }
        if let Some((payout, n)) = self.shell.keys().after.take() {
            self.card_open(Some(Card::ResignAfter { payout, n }));
        }
    }
}

fn why_line(name: &str, detail: &str) -> String {
    crate::house::refusal::line(crate::lang::lang(), name, detail)
}
