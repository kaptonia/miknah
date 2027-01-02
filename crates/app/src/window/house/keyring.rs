use super::card_sheets::{Card, Go};
use super::docs::{copy_as, dec};
use crate::window::identity::id_name;
use super::paper::*;
use super::*;
use crate::house::keys::{seat_word, Listed};
use crate::house::papers::{number, rows, text};
use crate::house::shell::Seat;
use miknah_cli::rotate::list::{Does, Leg, Stand, Use};
use miknah_literals::json::In;
use miknah_terms::u256::U256;
use miknah_ui::sheetparts as parts;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::window) enum Step3 {
    #[default]
    List,
    Words,
    Ask,
}

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct RotForm {
    pub(in crate::window) keep: bool,
    pub(in crate::window) at: Step3,
    pub(in crate::window) open: bool,
    pub(in crate::window) seen: bool,
    pub(in crate::window) off: Vec<String>,
    pub(in crate::window) answers: [crate::secret::Secret; 3],
    pub(in crate::window) bad: bool,
}

const ALARM_KEYS: f32 = 260.0;
const WRAP_LEAD: f32 = 90.0;

pub(super) fn seat_name(s: Seat) -> &'static str {
    t(if s == Seat::Serving { Key::IdSeatAuthor } else { Key::IdSeatGrantee })
}

fn step_name(step: &str) -> &'static str {
    use miknah_cli::rotate::run as r;
    t(match step {
        r::DUE => Key::RoDue,
        r::FEE => Key::WlFee,
        r::DECLARE => Key::IdRotateStepDeclare,
        r::ACCEDE => Key::IdRotateStepAccede,
        r::COINS | r::REST => Key::RoStepCoins,
        r::OFFERS => Key::RoStepOffers,
        _ => Key::NetReadAnchor,
    })
}

fn why_line(name: &str) -> String {
    crate::house::refusal::line(crate::lang::lang(), name, "")
}

fn leg_mark(l: &Leg, chain: &str, running: bool) -> (Mark, String) {
    let word = t(match l.stand {
        Stand::Done => Key::RoTaken,
        Stand::Declared => Key::RoDeclared,
        Stand::Moved(_) => Key::RoMovedOn,
        _ => Key::RoToDo,
    });
    if let Some((step, why)) = &l.stop {
        return (Mark::Bad, format!("{word} \u{b7} {}", fill2(Key::RoStoppedAt, step_name(step), &why_line(why))));
    }
    if let Some(step) = l.doing.filter(|_| running) {
        return (Mark::Work, step_name(step).to_string());
    }
    match &l.stand {
        Stand::Done => (Mark::Ok, word.to_string()),
        Stand::Moved(_) => (Mark::Bad, word.to_string()),
        Stand::Unread(why) => (Mark::Warn, why_line(why)),
        _ if l.short => (Mark::Warn, fill1(Key::RoNoGas, chain)),
        _ => (if running { Mark::Work } else { Mark::Todo }, word.to_string()),
    }
}

fn leg_of(chain: u64, name: &str, s: &In) -> Leg {
    let stand = match text(s, "state").as_str() {
        "confirmed" => Stand::Done,
        "awaitingAccession" => Stand::Declared,
        "local" => Stand::Local,
        "moved" => Stand::Moved(String::new()),
        "unread" => Stand::Unread(text(s, "why")),
        _ => Stand::Open,
    };
    let stop = s.get("stop").map(|x| (text(x, "step"), text(x, "why")));
    Leg { chain, name: name.to_string(), seat: seat_word(&text(s, "seat")).store(), stand, stop, short: false, doing: None }
}

fn legs_in(v: &In) -> Vec<Leg> {
    rows(v, "byChain").iter().flat_map(|c| rows(c, "seats").iter().map(|s| leg_of(number(c, "chainId"), &text(c, "name"), s))).collect()
}

fn wrapped(ui: &egui::Ui, whole: &str) -> String {
    let words: Vec<String> = whole.split_inclusive([' ', '\u{3001}']).map(str::to_string).collect();
    in_lines_of(ui, &words, "", ui.available_width() - WRAP_LEAD, card::title_font())
}

fn active_on(l: &miknah_cli::rotate::Checklist) -> impl Fn(u64) -> Option<usize> + '_ {
    let unread = l.unread_on();
    move |chain| (!unread.contains(&chain)).then(|| l.held.iter().filter(|h| h.chain == chain).count())
}

fn titled(x: &str) -> String {
    if x.trim().is_empty() { t(Key::Unnamed).to_string() } else { x.to_string() }
}

fn act_word(a: &miknah_terms::derive::Action) -> String {
    let name = a.name();
    let low = name.get(..1).map(|h| format!("{}{}", h.to_ascii_lowercase(), &name[1..])).unwrap_or_default();
    t(crate::house::queue::act_key(&low)).to_string()
}

fn eth(wei: &str) -> String {
    crate::house::queue::eth(wei)
}

impl Win {
    fn legs_view(&self, ui: &mut egui::Ui, legs: &[Leg], active: Option<&dyn Fn(u64) -> Option<usize>>, running: bool) {
        let mut chains: Vec<u64> = Vec::new();
        legs.iter().for_each(|l| {
            if !chains.contains(&l.chain) {
                chains.push(l.chain);
            }
        });
        for chain in chains {
            let name = self.house_chain_name(chain);
            card::section(ui, &name, "", |ui| {
                fields::rows(ui, |ui, f| {
                    for l in legs.iter().filter(|l| l.chain == chain) {
                        let seat = seat_name(Seat::of_store(l.seat));
                        if l.stand == Stand::Local {
                            let _ = f.info(ui, seat, card::Show::Text(t(Key::RoLocal)));
                            continue;
                        }
                        let (m, w) = leg_mark(l, &name, running);
                        let _ = f.info(ui, seat, card::Show::Mark(m, &w));
                    }
                    if let Some(n) = active.and_then(|n| n(chain)) {
                        let _ = f.info(ui, t(Key::RoActive), card::Show::Text(&n.to_string()));
                    }
                });
            });
        }
    }

    pub(super) fn rotate_sheet(&mut self, ctx: &egui::Context, was: RotForm) -> Option<Go> {
        let mut f = was.clone();
        let busy = self.card_busy();
        let label = self.shell.identities.as_ref().and_then(crate::identity::now_row).map(|(r, _)| id_name(&r)).unwrap_or_default();
        if let Some(v) = self.shell.desk.held.keys.done.clone() {
            return self.rotated_view(ctx, &label, &v, busy);
        }
        if busy && self.shell.desk.held.keys.going {
            return self.rotate_going(ctx, &label);
        }
        let begun = self.shell.desk.held.keys.unfinished();
        let listed = self.shell.desk.held.keys.list.clone();
        let unfinished = listed.as_ref().and_then(|l| l.as_ref().ok()).map_or(begun, |l| l.begun);
        if (f.keep || begun) && !busy {
            self.shell.keys_look();
        }
        let list = listed.as_ref().and_then(|l| l.as_ref().ok()).cloned();
        if f.at != Step3::List && !unfinished {
            return self.rotate_words(ctx, f, busy);
        }
        let keep = f.keep || begun || unfinished;
        let unread = listed.as_ref().and_then(|l| l.as_ref().err()).cloned();
        let said = self.shell.desk.held.keys.stopped.clone().filter(|_| !unfinished);
        let expire: Vec<String> = f.off.clone();
        let stop = list.as_ref().and_then(|l| self.rotate_stop(l));
        let due = list.as_ref().map_or(0, |l| l.l.due.len());
        let held_up = unfinished && list.as_ref().is_some_and(|l| due > 0 && l.l.legs.iter().all(|x| matches!(x.stand, Stand::Done | Stand::Local) && x.stop.is_none() || x.stand == Stand::Open && l.l.due_on(x.chain)));
        let mut body = |ui: &mut egui::Ui, me: &mut Win| {
            Self::sheet_head(ui, t(Key::IdRotate), &label);
            fields::rows(ui, |ui, fm| {
                if fm.switch(ui, t(Key::IdRotateKeep), "", keep, !(begun || unfinished || busy)) {
                    f.keep = !f.keep;
                }
            });
            if !keep {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::IdRotateFreshSay));
                return;
            }
            if let Some(s) = &unread {
                Self::sheet_said(ui, "rotate-unread", Some(s));
            }
            let Some(l) = &list else {
                if unread.is_none() {
                    states::okline(ui, Mark::Work, t(Key::RoReading));
                    if let Some(l) = crate::house::keys::so_far(&me.shell.desk.addr) {
                        me.legs_view(ui, &l.legs, Some(&active_on(&l)), false);
                    }
                    states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
                }
                return;
            };
            if unfinished {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::banner(ui, states::Banner::Warn, t(Key::RoResumeSay), |_| ());
                if due > 0 {
                    fields::rows(ui, |ui, f| me.rotate_due(ui, f, &l.l));
                }
                me.rotate_offers(ui, &l.l, &expire, &mut f.off);
            } else {
                me.rotate_list(ui, l, &expire, &mut f.off);
            }
            me.legs_view(ui, &l.l.legs, Some(&active_on(&l.l)), false);
            Self::sheet_said(ui, "rotate-said", said.as_ref());
        };
        let (word, why, on) = match () {
            () if unfinished => (t(Key::IdRotateResume), if held_up { t(Key::RoSettleFirst).to_string() } else { String::new() }, !busy && list.is_some() && !held_up),
            () if keep => (t(Key::IdRotate), stop.clone().unwrap_or_default(), !busy && list.is_some() && stop.is_none()),
            () => (t(Key::IdRotate), String::new(), !busy),
        };
        let out = sheet::show(ctx, sheet::Spec::new("rotate", tk::SHEET_WIDE), self, |ui, me| body(ui, me), |ui, _| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = key::show(ui, key::Key::new(word, Role::Commit).enabled(on).phase(phase).why(&why)).clicked();
            let settle = keep && due > 0 && key::key(ui, t(Key::RoSettle), Role::Secondary, !busy).clicked();
            (go, settle, foot_cancel(ui, !busy))
        });
        let (go, settle, back) = out.foot;
        if settle {
            self.shell.desk.held.said = None;
            self.step(Step::KeySettle, &[]);
        }
        let look = f.keep != was.keep || f.off != was.off;
        if look {
            self.hx.up.card = Some(Card::Rotate(Box::new(f.clone())));
        }
        if go && unfinished {
            let args: Vec<(&str, &str)> = list.iter().flat_map(|l| l.l.handed()).filter(|o| f.off.contains(&o.id)).map(|o| ("let-expire", o.id.as_str())).collect();
            self.step(Step::KeyRotate, &args);
        } else if go && keep {
            self.act(Action::NewIdentity, 0.0);
            self.hx.up.card = Some(Card::Rotate(Box::new(RotForm { at: Step3::Words, answers: Default::default(), ..f })));
        } else if go {
            self.id_layer_open(IdModal::New);
            self.act(Action::NewIdentity, 0.0);
            return Some(Go::Close);
        }
        ((back || out.esc) && !busy).then_some(Go::Close)
    }

    fn rotate_going(&mut self, ctx: &egui::Context, label: &str) -> Option<Go> {
        let legs = miknah_cli::rotate::legs_now(&self.shell.desk.addr);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("rotate", tk::SHEET_WIDE),
            self,
            |ui, me| {
                Self::sheet_head(ui, t(Key::IdRotate), label);
                match &legs {
                    Some(l) => me.legs_view(ui, l, None, true),
                    None => {
                        states::okline(ui, Mark::Work, t(Key::RoReading));
                        states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO);
                    }
                }
            },
            |ui, _| {
                let _ = key::show(ui, key::Key::new(t(Key::IdRotate), Role::Commit).enabled(false).phase(Phase::Busy { frac: None }));
                foot_cancel(ui, false)
            },
        );
        out.foot.then_some(Go::Close)
    }

    fn partly(&self, chains: &[u64]) -> Option<String> {
        let names: Vec<String> = chains.iter().map(|x| self.house_chain_name(*x)).collect();
        (!names.is_empty()).then(|| fill1(Key::NtNotRead, &names.join(t(Key::ListJoin))))
    }

    fn rotate_due(&self, ui: &mut egui::Ui, f: &mut card::Form, l: &miknah_cli::rotate::Checklist) {
        f.fold(ui, "rotate-due", t(Key::RoSettleFirst), &fill1(Key::RoItemsN, &l.due.len().to_string()), |ui, f| {
            for d in &l.due {
                let _ = f.info(ui, &titled(&d.title), card::Show::Mark(Mark::Warn, &self.does_word(d)));
            }
        });
    }

    fn rotate_offers(&self, ui: &mut egui::Ui, l: &miknah_cli::rotate::Checklist, expire: &[String], off: &mut Vec<String>) {
        let open: Vec<&miknah_cli::rotate::list::Stale> = l.handed().collect();
        if open.is_empty() {
            return;
        }
        card::section(ui, t(Key::RoOffers), "", |ui| {
            fields::rows(ui, |ui, f| {
                for o in open {
                    let on = !expire.contains(&o.id);
                    f.key(("rotate-offer", &o.id));
                    if f.switch(ui, &titled(&o.title), if on { "" } else { t(Key::RoVoid) }, on, true) {
                        if on { off.push(o.id.clone()) } else { off.retain(|x| *x != o.id) }
                    }
                }
            });
        });
    }

    fn rotate_stop(&self, l: &Listed) -> Option<String> {
        if !l.l.due.is_empty() {
            return Some(t(Key::RoSettleFirst).to_string());
        }
        let moving: Vec<&Leg> = l.l.legs.iter().filter(|x| matches!(x.stand, Stand::Open | Stand::Declared)).collect();
        if let Some(x) = moving.first().filter(|_| moving.iter().all(|x| x.short)) {
            return Some(fill1(Key::RoNoGas, &self.house_chain_name(x.chain)));
        }
        let down = l.l.legs.iter().all(|x| matches!(x.stand, Stand::Unread(_)));
        l.l.legs.first().filter(|_| down).map(|x| fill1(Key::RoUnread, &self.house_chain_name(x.chain)))
    }

    fn does_word(&self, d: &miknah_cli::rotate::Due) -> String {
        let coin = self.coin(d.chain, &d.token);
        match &d.does {
            Does::Release => t(Key::KsReleasable).to_string(),
            Does::Claim(n) => fill1(Key::RoDueClaim, &(n + 1).to_string()),
            Does::Overdue => t(Key::RoDueOverdue).to_string(),
            Does::Once(n) => fill1(Key::RoDueOnce, &(n + 1).to_string()),
            Does::Owed { amount, .. } => fill1(Key::RoDueOwed, &dec(amount, &coin)),
        }
    }

    fn rotate_list(&mut self, ui: &mut egui::Ui, l: &Listed, expire: &[String], off: &mut Vec<String>) {
        let l = &l.l;
        let unread = self.partly(&l.unread_on());
        let none = || match &unread {
            Some(x) => card::Show::Mark(Mark::Todo, x),
            None => card::Show::Empty(t(Key::Nothing)),
        };
        if unread.is_some() {
            let names: Vec<String> = l.unread_on().iter().map(|x| self.house_chain_name(*x)).collect();
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::banner(ui, states::Banner::Warn, &fill1(Key::DuUnread, &names.join(t(Key::ListJoin))), |_| ());
        }
        card::section(ui, t(Key::RoList), "", |ui| {
            fields::rows(ui, |ui, f| {
                let least = l.txs().saturating_sub(expire.len() as u64);
                let most = l.txs_most(&[]).saturating_sub(expire.len() as u64);
                let span = if least == most { least.to_string() } else { fill2(Key::RoTxsRange, &least.to_string(), &most.to_string()) };
                let fees = if most > 0 { fill1(Key::RoFees, &eth(&l.most(&[], expire).to_string())) } else { String::new() };
                let _ = f.line(ui, None, t(Key::IdRotateTxs), &fees, false, false, c(C::Ink), |ui| paint::text(ui, &span, Type::Note, c(C::Ink2)));
                if !l.due.is_empty() {
                    self.rotate_due(ui, f, l);
                } else {
                    let _ = f.info(ui, t(Key::RoDue), if unread.is_some() { none() } else { card::Show::Mark(Mark::Ok, t(Key::Nothing)) });
                }
                if l.held.is_empty() && unread.is_some() {
                    let _ = f.info(ui, t(Key::RoContracts), none());
                } else {
                    f.fold(ui, "rotate-held", t(Key::RoContracts), &fill1(Key::RoCopiesN, &l.held.len().to_string()), |ui, f| {
                    for h in &l.held {
                        let end = |w: &&str| t(if *w == "payout" { Key::SetPayout } else { Key::WlVault });
                        let named = |k: Key, v: &[&'static str]| (!v.is_empty()).then(|| fill1(k, &v.iter().map(end).collect::<Vec<_>>().join(t(Key::ListJoin))));
                        let said: Vec<String> = [named(Key::RoFollows, &h.follows), named(Key::RoFixed, &h.fixed)].into_iter().flatten().collect();
                        let _ = f.info(ui, &titled(&h.title), card::Show::Text(&said.join(" \u{b7} ")));
                    }
                    });
                }
                if l.needs.is_empty() {
                    let _ = f.info(ui, t(Key::RoNeeds), none());
                } else {
                    f.fold(ui, "rotate-needs", t(Key::RoNeeds), &fill1(Key::RoItemsN, &l.needs.len().to_string()), |ui, f| {
                        for n in &l.needs {
                            let coin = self.coin(n.chain, &n.token);
                            let why = |(w, x): &(Use, U256)| {
                                let word = match w {
                                    Use::Period(p) => fill1(Key::CardPeriodN, &(p + 1).to_string()),
                                    Use::Response => t(Key::ActContest).to_string(),
                                    Use::Offer => t(Key::NavOffers).to_string(),
                                };
                                format!("{word} {}", dec(x, &coin))
                            };
                            let sub = n.why.iter().map(why).collect::<Vec<_>>().join(" \u{b7} ");
                            let _ = f.line(ui, None, &format!("{} \u{b7} {}", coin.0, self.house_chain_name(n.chain)), &sub, false, false, c(C::Ink), |ui| paint::text(ui, &dec(&n.amount, &coin), Type::MonoSmall, c(C::Ink2)));
                        }
                    });
                }
                let offers: Vec<(String, String)> = l.offers.iter().filter(|o| !o.registered && expire.contains(&o.id)).map(|o| (t(Key::RoVoidOffer).to_string(), titled(&o.title))).collect();
                let papers = l.void.iter().map(|v| {
                    let n = v.n.unwrap_or_default().to_string();
                    match v.kind {
                        "receipt" => (t(Key::RcTitle).to_string(), titled(&v.title)),
                        "amendment" => (fill1(Key::RoVoidAmend, &n), titled(&v.title)),
                        "settle" => (t(Key::StOffer).to_string(), format!("{} \u{b7} {}", titled(&v.title), fill1(Key::CardClaimN, &n))),
                        "release" => (t(Key::ReOffer).to_string(), titled(&v.title)),
                        _ => (t(Key::RoVoidBinding).to_string(), format!("{} \u{b7} {}", self.house_chain_name(v.chain), short(&v.id))),
                    }
                });
                let gone: Vec<(String, String)> = offers.into_iter().chain(papers).collect();
                if gone.is_empty() {
                    let _ = f.info(ui, t(Key::RoVoid), none());
                } else {
                    f.fold(ui, "rotate-void", t(Key::RoVoid), &fill1(Key::RoPiecesN, &gone.len().to_string()), |ui, f| {
                        for (w, x) in &gone {
                            let _ = f.info(ui, w, card::Show::Text(x));
                        }
                    });
                }
                if !l.stuck.is_empty() {
                    f.fold(ui, "rotate-stuck", t(Key::RoStuck), &fill1(Key::RoStuckN, &l.stuck.len().to_string()), |ui, f| {
                        for d in &l.stuck {
                            let coin = self.coin(d.chain, &d.token);
                            let (who, amount) = d.does.owed().map(|(w, a)| (w.clone(), *a)).unwrap_or((String::new(), U256::ZERO));
                            let _ = f.line(ui, None, &titled(&d.title), &fill1(Key::RoHeldFor, &short(&who)), false, false, c(C::Ink), |ui| paint::text(ui, &dec(&amount, &coin), Type::MonoSmall, c(C::Ink2)));
                        }
                    });
                }
                let regs: Vec<&miknah_cli::consents::Row> = l.consents.iter().flat_map(|s| &s.rows).collect();
                let bad = regs.iter().filter(|r| r.strange()).count();
                let partly = self.partly(&l.partly_on());
                if let Some(x) = &partly {
                    let _ = f.info(ui, t(Key::CgTitle), card::Show::Mark(Mark::Todo, x));
                } else if regs.is_empty() {
                    let _ = f.info(ui, t(Key::CgTitle), card::Show::Empty(t(Key::Nothing)));
                }
                if !regs.is_empty() {
                    let sum = if bad > 0 { fill1(Key::RoRegsBad, &bad.to_string()) } else { fill1(Key::RoRegsValid, &regs.len().to_string()) };
                    f.fold(ui, "rotate-regs", t(Key::CgTitle), &sum, |ui, f| {
                        for r in regs {
                            let _ = self.reg_line(ui, f, r, "", false);
                        }
                    });
                }
                for (chain, key) in &l.former_on {
                    let _ = f.info(ui, &fill2(Key::RoFormerOn, &short(key), &self.house_chain_name(*chain)), card::Show::Mark(Mark::Warn, t(Key::RoFormerHas)));
                }
                let _ = f.info(ui, t(Key::RoLink), card::Show::Text(t(Key::RoLinkSay)));
            });
        });
        self.rotate_offers(ui, l, expire, off);
    }

    fn rotate_words(&mut self, ctx: &egui::Context, f: RotForm, busy: bool) -> Option<Go> {
        let mut now = f.clone();
        let fresh = self.shell.new_words.as_ref().map(|w| (w.words(), w.picks));
        let asking = f.at == Step3::Ask;
        let slide = if asking { sheet::Slide::Forward } else { sheet::Slide::Back };
        let said = self.shell.desk.held.keys.stopped.clone();
        let out = sheet::show(
            ctx,
            sheet::Spec::new("rotate", tk::SHEET_WIDE).step(1 + u64::from(asking), slide),
            self,
            |ui, _| {
                Self::sheet_head(ui, t(Key::IdRotate), t(if asking { Key::RoCheckWords } else { Key::RoWriteWords }));
                fields::stack(ui, |ui, st| match (&fresh, asking) {
                    (Some((_, picks)), true) => {
                        for (k, p) in picks.iter().enumerate() {
                            if st.field(ui, &fill1(Key::IdWordN, &(p + 1).to_string()), None, None, |ui, w| input::secret_line_w_marked(ui, &mut now.answers[k], "", w, f.bad)).changed() {
                                now.bad = false;
                            }
                        }
                    }
                    (words, _) => {
                        let words = words.as_ref().map(|(w, _)| w.clone());
                        if st.field(ui, t(Key::PhoneIdRotateWords), None, None, |ui, _| parts::words(ui, "rotate-words", words.as_deref(), f.open, t(Key::IdShowNewWords)).clicked()) {
                            (now.open, now.seen) = (true, true);
                        }
                    }
                });
                if !asking {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::note_box(ui, t(Key::RoWordsSay));
                }
                if f.bad {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::banner(ui, states::Banner::Bad, &format!("{} \u{b7} {}", t(Key::RoWordsBad), t(Key::RoWordsBadNext)), |_| ());
                }
                Self::sheet_said(ui, "rotate-words-said", said.as_ref());
            },
            |ui, _| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let (word, role, on) = if asking { (Key::RoConfirm, Role::Commit, f.answers.iter().all(|a| !a.expose().trim().is_empty())) } else { (Key::IdDoCopied, Role::Primary, f.seen) };
                let go = key::show(ui, key::Key::new(t(word), role).enabled(on && fresh.is_some() && !busy).phase(phase)).clicked();
                let leave = foot_cancel(ui, !busy);
                let back = asking && key::key(ui, t(Key::WizPrev), Role::Secondary, !busy).clicked();
                (go, back, leave)
            },
        );
        let (go, back, leave) = out.foot;
        if back {
            (now.at, now.answers, now.bad) = (Step3::Words, Default::default(), false);
        }
        if go && !asking {
            now.at = Step3::Ask;
        }
        if go && asking {
            let picks = fresh.as_ref().map(|(_, p)| *p).unwrap_or_default();
            let answers: Vec<(usize, crate::secret::Secret)> = picks.iter().copied().zip(now.answers.iter().cloned()).collect();
            let right = self.shell.new_words.as_ref().is_some_and(|w| crate::identity::confirm(w, &answers).is_ok());
            if right {
                let args: Vec<(&str, &str)> = std::iter::once(("words", "shown")).chain(now.off.iter().map(|x| ("let-expire", x.as_str()))).collect();
                self.step(Step::KeyRotate, &args);
            } else {
                now.bad = true;
            }
        }
        if (leave || out.esc) && !busy {
            self.act(Action::DropFresh, 0.0);
            return Some(Go::Close);
        }
        self.hx.up.card = Some(Card::Rotate(Box::new(now)));
        None
    }

    fn rotated_view(&mut self, ctx: &egui::Context, label: &str, v: &In, busy: bool) -> Option<Go> {
        let (allowed, said) = (self.shell.desk.held.keys.allowed.clone(), self.shell.desk.held.keys.stopped.clone());
        let mut allow = None;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("rotate", tk::SHEET_WIDE).step(4, sheet::Slide::Forward),
            self,
            |ui, me| {
                Self::sheet_head(ui, t(Key::IdRotate), label);
                let mut copied = None;
                fields::rows(ui, |ui, f| {
                    for k in rows(v, "keys") {
                        let new = text(k, "new");
                        copied = f.info(ui, &format!("{} \u{b7} {}", t(Key::IdRotateNew), seat_name(seat_word(&text(k, "seat")))), card::Show::CopyAs(&short(&new), &new)).or(copied.take());
                    }
                });
                tell_copied(ui.ctx(), copied);
                me.legs_view(ui, &legs_in(v), None, false);
                let moved = rows(v, "swept");
                if !moved.is_empty() {
                    card::form(ui, |ui, f| {
                        for x in moved {
                            let chain = number(x, "chainId");
                            let place = format!("{} \u{b7} {}", me.house_chain_name(chain), seat_name(seat_word(&text(x, "seat"))));
                            let token = text(x, "token");
                            let amount = if token.is_empty() { eth(&text(x, "amount")) } else { amount(&text(x, "amount"), &me.coin(chain, &token)) };
                            let (m, line, sub) = match text(x, "state").as_str() {
                                "moved" => (Mark::Ok, fill2(Key::IdRotateSwept, &place, &amount), ""),
                                "refused" => (Mark::Warn, fill2(Key::RoCoinStays, &place, &amount), t(Key::RoCoinRefused)),
                                "kept" => (Mark::Warn, fill2(Key::RoCoinStays, &place, &amount), t(Key::RoGasKept)),
                                _ => (Mark::Warn, miknah_vault::lang::filln(Key::IdRotateShort, &[&place, &amount, &eth(&text(x, "fee"))]), ""),
                            };
                            let _ = f.line(ui, Some(card::Lead::Mark(m)), &wrapped(ui, &line), sub, false, false, c(C::Ink), |_| ());
                        }
                    });
                }
                if let Some(In::Bool(on)) = v.get("published") {
                    let word = if *on { t(Key::PhoneOrdersNoteSentWaiting).to_string() } else { why_line("E_MSG_RELAY_DOWN") };
                    card::form(ui, |ui, f| f.info(ui, t(Key::RoPost), card::Show::Mark(if *on { Mark::Ok } else { Mark::Warn }, &word)));
                }
                let needs = rows(v, "allowances");
                if !needs.is_empty() {
                    card::section(ui, t(Key::RoAllowNew), "", |ui| {
                        fields::rows(ui, |ui, f| {
                            for (i, n) in needs.iter().enumerate() {
                                let chain = number(n, "chainId");
                                let coin = me.coin(chain, &text(n, "token"));
                                let title = format!("{} \u{b7} {} \u{b7} {}", coin.0, me.house_chain_name(chain), seat_name(seat_word(&text(n, "seat"))));
                                f.key(("rotate-allow", i));
                                f.with(ui, &title, "", |ui| {
                                    if allowed.contains(&i) {
                                        mark::mark(ui, Mark::Ok);
                                    } else if key::key(ui, t(Key::WlKindApprove), Role::Secondary, !busy).clicked() {
                                        allow = Some(i);
                                    }
                                    let _ = paint::text(ui, &amount(&text(n, "amount"), &coin), Type::MonoSmall, c(C::Ink2));
                                });
                            }
                        });
                    });
                }
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::banner(ui, states::Banner::Warn, t(Key::RoBackup), |_| ());
                Self::sheet_said(ui, "rotated-said", said.as_ref());
            },
            |ui, _| page::Page::new().primary_with(ui, t(Key::WizFinish), !busy).1.clicked(),
        );
        if let Some(i) = allow {
            self.step(Step::KeyAllow, &[("i", &i.to_string())]);
        }
        if out.foot || out.esc && !busy {
            let h = self.shell.keys();
            (h.done, h.stopped, h.allowed) = (None, None, Vec::new());
            return Some(Go::Close);
        }
        None
    }

    fn paper_word(&self, d: &miknah_cli::consents::Named) -> String {
        use miknah_standard::consent::Paper;
        let title = if d.title.trim().is_empty() { t(Key::Unnamed).to_string() } else { d.title.clone() };
        let kind = match d.paper {
            Paper::Offer => t(Key::NavOffers).to_string(),
            Paper::Contract => t(Key::QueueColContract).to_string(),
            Paper::Amendment { seq } => fill1(Key::AmN, &seq.to_string()),
            Paper::Act(a) => act_word(&a),
        };
        format!("{kind} \u{b7} {title}")
    }

    pub(super) fn reg_line(&self, ui: &mut egui::Ui, f: &mut card::Form, r: &miknah_cli::consents::Row, seat: &str, keyed: bool) -> bool {
        let known = r.document.as_ref();
        let fine = r.local || r.acknowledged;
        let head = known.map_or_else(|| t(Key::CgUnknown).to_string(), |d| self.paper_word(d));
        let mut sub = vec![self.house_chain_name(r.chain), short(&r.digest)];
        sub.extend((!seat.is_empty()).then(|| seat.to_string()));
        sub.extend(r.at.map(super::docs::at_word));
        sub.extend(known.is_none().then(|| t(Key::CgNoPaper).to_string()));
        let lead = if fine { Mark::Ok } else if known.is_some() { Mark::Warn } else { Mark::Bad };
        f.key(("reg", r.chain, &r.digest));
        f.line(ui, Some(card::Lead::Mark(lead)), &head, &sub.join(" \u{b7} "), false, false, c(C::Ink), |ui| {
            if r.local || r.acknowledged {
                let _ = paint::text(ui, t(if r.local { Key::CgSentHere } else { Key::CgAccepted }), Type::Note, c(C::Ink3));
            } else if known.is_none() {
                mark::pill(ui, t(Key::CgUnknown), PillTone::Bad);
            } else if keyed {
                return key::key(ui, t(Key::QueueHandled), Role::Secondary, !self.shell.tasks.in_flight(crate::task::Kind::Deal)).clicked();
            }
            false
        })
        .1
    }

    pub(in crate::window) fn regs_card(&mut self, ui: &mut egui::Ui) {
        let h = &self.shell.desk.held.keys;
        let strange = h.strange();
        let watched = h.watch.clone();
        let here = self.shell.desk.seat();
        let zero = strange > 0 && !self.shell.zero_rows().is_empty();
        let (mut accept, mut rotate, mut zeroes) = (None, false, false);
        if strange > 0 && self.shell.funds_want() && !self.shell.tasks.in_flight(crate::task::Kind::Funds) {
            self.shell.funds_read();
        }
        stagger(ui, 3, |ui| {
            card::section(ui, t(Key::CgTitle), "", |ui| {
                card::form(ui, |ui, f| {
                    if strange > 0 {
                        f.key("regs-alarm");
                        let whole = t(Key::CgAlarmSay);
                        let parts: Vec<String> = whole.split_inclusive(['\u{3002}', '.']).map(|x| x.trim().to_string()).collect();
                        let say = in_lines(ui, &parts, if crate::lang::lang() == crate::lang::Lang::En { " " } else { "" }, ui.available_width() - ALARM_KEYS);
                        let _ = f.line(ui, Some(card::Lead::Mark(Mark::Bad)), t(Key::CgAlarm), &say, false, false, c(C::Ink), |ui| {
                            rotate = key::key(ui, t(Key::IdRotate), Role::Secondary, true).clicked();
                            zeroes = zero && key::key(ui, t(Key::CgZero), Role::Secondary, true).clicked();
                        });
                    }
                    let Some(w) = &watched else {
                        let _ = f.line(ui, Some(card::Lead::Mark(Mark::Work)), t(Key::DoingWatch), "", false, false, c(C::Ink3), |_| ());
                        return;
                    };
                    let (mut any, mut partly) = (false, Vec::new());
                    for r in &w.regs {
                        let seat = if r.seat == here { "" } else { seat_name(r.seat) };
                        for x in r.got.iter().flat_map(|s| &s.rows) {
                            any = true;
                            if self.reg_line(ui, f, x, seat, true) {
                                accept = Some((x.chain, x.digest.clone(), r.seat));
                            }
                        }
                        let name = self.house_chain_name(r.chain);
                        if !r.got.as_ref().is_ok_and(miknah_cli::consents::Seen::whole) && !partly.contains(&name) {
                            partly.push(name);
                        }
                    }
                    if !partly.is_empty() {
                        f.key("regs-partly");
                        let whole = fill1(Key::NtNotRead, &partly.join(t(Key::ListJoin)));
                        let said = wrapped(ui, &whole);
                        let _ = f.line(ui, Some(card::Lead::Mark(Mark::Todo)), &said, "", false, false, c(C::Ink2), |_| ());
                    } else if !any {
                        let _ = f.line(ui, None, t(Key::CgNone), "", false, false, c(C::Ink3), |_| ());
                    }
                });
            });
        });
        let former = watched.map(|w| w.former).unwrap_or_default();
        if !former.is_empty() {
            let mut copied = None;
            stagger(ui, 3, |ui| {
                card::section(ui, t(Key::RoFormer), "", |ui| {
                    card::form(ui, |ui, f| {
                        for x in &former {
                            let sub = x.on.iter().map(|ch| self.house_chain_name(*ch)).collect::<Vec<_>>().join(t(Key::ListJoin));
                            f.key(("former", &x.key));
                            copied = f
                                .line(ui, None, &format!("{} \u{b7} {}", short(&x.key), seat_name(x.seat)), &sub, false, false, c(C::Ink), |ui| {
                                    if !x.on.is_empty() {
                                        mark::pill(ui, t(Key::RoLaterOn), PillTone::Warn);
                                    }
                                    copy_as(ui, "", &x.key)
                                })
                                .1
                                .or(copied.take());
                        }
                    });
                });
            });
            tell_copied(ui.ctx(), copied);
        }
        if let Some((chain, digest, seat)) = accept {
            self.step(Step::ConsentAccept, &[("chain", &chain.to_string()), ("digest", &digest), ("seat", seat.name())]);
        }
        if rotate {
            self.rotate_open(false);
        }
        if zeroes {
            self.card_open(Some(Card::ZeroAllow));
        }
    }

    pub(in crate::window) fn rotate_open(&mut self, keep: bool) {
        self.shell.keys_look_again();
        self.shell.keys().stopped = None;
        self.card_open(Some(Card::Rotate(Box::new(RotForm { keep, ..RotForm::default() }))));
    }

    pub(super) fn zero_sheet(&mut self, ctx: &egui::Context) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        if self.shell.funds_want() && !self.shell.tasks.in_flight(crate::task::Kind::Funds) && !busy {
            self.shell.funds_read();
        }
        let (votes, mine) = self.shell.zero_split();
        let unread = self.shell.zero_unread();
        let by = mine.is_empty() && self.shell.acts_for(None);
        let own = by || self.shell.ours().and_then(|o| o.ways.ok()).is_some_and(|w| w.fund.own);
        let read = self.shell.desk.held.funds.is_some();
        let more = !mine.is_empty() && !votes.is_empty();
        let n = if by { votes.len() } else { mine.len() };
        let all: Vec<_> = mine.into_iter().chain(votes).collect();
        let zero = fill1(Key::ZrGoN, &n.to_string());
        let body = |ui: &mut egui::Ui, me: &mut Win| {
            Self::sheet_head(ui, t(Key::CgZero), "");
            fields::rows(ui, |ui, f| {
                for (chain, token, held) in &all {
                    let coin = me.coin(*chain, token);
                    let shown = if miknah_cli::book::unlimited(held) { t(Key::WlUnlimited).to_string() } else { amount(held, &coin) };
                    let _ = f.info(ui, &format!("{} \u{b7} {}", coin.0, me.house_chain_name(*chain)), card::Show::Mono(&shown));
                }
                for (chain, token) in &unread {
                    let name = me.house_chain_name(*chain);
                    let head = token.as_ref().map_or_else(|| name.clone(), |x| format!("{} \u{b7} {name}", me.coin(*chain, x).0));
                    let _ = f.info(ui, &head, card::Show::Mark(Mark::Warn, t(Key::SetNotRead)));
                }
                if !read {
                    let _ = f.line(ui, Some(card::Lead::Mark(Mark::Work)), t(Key::DoingReadFunds), "", false, false, c(C::Ink3), |_| ());
                } else if all.is_empty() && unread.is_empty() {
                    let _ = f.line(ui, Some(card::Lead::Mark(Mark::Ok)), t(Key::ZrNone), "", false, false, c(C::Ink), |_| ());
                }
            });
            if n > 0 {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(if own { Key::ZrSay } else { Key::ZrOutside }));
            }
            Self::sheet_said(ui, "zero-said", said.as_ref());
        };
        let out = sheet::show(ctx, sheet::Spec::new("zero-allow", tk::SHEET_W), self, |ui, me| body(ui, me), |ui, _| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = n > 0 && if own { key::show(ui, key::Key::new(if by { t(Key::CoExport) } else { &zero }, Role::Commit).enabled(!busy).phase(phase)).clicked() } else { key::key(ui, t(Key::ZrWallet), Role::Primary, true).clicked() };
            (go, if n > 0 { foot_cancel(ui, !busy) } else { foot_leave(ui, t(Key::ToastClose), true) })
        });
        let (go, back) = out.foot;
        if go && own {
            let more = more.then(|| ("more", "true".to_string()));
            return Some(Go::Step(Step::AllowZero, [("n", n.to_string())].into_iter().chain(more).collect()));
        }
        if go {
            self.step(Step::Page, &[("to", "wallet")]);
            return Some(Go::Close);
        }
        ((back || out.esc) && !busy).then_some(Go::Close)
    }
}
