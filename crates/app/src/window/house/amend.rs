use super::docs::{at_word, dec};
use super::paper::*;
use super::*;
use crate::house::term::{cells_of, Of};
use miknah_amend::doc::{Amendment, Form, Item};
use miknah_amend::wide::Wide;
use miknah_cli::amends::Link;
use miknah_cli::standing::Standing;
use miknah_draft::change::{Cell, Change, How, Item as Row};
use miknah_term::amend::{self, After, No, Stage};
use miknah_terms::num::Signed;

const FIELD_MONEY: f32 = 184.0;
const FIELD_DAYS: f32 = 80.0;
const FIELD_TITLE: f32 = 240.0;
const FIELD_NOTE: f32 = 320.0;
const MENU_W: f32 = 180.0;

type Coin = (String, Option<u8>);

fn how_word(h: How) -> Key {
    match h {
        How::Once => Key::AmOnce,
        How::Each => Key::AmEach,
        How::Own => Key::AmOwn,
    }
}

fn guard_word(n: u8) -> Key {
    match n {
        4 => Key::AmBadItems,
        5 => Key::AmBadDues,
        6 => Key::AmBadDeposit,
        7 => Key::AmBadBond,
        8 => Key::AmBadCap,
        9 => Key::AmBadOver,
        _ => Key::AmOvertaken,
    }
}

fn signed(x: &Signed, c: &Coin) -> String {
    amount(&x.to_dec(), c)
}

fn net_say(x: Option<&Wide>, c: &Coin) -> String {
    let Some(x) = x else { return t(Key::AmByChain).to_string() };
    let size = if x.is_negative() { x.negated() } else { *x };
    let shown = amount(&size.to_dec(), c);
    if size == Wide::ZERO {
        return shown;
    }
    fill1(if x.is_negative() { Key::AmBack } else { Key::AmPays }, &shown)
}

pub(super) fn item_say(i: &Item, c: &Coin) -> String {
    let sum = signed(&i.amount, c);
    match i.form {
        Form::Once { .. } => fill1(Key::AmOnceOf, &sum),
        Form::Base => fill1(Key::AmEachOf, &sum),
        Form::Own { period } => fill2(Key::AmOwnOf, &lasts(period), &sum),
    }
}

pub(super) fn stage_say(l: &Link) -> (Key, PillTone) {
    match l.stage {
        _ if l.overtaken => (Key::AmOvertaken, PillTone::Bad),
        Stage::Stale => (Key::AmOvertaken, PillTone::Bad),
        Stage::Registered => (Key::AmRegistered, PillTone::Ok),
        Stage::ToRegister => (Key::AmToRegister, PillTone::Warn),
        Stage::ToSign => (Key::AmToSign, PillTone::Warn),
        Stage::AwaitingOther => (Key::AmAwaits, PillTone::Blue),
    }
}

impl Win {
    fn after_rows(&self, ui: &mut egui::Ui, f: &mut card::Form, x: &After, was: Option<&Standing>, c: &Coin) {
        let turns = |now: &miknah_terms::u256::U256, then: Option<miknah_terms::u256::U256>| match then {
            Some(w) => format!("{} \u{2192} {}", dec(&w, c), dec(now, c)),
            None => dec(now, c),
        };
        let _ = f.info(ui, t(Key::TpPerPeriod), card::Show::Mono(&turns(&x.dues, was.map(|s| s.live.head.dues))));
        let _ = f.info(ui, t(Key::OrdersKvBond), card::Show::Mono(&turns(&x.deposit, was.map(|s| s.live.escrow.deposit_target))));
        if was.is_some() {
            let _ = f.info(ui, t(Key::OfReserve), card::Show::Mono(&dec(&x.reserve, c)));
        }
        let _ = f.info(ui, t(Key::AmLf), card::Show::Mono(&x.lf.map_or_else(|| t(Key::AmByChain).to_string(), |v| dec(&v, c))));
        let _ = f.info(ui, t(Key::AmPayerNet), card::Show::Mono(&net_say(x.paying.as_ref(), c)));
        let _ = f.info(ui, t(Key::AmProviderNet), card::Show::Mono(&net_say(x.serving.as_ref(), c)));
    }

    pub(super) fn amend_page(&mut self, ui: &mut egui::Ui, k: &Of, seq: u64, s: &Standing) {
        let Some(l) = s.links.iter().find(|l| l.seq == seq).cloned() else {
            card::card(ui, |ui| states::empty(ui, Glyph::File, t(Key::AmNone)));
            return;
        };
        let c = self.term_coin(s);
        let stopped = !s.at_now().running();
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let doc = l.envelope.as_ref().map(|e| &e.amendment);
        let (word, tone) = stage_say(&l);
        let _ = card::hero(ui, &fill1(Key::AmN, &seq.to_string()), &self.term_sub(s), false, &[card::HeroPill { words: t(word).to_string(), tone, live: false }]);
        let over = l.overtaken || l.stage == Stage::Stale;
        let when = |x: Option<u64>| x.map_or_else(|| t(Key::SetNotRead).to_string(), at_word);
        let landed = l.landed.as_ref();
        let (glyph, tint, head, sub) = match l.stage {
            _ if over => (Glyph::Warn, card::Tint::Bad, t(Key::AmOvertaken).to_string(), fill1(Key::AmOvertakenSay, &s.live.head.seq.to_string())),
            Stage::Registered | Stage::Stale => (Glyph::Ok, card::Tint::Ok, t(Key::AmRegistered).to_string(), fill1(Key::AmInForce, &when(landed.and_then(|x| x.at)))),
            Stage::ToSign => {
                let by = match (l.by, l.consents) {
                    (_, [false, false]) => Key::AmDraftedHere,
                    (_, [true, _]) => Key::AmByServing,
                    _ => Key::AmByPaying,
                };
                (Glyph::Warn, card::Tint::Warn, t(Key::AmToSign).to_string(), fill1(by, &at_word(l.made)))
            }
            Stage::ToRegister => (Glyph::Warn, card::Tint::Warn, t(Key::AmBoth).to_string(), t(if stopped { Key::AmStopped } else { Key::AmUntil }).to_string()),
            Stage::AwaitingOther => (Glyph::File, card::Tint::Blue, t(Key::AmAwaits).to_string(), t(Key::AmGive).to_string()),
        };
        let (mut cosign, mut register, mut save) = (false, false, false);
        card::form(ui, |ui, f| {
            f.summary(ui, glyph, tint, &head, None, &sub, |ui| {
                let why = if stopped { t(Key::AmStopped) } else { "" };
                match l.stage {
                    _ if over => {}
                    Stage::ToSign => cosign = key::show(ui, key::Key::new(self.co_word(s.company, t(Key::OsSign)), Role::Commit).enabled(!stopped && !busy).why(why)).clicked(),
                    Stage::ToRegister => register = key::show(ui, key::Key::new(t(Key::ActRegister), Role::Commit).enabled(!stopped && !busy).why(why)).clicked(),
                    Stage::AwaitingOther => save = key::key(ui, t(Key::TpSaveFile), Role::Secondary, !busy).clicked(),
                    Stage::Registered | Stage::Stale => {}
                }
            });
        });
        if let Some(a) = doc {
            self.contents(ui, a, &c);
            if let Some(note) = Some(miknah_amend::compose::note_of(&l.envelope.as_ref().expect("the paper is here").document)).filter(|n| !n.trim().is_empty()) {
                card::section(ui, t(Key::AmNote), "", |ui| text_box(ui, "amend-note", &note, 260.0));
            }
        }
        if let Some(Ok(x)) = &l.after {
            card::section(ui, t(if l.stage == Stage::Registered { Key::AmAfter } else { Key::AmAtReg }), "", |ui| card::form(ui, |ui, f| self.after_rows(ui, f, x, None, &c)));
        }
        let mut again = false;
        card::section(ui, t(Key::AmSignatures), "", |ui| {
            card::form(ui, |ui, f| {
                for (k, on) in [(Key::IdSeatAuthor, l.consents[0]), (Key::IdSeatGrantee, l.consents[1])] {
                    let _ = f.info(ui, t(k), if on { card::Show::Mark(Mark::Ok, t(Key::AmSigned)) } else { card::Show::Mark(Mark::Todo, t(Key::AmUnsigned)) });
                }
                if l.made > 0 {
                    let _ = f.info(ui, t(Key::AmDrafted), card::Show::Mono(&at_word(l.made)));
                }
                if let Some(x) = landed {
                    let _ = f.info(ui, t(Key::AmRegisteredAt), card::Show::Mono(&when(x.at)));
                }
            });
        });
        if doc.is_some() && l.stage != Stage::Registered && !over {
            let both = l.consents == [true, true];
            card::section(ui, t(Key::QueueColAct), "", |ui| card::form(ui, |ui, f| again = f.go(ui, t(if both { Key::AmSaveBoth } else { Key::AmSave }), "", !busy, "").clicked()));
        }
        let mut rows = vec![(t(Key::AmSeq), kv::Val::Mono(seq.to_string())), (t(Key::AmDigest), kv::Val::Mono(l.hash.clone()))];
        rows.extend(doc.map(|a| (t(Key::AmPrev), kv::Val::Mono(miknah_galeed::hash::hex_encode(&a.prev)))));
        rows.push((t(Key::AcAt), kv::Val::Mono(s.instance.clone())));
        rows.extend(landed.map(|x| (t(Key::AmRegTx), kv::Val::Mono(x.tx.clone()))));
        let mut copied = None;
        self.term_details(ui, "amend-details", &rows, landed.and_then(|x| miknah_literals::constants::explorer_tx(s.chain, &x.tx)), &mut copied);
        tell_copied(ui.ctx(), copied);
        if let Some(dir) = path_answer(ui.ctx(), egui::Id::new("amend-save"), save || again, crate::platform::Pick::Folder) {
            self.amend_save(k, seq, &dir);
        }
        if cosign {
            self.step(Step::AmendSign, &[("contract", &k.contract), ("chain", &k.chain.to_string()), ("seq", &seq.to_string())]);
        }
        if register {
            self.shell.term_sheet(crate::house::term::Sheet::Register { of: k.clone(), seq });
        }
    }

    fn contents(&self, ui: &mut egui::Ui, a: &Amendment, c: &Coin) {
        card::section(ui, t(Key::DataContent), "", |ui| {
            card::form(ui, |ui, f| {
                for i in &a.items {
                    let name = i.title.clone().filter(|x| !x.trim().is_empty()).unwrap_or_else(|| t(Key::AmItem).to_string());
                    let _ = f.info(ui, &name, card::Show::Text(&item_say(i, c)));
                }
                let _ = f.info(ui, t(Key::TpDepositPeriods), card::Show::Mono(&a.deposit_periods.to_string()));
                if !a.deposit_extra.size().is_zero() {
                    let _ = f.info(ui, t(Key::TpDepositExtra), card::Show::Mono(&signed(&a.deposit_extra, c)));
                }
                let _ = f.info(ui, t(Key::TpBond), card::Show::Mono(&dec(&a.bond, c)));
                let _ = f.info(ui, t(Key::CardNotice), card::Show::Text(&fill1(Key::TvPeriodsN, &a.notice.to_string())));
                let at = a.items.iter().filter_map(|i| if let Form::Once { at } = i.form { Some(at) } else { None }).max().filter(|t| *t > 0);
                if let Some(x) = at {
                    let _ = f.info(ui, t(Key::AmArrives), card::Show::Text(&at_word(x)));
                }
            });
        });
    }

    pub(super) fn amend_draft(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let c = self.term_coin(s);
        let base = Change::of(&s.sheet, c.1);
        let mut form = match &self.shell.term().form {
            Some((x, f, _)) if x == k => f.clone(),
            _ => base.clone(),
        };
        let was = form.clone();
        let now = self.shell.desk.pace_now();
        let seq = s.live.head.seq + 1;
        let made = form.sheet(c.1, now);
        let bad = made.as_ref().err().copied();
        let tried = made.as_ref().ok().map(|x| amend::trial(&s.deal, &s.live, x));
        let fault = self.draft_fault(s, bad, tried.as_ref());
        let _ = card::hero(ui, &fill1(Key::AmDraftN, &seq.to_string()), &self.term_sub(s), false, &[]);
        let taken = s.links.iter().find(|l| l.stage != Stage::Registered && l.seq == seq && l.consents != [true, true]);
        if let Some(w) = taken.and_then(|l| crate::house::term::replaced_word(Key::AmReplaces, seq, l.consents, crate::house::deals::party(self.shell.desk.seat()))) {
            states::banner(ui, states::Banner::Warn, &w, |_| ());
        }
        let overtaken = matches!(tried, Some(Err(No::Guard(_))));
        if let Some(w) = fault.as_ref().filter(|_| overtaken) {
            states::banner(ui, states::Banner::Bad, w, |_| ());
        }
        let many = form.items.len() > 1;
        let mut gone = None;
        for (i, x) in form.items.iter_mut().enumerate() {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let name = fill1(Key::AmItemN, &(i + 1).to_string());
                if !many {
                    card::group_title(ui, &name);
                } else if card::group_head(ui, &name, |ui| ui.push_id(("amend-gone", i), |ui| key::key(ui, t(Key::KitRemove), Role::Plain, true).clicked()).inner) {
                    gone = Some(i);
                }
                ui.push_id(("amend-item", i), |ui| item_card(ui, i, x, &c, bad));
            });
        }
        if let Some(i) = gone {
            form.items.remove(i);
        }
        card::form(ui, |ui, f| {
            if f.add_row(ui, t(Key::AmAdd)).clicked() {
                form.items.push(Row::new(How::Once));
            }
        });
        card::section(ui, t(Key::TpEscrow), "", |ui| {
            card::form(ui, |ui, f| {
                f.with(ui, t(Key::TpDepositPeriods), "", |ui| small_unit(ui, &mut form.periods, "0", FIELD_DAYS, t(Key::TpPeriodsUnit), bad == Some(Cell::Periods)));
                f.with(ui, t(Key::TpDepositExtra), t(Key::TpMayNegative), |ui| small_unit(ui, &mut form.extra, "0", FIELD_MONEY, &c.0, bad == Some(Cell::Extra)));
                f.with(ui, t(Key::TpBond), "", |ui| small_unit(ui, &mut form.bond, "0", FIELD_MONEY, &c.0, bad == Some(Cell::Bond)));
                f.with(ui, t(Key::CardNotice), "", |ui| small_unit(ui, &mut form.notice, "1", FIELD_DAYS, t(Key::TpPeriodsUnit), bad == Some(Cell::Notice)));
            });
        });
        card::section(ui, t(Key::AmNote), "", |ui| {
            card::form(ui, |ui, f| f.with(ui, t(Key::AmNote), t(Key::ProxyCellOptional), |ui| fields::small(ui, &mut form.note, t(Key::AmNoteHint), FIELD_NOTE, false)));
        });
        if let Some(Ok((_, _, x))) = &tried {
            card::section(ui, t(Key::AmAfter), "", |ui| {
                card::form(ui, |ui, f| {
                    if x.once != Wide::ZERO {
                        let size = if x.once.is_negative() { x.once.negated() } else { x.once };
                        let to = t(if x.once.is_negative() { Key::AmToPaying } else { Key::AmToServing });
                        let when = if x.arrives > 0 { fill1(Key::AmArrivesAt, &at_word(x.arrives)) } else { t(Key::AmArrivesOnReg).to_string() };
                        f.with(ui, t(Key::AmOnceSum), &format!("{to} \u{b7} {when}"), |ui| drop(paint::text(ui, &amount(&size.to_dec(), &c), Type::Mono, c0(C::Ink))));
                    }
                    self.after_rows(ui, f, x, Some(s), &c);
                });
            });
        }
        if form != was || !matches!(&self.shell.term().form, Some((x, ..)) if x == k) {
            self.shell.term().form = Some((k.clone(), form.clone(), base));
        }
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let (sign, back) = miknah_ui::formparts::page_bar(ui, |ui| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let sign = key::show(ui, key::Key::new(self.co_word(s.company, t(Key::OsSign)), Role::Commit).enabled(fault.is_none() && !busy).phase(phase).why(fault.as_deref().unwrap_or_default())).clicked();
            let back = key::key(ui, t(Key::CfBack), Role::Secondary, !busy).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, fault.as_deref().unwrap_or_default(), false));
            (sign, back)
        });
        if back {
            self.step(Step::TermOpen, &[("open", "false")]);
        } else if sign {
            let Ok(cells) = cells_of(&form, s, &self.shell.desk.data.clone(), now) else { return };
            let chain = k.chain.to_string();
            let mut args: Vec<(&str, &str)> = vec![("contract", &k.contract), ("chain", &chain)];
            args.extend(cells.iter().map(|x| ("set", x.as_str())));
            self.step(Step::AmendMake, &args);
        }
    }

    fn draft_fault(&self, s: &Standing, bad: Option<Cell>, tried: Option<&Result<(Vec<u8>, Amendment, After), No>>) -> Option<String> {
        if !s.at_now().running() {
            return Some(t(Key::AmStopped).to_string());
        }
        let key = match (bad, tried) {
            (Some(Cell::Negative(_)), _) => Some(Key::AmBadOwn),
            (Some(Cell::Notice), _) => Some(Key::FtNotice),
            (Some(_), _) => Some(Key::AmBadCell),
            (None, Some(Err(No::Guard(n)))) => Some(guard_word(*n)),
            (None, Some(Err(No::Written(_)))) => Some(Key::AmBadText),
            (None, Some(Err(No::Cell(_)))) => Some(Key::AmBadCell),
            (None, Some(Ok(_))) if s.links.iter().any(|l| l.stage != Stage::Registered && l.consents == [true, true]) => Some(Key::AmWaiting),
            (None, Some(Ok((_, a, _)))) if amend::changes_nothing(&s.sheet, a) => Some(Key::AmNothing),
            _ => None,
        };
        key.map(|k| t(k).to_string())
    }
}

fn c0(x: C) -> egui::Color32 {
    miknah_ui::palette::c(x)
}

fn item_card(ui: &mut egui::Ui, i: usize, x: &mut Row, coin: &Coin, bad: Option<Cell>) {
    card::form(ui, |ui, f| {
        f.key(("amend-item", i));
        let items: Vec<menu::Item> = How::ALL.iter().map(|h| menu::Item::Row(menu::Row { label: t(how_word(*h)), check: Some(*h == x.how), ..Default::default() })).collect();
        let picked = f.with(ui, t(Key::CandsWay), "", |ui| menu::menu_key(ui, &format!("amend-how-{i}"), t(how_word(x.how)), false, MENU_W, &items));
        if let Some(h) = picked.and_then(|n| How::ALL.get(n)) {
            x.how = *h;
        }
        let off = matches!(bad, Some(Cell::Amount(n) | Cell::Negative(n)) if n == i);
        f.with(ui, t(Key::OrdersAmount), t(if x.how == How::Own { Key::AmAbove } else { Key::TpMayNegative }), |ui| small_unit(ui, &mut x.amount, "0", FIELD_MONEY, &coin.0, off));
        match x.how {
            How::Once => drop(f.with(ui, t(Key::AmArrives), t(if x.later.trim().parse::<u64>().is_ok_and(|d| d > 0) { Key::HnAtOnce } else { Key::AmAtOnce }), |ui| small_unit(ui, &mut x.later, "0", FIELD_DAYS, t(Key::AmLater), bad == Some(Cell::Later(i))))),
            How::Own => drop(f.with(ui, t(Key::AmEvery), t(Key::HnFromNext), |ui| small_unit(ui, &mut x.every, "7", FIELD_DAYS, t(Key::AmDaysOnce), bad == Some(Cell::Every(i))))),
            How::Each => drop(f.info(ui, t(Key::AmApplies), card::Show::Text(t(Key::AmNextPeriod)))),
        }
        f.with(ui, t(Key::GoodsName), "", |ui| fields::small(ui, &mut x.title, t(Key::ProxyCellOptional), FIELD_TITLE, false));
    });
}
