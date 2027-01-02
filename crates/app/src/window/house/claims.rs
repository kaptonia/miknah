use super::contracts::{state_say, Press, Rungs, Shown};
use super::docs::{at_word, dec};
use super::paper::*;
use super::term_cards::{fee_row, Coin, Look, Watch};
use super::*;
use crate::house::papers::{number, rows, text};
use crate::house::term::{outcome_word, Filing, Of, Proof, Sheet};
use miknah_claims::file::{self, Pick, TypeAt};
use miknah_claims::view;
use miknah_cli::standing::Standing;
use miknah_literals::json::In;
use miknah_standard::chain::Live;
use miknah_standard::ladder;
use miknah_standard::state::{self, Who, Word};
use miknah_terms::derive::Party;
use miknah_terms::doc::ClaimType;
use miknah_terms::u256::U256;

const RUNG_W: f32 = 300.0;
const PAID: u64 = 1;

pub(super) fn kind_of(s: &Standing, i: usize) -> Option<ClaimType> {
    let packed = s.payload.as_ref().and_then(|p| p.terms.claim_types.get(i));
    packed.or_else(|| s.deal.offer().claim_types.get(i)).cloned()
}

pub(super) fn type_title(s: &Standing, i: usize) -> String {
    kind_of(s, i).and_then(|k| k.title).filter(|x| !x.trim().is_empty()).unwrap_or_else(|| fill1(Key::TvTypeN, &(i + 1).to_string()))
}

pub(super) fn rung_note(s: &Standing, i: usize, rung: u64) -> String {
    kind_of(s, i).and_then(|k| k.ladder.get(usize::try_from(rung).ok()?).and_then(|g| g.note.clone())).filter(|x| !x.trim().is_empty()).unwrap_or_default()
}

pub(super) fn claim_note(s: &Standing, x: &miknah_standard::chain::Claim) -> String {
    rung_note(s, usize::try_from(x.ctype).unwrap_or(usize::MAX), x.rung)
}

fn covers(claim: Option<u64>, given: u64, filed: Option<u64>, n: u64) -> Option<bool> {
    match claim {
        Some(c) if c == n => Some(true),
        None if filed.is_some_and(|at| given >= at) => Some(false),
        _ => None,
    }
}

fn covering(s: &miknah_cli::standing::Standing, me: Party, n: u64) -> (usize, usize) {
    let filed = s.records.lines.iter().find(|r| r.also.iter().chain([&r.name]).any(|m| matches!(m, miknah_contracts::record::Name::Filed(v) if v.contains(&n)))).and_then(|r| r.tx.as_deref());
    let block = |tx: &str| s.records.lines.iter().find(|r| r.tx.as_deref() == Some(tx)).and_then(|r| r.block);
    let filed = filed.and_then(block);
    let mine = |e: &&miknah_cli::evidence::Shelved| s.handed.iter().find(|h| h.by == me && h.manifest.eq_ignore_ascii_case(&e.manifest)).map(|h| h.block);
    let all: Vec<bool> = s.shelf.iter().filter_map(|e| covers(e.claim, mine(&e)?, filed, n)).collect();
    (all.iter().filter(|own| **own).count(), all.iter().filter(|own| !**own).count())
}

#[cfg(test)]
mod covers_tests {
    use super::covers;

    #[test]
    fn evidence_for_the_whole_contract_counts_for_every_claim_filed_by_then_and_for_no_later_one() {
        assert_eq!([covers(Some(0), 9, Some(5), 0), covers(Some(1), 9, Some(5), 0)], [Some(true), None]);
        assert_eq!([covers(None, 5, Some(5), 1), covers(None, 9, Some(5), 0)], [Some(false); 2], "victim: one who sued on two types, gave the evidence once, reads that none was given and pays to give it again");
        assert_eq!([covers(None, 4, Some(5), 0), covers(None, 9, None, 0)], [None; 2], "what was given before the claim was filed is not said to be given for it");
    }
}

impl Win {
    pub(super) fn claims_tab(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let (s, l, c0) = (x.s, &x.l, &x.c);
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal) || s.in_flight.is_some();
        let mut out = None;
        if l.claims.is_empty() {
            card::form(ui, |ui, f| f.note(ui, t(if l.status.phase < 2 { Key::SuNotYet } else { Key::SuNone })));
        }
        for i in (0..l.claims.len()).rev() {
            ui.push_id(("claim", i), |ui| claim_card(ui, x, i, busy, &mut out));
        }
        let word = |i: usize| match file::type_at(l, x.me, i) {
            Some(TypeAt::Filed) => (Key::SuFiled, PillTone::Grey),
            Some(TypeAt::Passed) | None => (Key::SuPassed, PillTone::Grey),
            Some(TypeAt::Open) => (Key::SuCan, PillTone::Ok),
            Some(TypeAt::Others) => (Key::SuOtherCan, PillTone::Blue),
        };
        let cols = [
            table::col(t(Key::CardClaimType), table::Col::Fr(1.0)),
            table::col(t(Key::TpClaimWindow), table::Col::Auto { min: 150.0, max: 210.0 }),
            table::col(t(Key::CdNoJudge), table::Col::Auto { min: 112.0, max: 130.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 112.0, max: 190.0 }),
            table::CHEV,
        ];
        let make = |i: usize| {
            let k = &l.types[i];
            let window = if l.stopped() { fill1(Key::OsUntil, &at_word(state::filing_ends(l, k))) } else { fill1(Key::TpAfterTerm, &lasts(k.claim_window)) };
            let side = t(if k.claimant == 0 { Key::IdSeatAuthor } else { Key::IdSeatGrantee });
            let (w, tone) = word(i);
            table::Row { cells: vec![table::Cell::Two(type_title(s, i), side.into()), table::Cell::Text(window), table::Cell::Text(fill1(Key::TpRungN, &k.no_judge_rung.to_string())), table::Cell::Pill(t(w).into(), tone), table::Cell::Chev], click: true, gone: false, on: false }
        };
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if file::may_any(l, x.me) {
                if card::group_head(ui, t(Key::CardClaimType), |ui| key::show(ui, key::Key::new(t(Key::ActFileClaim), Role::Secondary).enabled(!busy).why(if s.in_flight.is_some() { t(Key::WlFlowWait) } else { "" })).clicked()) {
                    out = Some(Press::File);
                }
            } else {
                card::group_title(ui, t(Key::CardClaimType));
            }
            let words: Vec<Key> = (0..l.types.len()).map(|i| word(i).0).collect();
            let generation = listed_gen(self.shell.desk.rows_gen, &format!("types{words:?}{}{}", c0.0, l.stopped()));
            if let Some(i) = table::table_with(ui, "contract-types", table::Spec::new(&cols, generation).head(true), l.types.len(), make).clicked {
                out = Some(Press::Type(i));
            }
        });
        out
    }

    pub(super) fn type_sheet(&mut self, ctx: &egui::Context, of: &Of, at: usize) -> Option<super::card_sheets::Go> {
        let s = self.stands(of).ok()?;
        let Some(kind) = kind_of(&s, at) else { return Some(super::card_sheets::Go::Close) };
        let coin = self.term_coin(&s);
        self.ladder_sheet(ctx, &Rungs { hash: String::new(), kind, at, coin, text: None, brief: true })
    }

    pub(super) fn proof_group(&mut self, ui: &mut egui::Ui, id: &str, p: &mut Proof, s: &Standing) -> (bool, bool) {
        let me = crate::house::deals::party(self.shell.desk.seat());
        let sent = Self::dossier_sent(s, me);
        let (due, can) = (proof_due(s, me), s.payload.is_some());
        let when = sent.and_then(|e| s.handed.iter().find(|h| h.manifest.eq_ignore_ascii_case(&e.manifest))).and_then(|h| s.records.lines.iter().find(|r| r.tx.as_deref() == Some(h.tx.as_str()))).and_then(|r| r.at).map(at_word).unwrap_or_default();
        let say = match sent {
            _ if !can => t(Key::TvNoFile).to_string(),
            None => t(Key::CmAttachSay).to_string(),
            Some(e) => fill1(if e.current { Key::SfDossierGone } else { Key::SfDossierOld }, &when),
        };
        let mut asked = (false, false);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            card::group_head(ui, t(Key::OrdersEvidence), |ui| drop(paint::text(ui, t(Key::DeliverOptional), Type::Note, c(C::Ink3))));
            card::section(ui, "", t(Key::CmDropHere), |ui| card::form(ui, |ui, f| {
                let on = p.with(due);
                if f.switch(ui, t(Key::CmAttach), &say, on, can) {
                    p.dossier = Some(!on);
                }
                let mut gone = None;
                for (i, at) in p.files.iter().enumerate() {
                    f.key((id, i));
                    let path = std::path::Path::new(at);
                    let name = path.file_name().map_or_else(|| at.clone(), |n| n.to_string_lossy().into_owned());
                    let sub = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
                    if f.line(ui, Some(card::Lead::Glyph(Glyph::File)), &name, &sub, true, false, c(C::Ink), |ui| key::key(ui, t(Key::KitRemove), Role::Plain, true).clicked()).1 {
                        gone = Some(i);
                    }
                }
                if let Some(i) = gone {
                    p.files.remove(i);
                }
                asked = (f.add_row(ui, t(Key::PickFile)).clicked(), f.add_row(ui, t(Key::PickFolder)).clicked());
            }));
        });
        asked
    }

    pub(super) fn proof_takes(ctx: &egui::Context, id: &str, p: &mut Proof, asked: (bool, bool), drops: bool) {
        let one = path_answer(ctx, egui::Id::new((id, "file")), asked.0, crate::platform::Pick::File);
        let dir = path_answer(ctx, egui::Id::new((id, "folder")), asked.1, crate::platform::Pick::Folder);
        let dropped = if drops { drop::take_dropped(ctx) } else { Vec::new() };
        p.take(one.into_iter().chain(dir).chain(dropped));
    }

    pub(super) fn filing(&self) -> bool {
        matches!(self.shell.desk.held.term.at.last(), Some(crate::house::term::At::File(_)))
    }

    pub(super) fn filing_takes(&mut self, dropped: Vec<String>) {
        if let Some(crate::house::term::At::File(k)) = self.shell.desk.held.term.at.last().cloned() {
            let held = self.shell.term().file.take().filter(|(x, _)| *x == k).map(|(_, f)| f);
            let mut f = held.unwrap_or_default();
            f.proof.take(dropped);
            self.shell.term().file = Some((k, f));
        }
    }

    pub(super) fn file_page(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let l = s.at_now();
        let (d, c0, me) = (&s.deal, self.term_coin(s), crate::house::deals::party(self.shell.desk.seat()));
        let _ = card::hero(ui, t(Key::ActFileClaim), &self.term_sub(s), false, &[]);
        if !file::may_any(&l, me) {
            card::card(ui, |ui| states::empty(ui, Glyph::Receipt, t(Key::SfNone)));
            return;
        }
        let mut form = self.shell.term().file.clone().filter(|(x, _)| x == k).map(|(_, f)| f).unwrap_or_default();
        let was = form.clone();
        form.picks.retain(|p| file::may(&l, me, p.ctype as usize));
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let look = self.filed_look(k, s, &form, &c0, busy);
        let first = file::pays_first(d, &l, me, &form.picks);
        let terms = file::plan(d, &l, me, &form.picks);
        if terms.ends_term {
            states::banner(ui, states::Banner::Warn, &fill1(Key::SfEnds, &(terms.last + 1).to_string()), |_| ());
        }
        if let Some(n) = first {
            let n = (n + 1).to_string();
            if states::banner(ui, states::Banner::Warn, &fill1(Key::SfPayFirst, &n), |ui| key::key(ui, &fill1(Key::ActPayPeriod, &n), Role::Primary, true).clicked()) {
                self.shell.term_sheet(Sheet::Pay(k.clone()));
            }
        }
        card::section(ui, t(Key::CardClaimType), "", |ui| card::form(ui, |ui, f| pick_rows(ui, f, s, &l, me, &c0, &mut form)));
        let answer = look.as_ref().and_then(|x| x.ok.as_ref());
        let mut asked = (false, false);
        if !form.picks.is_empty() {
            card::section(ui, t(Key::SfAsk), "", |ui| match answer {
                Some(v) => card::form(ui, |ui, f| demand_rows(ui, f, s, v, &c0)),
                None if first.is_some() || look.as_ref().is_some_and(|x| x.lack.is_some()) => card::form(ui, |ui, f| demand_known(ui, f, s, &terms, &c0)),
                None => card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO)),
            });
        }
        if !l.status.no_judge && !s.company {
            asked = self.proof_group(ui, "file-proof", &mut form.proof, s);
        }
        if !form.picks.is_empty() {
            let lost = answer.map_or(0, |v| rows(v, "lost").len());
            card::section(ui, t(Key::SfAfter), "", |ui| {
                card::form(ui, |ui, f| {
                    let mut say = |ui: &mut egui::Ui, lead: Option<card::Lead>, a: &str, b: &str| drop(f.line(ui, lead, a, b, false, false, c(C::Ink), |_| ()));
                    say(ui, None, t(Key::SfOnce), "");
                    if lost > 0 {
                        say(ui, Some(card::Lead::Mark(Mark::Warn)), &fill1(Key::SfLost, &lost.to_string()), "");
                    }
                    say(ui, None, t(Key::SfLocks), t(Key::SfShort));
                    if let Some(x) = &look {
                        fee_row(ui, f, x);
                    }
                });
            });
        }
        let moved = look.as_ref().is_some_and(|x| x.watch.moved());
        if moved {
            states::banner(ui, states::Banner::Warn, t(Key::TmMoved), |_| ());
        }
        let lack = look.as_ref().and_then(|x| x.lack.clone()).filter(|_| first.is_none());
        if let Some(w) = &lack {
            states::banner(ui, states::Banner::Bad, w, |_| ());
        }
        Self::proof_takes(ui.ctx(), "file-proof", &mut form.proof, asked, false);
        if form != was || self.shell.term().file.is_none() {
            self.shell.term().file = Some((k.clone(), form.clone()));
        }
        let why = match () {
            _ if s.in_flight.is_some() => t(Key::WlFlowWait).to_string(),
            _ if form.picks.is_empty() => t(Key::SfPick).to_string(),
            _ if first.is_some() => fill1(Key::SfPayFirst, &(first.unwrap_or_default() + 1).to_string()),
            _ if lack.is_some() => lack.clone().unwrap_or_default(),
            _ if answer.is_none() => t(Key::OfReading).to_string(),
            _ => String::new(),
        };
        let word = if form.picks.len() > 1 { fill1(Key::SfGoN, &form.picks.len().to_string()) } else { t(Key::ActFileClaim).to_string() };
        let (go, back) = miknah_ui::formparts::page_bar(ui, |ui| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = key::show(ui, key::Key::new(self.co_word(s.company, &word), Role::Commit).enabled(why.is_empty() && !busy).phase(phase).why(&why)).clicked();
            (go, key::key(ui, t(Key::CfBack), Role::Secondary, !busy).clicked())
        });
        if back {
            self.step(Step::TermOpen, &[("open", "false")]);
        } else if go {
            let mut args = self.filed_args(k, s, &form);
            args.extend(look.map(|x| ("figures-seen", x.watch.digest)));
            let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(Step::ClaimFile, &given);
        }
    }

    fn filed_args(&self, k: &Of, s: &Standing, form: &Filing) -> crate::house::docs::Args {
        let me = crate::house::deals::party(self.shell.desk.seat());
        let mut args = k.args();
        args.extend(form.picks.iter().map(|p| ("type", format!("{}={}", p.ctype + 1, p.rung))));
        if !s.live.status.no_judge && !s.company {
            args.extend(form.proof.args(proof_due(s, me)));
        }
        args
    }

    fn filed_look(&mut self, k: &Of, s: &Standing, form: &Filing, coin: &Coin, busy: bool) -> Option<Look> {
        if form.picks.is_empty() {
            self.hx.filing = Default::default();
            return None;
        }
        let args = self.filed_args(k, s, form);
        let key = crate::house::docs::plan_key("claim-file", &args);
        let watch = std::mem::take(&mut self.hx.filing).filter(|(x, _)| *x == key).map(|(_, w)| w).unwrap_or_default();
        let look = self.look_as("claim-file", &args, watch, coin, busy || self.sheet_up());
        self.hx.filing = Some((key, look.watch.clone()));
        Some(look)
    }
}

pub(super) type Watched = Option<(String, Watch)>;

pub(super) fn proof_due(s: &Standing, me: Party) -> bool {
    s.payload.is_some() && !Win::dossier_sent(s, me).is_some_and(|e| e.current)
}

fn pick_rows(ui: &mut egui::Ui, f: &mut card::Form, s: &Standing, l: &Live, me: Party, coin: &Coin, form: &mut Filing) {
    for (i, k) in l.types.iter().enumerate().filter(|(_, k)| k.claimant == me.number()) {
        let ctype = i as u64;
        let (can, at) = (file::may(l, me, i), form.picks.iter().position(|p| p.ctype == ctype));
        let sub = if k.filed { t(Key::SuFiled).to_string() } else if !can { t(Key::SuPassed).to_string() } else { fill1(Key::SfDefault, &k.no_judge_rung.to_string()) };
        f.key(("file-type", i));
        if f.switch(ui, &type_title(s, i), &sub, at.is_some(), can) {
            match at {
                Some(n) => drop(form.picks.remove(n)),
                None => form.picks.push(Pick { ctype, rung: 1 }),
            }
            form.picks.sort_by_key(|p| p.ctype);
        }
        let Some(p) = form.picks.iter_mut().find(|p| p.ctype == ctype) else { continue };
        let names: Vec<String> = (1..k.ladder.len() as u64).map(|r| fill1(Key::TpRungN, &r.to_string())).collect();
        let subs: Vec<String> = (1..k.ladder.len() as u64).map(|r| {
            let ask = file::demand(&s.deal, l, Pick { ctype, rung: r }).map(|x| fill1(Key::SfDemand, &dec(&x, coin)));
            [Some(rung_note(s, i, r)).filter(|x| !x.is_empty()), ask].into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
        }).collect();
        let items: Vec<menu::Item> = names.iter().zip(&subs).enumerate().map(|(j, (n, x))| menu::Item::Row(menu::Row { label: n, sub: x, check: Some(p.rung == j as u64 + 1), ..Default::default() })).collect();
        f.key(("file-rung", i));
        let shown = fill1(Key::TpRungN, &p.rung.to_string());
        if let Some(j) = f.with(ui, t(Key::CardRung), &rung_note(s, i, p.rung), |ui| menu::menu_key(ui, &format!("file-rung-{i}"), &shown, false, RUNG_W, &items)) {
            p.rung = j as u64 + 1;
        }
    }
}

fn locks_say(fee: &str, by_claimant: bool, coin: &Coin) -> String {
    format!("{} \u{b7} {}", fill1(Key::SfEachLocks, &amount(fee, coin)), t(if by_claimant { Key::TvFeeClaimant } else { Key::TvFeeRespondent }))
}

fn sums(ui: &mut egui::Ui, f: &mut card::Form, many: bool, total: &str, held: &str, coin: &Coin) {
    if many {
        let _ = f.info(ui, t(Key::CardTotal), card::Show::Mono(&amount(total, coin)));
    }
    let over = U256::from_dec(total).zip(U256::from_dec(held)).is_some_and(|(a, b)| a.cmp_u(&b).is_gt());
    if over {
        let _ = f.with(ui, t(Key::SfHeld), t(Key::SfHeldSay), |ui| {
            let _ = paint::text(ui, &amount(held, coin), Type::Mono, c(C::Ink));
            let _ = mark::mark(ui, Mark::Warn);
        });
    }
}

fn demand_rows(ui: &mut egui::Ui, f: &mut card::Form, s: &Standing, v: &In, coin: &Coin) {
    let all = rows(v, "claims");
    for r in all {
        let at = usize::try_from(number(r, "type")).unwrap_or(1).saturating_sub(1);
        let _ = f.with(ui, &type_title(s, at), &locks_say(&text(r, "fee"), text(r, "feeBearer") == "claimant", coin), |ui| paint::text(ui, &amount(&text(r, "demand"), coin), Type::Mono, c(C::Ink)));
    }
    sums(ui, f, all.len() > 1, &text(v, "total"), &text(v, "held"), coin);
    if let Some(r) = all.first() {
        let _ = f.info(ui, t(Key::CardRespondBy), card::Show::Mono(&at_word(number(r, "respondBy"))));
    }
}

fn demand_known(ui: &mut egui::Ui, f: &mut card::Form, s: &Standing, p: &file::Plan, coin: &Coin) {
    for r in &p.rows {
        let of = |x: &Option<U256>| x.as_ref().map(U256::to_dec).unwrap_or_default();
        let _ = f.with(ui, &type_title(s, r.pick.ctype as usize), &locks_say(&of(&r.fee), r.bearer == 0, coin), |ui| paint::text(ui, &amount(&of(&r.demand), coin), Type::Mono, c(C::Ink)));
    }
    sums(ui, f, p.rows.len() > 1, &p.total().to_dec(), &p.held.to_dec(), coin);
}

fn claim_card(ui: &mut egui::Ui, x: &Shown<'_>, i: usize, busy: bool, out: &mut Option<Press>) {
    let (s, l, c0) = (x.s, &x.l, &x.c);
    let k = &l.claims[i];
    let (n, word, who) = (i as u64, view::word(l, k), view::who(l, k, x.me));
    let over = k.step == 4;
    let kind = usize::try_from(k.ctype).unwrap_or(usize::MAX);
    let note = claim_note(s, k);
    let rung = if note.is_empty() { fill1(Key::TpRungN, &k.rung.to_string()) } else { fill2(Key::SuAtRung, &k.rung.to_string(), &note) };
    let sub = format!("{} \u{b7} {rung}", t(if view::mine(l, k, x.me) { Key::SuMine } else { Key::SuTheirs }));
    let why = if s.in_flight.is_some() { t(Key::WlFlowWait) } else { "" };
    let (glyph, tint) = if over { (Glyph::Ok, card::Tint::Ok) } else { (Glyph::Warn, card::Tint::Warn) };
    card::form(ui, |ui, f| {
        f.summary(ui, glyph, tint, &fill2(Key::CmClaimN, &(i + 1).to_string(), &type_title(s, kind)), None, &sub, |ui| {
            let mut press = |ui: &mut egui::Ui, k: Key, role: Role, p: Press| {
                if key::show(ui, key::Key::new(t(k), role).enabled(!busy).why(why)).clicked() {
                    *out = Some(p);
                }
            };
            match (who, word) {
                (Who::Anyone, Some(Word::RulingOverdue)) => press(ui, Key::BoActAdvance, Role::Guide, Press::Settle),
                (Who::Anyone, _) => press(ui, Key::BoActAdvance, Role::Guide, Press::EndClaim(n)),
                (Who::Me, Some(Word::AwaitingResponse)) => press(ui, Key::ActContest, Role::Guide, Press::Respond(n)),
                (Who::Me, Some(Word::AwaitingFollowUp)) => press(ui, Key::ActFollowUp, Role::Guide, Press::Follow(n)),
                _ => {}
            }
            if !over && who != Who::Anyone {
                press(ui, Key::ActSettle, Role::Secondary, Press::Offer(n));
            }
        });
        let state = word.map_or_else(|| t(outcome_word(k.outcome)).to_string(), |w| t(state_say(w, x.me == Party::Serving).0).to_string());
        let dec_demand = dec(&k.demand, c0);
        let (last, value) = if over { (Key::SuExecuted, dec(&k.executed, c0)) } else { (Key::KtDue, state::window_of(l, k).filter(|_| word != Some(Word::NoJudge)).map_or_else(|| "\u{2014}".to_string(), at_word)) };
        let mut facts = vec![(t(Key::CardDemand), card::Fact::Text(&dec_demand)), (t(Key::SetZkState), card::Fact::Text(&state))];
        if !(over && k.outcome == PAID) {
            facts.push((t(last), if over { card::Fact::Text(&value) } else { card::Fact::Mono(&value) }));
        }
        f.facts(ui, &facts);
        let filed = s.records.lines.iter().find(|r| r.also.iter().chain([&r.name]).any(|m| matches!(m, miknah_contracts::record::Name::Filed(v) if v.contains(&n)))).and_then(|r| r.at);
        let _ = f.info(ui, t(Key::SuFiledAt), card::Show::Mono(&filed.map_or_else(|| t(Key::SetNotRead).to_string(), at_word)));
        if !k.lf_claimant.is_zero() || !k.lf_respondent.is_zero() {
            let _ = f.info(ui, t(Key::SuFeesHeld), card::Show::Text(&fill2(Key::SuFeesEach, &dec(&k.lf_claimant, c0), &dec(&k.lf_respondent, c0))));
        }
        if over && k.outcome == 3 {
            let by = l.types.get(kind).and_then(|t| t.ladder.get(k.ruled_rung as usize)).map_or(0, |g| g.fee_bearer);
            let _ = f.info(ui, t(Key::SuRuling), card::Show::Text(&fill1(if by == 0 { Key::SuRuledClaimant } else { Key::SuRuledRespondent }, &k.ruled_rung.to_string())));
        }
        if !over && l.status.no_judge {
            let rung = ladder::default_rung(l, k.ctype, k.rung).unwrap_or(0);
            let _ = f.info(ui, t(Key::CdNoJudge), card::Show::Text(&fill1(Key::SuClosesAt, &rung.to_string())));
        }
        for (at, o) in s.offers.iter().enumerate().filter(|(_, o)| o.terms.claim == n && miknah_claims::settle::stands(l, &o.terms)) {
            f.key(("offer", at));
            let say = fill2(Key::SuOfferSay, &dec(&o.terms.amount, c0), &at_word(o.terms.expiry));
            if f.line(ui, None, t(if o.mine { Key::SuOfferSent } else { Key::SuOfferGot }), &say, false, false, c(C::Ink), |ui| !o.mine && key::key(ui, t(Key::ImSee), Role::Secondary, !busy).clicked()).1 {
                *out = Some(Press::See(at));
            }
        }
        let (own, whole) = covering(s, x.me, n);
        let can = !over && !l.status.no_judge;
        if can || own + whole > 0 {
            let say = match (own, whole) {
                (0, 0) => t(Key::SuNotGiven).to_string(),
                (own, 0) => fill1(Key::SuGiven, &own.to_string()),
                (0, whole) => fill1(Key::SuGivenWhole, &whole.to_string()),
                (own, whole) => fill2(Key::SuGivenBoth, &own.to_string(), &whole.to_string()),
            };
            if f.line(ui, None, t(Key::OrdersEvidence), &say, false, false, c(C::Ink), |ui| can && key::key(ui, t(Key::OrdersEvidenceKey), Role::Secondary, !busy).clicked()).1 {
                *out = Some(Press::EvidenceFor(n));
            }
        }
    });
}
