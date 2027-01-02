use super::card_sheets::{Card, Go};
use super::docs::size_of;
use super::paper::*;
use super::*;
use miknah_claims::outbox;
use miknah_claims::recipient::No;
use miknah_cli::evidence::{Item, Past, Survey};
use miknah_literals::literals::DOSSIER_INDEX_FILE;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct CommitForm {
    pub chain: u64,
    pub contract: String,
    pub only: bool,
    pub dossier: bool,
    pub files: Vec<String>,
    pub kit: String,
    pub claim: Option<usize>,
    pub note: String,
}

impl CommitForm {
    fn args(&self) -> Vec<(&'static str, String)> {
        let mut a = vec![("chain", self.chain.to_string()), ("contract", self.contract.clone())];
        a.extend(self.dossier.then(|| ("dossier", "true".to_string())));
        a.extend(self.files.iter().map(|f| ("file", f.clone())));
        a.extend(Some(self.kit.clone()).filter(|k| !k.is_empty()).map(|k| ("kit", k)));
        a.extend(self.claim.map(|n| ("claim", (n + 1).to_string())));
        a.extend(Some(self.note.trim().to_string()).filter(|n| !n.is_empty()).map(|n| ("note", n)));
        a
    }
}

fn key_no(no: No) -> String {
    t(match no {
        No::Unread => Key::RkUnread,
        No::NoDocument => Key::ErrECANDSNODOCUMENT,
        No::None => Key::RkNone,
        No::OldForm => Key::RkOld,
        No::Unusable => Key::RkBad,
        No::Fork => Key::RkFork,
        No::Gap => Key::RkGap,
        No::Broken => Key::RkBroken,
    })
    .to_string()
}

pub(super) fn key_why(word: &str) -> String {
    No::ALL.into_iter().find(|n| n.word() == word).map_or_else(|| t(Key::SetNotRead).to_string(), key_no)
}

pub(super) fn key_short(k: &str) -> String {
    let n = k.len();
    if n < 24 { k.to_string() } else { format!("{}\u{2026}{}", &k[..12], &k[n - 6..]) }
}

pub(super) fn key_show(ui: &mut egui::Ui, f: &mut card::Form, k: Option<Result<&str, &str>>) -> Option<String> {
    match k {
        None => f.info(ui, t(Key::JudgeRecipient), card::Show::Empty(t(Key::OfReading))),
        Some(Ok(k)) => f.info(ui, t(Key::JudgeRecipient), card::Show::CopyAs(&key_short(k), k)),
        Some(Err(w)) => f.info(ui, t(Key::JudgeRecipient), card::Show::Mark(Mark::Bad, &key_why(w))),
    }
}

pub(super) fn not_here(lost: bool) -> &'static str {
    t(if lost { Key::SetNotRead } else { Key::OfReading })
}

fn in_dossier(name: &str) -> bool {
    matches!(name, "terms.md" | "payload.json" | "receipt.json" | DOSSIER_INDEX_FILE) || ["class-", "annex-", "amendment-", "entry-", "unlisted-entry-"].iter().any(|h| name.starts_with(h))
}

fn sum(items: &[&Item]) -> String {
    fill2(Key::CmFiles, &items.len().to_string(), &size_of(items.iter().map(|x| x.bytes).sum()))
}

fn tag(name: &str) -> &'static str {
    match name {
        "terms.md" => t(Key::EvTerms),
        "payload.json" => t(Key::TpOfferFile),
        "receipt.json" => t(Key::RcTitle),
        DOSSIER_INDEX_FILE => t(Key::EvIndex),
        n if n.starts_with("annex-") => t(Key::TpAnnexes),
        n if n.starts_with("amendment-") => t(Key::CardSeq),
        _ => "",
    }
}

fn item_rows(ui: &mut egui::Ui, f: &mut card::Form, items: &[&Item]) {
    for x in items {
        let _ = f.line(ui, None, &x.name, &format!("{} \u{b7} {}", size_of(x.bytes), short(&x.sha256)), true, false, c(C::Ink), |ui| {
            let _ = paint::text(ui, tag(&x.name), Type::Note, c(C::Ink3));
        });
    }
}

pub(super) fn state_say(at: outbox::At, was: bool, posts: bool) -> (String, bool) {
    let own = |k: Key| t(k).to_string();
    match at {
        outbox::At::Draw if !posts => (own(Key::DvDraw), true),
        outbox::At::NoKey(no) if !posts => (key_no(no), true),
        outbox::At::Exported => (own(Key::DvExported), false),
        outbox::At::ByHand if was => (own(Key::DvChanged), true),
        outbox::At::ByHand => (own(Key::DvByHand), false),
        at => (crate::house::post::words::told(at, was), crate::house::post::words::evidence(at, was).is_some_and(|w| w.hard)),
    }
}

impl Win {
    fn past_now(&mut self, chain: u64, contract: &str, manifest: &str) -> Option<Result<Past, crate::house::parts::Said>> {
        self.shell.past(chain, contract, manifest);
        let key = self.shell.desk.held.docs.evidence.asked.key().to_string();
        self.shell.desk.held.docs.evidence.past.as_ref().filter(|(k, _)| *k == key).map(|(_, r)| r.as_ref().map(|b| (**b).clone()).map_err(Clone::clone))
    }

    pub(super) fn commit_sheet(&mut self, ctx: &egui::Context, was: CommitForm) -> Option<Go> {
        let mut f = was.clone();
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let args = f.args();
        if !busy {
            self.shell.survey(&args);
        }
        let key = crate::house::docs::plan_key("commit", &args);
        let got = self.shell.desk.held.docs.evidence.survey.clone();
        let fresh = got.as_ref().is_some_and(|(k, _)| *k == key);
        let seen: Option<Survey> = got.as_ref().and_then(|(_, r)| r.as_ref().ok()).map(|b| (**b).clone());
        let bad = got.as_ref().filter(|_| fresh).and_then(|(_, r)| r.as_ref().err()).map(crate::house::docs::refused_line);
        let none: Vec<Item> = Vec::new();
        let items = seen.as_ref().map_or(&none, |s| &s.items);
        let (own, more): (Vec<&Item>, Vec<&Item>) = items.iter().partition(|x| f.dossier && in_dossier(&x.name) && x.name == x.was);
        let already = seen.as_ref().and_then(|s| s.already.clone());
        let no_judge = seen.as_ref().is_some_and(|s| s.no_judge);
        let why = if no_judge { Some(t(Key::CdNoJudgeLeft).to_string()) } else if already.is_some() { Some(t(Key::OrdersSentCommit).to_string()) } else if !fresh { Some(t(Key::OfReading).to_string()) } else if let Some(b) = &bad { Some(b.clone()) } else if items.is_empty() { Some(t(Key::PhoneSealNothing).to_string()) } else { None };
        let title = seen.as_ref().map(|s| s.title.clone()).unwrap_or_default();
        let kits = if f.only { Vec::new() } else { self.zk_kits() };
        let taken = !f.only && drop::dragging(ctx);
        drop::veil(ctx, taken, t(Key::CmDrop), "");
        let title_word = t(if f.only { Key::AcDossier } else { Key::OrdersEvidenceKey });
        let by = self.shell.desk.held.term.stands(&crate::house::term::Of::new(f.chain, &f.contract)).map_or_else(|| self.co(f.chain), |s| s.company);
        let word = self.co_word(by, title_word);
        let mut gone = None;
        let ((pick, folder), go, back) = Self::sheet_go(ctx, crate::house::docs::SHEET_COMMIT, tk::SHEET_WIDE, (word, Role::Commit, why.is_none() && !busy, why.as_deref().unwrap_or_default()), busy, |ui| {
            Self::sheet_head(ui, title_word, &title);
            let copied = fields::rows(ui, |ui, fm| {
                let judge = seen.as_ref().and_then(|s| s.judge.clone());
                match &judge {
                    Some(j) => {
                        let a = fm.info(ui, t(Key::PlCands), card::Show::CopyAs(&self.cand_label(j), j));
                        let k = seen.as_ref().and_then(|s| s.key.as_ref()).map(|k| k.as_ref().map(String::as_str).map_err(|w| *w));
                        key_show(ui, fm, k).or(a)
                    }
                    None if seen.is_none() => fm.info(ui, t(Key::PlCands), card::Show::Empty(not_here(bad.is_some()))),
                    None => fm.info(ui, t(Key::PlCands), card::Show::Empty(t(if no_judge { Key::CdNoJudgeLeft } else { Key::DvDraw }))),
                }
            });
            tell_copied(ui.ctx(), copied);
            if let Some(w) = seen.as_ref().and_then(|s| s.fee.as_ref()).filter(|_| !by) {
                fields::rows(ui, |ui, fm| fm.info(ui, t(Key::WlFee), card::Show::Mono(&fill1(Key::CardAbout, &crate::house::queue::eth(w)))));
            }
            card::form(ui, |ui, fm| {
                if !f.only && fm.switch(ui, t(Key::CmAttach), t(Key::CmAttachSay), f.dossier, true) {
                    f.dossier = !f.dossier;
                }
                if f.dossier {
                    fm.fold(ui, "commit-dossier", t(Key::AcDossierRow), &if seen.is_none() { not_here(bad.is_some()).to_string() } else if own.is_empty() { t(Key::Nothing).to_string() } else { sum(&own) }, |ui, fm| item_rows(ui, fm, &own));
                }
            });
            let mut asked = (false, false);
            if !f.only {
                if !kits.is_empty() {
                    card::section(ui, t(Key::CmKits), "", |ui| {
                        card::form(ui, |ui, fm| {
                            for k in &kits {
                                fm.key(("kit", &k.id));
                                let name = if k.note_md.trim().is_empty() { k.id.clone() } else { k.note_md.clone() };
                                let on = f.kit == k.path;
                                let (row, ()) = fm.line(ui, None, &name, &format!("{} \u{b7} {}", k.id, fill1(Key::BoFilesN, &k.contents.len().to_string())), false, true, c(C::Ink), |ui| {
                                    if on {
                                        drop(mark::mark(ui, Mark::Ok));
                                    }
                                });
                                if row.clicked() {
                                    f.kit = if on { String::new() } else { k.path.clone() };
                                }
                            }
                        });
                    });
                }
                card::section(ui, t(Key::CardFiles), t(Key::CmDropHere), |ui| {
                    card::form(ui, |ui, fm| {
                        for (i, p) in f.files.iter().enumerate() {
                            fm.key(("evidence", i));
                            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone());
                            let listed: Vec<&&Item> = more.iter().filter(|x| x.was == name).collect();
                            let sub = match listed.first() {
                                Some(x) if x.name != name => format!("{} \u{b7} {}", size_of(x.bytes), x.name),
                                Some(x) => size_of(x.bytes),
                                None => String::new(),
                            };
                            if fm.line(ui, Some(card::Lead::Glyph(Glyph::File)), &name, &sub, true, false, c(C::Ink), |ui| key::key(ui, t(Key::KitRemove), Role::Plain, true).clicked()).1 {
                                gone = Some(i);
                            }
                        }
                        asked.0 = fm.add_row(ui, t(Key::PickFile)).clicked();
                        asked.1 = fm.add_row(ui, t(Key::PickFolder)).clicked();
                    });
                });
                if let Some(l) = seen.as_ref().map(|s| &s.links).filter(|l| !l.is_empty()) {
                    states::note_box(ui, &fill1(Key::CmLinks, &l.join(t(Key::ListJoin))));
                }
                if let Some(titles) = seen.as_ref().map(|s| &s.claims).filter(|x| !x.is_empty()) {
                    let name = |i: usize| fill2(Key::CmClaimN, &(i + 1).to_string(), &titles[i]);
                    let names: Vec<String> = (0..titles.len()).map(name).collect();
                    let shown = f.claim.map_or_else(|| t(Key::CmWhole).to_string(), |i| names.get(i).cloned().unwrap_or_default());
                    fields::rows(ui, |ui, fm| {
                        let mut all = vec![menu::Item::Row(menu::Row { label: t(Key::CmWhole), check: Some(f.claim.is_none()), ..Default::default() })];
                        all.extend(names.iter().enumerate().map(|(i, n)| menu::Item::Row(menu::Row { label: n, check: Some(f.claim == Some(i)), ..Default::default() })));
                        if let Some(i) = fm.with(ui, t(Key::CmAbout), "", |ui| menu::menu_key(ui, "ev-claim", &shown, false, 200.0, &all)) {
                            f.claim = i.checked_sub(1);
                        }
                    });
                }
                fields::stack(ui, |ui, st| st.field(ui, t(Key::CmNote), None, None, |ui, w| fields::line(ui, &mut f.note, "", w, fields::Look::default())));
            }
            if let Some(tx) = &already {
                states::note_box(ui, &format!("{} \u{b7} {}", t(Key::OrdersSentCommit), short(tx)));
            } else if let Some(b) = &bad {
                states::banner(ui, states::Banner::Bad, b, |_| ());
            }
            Self::sheet_said(ui, "commit-said", said.as_ref());
            asked
        });
        if let Some(i) = gone {
            f.files.remove(i);
        }
        let one = path_answer(ctx, egui::Id::new("evidence-file"), pick, crate::platform::Pick::File);
        let dir = path_answer(ctx, egui::Id::new("evidence-folder"), folder, crate::platform::Pick::Folder);
        let dropped = if f.only { Vec::new() } else { drop::take_dropped(ctx) };
        for p in one.into_iter().chain(dir).chain(dropped) {
            if !f.files.contains(&p) {
                f.files.push(p);
            }
        }
        if f.args() != was.args() || f.note != was.note {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Commit(Box::new(f)));
        }
        if go {
            return Some(Go::Step(Step::EvidenceSend, args));
        }
        back.then_some(Go::Close)
    }

    fn zk_kits(&mut self) -> Vec<miknah_zikaron::index::Kit> {
        if self.shell.desk.held.docs.evidence.kits.is_none() {
            let dir = self.shell.desk.data.clone();
            let set = miknah_vault::store::read_identity(&dir, &self.shell.desk.addr).ok();
            let off = set.as_ref().is_some_and(|i| i.zikaron_link == Some(false));
            let manual = set.map(|i| i.zikaron_dir).filter(|d| !d.is_empty());
            let got = if off { Vec::new() } else { miknah_zikaron::place::base().ok().and_then(|h| miknah_zikaron::survey(&h, manual.as_deref()).ok()).map(|v| v.kits.into_iter().filter(|k| !k.sealed).collect()).unwrap_or_default() };
            self.shell.docs().evidence.kits = Some(Ok(got));
        }
        self.shell.desk.held.docs.evidence.kits.clone().and_then(Result::ok).unwrap_or_default()
    }

    pub(super) fn evidence_one(&mut self, ctx: &egui::Context, chain: u64, contract: &str, manifest: &str) -> Option<Go> {
        let got = self.past_now(chain, contract, manifest);
        let p = got.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let head = t(match p.as_ref() {
            Some(p) if p.dossier && p.items.iter().all(|x| in_dossier(&x.name)) => Key::AcDossierRow,
            Some(p) if p.dossier => Key::EvBoth,
            _ => Key::OrdersEvidence,
        });
        let out = sheet::show(
            ctx,
            sheet::Spec::new("evidence-one", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, head, p.as_ref().map(|p| p.title.as_str()).unwrap_or_default());
                match (&got, &p) {
                    (None, _) => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                    (Some(Err(s)), _) => Self::sheet_said(ui, "evidence-one-unread", Some(s)),
                    (_, Some(p)) => {
                        let copied = fields::rows(ui, |ui, f| {
                            if let Some(n) = p.claim {
                                let _ = f.info(ui, t(Key::CmAbout), card::Show::Text(&fill1(Key::CardClaimN, &(n + 1).to_string())));
                            }
                            if !p.note.is_empty() {
                                let _ = f.info(ui, t(Key::BoNote), card::Show::Text(&p.note));
                            }
                            let _ = f.info(ui, t(Key::SetZkState), if p.tx.is_some() { card::Show::Pill(t(Key::MsgEvOnChain), PillTone::Ok) } else { card::Show::Pill(t(Key::LostHead), PillTone::Warn) });
                            f.info(ui, t(Key::CardManifest), card::Show::CopyAs(&short(&p.manifest), &p.manifest))
                        });
                        tell_copied(ui.ctx(), copied);
                        let all: Vec<&Item> = p.items.iter().collect();
                        card::form(ui, |ui, f| item_rows(ui, f, &all));
                    }
                    _ => {}
                }
            },
            |ui, ()| (p.is_some() && key::key(ui, t(Key::MsgDeliveryTitle), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::ToastClose), true)),
        );
        if out.foot.0 {
            return Some(Go::Next(Card::Delivery { chain, contract: contract.to_string(), manifest: manifest.to_string() }));
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn posts(&self) -> bool {
        self.shell.desk.held.post.mail().is_some_and(|m| m.set.as_ref().is_some_and(|s| s.on) && !m.company)
    }

    pub(super) fn delivery_sheet(&mut self, ctx: &egui::Context, chain: u64, contract: &str, manifest: &str) -> Option<Go> {
        let (heard, posts) = (crate::house::post::listen::generation(), self.posts());
        let gen_id = egui::Id::new("delivery-heard");
        if ctx.data_mut(|d| std::mem::replace(d.get_temp_mut_or_insert_with(gen_id, || heard), heard)) != heard {
            self.shell.docs().evidence.asked.clear();
        }
        let got = self.past_now(chain, contract, manifest);
        let p = got.as_ref().and_then(|r| r.as_ref().ok()).cloned();
        let reading = self.shell.tasks.in_flight(crate::task::Kind::Plan);
        let can = p.as_ref().is_some_and(|p| p.place.at.can_seal() && !p.place.at.sent());
        let hears = p.as_ref().and_then(|p| crate::house::post::words::evidence(p.place.at, p.place.was.is_some())).filter(|_| posts);
        let id = miknah_casepost::outbox::record_id(contract, manifest);
        let going = self.shell.desk.held.post.resending.as_ref().is_some_and(|(m, _)| *m == id);
        let by_hand = p.as_ref().is_some_and(|p| matches!(p.place.at, outbox::At::ByHand | outbox::At::Exported));
        let out = sheet::show(
            ctx,
            sheet::Spec::new("delivery", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::MsgDeliveryTitle), p.as_ref().map(|p| p.title.as_str()).unwrap_or_default());
                let mut pressed = (false, false, false);
                match (&got, &p) {
                    (None, _) => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                    (Some(Err(s)), _) => Self::sheet_said(ui, "delivery-unread", Some(s)),
                    (_, Some(p)) => {
                        let at = p.place.at;
                        let (say, bad) = state_say(at, p.place.was.is_some(), posts);
                        let judge = p.place.judge.as_deref().map(|j| format!("{} \u{b7} {}", t(Key::PlCands), self.cand_label(j))).unwrap_or_else(|| t(Key::PlCands).to_string());
                        card::form(ui, |ui, f| {
                            let lead = if bad { Mark::Warn } else if at == outbox::At::Exported || at.sent() { Mark::Ok } else if at == outbox::At::Going { Mark::Busy } else { Mark::Todo };
                            pressed = f
                                .line(ui, Some(card::Lead::Mark(lead)), &judge, if going { t(Key::MsgResending) } else { &say }, false, false, c(C::Ink), |ui| {
                                    if at.sent() {
                                        super::chatcard::ticks_in(ui, if at == outbox::At::Received { 2 } else { 1 });
                                        return (false, false, false);
                                    }
                                    let settings = hears.as_ref().is_some_and(|h| h.settings) && key::key(ui, t(Key::PhoneAllowGo), Role::Secondary, true).clicked();
                                    let resend = hears.as_ref().is_some_and(|h| h.resend);
                                    let again = resend && key::key(ui, t(Key::MsgResend), Role::Secondary, !going).clicked();
                                    (bad && !resend && key::key(ui, t(Key::DvAgain), Role::Secondary, !reading).clicked(), again, settings)
                                })
                                .1;
                        });
                        if by_hand {
                            states::note_box(ui, t(Key::DvNote));
                        } else if posts && matches!(at, outbox::At::NoKey(_)) {
                            states::note_box(ui, t(Key::DvAlso));
                        }
                    }
                    _ => {}
                }
                pressed
            },
            |ui, ()| (can && key::key(ui, t(Key::SealExportKey), if by_hand { Role::Primary } else { Role::Secondary }, true).clicked(), foot_leave(ui, t(Key::ToastClose), true)),
        );
        let (again, resend, settings) = out.body;
        if again {
            self.shell.docs().evidence.asked.clear();
        }
        if resend {
            self.step(Step::MsgResend, &[("contract", contract), ("chain", &chain.to_string()), ("message", &id)]);
        }
        if settings {
            self.go(Place::Settings(crate::nav::Section::Notify), motion::now(ctx));
            return Some(Go::Close);
        }
        if out.foot.0 {
            return Some(Go::Next(Card::Seal { chain, contract: contract.to_string(), manifest: manifest.to_string(), dir: String::new() }));
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn seal_sheet(&mut self, ctx: &egui::Context, chain: u64, contract: &str, manifest: &str, dir: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let named = !manifest.is_empty();
        let got = if named { self.past_now(chain, contract, manifest) } else { None };
        let lost = matches!(got, Some(Err(_)));
        let p = got.and_then(Result::ok);
        let judge = p.as_ref().and_then(|p| p.place.judge.clone());
        let title = p.as_ref().map(|p| p.title.clone()).unwrap_or_default();
        let out = sheet::show(
            ctx,
            sheet::Spec::new("seal", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::SealExportKey), &title);
                fields::rows(ui, |ui, f| {
                    match &judge {
                        Some(j) => drop(f.info(ui, t(Key::PlCands), card::Show::Text(&self.cand_label(j)))),
                        None if named && p.is_none() => drop(f.info(ui, t(Key::PlCands), card::Show::Empty(not_here(lost)))),
                        None => {}
                    }
                    f.folder(ui, t(Key::SlTo), &dir, t(Key::PickNone));
                });
                let shown = said.as_ref().map(|s| crate::house::parts::Said { detail: crate::house::docs::refused_line(s), ..s.clone() });
                Self::sheet_said(ui, "seal-said", shown.as_ref());
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let go = key::show(ui, key::Key::new(t(Key::IdExportGroup), Role::Primary).enabled(!busy && !dir.is_empty()).phase(phase).why(t(Key::SlNoDir))).clicked();
                (go, foot_pick(ui, "seal-dir", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if let Some(d) = picked {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Seal { chain, contract: contract.to_string(), manifest: manifest.to_string(), dir: d });
            return None;
        }
        if go {
            let mut args = vec![("chain", chain.to_string()), ("contract", contract.to_string()), ("out", dir)];
            args.push(if named { ("manifest", manifest.to_string()) } else { ("dossier", "true".into()) });
            return Some(Go::Step(Step::EvidenceSeal, args));
        }
        (back || out.esc).then_some(Go::Close)
    }
}
