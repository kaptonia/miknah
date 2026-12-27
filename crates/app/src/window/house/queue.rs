use super::*;
use crate::house::exec::queue::{SHEET_RAISE, SHEET_VOID};
use crate::house::queue::{act_name, Ask, Row, State, View as Sent};
use crate::nav::Detail;
use crate::task::Kind;

const STATUS_MIN_W: f32 = 112.0;

fn pill_tone(s: State) -> PillTone {
    match s {
        State::Waiting | State::Voided => PillTone::Grey,
        State::Landed => PillTone::Ok,
        State::Lost | State::Reverted | State::Unrecorded => PillTone::Bad,
    }
}

fn short(a: &str) -> String {
    miknah_contracts::table::short(a)
}

impl Win {
    pub(super) fn queue_page(&mut self, ui: &mut egui::Ui, route: &Route) {
        let Some(v) = self.shell.desk.sh.queue.clone() else {
            states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            return;
        };
        match route {
            Route::House(Detail::Sent(tx)) => match v.find(tx) {
                Some(r) => self.queue_item(ui, r, v.said.as_ref()),
                None => card::card(ui, |ui| states::empty(ui, Glyph::Queue, t(Key::QueueEmpty))),
            },
            _ => self.queue_list(ui, &v),
        }
    }

    fn queue_list(&mut self, ui: &mut egui::Ui, v: &Sent) {
        if let Some(Err(s)) = &v.rows {
            let lang = crate::lang::lang();
            states::err_box(ui, "queue-unread", &crate::house::refusal::line(lang, &s.name, &s.detail), "", t(Key::U3RawError), &format!("{} · {}", s.name, s.detail));
            return;
        }
        let Some(Ok(rows)) = &v.rows else {
            states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            return;
        };
        let kind = table::Column { head: t(Key::U3RawType), ..table::TYPE };
        let status = table::col(t(Key::SetZkState), table::Col::Fit { min: STATUS_MIN_W, max: STATUS_MIN_W * 2.0 });
        let cols = [kind, table::col(t(Key::QueueColAct), table::Col::Fr(1.0)), table::col(t(Key::QueueColContract), table::Col::Fr(1.0)), status, table::CHEV];
        let make = |i: usize| {
            let r = &rows[i];
            let whose = r.title.clone().or_else(|| r.contract.as_deref().map(short)).unwrap_or_else(|| short(&r.to));
            let cells = vec![
                table::Cell::Tag(t(if r.contract.is_some() { Key::QueueOfContract } else { Key::QueueSentDirect }).to_string()),
                table::Cell::Text(act_name(r)),
                table::Cell::Text(whose),
                table::Cell::Pill(t(r.state.pill()).to_string(), pill_tone(r.state)),
                table::Cell::Chev,
            ];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, "");
        let hit = table::table_with(ui, "queue", table::Spec::new(&cols, generation).head(true).empty(t(Key::QueueEmpty)), rows.len(), make).clicked;
        if let Some(r) = hit.and_then(|i| rows.get(i)) {
            self.step(Step::QueueOpen, &[("tx", &r.tx)]);
        }
    }

    fn queue_item(&mut self, ui: &mut egui::Ui, r: &Row, said: Option<&crate::house::parts::Said>) {
        let name = act_name(r);
        let sub = r.title.clone().or_else(|| r.contract.as_deref().map(short)).unwrap_or_else(|| t(Key::QueueSentDirect).to_string());
        Self::hero_beside(ui, &name, &sub, &[], |_| {});
        let mut press: Option<(Step, bool)> = None;
        let free = !self.shell.tasks.in_flight(Kind::QueueAct);
        let held = self.shell.write_why(crate::house::shell::Write::Chain(r.chain));
        card::form(ui, |ui, f| press = state_line(ui, f, r, free, held.as_deref()));
        if let Some(s) = said {
            let lang = crate::lang::lang();
            states::err_box(ui, "queue-said", &crate::house::refusal::line(lang, &s.name, &s.detail), "", t(Key::U3RawError), &format!("{} · {}", s.name, s.detail));
        }
        let mut copied = None;
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                let mut c = None;
                if !r.to.is_empty() {
                    c = f.info(ui, t(Key::QueueSentTo), card::Show::Short(&r.to)).or(c);
                }
                let _ = f.info(ui, t(Key::SetNetwork), card::Show::Text(&self.house_chain_name(r.chain)));
                c = f.info(ui, t(Key::QueueSentFrom), card::Show::Short(&r.from)).or(c);
                if let Some(n) = r.nonce.filter(|_| r.state != State::Lost) {
                    let _ = f.info(ui, "nonce", card::Show::Mono(&n.to_string()));
                }
                copied = c;
            });
        });
        let url = miknah_literals::constants::explorer_tx(r.chain, &r.tx);
        let mut rows: Vec<(&str, kv::Val)> = vec![(t(Key::WlHash), kv::Val::Mono(r.tx.clone())), (t(Key::QueueSentFrom), kv::Val::Mono(r.from.clone()))];
        if !r.to.is_empty() {
            rows.push((t(Key::QueueSentTo), kv::Val::Mono(r.to.clone())));
        }
        if let Some(c) = &r.contract {
            rows.push((t(Key::QueueColContract), kv::Val::Mono(c.clone())));
        }
        let mut explorer = false;
        card::form(ui, |ui, f| {
            explorer = url.is_some() && f.go(ui, t(Key::OrdersExplorer), "", true, "").clicked();
            let (detail, widest) = detail_rows_of(ui, &rows);
            copied = f.details(ui, "queue-item-details", t(Key::SetEvidence), &detail, widest).or(copied.take());
        });
        tell_copied(ui.ctx(), copied);
        if let Some(u) = url.filter(|_| explorer)
            && let Err(e) = crate::house::platform::open_foreign(&u)
        {
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: e, next: String::new(), detail: None });
        }
        if let Some((step, _)) = press {
            self.step(step, &[("tx", &r.tx)]);
        }
    }

    pub(super) fn queue_sheets(&mut self, ctx: &egui::Context) {
        let Some(q) = &self.shell.desk.sh.queue else { return };
        let (Some(ask), Some(r)) = (q.ask, q.shown().cloned()) else { return };
        let acting = self.shell.tasks.in_flight(Kind::QueueAct);
        let raise = ask == Ask::Raise;
        let over = raise && r.state != State::Waiting;
        let id = if raise { SHEET_RAISE } else { SHEET_VOID };
        let fee = q.fee.clone();
        let (_, go, back) = Self::sheet_with(ctx, id, miknah_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, t(if raise { Key::QueueRaiseTitle } else { Key::QueueVoidTitle }), &act_name(&r));
            if over {
                states::banner(ui, states::Banner::Ok, t(Key::QueueLandedMeanwhile), |_| ());
                Self::sheet_keys(keys, t(Key::ToastClose), None);
                return;
            }
            let mut all = vec![(t(Key::SendTx), kv::Val::Mono(short(&r.tx)))];
            all.extend(r.nonce.map(|n| ("nonce", kv::Val::Mono(n.to_string()))));
            match &fee {
                _ if !raise => {}
                Some(Ok(w)) => all.push((t(Key::WlFee), kv::Val::text(w))),
                Some(Err(_)) => {}
                None => all.push((t(Key::WlFee), kv::Val::Quiet("\u{2026}".into()))),
            }
            kv::kv(ui, &all);
            if let Some(Err(s)) = &fee {
                Self::sheet_said(ui, "queue-fee", Some(s));
            }
            if !raise {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::QueueVoidNote));
            }
            let ready = !acting && (!raise || matches!(fee, Some(Ok(_))));
            let (word, role) = if raise { (Key::QueueRaise, Role::Commit) } else { (Key::OrdersVoidKey, Role::Danger) };
            Self::sheet_keys(keys, t(Key::CfBack), Some((t(word), role, ready)));
        });
        let step = if raise { Step::QueueRaise } else { Step::QueueVoid };
        if go {
            self.step(step, &[("tx", &r.tx), ("go", "true")]);
        } else if back {
            self.step(step, &[("tx", &r.tx), ("close", "true")]);
        }
    }
}

fn state_line(ui: &mut egui::Ui, f: &mut card::Form, r: &Row, free: bool, held: Option<&str>) -> Option<(Step, bool)> {
    let live = free && held.is_none();
    let why = held.unwrap_or_default();
    let (mark, head, sub) = match r.state {
        State::Waiting => (Mark::Busy, Key::QueueWaiting, fill1(Key::OrdersNoteSentWaiting, &short(&r.tx))),
        State::Lost => (Mark::Bad, Key::LostHead, fill1(Key::LostSub, &short(&r.tx))),
        State::Unrecorded => (Mark::Bad, Key::QueueUnrecordedHead, fill1(Key::QueueUnrecordedSub, &act_name(r))),
        State::Reverted => (Mark::Bad, Key::QueueLandedDidNothing, String::new()),
        State::Landed => (Mark::Ok, Key::MsgEvOnChain, String::new()),
        State::Voided => (Mark::Todo, Key::QueueVoided, String::new()),
    };
    let (_, hit) = f.line(ui, Some(card::Lead::Mark(mark)), t(head), &sub, false, false, c(C::Ink), |ui| {
        let mut one = |word: Key, role: Role, on: bool, why: &str| key::show(ui, key::Key::new(t(word), role).enabled(on).why(why)).clicked();
        let mut hit = None;
        match r.state {
            State::Waiting => {
                let _ = one(Key::OrdersVoidKey, Role::Secondary, false, t(Key::QueueStillHeld));
                if one(Key::QueueRaise, Role::Secondary, live, why) {
                    hit = Some((Step::QueueRaise, true));
                }
            }
            State::Lost => {
                if one(Key::OrdersVoidKey, Role::Secondary, live, why) {
                    hit = Some((Step::QueueVoid, true));
                }
                if one(Key::GoodsResend, Role::Guide, live, why) {
                    hit = Some((Step::QueueResend, false));
                }
            }
            State::Unrecorded => {
                if one(Key::QueueCheck, Role::Guide, live, why) {
                    hit = Some((Step::QueueCheck, false));
                }
            }
            State::Reverted => {
                if one(Key::QueueHandled, Role::Plain, live, why) {
                    hit = Some((Step::QueueHandled, false));
                }
            }
            State::Landed | State::Voided => {}
        }
        hit
    });
    hit
}
