use super::paper::*;
use super::*;
use crate::house::papers::fault_words;
use miknah_draft::form;
use miknah_draft::warn::timed_by_claimant;
use miknah_terms::compose;

const FIELD_NAME: f32 = 240.0;
const FIELD_NOTE: f32 = 280.0;
const FIELD_SMALL: f32 = 80.0;
const FIELD_MONEY: f32 = 184.0;

fn share(ui: &mut egui::Ui, f: &mut card::Form, label: Key, v: &mut String) {
    f.with(ui, t(label), "", |ui| small_unit(ui, v, "0", FIELD_SMALL, "%", false));
}

impl Win {
    pub(super) fn claim_page(&mut self, ui: &mut egui::Ui) {
        let Some(mut e) = self.shell.desk.held.papers.ed.take() else { return };
        let Some(mut k) = e.kind.take() else {
            self.shell.desk.held.papers.ed = Some(e);
            return;
        };
        let (adv, decimals, coin) = (e.form.in_advance, e.decimals, e.coin.clone());
        let value = k.form.value(adv, decimals);
        let mut probe = e.cells().clone();
        let said = if k.form.title.trim().is_empty() {
            t(Key::TyNoName).to_string()
        } else if form::same_type(e.cells(), k.at, &value) {
            t(Key::TySame).to_string()
        } else {
            let all = form::with_type(e.cells(), k.at, value);
            let tried = miknah_draft::cells::put(&mut probe, "claimTypes", &all).and_then(|()| miknah_draft::cells::settled(probe.clone()));
            tried.err().filter(|b| b.cell == "claimTypes").map(|b| fault_words(&miknah_draft::bad::Bad { kind: None, ..b }, e.cells())).unwrap_or_default()
        };
        let fresh = k.at.is_none();
        if !said.is_empty() && !fresh {
            states::banner(ui, states::Banner::Warn, &said, |_| ());
        }
        let head = Some(k.form.title.trim()).filter(|x| !x.is_empty()).unwrap_or(t(if fresh { Key::TpAddType } else { Key::TyEdit }));
        let of = Some(e.form.title.trim()).filter(|x| !x.is_empty()).unwrap_or(t(Key::Unnamed));
        card::hero(ui, head, &format!("{of} \u{b7} {}", t(Key::CardClaimType)), false, &[]);
        let serving = k.form.claimant == 0;
        let notes: Vec<String> = k.form.ladder.iter().map(|g| g.note.clone()).collect();
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                f.with(ui, t(Key::GoodsName), "", |ui| fields::small(ui, &mut k.form.title, t(Key::TyNameHint), FIELD_NAME, false));
                let cells = [seg::Cell { text: t(Key::IdSeatAuthor), count: None }, seg::Cell { text: t(Key::IdSeatGrantee), count: None }];
                if let Some(i) = f.with(ui, t(Key::TyClaimant), "", |ui| seg::seg(ui, "claim-side", &cells, usize::from(!serving))) {
                    k.form.claimant = i as u64;
                }
                f.with(ui, t(Key::TpClaimWindow), t(Key::TyAfter), |ui| small_unit(ui, &mut k.form.days, "0", FIELD_SMALL, t(Key::TpDaysUnit), false));
                let labels: Vec<String> = (0..notes.len()).map(|r| fill1(Key::TpRungN, &r.to_string())).collect();
                let items: Vec<menu::Item> = labels.iter().enumerate().map(|(r, l)| menu::Item::Row(menu::Row { label: l, check: Some(r == k.form.dflt), sub: if r == 0 { t(Key::TyNotUpheld) } else { &notes[r] }, ..Default::default() })).collect();
                let hit = f.with(ui, t(Key::CdNoJudge), t(Key::TyGets), |ui| menu::menu_key(ui, "claim-default", &labels[k.form.dflt.min(labels.len() - 1)], false, 240.0, &items));
                if let Some(r) = hit {
                    k.form.dflt = r;
                }
            });
        });
        card::section(ui, &fill1(Key::TpRungN, "0"), "", |ui| {
            card::form(ui, |ui, f| f.info(ui, t(Key::TyEmpty), card::Show::Text(t(Key::TyNotUpheld))));
        });
        let mut gone = None;
        let removable = k.form.ladder.len() > 2;
        for (r, g) in k.form.ladder.iter_mut().enumerate().skip(1) {
            let cut = ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let cut = card::group_head(ui, &fill1(Key::TpRungN, &r.to_string()), |ui| ui.push_id(("rung-del", r), |ui| removable && key::key(ui, t(Key::SetRemove), Role::Plain, true).clicked()).inner);
            ui.push_id(("rung", r), |ui| {
                card::form(ui, |ui, f| {
                    f.with(ui, t(Key::TyNote), "", |ui| fields::small(ui, &mut g.note, t(Key::TyNoteHint), FIELD_NOTE, false));
                    if serving {
                        share(ui, f, Key::TyUnpaid, &mut g.unpaid);
                        share(ui, f, Key::CardNotice, &mut g.notice);
                    }
                    f.with(ui, t(Key::TyPeriods), "", |ui| small_unit(ui, &mut g.periods, "0", FIELD_SMALL, t(Key::TpPeriodsUnit), false));
                    share(ui, f, Key::TyEscrow, &mut g.escrow);
                    if !serving && adv {
                        share(ui, f, Key::TyPrepaid, &mut g.prepaid);
                    }
                    f.with(ui, t(Key::TyFixed), "", |ui| small_unit(ui, &mut g.fixed, "0", FIELD_MONEY, &coin, false));
                    let cells = [seg::Cell { text: t(Key::TyByClaimant), count: None }, seg::Cell { text: t(Key::TyByRespondent), count: None }];
                    if let Some(i) = f.with(ui, t(Key::TyRulingFee), "", |ui| seg::seg(ui, "claim-bearer", &cells, usize::from(g.bearer == 1))) {
                        g.bearer = i as u64;
                    }
                });
            });
                cut
            }).inner;
            if cut {
                gone = Some(r);
            }
        }
        if let Some(r) = gone {
            k.form.drop_rung(r);
        }
        if k.form.ladder.len() < miknah_literals::constants::LADDER_MAX_RUNGS && card::form(ui, |ui, f| f.add_row(ui, t(Key::TyAddRung)).clicked()) {
            k.form.ladder.push(form::RungForm::new());
        }
        let shown = {
            let mut c = Vec::new();
            miknah_draft::cells::put(&mut c, "claimTypes", &form::with_type(&Vec::new(), None, k.form.value(adv, decimals))).ok().and_then(|()| compose::claim_types(&c).ok()).unwrap_or_default()
        };
        if timed_by_claimant(&shown) {
            card::group_foot(ui, t(Key::TyTimed));
        }
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Paper);
        let (save, del, back) = miknah_ui::formparts::page_bar(ui, |ui| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let save = key::show(ui, key::Key::new(t(Key::ReadNetSave), Role::Primary).enabled(said.is_empty() && !busy).phase(phase).why(&said)).clicked();
            let del = !fresh && key::key(ui, t(Key::TyDelete), Role::Secondary, !busy).clicked();
            (save, del, foot_cancel(ui, true))
        });
        e.kind = Some(k);
        self.shell.desk.held.papers.ed = Some(e);
        if save {
            self.step(Step::TypeSave, &[]);
        } else if del {
            self.step(Step::TypeRemove, &[]);
        } else if back {
            self.step(Step::TypeOpen, &[("open", "false")]);
        }
    }
}
