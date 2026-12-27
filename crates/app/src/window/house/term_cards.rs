use super::card_sheets::{Card, Go};
use super::doc_sheets::gas_word;
use super::docs::at_word;
use super::paper::*;
use super::*;
use crate::house::docs::{refused_line, Args};
use crate::house::papers::{number, rows, text};
use crate::house::parts::Said;
use crate::house::term::{coin, Of, SHEET_DRAW, SHEET_NOTICE, SHEET_PAY, SHEET_REGISTER, SHEET_RELEASE};
use miknah_cli::standing::Standing;
use miknah_literals::json::In;
use miknah_term::{end, pay};
use miknah_terms::u256::U256;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct Watch {
    digest: String,
    now: Option<In>,
    was: Option<In>,
}

impl Watch {
    fn see(&mut self, v: &In) {
        let digest = text(v, "figuresDigest");
        if self.digest == digest && self.now.is_some() {
            return;
        }
        self.was = self.was.take().or_else(|| self.now.take());
        (self.digest, self.now) = (digest, Some(v.clone()));
    }

    fn moved(&self) -> bool {
        self.was.as_ref().is_some_and(|w| text(w, "figuresDigest") != self.digest)
    }
}

struct Look {
    watch: Watch,
    ok: Option<In>,
    lack: Option<String>,
}

type Coin = (String, Option<u8>);

fn at<'a>(v: &'a In, path: &str) -> Option<&'a str> {
    path.split('.').try_fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => v.as_arr()?.get(i),
        Err(_) => v.get(k),
    })?.as_str()
}

fn money(ui: &mut egui::Ui, f: &mut card::Form, k: Key, l: &Look, path: &str, coin: &Coin) {
    let of = |v: Option<&In>| v.and_then(|v| at(v, path)).map(|x| if x == "0" && k == Key::CardStandby { t(Key::Nothing).to_string() } else { amount(x, coin) });
    let Some(now) = of(l.ok.as_ref()) else { return };
    match of(l.watch.was.as_ref()).filter(|was| *was != now) {
        Some(was) => {
            let shown = format!("{now} \u{b7} {}", fill1(Key::OsWas, &was));
            let _ = f.info(ui, t(k), card::Show::Mark(Mark::Warn, &shown));
        }
        None => drop(f.info(ui, t(k), card::Show::Mono(&now))),
    }
}

fn moment(ui: &mut egui::Ui, f: &mut card::Form, k: Key, l: &Look, name: &str, say: &dyn Fn(u64) -> String) {
    let Some(v) = &l.ok else { return };
    let now = number(v, name);
    match l.watch.was.as_ref().map(|w| number(w, name)).filter(|w| *w != now) {
        Some(was) => {
            let shown = format!("{} \u{b7} {}", say(now), fill1(Key::OsWas, &say(was)));
            let _ = f.info(ui, t(k), card::Show::Mark(Mark::Warn, &shown));
        }
        None => drop(f.info(ui, t(k), card::Show::Text(&say(now)))),
    }
}

fn below(ui: &mut egui::Ui, l: &Look, note: &str) {
    ui.add_space(miknah_ui::metrics::CARD_GAP);
    if l.watch.moved() {
        states::banner(ui, states::Banner::Warn, t(Key::TmMoved), |_| ());
    }
    match &l.lack {
        Some(w) => states::banner(ui, states::Banner::Bad, w, |_| ()),
        None if !note.is_empty() => states::note_box(ui, note),
        None => {}
    }
}

fn fee_row(ui: &mut egui::Ui, f: &mut card::Form, l: &Look) {
    if let Some(v) = &l.ok {
        let (gas, short) = gas_word(v);
        let _ = f.info(ui, t(Key::WlFee), if short { card::Show::Mark(Mark::Warn, &gas) } else { card::Show::Mono(&gas) });
    }
}

fn waits(l: &Look) -> String {
    match &l.lack {
        Some(w) => w.clone(),
        None if l.ok.is_none() => t(Key::OfReading).to_string(),
        None => String::new(),
    }
}

pub(super) fn approves(v: Option<&In>) -> bool {
    v.is_some_and(|v| !rows(v, "approvals").is_empty())
}

fn as_link(text: &str) -> String {
    use miknah_literals::literals::{PREFIX_RELEASE, PREFIX_RELEASE_SCHEME};
    text.strip_prefix(PREFIX_RELEASE).map_or_else(|| text.to_string(), |rest| format!("{PREFIX_RELEASE_SCHEME}{rest}"))
}

impl Win {
    pub(super) fn term_over(&self) -> Option<Of> {
        match &self.hx.up.card {
            Some(Card::Pay { of, .. } | Card::Notice { of, .. } | Card::Draw { of, .. } | Card::Release { of, .. } | Card::Register { of, .. }) => Some(of.clone()),
            _ => None,
        }
    }

    pub(super) fn stands(&mut self, k: &Of) -> Result<Arc<Standing>, Option<String>> {
        self.shell.term_look_again(k);
        match self.shell.desk.held.term.look(k) {
            None => Err(None),
            Some(Err(s)) => Err(Some(refused_line(s))),
            Some(Ok(s)) => Ok(s.clone()),
        }
    }

    pub(super) fn term_coin(&self, s: &Standing) -> Coin {
        coin(s, &self.shell.desk.data)
    }

    fn look(&mut self, verb: &'static str, args: &Args, mut watch: Watch, coin: &Coin) -> Look {
        if !self.card_busy() {
            self.shell.plan(verb, args);
        }
        let plan = self.shell.planned_for(verb, args).cloned();
        let ok = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        if let Some(v) = &ok {
            watch.see(v);
        }
        let ok = ok.or_else(|| watch.now.clone().filter(|_| plan.is_none()));
        Look { watch, ok, lack: plan.as_ref().and_then(|p| p.lack(coin, "")) }
    }

    fn term_said(&self) -> Option<Said> {
        self.shell.desk.held.said.as_ref().map(|s| Said { detail: refused_line(s), ..s.clone() })
    }

    fn unread_sheet(&mut self, ctx: &egui::Context, id: &'static str, title: &str, why: Option<&str>) -> Option<Go> {
        let out = sheet::show(ctx, sheet::Spec::new(id, tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, title, "");
            match why {
                None => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                Some(w) => states::note_box(ui, w),
            }
        }, |ui, ()| foot_leave(ui, t(Key::ToastClose), true));
        (out.foot || out.esc).then_some(Go::Close)
    }

    pub(super) fn pay_sheet(&mut self, ctx: &egui::Context, of: Of, watch: Watch) -> Option<Go> {
        let busy = self.card_busy();
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_PAY, t(Key::DuPayTitle), why.as_deref()),
        };
        let Some(next) = pay::next(&s.deal, &s.live) else { return self.unread_sheet(ctx, SHEET_PAY, t(Key::DuPayTitle), Some(t(Key::DuNoPeriod))) };
        if s.paying == Some(next.n) && !busy {
            return self.unread_sheet(ctx, SHEET_PAY, t(Key::DuPayTitle), Some(t(Key::WlFlowWait)));
        }
        let (c, said) = (self.term_coin(&s), self.term_said());
        let period = (next.n + 1).to_string();
        let mut args = of.args();
        args.push(("period", period.clone()));
        let l = self.look("pay", &args, watch, &c);
        self.hx.up.card = Some(Card::Pay { of: of.clone(), watch: l.watch.clone() });
        let two = approves(l.ok.as_ref());
        let (word, why) = (t(if two { Key::DuApprovePay } else { Key::ActPay }), waits(&l));
        let ((), go, back) = Self::sheet_go(ctx, SHEET_PAY, tk::SHEET_W, (word, Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, &fill1(Key::ActPayPeriod, &period), &format!("{} \u{b7} {}", s.title, fill1(Key::DuDueAt, &at_word(next.due))));
            let Some(v) = &l.ok else {
                if l.lack.is_none() {
                    states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
                }
                below(ui, &l, "");
                return;
            };
            let copied = fields::rows(ui, |ui, f| {
                for (k, path) in [(Key::CardDues, "periods.0.dues"), (Key::CardStandby, "periods.0.standby"), (Key::CardTotal, "periods.0.total")] {
                    money(ui, f, k, &l, path, &c);
                }
                let of = |k: &str| v.get("vault").map(|x| text(x, k)).unwrap_or_default();
                let (fund, held, allowed) = (of("address"), of("held"), of("allowed"));
                let copied = f.info(ui, t(Key::DuFromVault), card::Show::CopyAs(&short(&fund), &fund));
                let short_of = |x: &str| U256::from_dec(x).zip(U256::from_dec(at(v, "periods.0.total").unwrap_or_default())).is_some_and(|(h, n)| h.cmp_u(&n).is_lt());
                for (k, raw) in [(Key::PlStepBalance, &held), (Key::OsAllowed, &allowed)] {
                    let shown = if raw.len() >= 77 { t(Key::WlUnlimited).to_string() } else { amount(raw, &c) };
                    let _ = f.info(ui, t(k), if k == Key::PlStepBalance && short_of(raw) { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Mono(&shown) });
                }
                fee_row(ui, f, &l);
                copied
            });
            tell_copied(ui.ctx(), copied);
            below(ui, &l, if two { t(Key::DuTwoTxs) } else { "" });
            Self::sheet_said(ui, "pay-said", said.as_ref());
        });
        if go {
            args.push(("figures-seen", l.watch.digest));
            return Some(Go::Step(Step::Pay, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn notice_sheet(&mut self, ctx: &egui::Context, of: Of, watch: Watch) -> Option<Go> {
        let busy = self.card_busy();
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_NOTICE, t(Key::ActTerminate), why.as_deref()),
        };
        let (c, said, args) = (self.term_coin(&s), self.term_said(), of.args());
        let l = self.look("terminate", &args, watch, &c);
        self.hx.up.card = Some(Card::Notice { of: of.clone(), watch: l.watch.clone() });
        let why = waits(&l);
        let ((), go, back) = Self::sheet_go(ctx, SHEET_NOTICE, tk::SHEET_W, (t(Key::ActTerminate), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::ActTerminate), &s.title);
            if l.ok.is_none() && l.lack.is_none() {
                states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            }
            if l.ok.is_some() {
                fields::rows(ui, |ui, f| {
                    moment(ui, f, Key::CardLast, &l, "last", &|n| fill1(Key::CardPeriodN, &n.to_string()));
                    moment(ui, f, Key::NoTermEnds, &l, "stops", &at_word);
                    moment(ui, f, Key::CardNotice, &l, "notice", &|n| fill1(Key::NoAsUsual, &n.to_string()));
                    moment(ui, f, Key::NoReturnable, &l, "releaseFrom", &at_word);
                    fee_row(ui, f, &l);
                });
            }
            below(ui, &l, t(Key::NoOnce));
            Self::sheet_said(ui, "terminate-said", said.as_ref());
        });
        if go {
            let mut args = args;
            args.push(("figures-seen", l.watch.digest));
            return Some(Go::Step(Step::Terminate, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn draw_sheet(&mut self, ctx: &egui::Context, of: Of, settle: bool) -> Option<Go> {
        let title = t(if settle { Key::BoActAdvance } else { Key::ActDraw });
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_DRAW, title, why.as_deref()),
        };
        let (word, _, then) = s.word_now(crate::house::deals::party(self.shell.desk.seat()));
        if !then.is_some_and(miknah_standard::state::Then::ends_it) || settle != (word == miknah_standard::state::Word::AcceptOverdue) {
            return Some(Go::Close);
        }
        let ((), go, back) = Self::sheet_go(ctx, SHEET_DRAW, tk::SHEET_W, (title, Role::Commit, true, ""), false, |ui| {
            Self::sheet_head(ui, title, &s.title);
            states::banner(ui, states::Banner::Warn, &super::contracts::what_follows(&s.at_now(), word, then), |_| ());
            states::note_box(ui, t(Key::DwNoBack));
        });
        if go {
            self.step(if settle { Step::Advance } else { Step::Redraw }, &[("contract", &of.contract), ("chain", &of.chain.to_string())]);
            self.shell.sheet_done(crate::task::Kind::Deal);
        }
        (go || back).then_some(Go::Close)
    }

    pub(super) fn release_sheet(&mut self, ctx: &egui::Context, of: Of, theirs: Option<String>, watch: Watch) -> Option<Go> {
        let busy = self.card_busy();
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_RELEASE, t(Key::ActRelease), why.as_deref()),
        };
        let due = end::due(&s.live);
        if let Some(own) = s.offered.clone().filter(|_| !due && theirs.is_none() && s.live.status.phase == 2 && !busy) {
            return self.release_mine(ctx, &own);
        }
        let (c, said) = (self.term_coin(&s), self.term_said());
        let mut args = of.args();
        let verb = if due || theirs.is_some() || s.live.status.phase != 2 { "release" } else { "release-offer" };
        args.extend(theirs.clone().filter(|_| !due && s.live.status.phase == 2).map(|x| ("release", x)));
        let mut l = self.look(verb, &args, watch, &c);
        let me = if self.shell.desk.seat() == crate::house::shell::Seat::Serving { miknah_terms::derive::Party::Serving } else { miknah_terms::derive::Party::Paying };
        if verb == "release-offer" && l.lack.is_some() && end::may_offer(&s.live, me).is_err() {
            l.lack = Some(t(Key::ReOwnOpen).to_string());
        }
        self.hx.up.card = Some(Card::Release { of: of.clone(), theirs: theirs.clone(), watch: l.watch.clone() });
        let early = !due && theirs.is_some();
        let (title, sub, word) = match (due, early) {
            (true, _) => (t(Key::ActRelease), t(Key::ReDueSub).to_string(), t(Key::ActRelease)),
            (_, true) => (t(Key::ReAccept), t(Key::ReOtherSigned).to_string(), t(Key::ReAcceptGo)),
            _ => (t(Key::ReSign), s.title.clone(), t(Key::ReSign)),
        };
        let why = waits(&l);
        let ((), go, back) = Self::sheet_go(ctx, SHEET_RELEASE, tk::SHEET_W, (word, Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, title, &sub);
            if l.ok.is_none() && l.lack.is_none() {
                states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            }
            if let Some(v) = &l.ok {
                fields::rows(ui, |ui, f| {
                    for (k, path) in [(Key::ReToPayer, "to.payingFund"), (Key::ReToProvider, "to.servingFund"), (Key::ReToPayout, "to.servingPayout")] {
                        money(ui, f, k, &l, path, &c);
                    }
                    if early {
                        let _ = f.info(ui, t(Key::ReSignature), card::Show::Mark(Mark::Ok, t(Key::ReByCurrent)));
                    }
                    for n in rows(v, "abandons").iter().filter_map(|n| if let In::Int(n) = n { Some(*n) } else { None }) {
                        let _ = f.info(ui, &fill1(Key::CardClaimN, &n.to_string()), card::Show::Mark(Mark::Warn, t(Key::ReClaimZero)));
                    }
                    if verb == "release" {
                        fee_row(ui, f, &l);
                    }
                });
            }
            below(ui, &l, if verb == "release-offer" { t(Key::CardReleaseOfferWarn) } else { "" });
            Self::sheet_said(ui, "release-said", said.as_ref());
        });
        if go {
            args.push(("figures-seen", l.watch.digest));
            return Some(Go::Step(if verb == "release" { Step::Release } else { Step::ReleaseSign }, args));
        }
        back.then_some(Go::Close)
    }

    fn release_mine(&mut self, ctx: &egui::Context, own: &str) -> Option<Go> {
        let out = sheet::show(ctx, sheet::Spec::new("release-mine", tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, t(Key::ReSign), "");
            states::note_box(ui, t(Key::ReWaiting));
        }, |ui, ()| (key::key(ui, t(Key::ReCopy), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::ToastClose), true)));
        if out.foot.0 {
            let link = as_link(own);
            ctx.copy_text(link.clone());
            tell_copied(ctx, Some(link));
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn release_text(&mut self, ctx: &egui::Context, whole: &str, title: &str) -> Option<Go> {
        let link = as_link(whole);
        let whole = link.as_str();
        let out = sheet::show(ctx, sheet::Spec::new("release-text", tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, t(Key::ReOffer), title);
            let copied = card::whole(ui, whole, ui.available_width());
            tell_copied(ui.ctx(), copied);
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::note_box(ui, t(Key::ReByLink));
        }, |ui, ()| (key::key(ui, t(Key::OrdersCopy), Role::Primary, true).clicked(), foot_leave(ui, t(Key::WizFinish), true)));
        if out.foot.0 {
            ctx.copy_text(whole.to_string());
            tell_copied(ctx, Some(whole.to_string()));
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn amend_file(&self, title: &str, seq: u64, both: bool) -> String {
        miknah_file::names::amendment(crate::house::papers::tongue(), title, seq, both)
    }

    pub(super) fn amend_save(&mut self, of: &Of, seq: u64, dir: &str) {
        self.step(Step::AmendSave, &[("contract", &of.contract), ("chain", &of.chain.to_string()), ("seq", &seq.to_string()), ("out", dir)]);
    }

    pub(super) fn amend_signed(&mut self, ctx: &egui::Context, of: &Of, seq: u64, title: &str) -> Option<Go> {
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let name = self.amend_file(title, seq, false);
        let out = sheet::show(ctx, sheet::Spec::new("amend-signed", tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, &fill1(Key::AmSignedN, &seq.to_string()), title);
            let _ = drop::file_row(ui, "amend-signed", &name, "", false, "");
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::note_box(ui, t(Key::AmGiveFile));
        }, |ui, ()| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let asked = key::show(ui, key::Key::new(t(Key::TpSaveFile), Role::Primary).enabled(!busy).phase(phase)).clicked();
            (path_answer(ui.ctx(), egui::Id::new("amend-signed-save"), asked, crate::platform::Pick::Folder), foot_leave(ui, t(Key::WizFinish), !busy))
        });
        if let Some(dir) = out.foot.0 {
            self.amend_save(of, seq, &dir);
            return None;
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn register_sheet(&mut self, ctx: &egui::Context, of: Of, seq: u64, watch: Watch) -> Option<Go> {
        let busy = self.card_busy();
        let title = fill1(Key::AmBothN, &seq.to_string());
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_REGISTER, &title, why.as_deref()),
        };
        let (c, said) = (self.term_coin(&s), self.term_said());
        let mut args = of.args();
        args.push(("seq", seq.to_string()));
        let other = if self.shell.desk.seat() == crate::house::shell::Seat::Serving { miknah_terms::derive::Party::Paying } else { miknah_terms::derive::Party::Serving };
        let theirs = miknah_standard::consent::fund_now(&s.deal, &s.live, other).to_string();
        let mut l = self.look("amend-register", &args, watch, &c);
        if self.shell.planned_for("amend-register", &args).and_then(|p| p.purse.as_ref()).is_some_and(|(fund, _)| fund.eq_ignore_ascii_case(&theirs)) {
            l.lack = Some(t(Key::AmOtherShort).to_string());
        }
        self.hx.up.card = Some(Card::Register { of: of.clone(), seq, watch: l.watch.clone() });
        let (two, why) = (approves(l.ok.as_ref()), waits(&l));
        let name = self.amend_file(&s.title, seq, true);
        let live = s.links.iter().any(|x| x.seq == seq && x.envelope.is_some());
        let out = sheet::show(ctx, sheet::Spec::new(SHEET_REGISTER, tk::SHEET_WIDE), &mut (), |ui, ()| {
            Self::sheet_head(ui, &title, &s.title);
            let _ = drop::file_row(ui, "amend-both", &name, "", false, "");
            fields::rows(ui, |ui, f| {
                if l.watch.moved() {
                    for (k, path) in [(Key::TpPerPeriod, "dues"), (Key::OrdersKvBond, "deposit"), (Key::AmLf, "lf")] {
                        money(ui, f, k, &l, path, &c);
                    }
                }
                fee_row(ui, f, &l);
            });
            below(ui, &l, t(Key::AmEither));
            if two {
                states::note_box(ui, t(Key::AmTwoTxs));
            }
            Self::sheet_said(ui, "register-said", said.as_ref());
        }, |ui, ()| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = key::show(ui, key::Key::new(t(Key::ActRegister), Role::Commit).enabled(why.is_empty() && !busy).phase(phase).why(&why)).clicked();
            let asked = key::key(ui, t(Key::TpSaveFile), Role::Secondary, !busy && live).clicked();
            (go, path_answer(ui.ctx(), egui::Id::new("amend-both-save"), asked, crate::platform::Pick::Folder), foot_cancel(ui, true))
        });
        let (go, dir, back) = out.foot;
        if let Some(dir) = dir {
            self.amend_save(&of, seq, &dir);
            return None;
        }
        if go {
            args.push(("figures-seen", l.watch.digest));
            return Some(Go::Step(Step::AmendRegister, args));
        }
        (back || out.esc).then_some(Go::Close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_seen_is_what_the_sheet_first_said_however_often_it_moves() {
        let of = |x: &str| miknah_literals::json::read(format!("{{\"figuresDigest\":\"{x}\",\"total\":\"{x}\"}}").as_bytes()).expect("an answer");
        let mut w = Watch::default();
        w.see(&of("101"));
        assert!(!w.moved());
        for x in ["100", "102"] {
            w.see(&of(x));
            assert!(w.moved() && w.was.as_ref().and_then(|v| at(v, "total")) == Some("101"), "victim: one who is shown the last change and not what he agreed to");
        }
        w.see(&of("101"));
        assert!(!w.moved(), "back to what he saw");
    }
}
