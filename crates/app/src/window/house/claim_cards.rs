use super::card_sheets::{Card, Go};
use super::claims::{claim_note, proof_due, type_title};
use super::docs::{at_word, dec};
use super::paper::*;
use super::term_cards::{approves, below, fee_row, money, vault_rows, waits, Coin, Look, Watch};
use super::*;
use crate::house::papers::{number, text};
use crate::house::term::{Of, Proof, SHEET_ACCEPT, SHEET_FOLLOW, SHEET_RESPOND, SHEET_SETTLE};
use miknah_claims::answer::{self, Dispute};
use miknah_claims::{settle, view};
use miknah_cli::standing::Standing;
use miknah_file::texts::Text;
use miknah_literals::json::In;
use miknah_literals::units;
use miknah_standard::chain::{Claim, Live};
use miknah_standard::state::Word;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::window) enum How {
    #[default]
    Pay,
    Contest,
    Settle,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::window) struct SettleForm {
    pub amount: Option<String>,
    pub days: Option<u64>,
    pub own: String,
}

impl Default for SettleForm {
    fn default() -> SettleForm {
        SettleForm { amount: None, days: Some(3), own: String::new() }
    }
}

impl SettleForm {
    fn holds(&self) -> Option<u64> {
        self.days.or_else(|| self.own.trim().parse().ok()).filter(|d| settle::DAYS.contains(d))
    }

    fn plain(coin: &Coin, x: &U256) -> String {
        units::units_text(&x.to_dec(), coin.1.unwrap_or(0), false)
    }

    fn arg(coin: &Coin, x: &U256) -> (&'static str, String) {
        if coin.1.is_some() { ("amount-text", SettleForm::plain(coin, x)) } else { ("amount", x.to_dec()) }
    }

    fn unit(coin: &Coin) -> String {
        if coin.1.is_some() { coin.0.clone() } else { format!("{} \u{b7} {}", crate::house::coin::words(crate::lang::lang()).smallest, coin.0) }
    }

    fn sum(&self, coin: &Coin, most: &U256) -> Option<U256> {
        let raw = units::units_of(self.amount.as_deref()?.trim(), coin.1.unwrap_or(0)).ok()?;
        U256::from_dec(&raw).filter(|x| !x.cmp_u(most).is_gt())
    }
}

struct Open {
    s: Arc<Standing>,
    l: Live,
    x: Claim,
    c: Coin,
    me: Party,
    n: String,
}

const OWN_W: f32 = 200.0;

fn off_say(w: &settle::WrittenOff, c: &Coin) -> String {
    fill2(Key::StOff, &w.periods.to_string(), &dec(&w.amount, c))
}

fn off_of(v: &In) -> Option<settle::WrittenOff> {
    let w = v.get("writesOff")?;
    Some(settle::WrittenOff { periods: number(w, "periods"), amount: U256::from_dec(&text(w, "amount"))? })
}

fn lock_rows(ui: &mut egui::Ui, f: &mut card::Form, l: &Look, c: &Coin) {
    let Some(v) = &l.ok else { return };
    if v.get("default").is_some() {
        return;
    }
    money(ui, f, Key::SaLocked, l, "lock", c);
    let from = text(v, "fromFund");
    let short = v.get("vault").map(|x| text(x, "held")).and_then(|h| U256::from_dec(&h)).zip(U256::from_dec(&from)).is_some_and(|(h, n)| h.cmp_u(&n).is_lt());
    if short {
        let _ = f.info(ui, t(Key::SaFromVault), card::Show::Mark(Mark::Warn, &amount(&from, c)));
    } else {
        let shown = if from == "0" { t(Key::Nothing).to_string() } else { amount(&from, c) };
        let _ = f.info(ui, t(Key::SaFromVault), card::Show::Mono(&shown));
    }
}

impl Win {
    fn claim_open(&mut self, ctx: &egui::Context, id: &'static str, title: &str, of: &Of, claim: u64, at: &[Word]) -> Result<Open, Option<Go>> {
        let s = match self.stands(of) {
            Ok(s) => s,
            Err(why) => return Err(self.unread_sheet(ctx, id, title, why.as_deref())),
        };
        let l = s.at_now();
        let Some(x) = l.claims.get(claim as usize).cloned() else { return Err(Some(Go::Close)) };
        let refused = |name: &str| crate::house::refusal::line(crate::lang::lang(), name, "");
        let why = match view::word(&l, &x) {
            _ if self.card_busy() => None,
            Some(Word::NoJudge) if x.step != 2 && id == SHEET_FOLLOW => Some(refused("E_SUIT_STEP")),
            None => Some(refused("E_SUIT_ENDED")),
            Some(w) if at.contains(&w) => s.in_flight.as_ref().map(|_| t(Key::WlFlowWait).to_string()),
            Some(Word::ResponseOverdue | Word::FollowUpOverdue) => Some(refused("E_SUIT_LATE")),
            Some(_) => Some(refused("E_SUIT_STEP")),
        };
        if let Some(w) = why {
            return Err(self.unread_sheet(ctx, id, title, Some(&w)));
        }
        let (c, me) = (self.term_coin(&s), crate::house::deals::party(self.shell.desk.seat()));
        Ok(Open { s, l, x, c, me, n: (claim + 1).to_string() })
    }

    pub(super) fn respond_sheet(&mut self, ctx: &egui::Context, of: Of, claim: u64, how: How, proof: Proof, watch: Watch) -> Option<Go> {
        let title = fill1(Key::SaTitle, &(claim + 1).to_string());
        let o = match self.claim_open(ctx, SHEET_RESPOND, &title, &of, claim, &[Word::AwaitingResponse]) {
            Ok(o) => o,
            Err(go) => return go,
        };
        let (busy, said) = (self.card_busy(), self.term_said());
        let (s, l, x, c0) = (&o.s, &o.l, &o.x, &o.c);
        let by_hand = l.status.no_judge || s.company;
        let due = proof_due(s, o.me);
        let paying = answer::paying(&s.deal, l, x);
        let dispute = answer::contested(&s.deal, l, x, o.me);
        let mut args = of.args();
        args.push(("claim", o.n.clone()));
        let look = match how {
            How::Settle => None,
            How::Pay => {
                if !paying.first.is_empty() {
                    args.push(("pay-periods", "true".into()));
                }
                Some(self.look("claim-pay", &args, watch.clone(), c0))
            }
            How::Contest => {
                if !by_hand {
                    args.extend(proof.args(due));
                }
                Some(self.look("claim-contest", &args, watch.clone(), c0))
            }
        };
        let ok = look.as_ref().and_then(|l| l.ok.as_ref());
        let why = look.as_ref().map(waits).unwrap_or_default();
        let word = t(match how {
            How::Pay if !paying.first.is_empty() => Key::SaPayAll,
            How::Pay if approves(ok) => Key::SaApprovePay,
            How::Pay => Key::SaPayGo,
            How::Contest => Key::SaContest,
            How::Settle => Key::WizardNext,
        });
        let word = self.co_word(s.company && how != How::Settle, word);
        let role = if how == How::Settle { Role::Primary } else { Role::Commit };
        let (mut to, mut kept, mut asked) = (how, proof.clone(), (false, false));
        let unpaid = settle::written_off(&s.deal, l, x).is_some();
        let ((), go, back) = Self::sheet_go(ctx, SHEET_RESPOND, tk::SHEET_WIDE, (word, role, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, &title, &format!("{} \u{b7} {}", s.title, type_title(s, x.ctype as usize)));
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::CardDemand), card::Show::Mono(&dec(&x.demand, c0)));
                let note = claim_note(s, x);
                let _ = f.info(ui, t(Key::CardRung), card::Show::Text(&if note.is_empty() { fill1(Key::TpRungN, &x.rung.to_string()) } else { fill2(Key::SuRungSay, &x.rung.to_string(), &note) }));
                let _ = f.info(ui, t(Key::CardRespondBy), card::Show::Mono(&at_word(x.respond_by)));
            });
            let contest = match &dispute {
                Dispute::Ends { rung, .. } => fill1(Key::SaContestEnds, &rung.to_string()),
                Dispute::Locks { lock, .. } => fill2(Key::SaContestSay, &lock.as_ref().map(|k| dec(&k.fee, c0)).unwrap_or_default(), &lasts(s.deal.offer().follow_up_window)),
            };
            let pays = paying.amount.as_ref().map(|a| dec(a, c0)).unwrap_or_default();
            ui.vertical(|ui| {
                for (h, head, sub) in [(How::Pay, fill1(Key::SaPay, &pays), t(Key::SaPaySay).to_string()), (How::Contest, t(Key::SaContest).to_string(), contest), (How::Settle, t(Key::SaSettle).to_string(), t(Key::SaSettleSay).to_string())] {
                    if miknah_ui::full::radio_row(ui, ui.id().with(("respond", h as u8)), how == h, !busy, &head, None, &sub).clicked() {
                        to = h;
                    }
                }
            });
            let Some(look) = &look else {
                Self::sheet_said(ui, "respond-said", said.as_ref());
                return;
            };
            if look.ok.is_none() && look.lack.is_none() {
                states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            }
            let copied = look.ok.as_ref().and_then(|v| {
                fields::rows(ui, |ui, f| {
                    if how == How::Pay {
                        if unpaid {
                            let _ = f.info(ui, t(Key::TyUnpaid), card::Show::Text(&first_say(v, c0)));
                        }
                        let copied = vault_rows(ui, f, v, &text(v, "total"), c0);
                        fee_row(ui, f, look);
                        return copied;
                    }
                    if v.get("default").is_some() {
                        money(ui, f, Key::SaYouPay, look, "default.executes", c0);
                    }
                    lock_rows(ui, f, look, c0);
                    fee_row(ui, f, look);
                    None
                })
            });
            tell_copied(ui.ctx(), copied);
            if how == How::Contest && !by_hand {
                asked = self.proof_group(ui, "respond-proof", &mut kept, s);
            }
            below(ui, look, "");
            Self::sheet_said(ui, "respond-said", said.as_ref());
        });
        let drops = how == How::Contest && !by_hand;
        drop::veil(ctx, drops && drop::dragging(ctx), t(Key::CmDrop), "");
        Self::proof_takes(ctx, "respond-proof", &mut kept, asked, drops);
        let digest = look.as_ref().map(|l| l.watch.digest.clone()).unwrap_or_default();
        if to != how || kept != proof {
            self.shell.desk.held.said = None;
        }
        let watch = look.map(|l| l.watch).filter(|_| to == how).unwrap_or_default();
        self.hx.up.card = Some(Card::Respond { of: of.clone(), claim, how: to, proof: kept, watch });
        if go {
            if how == How::Settle {
                return Some(Go::Next(Card::Settle { of, claim, form: SettleForm::default() }));
            }
            args.push(("figures-seen", digest));
            return Some(Go::Step(if how == How::Pay { Step::ClaimPay } else { Step::ClaimContest }, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn follow_sheet(&mut self, ctx: &egui::Context, of: Of, claim: u64, proof: Proof, watch: Watch) -> Option<Go> {
        let title = fill1(Key::RvFollowed, &(claim + 1).to_string());
        let o = match self.claim_open(ctx, SHEET_FOLLOW, &title, &of, claim, &[Word::AwaitingFollowUp, Word::NoJudge]) {
            Ok(o) => o,
            Err(go) => return go,
        };
        let (busy, said) = (self.card_busy(), self.term_said());
        let (s, l, x, c0) = (&o.s, &o.l, &o.x, &o.c);
        let ends = l.status.no_judge;
        let proves = !ends && !s.company;
        let mut args = of.args();
        args.push(("claim", o.n.clone()));
        if proves {
            args.extend(proof.args(proof_due(s, o.me)));
        }
        let look = self.look("claim-follow", &args, watch, c0);
        let why = waits(&look);
        let (mut kept, mut asked) = (proof.clone(), (false, false));
        let note = t(if settle::written_off(&s.deal, l, x).is_some() { Key::SuLapsing } else { Key::SuLapsingNot });
        let ((), go, back) = Self::sheet_go(ctx, SHEET_FOLLOW, tk::SHEET_WIDE, (self.co_word(s.company, t(Key::ActFollowUp)), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, &title, &s.title);
            if look.ok.is_none() && look.lack.is_none() {
                states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
            }
            fields::rows(ui, |ui, f| {
                lock_rows(ui, f, &look, c0);
                let _ = f.info(ui, t(Key::CandsQRuling), card::Show::Text(&if ends { t(Key::SaEndsNow).to_string() } else { lasts(s.deal.quote.ruling_window) }));
                let _ = f.info(ui, t(Key::CardFollowBy), card::Show::Mono(&at_word(x.follow_by)));
                fee_row(ui, f, &look);
            });
            if proves {
                asked = self.proof_group(ui, "follow-proof", &mut kept, s);
            }
            below(ui, &look, note);
            Self::sheet_said(ui, "follow-said", said.as_ref());
        });
        drop::veil(ctx, proves && drop::dragging(ctx), t(Key::CmDrop), "");
        Self::proof_takes(ctx, "follow-proof", &mut kept, asked, proves);
        if kept != proof {
            self.shell.desk.held.said = None;
        }
        let digest = look.watch.digest.clone();
        self.hx.up.card = Some(Card::Follow { of, claim, proof: kept, watch: look.watch });
        if go {
            args.push(("figures-seen", digest));
            return Some(Go::Step(Step::ClaimFollow, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn settle_sheet(&mut self, ctx: &egui::Context, of: Of, claim: u64, form: SettleForm) -> Option<Go> {
        let all = [Word::AwaitingResponse, Word::AwaitingFollowUp, Word::AwaitingRuling, Word::NoJudge, Word::ResponseOverdue, Word::FollowUpOverdue, Word::RulingOverdue];
        let o = match self.claim_open(ctx, SHEET_SETTLE, t(Key::ActSettle), &of, claim, &all) {
            Ok(o) => o,
            Err(go) => return go,
        };
        let (busy, said) = (self.card_busy(), self.term_said());
        let (s, l, x, c0) = (&o.s, &o.l, &o.x, &o.c);
        let plain = |v: &U256| SettleForm::plain(c0, v);
        let most = crate::house::coin::figure(&x.demand.to_dec(), c0.1);
        let mut f0 = SettleForm { amount: form.amount.clone().or_else(|| Some(plain(&settle::half(x)))), ..form.clone() };
        let (sum, days) = (f0.sum(c0, &x.demand), f0.holds());
        let args = sum.as_ref().zip(days).map(|(a, d)| {
            let mut args = of.args();
            args.extend([("claim", o.n.clone()), SettleForm::arg(c0, a), ("valid-days", d.to_string())]);
            args
        });
        let look = args.as_ref().map(|a| self.look("settle-offer", a, Watch::default(), c0));
        let ok = look.as_ref().and_then(|l| l.ok.clone());
        let why = match (&sum, days, &look) {
            (None, ..) => fill1(Key::StBetween, &most),
            (_, None, _) => t(Key::StDaysHint).to_string(),
            (_, _, Some(l)) => waits(l),
            _ => String::new(),
        };
        let pays = settle::pays(l, x) == o.me;
        let ((), go, back) = Self::sheet_go(ctx, SHEET_SETTLE, tk::SHEET_W, (self.co_word(s.company, t(Key::OsSign)), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::ActSettle), t(Key::StOne));
            fields::stack(ui, |ui, st| {
                let bad = sum.is_none();
                let line = if bad { fill1(Key::StBetween, &most) } else { fill1(Key::SfDemand, &dec(&x.demand, c0)) };
                let v = f0.amount.get_or_insert_default();
                st.field(ui, t(Key::SuExecuted), None, Some((&line, bad)), |ui, _| {
                    let look = fields::Look { mono: true, bad, ..Default::default() };
                    let unit = |ui: &mut egui::Ui| {
                        ui.add_space(tk::S2);
                        let _ = paint::text(ui, &SettleForm::unit(c0), Type::Note, c(C::Ink2));
                        ui.add_space(tk::S1);
                    };
                    fields::joined(ui, v, "0", OWN_W, look, Some(unit))
                });
                st.field(ui, t(Key::U3Window), None, None, |ui, _| {
                    let words: Vec<String> = settle::HELD.iter().map(|d| lasts(d * 86_400)).collect();
                    let mut cells: Vec<seg::Cell> = words.iter().map(|w| seg::Cell { text: w, count: None }).collect();
                    cells.push(seg::Cell { text: t(Key::StOwnDays), count: None });
                    let at = f0.days.and_then(|d| settle::HELD.iter().position(|h| *h == d)).unwrap_or(settle::HELD.len());
                    if let Some(i) = seg::seg(ui, "settle-days", &cells, at) {
                        f0.days = settle::HELD.get(i).copied();
                    }
                });
                if f0.days.is_none() {
                    let bad = !f0.own.trim().is_empty() && days.is_none();
                    st.field(ui, t(Key::StOwnDays), None, Some((t(Key::StDaysHint), bad)), |ui, _| {
                        let look = fields::Look { mono: true, bad, ..Default::default() };
                        let unit = |ui: &mut egui::Ui| {
                            ui.add_space(tk::S2);
                            let _ = paint::text(ui, t(Key::TpDaysUnit).trim(), Type::Note, c(C::Ink2));
                            ui.add_space(tk::S1);
                        };
                        fields::joined(ui, &mut f0.own, "", OWN_W, look, Some(unit))
                    });
                }
            });
            fields::rows(ui, |ui, f| {
                let known = sum.and_then(|a| settle::terms(&s.deal, l, claim, a, l.now.timestamp.saturating_add(1)).ok()).and_then(|t| t.executable);
                if let Some(gets) = ok.as_ref().and_then(|v| U256::from_dec(&text(v, "executable"))).or(known) {
                    let shown = dec(&gets, c0);
                    let less = sum.is_some_and(|a| gets.cmp_u(&a).is_lt());
                    let _ = f.info(ui, t(Key::CardExecutable), if less { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Mono(&shown) });
                }
                let _ = f.info(ui, t(Key::SuFeesHeld), card::Show::Text(t(Key::StBack)));
                if let Some(w) = settle::written_off(&s.deal, l, x) {
                    let _ = f.info(ui, t(Key::TyUnpaid), card::Show::Mark(Mark::Warn, &off_say(&w, c0)));
                }
            });
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            match look.as_ref().and_then(|l| l.lack.as_ref()) {
                Some(w) => states::banner(ui, states::Banner::Bad, w, |_| ()),
                None if pays => states::note_box(ui, t(Key::StNotTwice)),
                None => {}
            }
            Self::sheet_said(ui, "settle-said", said.as_ref());
        });
        if f0 != form {
            if form.amount.is_some() {
                self.shell.desk.held.said = None;
            }
            self.hx.up.card = Some(Card::Settle { of, claim, form: f0 });
        }
        if go {
            return args.map(|a| Go::Step(Step::SettleSign, a));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn settle_text(&mut self, ctx: &egui::Context, whole: &str, _title: &str) -> Option<Go> {
        self.link_out(ctx, "settle-text", t(Key::StOffer), t(Key::StTwo), whole)
    }

    pub(super) fn accept_sheet(&mut self, ctx: &egui::Context, of: Of, whole: String, watch: Watch) -> Option<Go> {
        let Ok(Text::Settle(x)) = miknah_file::texts::read(&whole) else { return Some(Go::Close) };
        let title = fill1(Key::StOfferN, &(x.claim + 1).to_string());
        let s = match self.stands(&of) {
            Ok(s) => s,
            Err(why) => return self.unread_sheet(ctx, SHEET_ACCEPT, &title, why.as_deref()),
        };
        let l = s.at_now();
        let (busy, said, c0) = (self.card_busy(), self.term_said(), self.term_coin(&s));
        let claim = l.claims.get(x.claim as usize).cloned().filter(|_| settle::stands(&l, &x) || busy);
        let Some(claim) = claim else { return self.unread_sheet(ctx, SHEET_ACCEPT, &title, Some(t(Key::StGone))) };
        if s.in_flight.is_some() && !busy {
            return self.unread_sheet(ctx, SHEET_ACCEPT, &title, Some(t(Key::WlFlowWait)));
        }
        let mut args = of.args();
        args.push(("settle", whole.clone()));
        let current = settle::signed_now(&s.deal, &l, &x);
        let look = self.look("settle", &args, watch, &c0);
        if current && (!x.sig.is_empty() || look.ok.is_some()) && !s.offers.iter().any(|o| !o.mine && o.text == whole.trim()) {
            self.shell.settle_kept(&of, whole.trim());
        }
        self.hx.up.card = Some(Card::Accept { of, text: whole, watch: look.watch.clone() });
        let not_theirs = self.shell.planned_for("settle", &args).and_then(|p| p.got.as_ref().err()).is_some_and(|s| s.name == "E_TEXT_NOT_THEIRS");
        let known = current || not_theirs || look.lack.is_some();
        let (signed, advice) = if not_theirs { (t(Key::HnNotTheirs), t(Key::ImAskAgain)) } else { (t(Key::StKeyOld), t(Key::StAskAgain)) };
        let why = if current { waits(&look) } else if known { advice.to_string() } else { t(Key::OfReading).to_string() };
        let ((), go, back) = Self::sheet_go(ctx, SHEET_ACCEPT, tk::SHEET_W, (self.co_word(s.company, t(Key::CardSettle)), Role::Commit, why.is_empty() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, &title, &s.title);
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::StFrom), card::Show::Text(t(if x.by == Party::Serving { Key::IdSeatAuthor } else { Key::IdSeatGrantee })));
                money(ui, f, Key::SuExecuted, &look, "executable", &c0);
                let _ = f.info(ui, t(Key::CardDemand), card::Show::Mono(&dec(&claim.demand, &c0)));
                let _ = f.info(ui, t(Key::BoExpiry), card::Show::Mono(&at_word(x.expiry)));
                let _ = f.info(ui, t(Key::SuFeesHeld), card::Show::Text(t(Key::StReturned)));
                if let Some(w) = look.ok.as_ref().and_then(off_of).or_else(|| settle::written_off(&s.deal, &l, &claim)) {
                    let _ = f.info(ui, t(Key::TyUnpaid), card::Show::Text(&off_say(&w, &c0)));
                }
                let _ = f.info(ui, t(Key::ReSignature), if current { card::Show::Mark(Mark::Ok, t(Key::ReByCurrent)) } else if known { card::Show::Mark(Mark::Bad, signed) } else { card::Show::Mark(Mark::Work, t(Key::OfReading)) });
                fee_row(ui, f, &look);
            });
            if current {
                below(ui, &look, "");
            } else if known {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::banner(ui, states::Banner::Bad, &format!("{signed} \u{b7} {advice}"), |_| ());
            }
            Self::sheet_said(ui, "settle-view-said", said.as_ref());
        });
        if go {
            args.push(("figures-seen", look.watch.digest));
            return Some(Go::Step(Step::SettleTake, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn link_out(&mut self, ctx: &egui::Context, id: &str, title: &str, sub: &str, whole: &str) -> Option<Go> {
        let link = super::term_cards::as_link(whole);
        let whole = link.as_str();
        let out = sheet::show(ctx, sheet::Spec::new(id, tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, title, sub);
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
}

fn first_say(v: &In, c: &Coin) -> String {
    let Some(f) = v.get("first") else { return t(Key::SaWithIt).to_string() };
    let (from, through, sum) = (number(f, "from").to_string(), number(f, "through").to_string(), amount(&text(f, "amount"), c));
    if from == through { fill2(Key::SaFirstOne, &from, &sum) } else { miknah_vault::lang::fill3(Key::SaFirstMany, &from, &through, &sum) }
}
