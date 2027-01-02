use super::card_sheets::{Card, Go};
use super::docs::{anyone, at_word, chain_of, dec, fees_of, size_of};
use super::paper::*;
use super::term_cards::votes;
use super::*;
use crate::house::came::{no_words, refusal_words, Now, Row};
use crate::house::docs::{refused_line, Activated, At, Dossier, Sheet};
use crate::house::papers::{rows, text};
use crate::house::parts::Said;
use miknah_draft::send::{self, Row as To};
use miknah_literals::json::In;
use miknah_terms::u256::U256;

pub(super) const DAY: u64 = 86_400;
const DAYS_W: f32 = 96.0;
const COPIES: usize = 10;

#[derive(Clone, Debug)]
pub(in crate::window) struct SignForm {
    pub template: Option<String>,
    pub draft: Option<String>,
    pub cands: Vec<String>,
    pub title: String,
    pub fixed: Option<String>,
    pub chain: u64,
    pub token: String,
    pub fee: String,
    pub days: String,
    pub named: bool,
    pub rows: Vec<(String, Option<String>)>,
    pub copies: usize,
    pub consent: bool,
    pub fees: Vec<In>,
    pub digest: String,
    pub old: Vec<In>,
}

impl Default for SignForm {
    fn default() -> SignForm {
        SignForm { template: None, draft: None, cands: Vec::new(), title: String::new(), fixed: None, chain: 0, token: String::new(), fee: String::new(), days: "14".into(), named: false, rows: vec![(String::new(), None)], copies: 1, consent: false, fees: Vec::new(), digest: String::new(), old: Vec::new() }
    }
}

impl SignForm {
    fn days(&self) -> Option<u64> {
        self.days.trim().parse::<u64>().ok().filter(|d| (1..=365).contains(d))
    }

    fn judged(&self, me: &str) -> Vec<To> {
        let typed: Vec<String> = self.rows.iter().map(|(a, _)| a.clone()).collect();
        send::rows(&typed, me)
    }

    fn fund_bad(&self, i: usize) -> bool {
        self.rows[i].1.as_ref().is_some_and(|f| !f.trim().is_empty() && !miknah_galeed::hexform::is_hex20(&f.trim().to_ascii_lowercase()))
    }

    fn to(&self, me: &str) -> Option<Vec<String>> {
        if self.fixed.is_some() || !self.named {
            return Some(Vec::new());
        }
        let judged = self.judged(me);
        send::ready(&judged).filter(|_| (0..self.rows.len()).all(|i| !self.fund_bad(i)))?;
        let one = |(r, (_, fund)): (&To, &(String, Option<String>))| match r {
            To::Good(a) => Some(match fund.as_ref().map(|f| f.trim().to_ascii_lowercase()).filter(|f| !f.is_empty()) {
                Some(f) => format!("{a}={f}"),
                None => a.clone(),
            }),
            _ => None,
        };
        Some(judged.iter().zip(&self.rows).filter_map(one).collect())
    }

    fn count(&self, to: &[String]) -> usize {
        if self.fixed.is_some() { 1 } else if self.named { to.len() } else { self.copies }
    }
}

pub(super) fn sign_args(f: &SignForm, to: &[String]) -> Vec<(&'static str, String)> {
    let mut args = Vec::new();
    args.extend(f.template.clone().map(|x| ("template", x)));
    args.extend(f.draft.clone().map(|x| ("draft", x)));
    if f.draft.is_some() {
        args.extend(f.cands.iter().map(|x| ("candidate", x.clone())));
    }
    args.push(("valid-days", f.days().unwrap_or(14).to_string()));
    args.extend(to.iter().map(|x| ("paying", x.clone())));
    if to.is_empty() && f.template.is_some() && f.fixed.is_none() && !f.named {
        args.push(("paying", miknah_cli::offers::ANYONE.to_string()));
    }
    if to.is_empty() && f.fixed.is_none() && f.copies > 1 {
        args.push(("copies", f.copies.to_string()));
    }
    if f.consent {
        args.push(("by", "consent".into()));
    }
    args
}

fn text_area(ui: &mut egui::Ui, label: Key, v: &mut String, hint: &str) -> bool {
    fields::stack(ui, |ui, st| st.field(ui, t(label), None, None, |ui, _| miknah_ui::input::area_hint(ui, v, 4, hint))).changed()
}

pub(super) fn gas_word(v: &In) -> (String, bool) {
    let of = |k: &str| v.get("networkFee").map(|f| text(f, k)).unwrap_or_default();
    let (most, held) = (of("most"), of("held"));
    let short = U256::from_dec(&held).zip(U256::from_dec(&most)).is_some_and(|(h, m)| h.cmp_u(&m).is_lt());
    (if most.is_empty() { t(Key::SetNotRead).to_string() } else { fill1(Key::CardAbout, &crate::house::queue::eth(&most)) }, short)
}

fn step_word(s: &str) -> Key {
    match s {
        "approve" => Key::WlKindApprove,
        "deploy" => Key::AcDeploy,
        "init" => Key::ActActivate,
        "redraw" => Key::ActDraw,
        _ => Key::AcDossier,
    }
}

fn left_steps(v: &In) -> Vec<String> {
    let open = |s: &&In| s.get("done") == Some(&In::Bool(false));
    rows(v, "steps").iter().filter(open).map(|s| t(step_word(&text(s, "step"))).to_string()).collect()
}

impl Win {
    pub(super) fn sign_open(&mut self, f: SignForm, chain: u64, token: &str, fee: String) {
        self.shell.docs().fees.clear();
        self.shell.plan_forget();
        self.card_open(Some(Card::OfferSend(Box::new(SignForm { chain, token: token.to_string(), fee, ..f }))));
    }

    pub(super) fn docs_sheet_turn(&mut self) {
        if self.co_sheet_turn() {
            return;
        }
        if self.hx.up.taken() {
            return;
        }
        if let Some(s) = self.shell.term().sheet.take() {
            self.card_open(Some(super::card_sheets::of_term(s)));
            return;
        }
        let Some(s) = self.shell.docs().sheet.take() else { return };
        self.shell.plan_again();
        let card = match s {
            Sheet::Signed(id) => Card::OfferSigned { id },
            Sheet::Activated(a) => Card::Activated(a),
            Sheet::RcptOut { text, title } => Card::RcptOut { text, title },
            Sheet::Receipt { id, title, by } => Card::Receipt { offer: id, title, by },
            Sheet::RcptView { instance, chain, paying, title } => Card::RcptView { instance, chain, paying, title },
            Sheet::ImportBad { name, bytes, refused } => Card::ImportBad { name, bytes, refused },
            Sheet::PasteText { text } => Card::PasteText { text },
            Sheet::Commit { chain, contract, only, claim } => Card::Commit(Box::new(super::evidence_sheets::CommitForm { chain, contract, only, claim, dossier: true, ..Default::default() })),
            Sheet::EvOpen { chain, contract, manifest } => Card::EvOpen { chain, contract, manifest },
            Sheet::Delivery { chain, contract, manifest } => Card::Delivery { chain, contract, manifest },
            Sheet::Seal { chain, contract, manifest } => Card::Seal { chain, contract, manifest, dir: String::new() },
        };
        self.card_open(Some(card));
    }

    pub(super) fn offer_send(&mut self, ctx: &egui::Context, was: SignForm) -> Option<Go> {
        let mut f = was.clone();
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let (me, names) = (self.shell.desk.addr.clone(), self.names());
        let coin = self.coin(f.chain, &f.token);
        let (days, to) = (f.days(), f.to(&me));
        let args = sign_args(&f, to.as_deref().unwrap_or_default());
        if days.is_some() && to.is_some() && !busy {
            self.shell.plan("offer-sign", &args);
        }
        let plan = self.shell.planned_for("offer-sign", &args).cloned();
        let ok = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        if let Some(v) = &ok {
            let (fees, digest) = fees_of(v);
            if f.digest.is_empty() {
                (f.fees, f.digest) = (fees, digest);
            } else if f.digest != digest {
                (f.old, f.fees, f.digest) = (std::mem::take(&mut f.fees), fees, digest);
            }
        }
        let lack = plan.as_ref().and_then(|p| p.lack(&coin, ""));
        let n = f.count(to.as_deref().unwrap_or_default());
        let many = n > 1;
        let by = self.co(f.chain);
        f.consent |= by;
        let moved = !f.old.is_empty();
        let approves = ok.as_ref().map_or(0, |v| rows(v, "approvals").len());
        let word = match (moved, f.consent, approves > 0, many) {
            (true, ..) => t(Key::OsSignNew).to_string(),
            (_, true, _, true) => fill1(Key::OsRegisterN, &n.to_string()),
            (_, true, _, false) => t(Key::OsRegister).to_string(),
            (_, _, true, true) => fill1(Key::OsApproveN, &n.to_string()),
            (_, _, true, false) => t(Key::RcApproveSignShort).to_string(),
            (_, _, _, true) => fill1(Key::OsSignN, &n.to_string()),
            _ => t(Key::OsSign).to_string(),
        };
        let word = self.co_word(by, &word).to_string();
        let why = if days.is_none() { Some(t(Key::OsDaysBad).to_string()) } else if to.is_none() { Some(t(Key::OsNoPayer).to_string()) } else if ok.is_none() && lack.is_none() { Some(t(Key::OfReading).to_string()) } else { lack.clone() };
        let judged = f.judged(&me);
        let reading = self.shell.tasks.in_flight(crate::task::Kind::Plan);
        let until = self.shell.desk.pace_now().saturating_add(days.unwrap_or_default() * DAY);
        let fee = U256::from_dec(&f.fee).unwrap_or(U256::ZERO);
        let txs = if by { 0 } else { approves + if f.consent { n } else { 0 } };
        let (more, go, back) = Self::sheet_go(ctx, "offer-send", tk::SHEET_XWIDE, (&word, Role::Commit, why.is_none() && !busy, why.as_deref().unwrap_or_default()), busy, |ui| {
            Self::sheet_head(ui, t(Key::OsTitle), &f.title);
            let mut more = false;
            fields::stack(ui, |ui, st| {
                let line = if days.is_none() { t(Key::OsDaysSay).to_string() } else { fill1(Key::OsUntil, &at_word(until)) };
                st.field(ui, t(Key::U3Window), None, Some((&line, days.is_none())), |ui, _| {
                    let look = fields::Look { mono: true, bad: days.is_none(), ..Default::default() };
                    let unit = |ui: &mut egui::Ui| {
                        ui.add_space(tk::S2);
                        let _ = paint::text(ui, t(Key::TpDaysUnit).trim(), Type::Note, c(C::Ink2));
                        ui.add_space(tk::S1);
                    };
                    let _ = fields::joined(ui, &mut f.days, "14", DAYS_W * 2.0, look, Some(unit));
                });
            });
            match &f.fixed {
                Some(a) => {
                    let names_of = self.shell.name_of(a);
                    let copied = fields::rows(ui, |ui, fm| fm.info(ui, t(Key::IdSeatGrantee), card::Show::CopyAs(&names_of, a)));
                    tell_copied(ui.ctx(), copied);
                }
                None => {
                    fields::stack(ui, |ui, st| {
                        st.field(ui, t(Key::IdSeatGrantee), None, None, |ui, _| {
                            let cells = [seg::Cell { text: t(Key::PpNamed), count: None }, seg::Cell { text: t(Key::PpAnyone), count: None }];
                            if let Some(i) = seg::seg(ui, "offer-to", &cells, usize::from(!f.named)) {
                                f.named = i == 0;
                            }
                        });
                    });
                    if f.named {
                        more = payer_rows(ui, &mut f, &judged, &names);
                    } else {
                        fields::rows(ui, |ui, fm| {
                            fm.with(ui, t(Key::OsCopies), t(Key::OsOnce), |ui| {
                                let up = key::key(ui, "+", Role::Secondary, f.copies < COPIES).clicked();
                                let _ = paint::text(ui, &f.copies.to_string(), Type::Strong, c(C::Ink));
                                let down = key::key(ui, "\u{2212}", Role::Secondary, f.copies > 1).clicked();
                                f.copies = f.copies + usize::from(up) - usize::from(down);
                            });
                        });
                    }
                }
            }
            if !by {
                fields::stack(ui, |ui, st| {
                st.field(ui, t(Key::OsConsent), None, None, |ui, _| {
                    for (on, title, sub) in [(false, Key::OsBySig, ""), (true, Key::OsByConsent, t(Key::OsByConsentSay))] {
                        if miknah_ui::full::radio_row(ui, ui.id().with(("offer-by", on)), f.consent == on, true, t(title), None, sub).clicked() {
                            f.consent = on;
                        }
                    }
                });
                });
            }
            card::section(ui, &fill1(Key::OsFees, &coin.0), "", |ui| {
                let asked = days.is_some() && to.is_some();
                match why.as_deref().filter(|_| f.fees.is_empty() && ok.is_none()) {
                    Some(_) if asked && lack.is_none() => card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO)),
                    Some(w) => self.fee_table(ui, "offer-fees", &[], &[], &coin, &fee, w),
                    None => self.fee_table(ui, "offer-fees", &f.fees, &f.old, &coin, &fee, t(Key::OsNoCands)),
                }
            });
            if let Some(v) = &ok {
                let most = rows(v, "escrow").iter().chain(rows(v, "fees").iter().filter_map(|r| r.get("now"))).filter_map(|r| U256::from_dec(&text(r, "serving"))).max_by(|a, b| a.cmp_u(b)).unwrap_or(U256::ZERO);
                fields::rows(ui, |ui, fm| {
                    let _ = fm.info(ui, t(if many { Key::OsEach } else { Key::CardServingEscrow }), card::Show::Mono(&dec(&most, &coin)));
                    if many && !most.is_zero() {
                        let all = (0..n).fold(U256::ZERO, |x, _| miknah_standard::ladder::plus(&x, &most));
                        let _ = fm.info(ui, t(Key::OsAll), card::Show::Mono(&dec(&all, &coin)));
                    }
                    self.purse_rows(ui, fm, v, &coin, &most, n, approves > 0);
                    if txs > 0 {
                        let (gas, short) = gas_word(v);
                        let shown = fill1(if short { Key::OsNoGas } else { Key::OsTxsN }, &txs.to_string());
                        let _ = fm.info(ui, t(Key::FlowTxs), if short { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Text(&shown) });
                        let _ = fm.info(ui, t(Key::WlFee), card::Show::Mono(&gas));
                    }
                });
            }
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            if moved {
                states::banner(ui, states::Banner::Warn, t(Key::OsMoved), |_| ());
            }
            match &lack {
                Some(w) if !reading => states::banner(ui, states::Banner::Bad, w, |_| ()),
                _ => states::note_box(ui, t(Key::OsNoBack)),
            }
            let shown = said.as_ref().filter(|s| s.name != "E_OFFER_FEES_MOVED").map(|s| Said { detail: refused_line(s), ..s.clone() });
            Self::sheet_said(ui, "offer-send-said", shown.as_ref());
            more
        });
        let typed = {
            let mut v: Vec<String> = f.rows.iter().map(|(a, _)| a.clone()).collect();
            for i in 0..v.len() {
                send::pasted(&mut v, i);
            }
            v
        };
        if typed.len() != f.rows.len() {
            f.rows = typed.into_iter().map(|a| (a, None)).collect();
        }
        if more {
            f.rows.push((String::new(), None));
        }
        let key_of = |x: &SignForm| (x.days.clone(), x.named, x.rows.clone(), x.copies, x.consent, x.digest.clone());
        if key_of(&f) != key_of(&was) {
            if f.digest == was.digest {
                self.shell.desk.held.said = None;
            }
            self.hx.up.card = Some(Card::OfferSend(Box::new(f.clone())));
        }
        if go {
            let mut args = args;
            args.push(("fees-seen", f.digest.clone()));
            args.extend([("title", f.title.clone()), ("until", until.to_string()), ("on-chain", f.chain.to_string())]);
            return Some(Go::Step(Step::OfferSign, args));
        }
        back.then_some(Go::Close)
    }

    fn purse_rows(&self, ui: &mut egui::Ui, fm: &mut card::Form, v: &In, coin: &(String, Option<u8>), each: &U256, n: usize, approves: bool) {
        let of = |k: &str| v.get("vault").map(|f| text(f, k)).unwrap_or_default();
        let (held, allowed) = (of("held"), of("allowed"));
        let Some(h) = U256::from_dec(&held).filter(|_| !each.is_zero()) else { return };
        let mut covers = 0;
        let mut left = h;
        while covers < n {
            let (next, under) = left.overflowing_sub(each);
            if under {
                break;
            }
            (left, covers) = (next, covers + 1);
        }
        let shown = amount(&held, coin);
        let lacks = fill2(Key::OsCovers, &shown, &covers.to_string());
        let _ = fm.info(ui, t(Key::OsHeld), if covers < n { card::Show::Mark(Mark::Warn, &lacks) } else { card::Show::Mono(&shown) });
        let shown = if miknah_cli::book::unlimited(&allowed) { t(Key::WlUnlimited).to_string() } else { amount(&allowed, coin) };
        let _ = fm.info(ui, t(Key::OsAllowed), if approves { card::Show::Mark(Mark::Warn, &shown) } else { card::Show::Mono(&shown) });
    }

    pub(super) fn offer_signed(&mut self, ctx: &egui::Context, id: &str) -> Option<Go> {
        let sent = self.shell.desk.held.papers.lists.sent.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| rows(v, "offers").iter().find(|o| text(o, "id") == id).cloned());
        let title = sent.as_ref().map(|o| text(o, "title")).unwrap_or_default();
        let to = sent.as_ref().map(|o| text(o, "other")).unwrap_or_default();
        let until = sent.as_ref().map(|o| at_word(crate::house::papers::number(o, "expiry")));
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let name = miknah_file::names::offer(crate::house::papers::tongue(), &title, "", "");
        let out = sheet::show(
            ctx,
            sheet::Spec::new("offer-signed", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::OsSigned), &title);
                let _ = drop::file_row(ui, id, &name, "", false, "");
                fields::rows(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::BoExpiry), until.as_deref().map_or(card::Show::Empty(t(Key::OfReading)), card::Show::Text));
                    let payer = if to.is_empty() { anyone() } else { self.shell.name_of(&to) };
                    let _ = f.info(ui, t(Key::IdSeatGrantee), if until.is_some() { card::Show::Text(&payer) } else { card::Show::Empty(t(Key::OfReading)) });
                });
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::OsGive));
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let asked = key::show(ui, key::Key::new(t(Key::TpSaveFile), Role::Primary).enabled(!busy).phase(phase)).clicked();
                (path_answer(ui.ctx(), egui::Id::new("offer-signed-save"), asked, crate::platform::Pick::Folder), foot_leave(ui, t(Key::WizFinish), !busy))
            },
        );
        if let Some(dir) = out.foot.0 {
            return Some(Go::Step(Step::OfferSave, vec![("id", id.to_string()), ("out", dir)]));
        }
        (out.foot.1 || out.esc).then(|| {
            self.shell.papers().seg = 1;
            Go::Close
        })
    }

    pub(super) fn activate_sheet(&mut self, ctx: &egui::Context, offer: &str, title: &str) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let Some(d) = self.shell.desk.held.docs.doc.clone().filter(|d| d.at == At::Offer(offer.to_string())) else { return Some(Go::Close) };
        let plan = self.activate_plan(&d);
        let t0 = &d.payload.terms;
        let coin = self.coin(t0.chain_id, &t0.token);
        let args = self.activate_args(&d);
        let i = args.as_ref().and_then(|a| a.iter().find(|(k, _)| *k == "candidate")).and_then(|(_, n)| n.parse::<usize>().ok()).unwrap_or(1) - 1;
        let x = &t0.candidates[i.min(t0.candidates.len() - 1)];
        let v = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        let lack = plan.as_ref().and_then(|p| p.lack(&coin, ""));
        let fund = self.fund_at(t0.chain_id);
        let guild = matches!(x.who, miknah_terms::doc::Who::Guild(_));
        let name = format!("{} \u{b7} {}", self.cand_label(x.who.address()), t(if guild { Key::CandsGuild } else { Key::PlCands }));
        let note = if x.quote.auto_accept { String::new() } else { fill1(if guild { Key::AcRedrawn } else { Key::AcVoided }, &lasts(x.quote.offer_window)) };
        let why = if v.is_none() { lack.clone().unwrap_or_else(|| t(Key::OfReading).to_string()) } else { String::new() };
        let by = v.as_ref().is_some_and(votes);
        let note = if by { t(Key::CoFirst).to_string() } else { note };
        let ((), go, back) = Self::sheet_go(ctx, crate::house::docs::SHEET_ACTIVATE, tk::SHEET_W, (self.co_word(by, t(Key::AcKey)), Role::Commit, v.is_some() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::AcAsk), title);
            if d.kin.twin.is_some() {
                states::banner(ui, states::Banner::Warn, t(Key::AcTwin), |_| ());
            }
            match &v {
                None if lack.is_none() => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                None => states::banner(ui, states::Banner::Bad, lack.as_deref().unwrap_or_default(), |_| ()),
                Some(v) => {
                    let e = v.get("escrow").cloned().unwrap_or(In::Null);
                    let steps = left_steps(v);
                    if let Some(w) = v.get("panelMoved").and_then(|m| self.panel_word(m)) {
                        states::banner(ui, states::Banner::Warn, &w, |_| ());
                    }
                    let priced = v.get("priced").filter(|_| !x.quote.direct());
                    let payer = amount(&text(&e, "paying"), &coin);
                    let most = priced.map(|p| fill1(Key::CardAbout, &amount(&text(p, "atMost"), &coin)));
                    let mut table = vec![(t(Key::PlCands), kv::Val::text(&name)), (t(Key::AcFromPayer), kv::Val::mono(if priced.is_some() { fill1(Key::HnAboutNow, &payer) } else { payer }))];
                    table.extend(most.map(|m| (t(Key::HnApproval), kv::Val::mono(m))));
                    table.extend([(t(Key::AcFromProvider), kv::Val::mono(amount(&text(&e, "serving"), &coin))), (t(if self.co(t0.chain_id) { Key::CoFromWallet } else { Key::WlVault }), kv::Val::mono(short(&fund)))]);
                    if !by {
                        table.extend([(t(Key::AcTxs), kv::Val::text(steps.join(t(Key::ListJoin)))), (t(Key::WlFee), kv::Val::mono(gas_word(v).0))]);
                    }
                    kv::kv(ui, &table);
                }
            }
            if !x.quote.direct() {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::HnConverts));
            }
            if !note.is_empty() {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, &note);
            }
            let shown = said.as_ref().map(|s| Said { detail: refused_line(s), ..s.clone() });
            Self::sheet_said(ui, "activate-said", shown.as_ref());
        });
        if go {
            let mut args = args?;
            args.push(("fees-seen", text(v.as_ref()?, "feesDigest")));
            args.push(("on-chain", t0.chain_id.to_string()));
            return Some(Go::Step(if by { Step::ReceiptSign } else { Step::Activate }, args));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn sign_receipt(&mut self, ctx: &egui::Context, offer: &str, title: &str) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let Some(d) = self.shell.desk.held.docs.doc.clone().filter(|d| d.at == At::Offer(offer.to_string())) else { return Some(Go::Close) };
        let mut args = self.activate_args(&d)?;
        let t0 = &d.payload.terms;
        let coin = self.coin(t0.chain_id, &t0.token);
        if !busy {
            self.shell.plan("receipt-sign", &args);
        }
        let plan = self.shell.planned_for("receipt-sign", &args).cloned();
        let v = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        let lack = plan.as_ref().and_then(|p| p.lack(&coin, ""));
        let fund = self.fund_at(t0.chain_id);
        let approves = v.as_ref().is_some_and(|v| !rows(v, "approvals").is_empty());
        let why = if v.is_none() { lack.clone().unwrap_or_else(|| t(Key::OfReading).to_string()) } else { String::new() };
        let word = t(if approves { Key::RcApproveSignShort } else { Key::OsSign });
        let ((), go, back) = Self::sheet_go(ctx, crate::house::docs::SHEET_RECEIPT, tk::SHEET_W, (word, Role::Commit, v.is_some() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::CardReceiptSign), title);
            match &v {
                None if lack.is_none() => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                None => states::banner(ui, states::Banner::Bad, lack.as_deref().unwrap_or_default(), |_| ()),
                Some(v) => {
                    let e = v.get("escrow").cloned().unwrap_or(In::Null);
                    let sum = |k: &str| kv::Val::mono(amount(&text(&e, k), &coin));
                    let mut table = vec![(t(Key::PlCands), kv::Val::text(self.cand_label(&text(&e, "address")))), (t(Key::AcFromPayer), sum("paying")), (t(Key::AcFromProvider), sum("serving")), (t(Key::WlVault), kv::Val::mono(short(&fund))), (t(Key::BoExpiry), kv::Val::text(at_word(crate::house::papers::number(v, "expiry"))))];
                    table.extend(approves.then(|| (t(Key::WlFee), kv::Val::mono(gas_word(v).0))));
                    kv::kv(ui, &table);
                }
            }
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::note_box(ui, t(Key::CardReceiptSignWarn));
            let shown = said.as_ref().map(|s| Said { detail: refused_line(s), ..s.clone() });
            Self::sheet_said(ui, "receipt-sign-said", shown.as_ref());
        });
        let go = go && v.is_some() && !busy;
        if go {
            args.push(("fees-seen", text(v.as_ref()?, "feesDigest")));
            args.push(("on-chain", t0.chain_id.to_string()));
            return Some(Go::Step(Step::ReceiptSign, args));
        }
        back.then_some(Go::Close)
    }

    fn panel_word(&self, m: &In) -> Option<String> {
        let names = |k: &str| rows(m, k).iter().filter_map(In::as_str).map(|a| self.shell.name_of(a)).collect::<Vec<_>>().join(t(Key::ListJoin));
        let (added, gone) = (names("added"), names("removed"));
        match (added.is_empty(), gone.is_empty()) {
            (false, false) => Some(fill2(Key::HnPanel, &added, &gone)),
            (false, true) => Some(fill1(Key::HnPanelAdded, &added)),
            (true, false) => Some(fill1(Key::HnPanelRemoved, &gone)),
            _ => None,
        }
    }

    pub(super) fn activated(&mut self, ctx: &egui::Context, a: &Activated) -> Option<Go> {
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let state = t(match a.state.as_str() {
            miknah_cli::book::PENDING => Key::QueueWaiting,
            "awaitingAccept" => Key::AcAwaits,
            "awaitingDraw" => Key::AcAwaitsDraw,
            _ => Key::AcLive,
        });
        let kept = match &a.dossier {
            Some(Dossier::Kept { at, manifest }) if at.can_seal() && !manifest.is_empty() => Some(manifest.clone()),
            _ => None,
        };
        let lost = match &a.dossier {
            Some(Dossier::NotSent(s)) => Some(s),
            _ => None,
        };
        let said = self.shell.desk.held.said.clone();
        let note = if a.gives_pack { t(Key::AcGivePack) } else if a.state == "awaitingAccept" { t(Key::AcFirstPeriod) } else { "" };
        let out = sheet::show(
            ctx,
            sheet::Spec::new("activated", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::PpActivated), &a.title);
                let copied = fields::rows(ui, |ui, f| {
                    let copied = f.info(ui, t(Key::AcAt), card::Show::Short(&a.instance));
                    let _ = f.info(ui, t(Key::SetZkState), card::Show::Pill(state, PillTone::Blue));
                    match &a.dossier {
                        Some(Dossier::Kept { at, .. }) => {
                            let (w, bad) = super::evidence_sheets::state_say(*at, false, self.posts());
                            let _ = f.info(ui, t(Key::AcDossierRow), if bad { card::Show::Mark(Mark::Warn, &w) } else { card::Show::Text(&w) });
                        }
                        Some(Dossier::NotSent(_)) => {
                            let _ = f.info(ui, t(Key::AcDossierRow), card::Show::Mark(Mark::Bad, t(Key::AcDossierLost)));
                        }
                        None => {}
                    }
                    if let Some(w) = &a.undrawn {
                        let _ = f.info(ui, t(Key::ActDraw), card::Show::Mark(Mark::Warn, &crate::house::refusal::line(crate::lang::lang(), w, "")));
                    }
                    copied
                });
                tell_copied(ui.ctx(), copied);
                if let Some(s) = lost.map(|l| said.as_ref().unwrap_or(l)) {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::err_box(ui, "dossier-lost", &refused_line(s), t(Key::AcDossierNext), t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                }
                if !note.is_empty() {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::note_box(ui, note);
                }
            },
            |ui, ()| {
                let seal = kept.is_some() && key::key(ui, t(Key::SealExportKey), Role::Primary, !busy).clicked();
                let again = lost.is_some() && key::key(ui, t(Key::GlResubmit), Role::Primary, !busy).clicked();
                let asked = key::key(ui, t(Key::AcSavePack), Role::Secondary, !busy).clicked();
                let see = key::key(ui, t(Key::KtSee), Role::Secondary, true).clicked();
                (seal, again, path_answer(ui.ctx(), egui::Id::new("pack-save"), asked, crate::platform::Pick::Folder), foot_leave(ui, t(Key::ToastClose), true), see)
            },
        );
        let (seal, again, dir, close, see) = out.foot;
        if see {
            self.contract_go(a.chain, &a.instance);
            return Some(Go::Close);
        }
        if let Some(dir) = dir {
            self.step(Step::PackSave, &[("contract", &a.instance), ("chain", &a.chain.to_string()), ("out", &dir)]);
            return None;
        }
        if again {
            const SENT: [&str; 5] = ["id", "candidate", "fees-seen", "on-chain", "title"];
            return Some(Go::Step(Step::Activate, SENT.into_iter().filter_map(|k| a.again.iter().find(|(n, _)| n == k).map(|(_, v)| (k, v.clone()))).collect()));
        }
        if let Some(manifest) = kept.filter(|_| seal) {
            return Some(Go::Next(Card::Seal { chain: a.chain, contract: a.instance.clone(), manifest, dir: String::new() }));
        }
        (close || out.esc).then_some(Go::Close)
    }

    pub(super) fn paste_receipt(&mut self, ctx: &egui::Context, mut v: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let (changed, go, back) = Self::sheet_go(ctx, "paste-receipt", tk::SHEET_W, (t(Key::PrOpen), Role::Primary, !v.trim().is_empty() && !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::PrTitle), "");
            let changed = text_area(ui, Key::PrText, &mut v, "miknah-receipt:\u{2026}");
            Self::sheet_said(ui, "paste-receipt-said", said.as_ref());
            changed
        });
        if changed {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::PasteRcpt { text: v.clone() });
        }
        if go {
            return Some(Go::Step(Step::TextIn, vec![("text", v.trim().to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn paste_text(&mut self, ctx: &egui::Context, mut v: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let (changed, go, back) = Self::sheet_go(ctx, "paste-text", tk::SHEET_W, (t(Key::PrOpen), Role::Primary, !v.trim().is_empty() && !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::KaPaste), "");
            let changed = text_area(ui, Key::PtText, &mut v, "miknah://settle?s=\u{2026} \u{b7} miknah://release?r=\u{2026}");
            Self::sheet_said(ui, "paste-text-said", said.as_ref());
            changed
        });
        if changed {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::PasteText { text: v.clone() });
        }
        if go {
            return Some(Go::Step(Step::TextIn, vec![("text", v.trim().to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn receipt_sheet(&mut self, ctx: &egui::Context, offer: &str, title: &str, by: &crate::house::docs::Payer) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let args = vec![("id", offer.to_string())];
        if !busy {
            self.shell.plan("contract-activate", &args);
        }
        let plan = self.shell.planned_for("contract-activate", &args).cloned();
        let v = plan.as_ref().and_then(|p| p.got.as_ref().ok()).cloned();
        let sent = self.shell.desk.held.papers.lists.sent.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| rows(v, "offers").iter().find(|o| text(o, "id") == offer).cloned());
        let token = sent.as_ref().map(|o| text(o, "token")).unwrap_or_default();
        let coin = self.coin(v.as_ref().map_or(0, chain_of), &token);
        let lack = plan.as_ref().and_then(|p| p.lack(&coin, ""));
        let why = lack.clone().unwrap_or_else(|| if v.is_none() { t(Key::OfReading).to_string() } else { String::new() });
        let ((), go, back) = Self::sheet_go(ctx, crate::house::docs::SHEET_RECEIPT, tk::SHEET_W, (t(Key::AcKey), Role::Commit, v.is_some() && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::RcTitle), title);
            match &v {
                None if lack.is_none() => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                None => states::banner(ui, states::Banner::Bad, lack.as_deref().unwrap_or_default(), |_| ()),
                Some(v) => {
                    let e = v.get("escrow").cloned().unwrap_or(In::Null);
                    let judge = self.cand_label(&text(&e, "address"));
                    let steps = left_steps(v);
                    let stands = t(if by.registered { Key::OfByConsent } else { Key::RcByKey });
                    kv::kv(ui, &[(t(Key::IdSeatGrantee), kv::Val::text(self.party(&by.key))), (t(Key::PlCands), kv::Val::text(judge)), (t(Key::AcFromPayer), kv::Val::mono(amount(&text(&e, "paying"), &coin))), (t(Key::AcFromProvider), kv::Val::mono(amount(&text(&e, "serving"), &coin))), (t(Key::TpPayerVault), kv::Val::mono(short(&by.fund))), (t(Key::RcSignature), kv::Val::text(stands)), (t(Key::WlFee), kv::Val::mono(gas_word(v).0))]);
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::note_box(ui, &fill2(Key::RcTxs, &steps.len().to_string(), &steps.join(t(Key::ListJoin))));
                }
            }
            let shown = said.as_ref().map(|s| Said { detail: refused_line(s), ..s.clone() });
            Self::sheet_said(ui, "receipt-said", shown.as_ref());
        });
        if go {
            let v = v?;
            return Some(Go::Step(Step::Activate, vec![("id", offer.to_string()), ("fees-seen", text(&v, "feesDigest")), ("on-chain", chain_of(&v).to_string()), ("title", title.to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn receipt_out(&mut self, ctx: &egui::Context, whole: &str, title: &str) -> Option<Go> {
        let out = sheet::show(
            ctx,
            sheet::Spec::new("receipt-out", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::RcTitle), title);
                let copied = card::whole(ui, whole, ui.available_width());
                tell_copied(ui.ctx(), copied);
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::RcGive));
            },
            |ui, ()| (key::key(ui, t(Key::OrdersCopy), Role::Primary, true).clicked(), foot_leave(ui, t(Key::WizFinish), true)),
        );
        if out.foot.0 {
            ctx.copy_text(whole.to_string());
            tell_copied(ctx, Some(whole.to_string()));
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn receipt_view(&mut self, ctx: &egui::Context, instance: &str, chain: u64, paying: &str, title: &str) -> Option<Go> {
        let out = sheet::show(
            ctx,
            sheet::Spec::new("receipt-view", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::RcTitle), title);
                let copied = fields::rows(ui, |ui, f| {
                    let a = f.info(ui, t(Key::AcAt), card::Show::Short(instance));
                    let _ = f.info(ui, t(Key::SetChain), card::Show::Text(&self.house_chain_name(chain)));
                    f.info(ui, t(Key::IdSeatGrantee), card::Show::Short(paying)).or(a)
                });
                tell_copied(ui.ctx(), copied);
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        (out.foot || out.esc).then_some(Go::Close)
    }

    pub(super) fn import_bad(&mut self, ctx: &egui::Context, name: &str, bytes: u64, r: &miknah_file::refusal::Refusal) -> Option<Go> {
        let (why, next) = refusal_words(r);
        let raw = [r.token().to_string(), r.detail()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        let out = sheet::show(
            ctx,
            sheet::Spec::new("import-bad", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::ImBadTitle), "");
                let _ = drop::file_row(ui, name, name, &if bytes > 0 { size_of(bytes) } else { String::new() }, true, "");
                fields::rows(ui, |ui, f| {
                    let _ = f.line(ui, Some(card::Lead::Mark(Mark::Bad)), &why, &next, false, false, c(C::Ink), |_| ());
                    f.fold(ui, "import-bad-raw", t(Key::SetEvidence), "", |ui, f| f.free(ui, |ui| drop(paint::text(ui, &raw, Type::MonoSmall, c(C::Ink2)))));
                });
            },
            |ui, ()| {
                let asked = key::key(ui, t(Key::ImAgain), Role::Secondary, true).clicked();
                (path_answer(ui.ctx(), egui::Id::new("import-again"), asked, crate::platform::Pick::File), foot_leave(ui, t(Key::ToastClose), true))
            },
        );
        if let Some(p) = out.foot.0 {
            self.card_open(None);
            self.step(Step::DocImport, &[("file", &p)]);
            return None;
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn imports_page(&mut self, ui: &mut egui::Ui) {
        let h = self.shell.desk.held.docs.came.clone();
        let seat = self.shell.desk.seat();
        let _ = card::hero(ui, t(Key::ImTitle), &fill1(Key::ImFiles, &h.rows.len().to_string()), false, &[]);
        if h.rows.is_empty() {
            card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
            return;
        }
        let stop = self.shell.deal_stop().cloned();
        let running = stop.is_some();
        let left = h.rows.iter().filter(|r| r.now == Now::Waiting).count();
        let (mut see, mut deal) = (None, None);
        let open_at = egui::Id::new("imports-open");
        let mut open = ui.data(|d| d.get_temp::<Option<usize>>(open_at)).flatten();
        card::form(ui, |ui, f| {
            for (i, r) in h.rows.iter().enumerate() {
                f.key(("import", i));
                let (mark, word) = match (&r.now, &r.to) {
                    (Now::Waiting, _) if running => (Mark::Work, t(Key::ImDoing).to_string()),
                    (Now::Waiting, _) => (Mark::Todo, t(Key::ImTodo).to_string()),
                    (Now::Had, _) => (Mark::Ok, t(Key::ImHad).to_string()),
                    (Now::Done, _) => (Mark::Ok, t(Key::ImDone).to_string()),
                    (Now::Failed(why), _) => (Mark::Bad, why.clone()),
                    (Now::No, Err(no)) => (Mark::Bad, no_words(no, seat).0),
                    (Now::No, Ok(_)) => (Mark::Bad, String::new()),
                };
                let title = r.told.as_ref().map(|x| x.title.clone()).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| r.name.clone());
                let facts = self.import_facts(r);
                let sub = if r.told.is_some() { facts.iter().take(2).map(|(_, v)| v.as_str()).collect::<Vec<_>>().join(" \u{b7} ") } else { size_of(r.bytes) };
                let (row, went) = f.line(ui, Some(card::Lead::Mark(mark)), &title, &sub, false, true, c(C::Ink), |ui| {
                    let hit = r.went().filter(|_| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked());
                    if let Some(k) = r.contract().filter(|_| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()) {
                        deal = Some(k);
                    }
                    let _ = paint::text(ui, &word, Type::Note, c(C::Ink2));
                    hit
                });
                if went.is_some() || deal.is_some() {
                    see = went;
                } else if row.clicked() {
                    open = if open == Some(i) { None } else { Some(i) };
                }
                if open == Some(i) {
                    for (k, v) in &facts {
                        let _ = f.info(ui, k, card::Show::Text(v));
                    }
                    for (n, size) in r.told.iter().flat_map(|x| &x.annexes) {
                        let _ = f.line(ui, Some(card::Lead::Glyph(Glyph::File)), n, &size_of(*size), true, false, c(C::Ink), |_| ());
                    }
                }
            }
        });
        ui.data_mut(|d| d.insert_temp(open_at, open));
        let done = stop.as_ref().map_or(0, |s| s.done());
        let (run, back) = miknah_ui::formparts::page_bar(ui, |ui| {
            if left > 0 || running {
                let phase = if running { Phase::Busy { frac: None } } else { Phase::Idle };
                let run = key::show(ui, key::Key::new(&fill1(Key::ImRun, &left.to_string()), Role::Primary).enabled(!running).phase(phase)).clicked();
                let back = key::key(ui, t(Key::CfBack), Role::Secondary, !running).clicked();
                if running {
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, &fill2(Key::ImRunning, &done.to_string(), &h.all.to_string()), false));
                }
                (run, back)
            } else {
                (false, key::key(ui, t(Key::ImBack), Role::Primary, true).clicked())
            }
        });
        if let Some(at) = see {
            self.step(Step::DocOpen, &[("kind", at.word()), ("id", at.id())]);
        } else if let Some((of, seq)) = deal {
            let (chain, n) = (of.chain.to_string(), seq.unwrap_or_default().to_string());
            let form = if seq.is_some() { "amend" } else { "contract" };
            self.step(Step::TermOpen, &[("form", form), ("contract", &of.contract), ("chain", &chain), ("seq", &n)]);
        } else if run {
            self.step(Step::ImportRun, &[]);
        } else if back {
            self.shell.papers().seg = 2;
            self.step(Step::DocOpen, &[("open", "false"), ("all", "true")]);
        }
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
    }

    fn import_facts(&self, r: &Row) -> Vec<(String, String)> {
        use miknah_file::read::Kind as Sort;
        let file = (t(Key::OrdersFileSheet).to_string(), format!("{} \u{b7} {}", r.name, size_of(r.bytes)));
        let mut out = Vec::new();
        if let Some(x) = &r.told {
            let kind = t(match x.sort {
                Sort::Draft => Key::PpDraft,
                Sort::Offer => Key::TpOfferFile,
                Sort::Pack => Key::ImPack,
                Sort::Amendment => Key::CardSeq,
            });
            out.push((t(Key::WlColKind).to_string(), kind.to_string()));
            if !x.token.is_empty() {
                let coin = self.coin(x.chain, &x.token);
                let serving = self.shell.desk.seat() == crate::house::shell::Seat::Serving;
                out.push((t(if serving { Key::IdSeatGrantee } else { Key::IdSeatAuthor }).to_string(), x.who.as_deref().map_or_else(anyone, short)));
                out.push((t(Key::SetChain).to_string(), self.house_chain_name(x.chain)));
                out.push((t(Key::CardDues).to_string(), format!("{} / {}", amount(&x.fee, &coin), lasts(x.period))));
                out.extend(x.expiry.map(|e| (t(Key::BoExpiry).to_string(), at_word(e))));
                out.push((t(Key::OfDigest).to_string(), short(&x.hash)));
            } else if let Some(k) = &x.contract {
                out.push((t(Key::AcAt).to_string(), short(k)));
            }
        }
        if let Err(no) = &r.to {
            let (why, next) = no_words(no, self.shell.desk.seat());
            out.push((t(Key::ImWhy).to_string(), format!("{why} \u{b7} {next}")));
        }
        out.push(file);
        out
    }
}

fn payer_rows(ui: &mut egui::Ui, f: &mut SignForm, judged: &[To], names: &super::paper_sheets::Names) -> bool {
    let n = f.rows.len();
    let mut gone = None;
    let bad_fund: Vec<bool> = (0..n).map(|i| f.fund_bad(i)).collect();
    fields::stack(ui, |ui, st| {
        for (i, (a, fund)) in f.rows.iter_mut().enumerate() {
            let bad = match &judged[i] {
                To::Empty | To::Good(_) => None,
                To::NotAnAddress => Some(t(Key::NetSaidBadAddress).to_string()),
                To::SameAs(j) => Some(fill1(Key::DrRowSame, &(j + 1).to_string())),
                To::Myself => Some(t(Key::OsRowMe).to_string()),
            };
            let label = if i == 0 { t(Key::TpPayerAddr).to_string() } else { format!("{} {}", t(Key::TpPayerAddr), i + 1) };
            ui.push_id(("offer-to", i), |ui| {
                super::paper_sheets::who_field(ui, st, &label, a, bad.as_deref(), names);
                match fund {
                    Some(v) => {
                        let look = fields::Look { mono: true, bad: bad_fund[i], ..Default::default() };
                        let line = bad_fund[i].then(|| (t(Key::OsFundBad), true));
                        st.field(ui, t(Key::TpPayerVault), None, line, |ui, w| fields::line(ui, v, t(Key::OsFundHint), w, look));
                    }
                    None => {
                        ui.horizontal(|ui| {
                            if miknah_ui::house::quiet_link(ui, t(Key::OsFundOwn)) {
                                *fund = Some(String::new());
                            }
                            if n > 1 && miknah_ui::house::quiet_link(ui, t(Key::KitRemove)) {
                                gone = Some(i);
                            }
                        });
                    }
                }
            });
        }
    });
    if let Some(i) = gone {
        f.rows.remove(i);
    }
    f.rows.len() < send::AT_ONCE && miknah_ui::house::quiet_link(ui, t(Key::DrAddOne))
}
