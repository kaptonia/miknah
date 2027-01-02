use super::card_sheets::{Card, Go};
use super::doc_sheets::gas_word;
use super::docs::at_word;
use super::paper::*;
use super::*;
use crate::house::docs::{refused_line, Args};
use crate::house::papers::{number, rows, text};
use crate::house::parts::Said;
use crate::house::term::{coin, Due, Of, SHEET_DRAW, SHEET_DUE, SHEET_NOTICE, SHEET_PAY, SHEET_REGISTER, SHEET_RELEASE};
use miknah_cli::standing::Standing;
use miknah_literals::json::In;
use miknah_term::{end, pay};
use miknah_terms::u256::U256;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct Watch {
    pub(super) digest: String,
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

    pub(super) fn moved(&self) -> bool {
        self.was.as_ref().is_some_and(|w| text(w, "figuresDigest") != self.digest)
    }
}

pub(super) struct Look {
    pub(super) watch: Watch,
    pub(super) ok: Option<In>,
    pub(super) lack: Option<String>,
}

pub(super) type Coin = (String, Option<u8>);

pub(super) fn at<'a>(v: &'a In, path: &str) -> Option<&'a str> {
    path.split('.').try_fold(v, |v, k| match k.parse::<usize>() {
        Ok(i) => v.as_arr()?.get(i),
        Err(_) => v.get(k),
    })?.as_str()
}

pub(super) fn money(ui: &mut egui::Ui, f: &mut card::Form, k: Key, l: &Look, path: &str, coin: &Coin) {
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

pub(super) fn moment(ui: &mut egui::Ui, f: &mut card::Form, k: Key, l: &Look, name: &str, say: &dyn Fn(u64) -> String) {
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

pub(super) fn below(ui: &mut egui::Ui, l: &Look, note: &str) {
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

pub(super) fn votes(v: &In) -> bool {
    text(v, "why") == miknah_cli::company::E_PROPOSES
}

pub(super) fn fee_row(ui: &mut egui::Ui, f: &mut card::Form, l: &Look) {
    if let Some(v) = l.ok.as_ref().filter(|v| !votes(v)) {
        let (gas, short) = gas_word(v);
        let _ = f.info(ui, t(Key::WlFee), if short { card::Show::Mark(Mark::Warn, &gas) } else { card::Show::Mono(&gas) });
    }
}

fn sum_line(label: String, value: String) -> crate::house::card::Line {
    crate::house::card::Line { label, value, mono: true, moves: false }
}

fn figures(ui: &mut egui::Ui, l: &Look, lines: &[crate::house::card::Line]) {
    if l.ok.is_none() && l.lack.is_none() {
        states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
    }
    if l.ok.is_some() {
        fields::rows(ui, |ui, f| {
            for x in lines {
                let _ = f.info(ui, &x.label, if x.mono { card::Show::Mono(&x.value) } else { card::Show::Text(&x.value) });
            }
            fee_row(ui, f, l);
        });
    }
}

pub(super) fn vault_rows(ui: &mut egui::Ui, f: &mut card::Form, v: &In, need: &str, c: &Coin) -> Option<String> {
    let of = |k: &str| v.get("vault").map(|x| text(x, k)).unwrap_or_default();
    let (fund, held, allowed) = (of("address"), of("held"), of("allowed"));
    let copied = f.info(ui, t(if votes(v) { Key::CoFromWallet } else { Key::DuFromVault }), card::Show::CopyAs(&short(&fund), &fund));
    let short_of = |x: &str| U256::from_dec(x).zip(U256::from_dec(need)).is_some_and(|(h, n)| h.cmp_u(&n).is_lt());
    for (k, raw) in [(Key::PlStepBalance, &held), (Key::OsAllowed, &allowed)] {
        let shown = if miknah_cli::book::unlimited(raw) { t(Key::WlUnlimited).to_string() } else { amount(raw, c) };
        let _ = f.info(ui, t(k), if k == Key::PlStepBalance && short_of(raw) { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Mono(&shown) });
    }
    copied
}

pub(super) fn waits(l: &Look) -> String {
    match &l.lack {
        Some(w) => w.clone(),
        None if l.ok.is_none() => t(Key::OfReading).to_string(),
        None => String::new(),
    }
}

pub(super) fn approves(v: Option<&In>) -> bool {
    v.is_some_and(|v| !rows(v, "approvals").is_empty())
}

pub(super) fn as_link(text: &str) -> String {
    use miknah_literals::literals::{PREFIX_RELEASE, PREFIX_RELEASE_SCHEME, PREFIX_SETTLE, PREFIX_SETTLE_SCHEME};
    let forms = [(PREFIX_RELEASE, PREFIX_RELEASE_SCHEME), (PREFIX_SETTLE, PREFIX_SETTLE_SCHEME)];
    forms.iter().find_map(|(plain, link)| Some(format!("{link}{}", text.strip_prefix(plain)?))).unwrap_or_else(|| text.to_string())
}

impl Win {
    pub(super) fn term_over(&self) -> Option<Of> {
        match &self.hx.up.card {
            Some(Card::Pay { of, .. } | Card::Notice { of, .. } | Card::Due { of, .. } | Card::Release { of, .. } | Card::Register { of, .. } | Card::Respond { of, .. } | Card::Follow { of, .. } | Card::Settle { of, .. } | Card::Accept { of, .. }) => Some(of.clone()),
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

    pub(super) fn look(&mut self, verb: &'static str, args: &Args, watch: Watch, coin: &Coin) -> Look {
        self.look_as(verb, args, watch, coin, self.card_busy())
    }

    pub(super) fn look_as(&mut self, verb: &'static str, args: &Args, mut watch: Watch, coin: &Coin, held: bool) -> Look {
        if !held {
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

    pub(super) fn term_said(&self) -> Option<Said> {
        self.shell.desk.held.said.as_ref().map(|s| Said { detail: refused_line(s), ..s.clone() })
    }

    pub(super) fn unread_sheet(&mut self, ctx: &egui::Context, id: &'static str, title: &str, why: Option<&str>) -> Option<Go> {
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
        let (word, why) = (self.co_word(s.company, t(if two { Key::DuApprovePay } else { Key::ActPay })), waits(&l));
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
                let copied = vault_rows(ui, f, v, at(v, "periods.0.total").unwrap_or_default(), &c);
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
        let ((), go, back) = Self::sheet_go(ctx, SHEET_NOTICE, tk::SHEET_W, (self.co_word(s.company, t(Key::ActTerminate)), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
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

    pub(super) fn due_sheet(&mut self, ctx: &egui::Context, of: Of, due: Due, watch: Watch) -> Option<Go> {
        use miknah_standard::state::{Then, Word};
        let busy = self.card_busy();
        let title = t(match due {
            Due::Advance | Due::Claim(_) => Key::BoActAdvance,
            Due::Redraw => Key::ActDraw,
            Due::Once(_) => Key::ActClaimOnce,
            Due::Credit(_) => Key::ActCredit,
            Due::Sweep(_) => Key::BoActSweep,
        });
        let id = if due == Due::Redraw { SHEET_DRAW } else { SHEET_DUE };
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, id, title, why.as_deref()),
        };
        let seat = self.shell.desk.seat();
        let (word, _, then) = s.word_now(crate::house::deals::party(seat));
        let turns = matches!(due, Due::Advance | Due::Redraw);
        let ends = turns && then.is_some_and(|x| x == Then::Void || x.ends_it() && word != Word::RulingOverdue);
        let voids = turns && matches!(then, Some(Then::Void | Then::LastDrawVoids)) && word != Word::RulingOverdue;
        if !busy && match due {
            Due::Redraw => !ends,
            Due::Advance => !matches!(word, Word::AcceptOverdue | Word::DrawOverdue | Word::RulingOverdue),
            _ => false,
        } {
            return Some(Go::Close);
        }
        let (c, said, args) = (self.term_coin(&s), self.term_said(), due.args(&of));
        let l = self.look(due.verb(), &args, watch, &c);
        self.hx.up.card = Some(Card::Due { of: of.clone(), due: due.clone(), watch: l.watch.clone() });
        let off = matches!(due, Due::Claim(n) if s.live.claims.get(n as usize).is_some_and(|x| miknah_claims::settle::written_off(&s.deal, &s.live, x).is_some()));
        let mut lines = l.ok.as_ref().map(|v| crate::house::card::listed(due.verb(), seat, v, (of.chain, &s.deal.offer().token, &s.title), &self.shell.desk.data)).unwrap_or_default();
        if voids {
            let back = |who: u64| super::docs::dec(&miknah_standard::ladder::held_of(&s.deal, &s.live, who), &c);
            lines.extend([(Key::CardServingBack, 0), (Key::CardPayingBack, 1)].map(|(k, who)| sum_line(t(k).to_string(), back(who))));
        }
        let (why, follows) = (waits(&l), if turns { self.settling(&of, &s) } else { String::new() });
        let ((), go, back) = Self::sheet_go(ctx, id, tk::SHEET_W, (self.co_word(s.company, title), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, title, &s.title);
            if turns {
                states::banner(ui, states::Banner::Warn, &follows, |_| ());
            }
            figures(ui, &l, &lines);
            below(ui, &l, &if ends { t(Key::DwNoBack).to_string() } else if off { crate::house::card::warned(due.verb()).unwrap_or_default() } else { String::new() });
            Self::sheet_said(ui, "due-said", said.as_ref());
        });
        let go = go && l.ok.is_some() && !busy;
        if go && due == Due::Redraw {
            self.step(Step::Redraw, &[("contract", &of.contract), ("chain", &of.chain.to_string())]);
            self.shell.sheet_done(crate::task::Kind::Deal);
            return Some(Go::Close);
        }
        if go {
            return Some(Go::Step(due.step(), args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn take_sheet(&mut self, ctx: &egui::Context, step: Step, args: Args, on: (u64, String, String), watch: Watch) -> Option<Go> {
        let (busy, from_former) = (self.card_busy() || self.shell.sending(), step == Step::WlFormerMove);
        let (verb, title) = if from_former { ("wallet-former-move", Key::CardFormerMove) } else { ("sweep", Key::FlowClaim) };
        let l = self.look_as(verb, &args, watch, &self.coin(on.0, &on.1), busy);
        self.hx.up.card = Some(Card::Take { step, args: args.clone(), on: on.clone(), watch: l.watch.clone() });
        let lines = l.ok.as_ref().map(|v| crate::house::card::listed(verb, self.shell.desk.seat(), v, (on.0, &on.1, &on.2), &self.shell.desk.data)).unwrap_or_default();
        let why = waits(&l);
        let ((), go, back) = Self::sheet_go(ctx, SHEET_DUE, tk::SHEET_W, (t(title), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(title), &on.2);
            figures(ui, &l, &lines);
            below(ui, &l, "");
        });
        let go = go && l.ok.is_some() && !busy;
        if go {
            let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(step, &given);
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
        let (word, why) = (self.co_word(s.company && !due, word), waits(&l));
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
        self.link_out(ctx, "release-text", t(Key::ReOffer), title, whole)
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
        let of_net = [Key::CardServingAdds, Key::CardPayingAdds, Key::CardServingBack, Key::CardPayingBack].map(t);
        let mut net = l.ok.as_ref().map(|v| crate::house::card::listed("amend-register", self.shell.desk.seat(), v, (of.chain, &s.deal.offer().token, &s.title), &self.shell.desk.data)).unwrap_or_default();
        net.retain(|x| of_net.contains(&x.label.as_str()));
        let name = self.amend_file(&s.title, seq, true);
        let out = sheet::show(ctx, sheet::Spec::new(SHEET_REGISTER, tk::SHEET_WIDE), &mut (), |ui, ()| {
            Self::sheet_head(ui, &title, &s.title);
            let _ = drop::file_row(ui, "amend-both", &name, "", false, "");
            fields::rows(ui, |ui, f| {
                for (k, path) in [(Key::TpPerPeriod, "dues"), (Key::OrdersKvBond, "deposit"), (Key::AmLf, "lf")] {
                    money(ui, f, k, &l, path, &c);
                }
                for x in &net {
                    let _ = f.info(ui, &x.label, card::Show::Mono(&x.value));
                }
                fee_row(ui, f, &l);
            });
            below(ui, &l, "");
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::banner(ui, states::Banner::Warn, t(Key::HnRegisterNow), |_| ());
            if two {
                states::note_box(ui, t(Key::AmTwoTxs));
            }
            Self::sheet_said(ui, "register-said", said.as_ref());
        }, |ui, ()| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = key::show(ui, key::Key::new(t(Key::ActRegister), Role::Commit).enabled(why.is_empty() && !busy).phase(phase).why(&why)).clicked();
            (go, foot_cancel(ui, true))
        });
        let (go, back) = out.foot;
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
