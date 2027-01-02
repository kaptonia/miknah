use super::card_sheets::Card;
use super::paper::*;
use super::*;
use crate::house::docs::{cand_why, refused_line, At, Doc, Plan};
use crate::house::papers::{number, rows, text};
use crate::house::shell::Seat;
use miknah_cands::fit::Fit;
use miknah_literals::json::In;
use miknah_standard::offered::Word;
use miknah_terms::doc::{Terms, Who};
use miknah_terms::u256::U256;

const BODY_H: f32 = 420.0;
const PICK_SIDE: f32 = 150.0;

pub(in crate::window) struct Read<'a> {
    pub(in crate::window) terms: Terms,
    pub(in crate::window) body: Option<String>,
    pub(in crate::window) compliance: String,
    pub(in crate::window) enclosures: &'a [Vec<u8>],
}

impl Read<'_> {
    fn of(d: &Doc) -> Read<'_> {
        Read { terms: d.payload.terms.clone(), body: Some(d.body.clone()), compliance: d.compliance.clone(), enclosures: &d.payload.enclosures }
    }
}

pub(in crate::window) fn at_word(secs: u64) -> String {
    miknah_contracts::when::short(secs)
}

pub(in crate::window) fn dec(x: &U256, coin: &(String, Option<u8>)) -> String {
    amount(&x.to_dec(), coin)
}

fn less(a: &U256, b: &U256) -> Option<String> {
    let (x, under) = a.overflowing_sub(b);
    (!under).then(|| x.to_dec())
}

fn whole(raw: &str, coin: &(String, Option<u8>)) -> String {
    if raw.is_empty() { "\u{2014}".into() } else { amount(raw, coin) }
}

pub(in crate::window) fn size_of(bytes: u64) -> String {
    crate::house::shown::figure::size_say(bytes)
}

pub(in crate::window) fn doc_state(d: &Doc, serving: bool) -> (String, PillTone) {
    if matches!(d.at, At::Draft(_)) {
        return if d.field("offer").is_some() { (t(Key::PpSignedInto).into(), PillTone::Ok) } else { (t(if serving { Key::PpToReview } else { Key::PpAwaiting }).into(), PillTone::Blue) };
    }
    let word = d.seen.as_ref().and_then(|s| s.got.as_ref().ok()).map_or("", |j| j.word.word());
    super::papers::paper_state(word, false, serving)
}

fn hero_pill((words, tone): (String, PillTone)) -> card::HeroPill {
    card::HeroPill { words, tone, live: false }
}

struct Check {
    ok: Option<bool>,
    says: Key,
    fails: Key,
    note: String,
}

fn checks_of(d: &Doc, chain: &str, added: bool) -> Vec<Check> {
    let t0 = &d.payload.terms;
    let got = d.seen.as_ref().and_then(|s| s.got.as_ref().ok());
    let fits = d.seen.as_ref().map(|s| s.fits.as_slice()).unwrap_or_default();
    let alive = fits.iter().filter(|f| f.choosable() == Some(true)).count();
    let unread = fits.iter().any(|f| matches!(f, Fit::Unread(_)));
    let registered = got.is_some_and(|j| j.registered);
    let key = |ok, says, fails, note: String| Check { ok, says, fails, note };
    let hash = miknah_galeed::hash::hex_encode(&t0.terms_hash);
    vec![
        key(Some(true), Key::OfCkDigest, Key::OfCkDigest, short(&hash)),
        key(Some(true), Key::OfCkFiles, Key::OfCkFiles, (t0.claim_types.len() + t0.annexes.len()).to_string()),
        key(Some(added), Key::OfCkChain, Key::OfNoChain, chain.to_string()),
        key(Some(true), Key::OfCkVersion, Key::OfCkVersion, short(&d.payload.proxy_code_hash)),
        key(got.map(|j| !j.facts.voided), if registered { Key::OfCkConsent } else { Key::OfCkKey }, if d.payload.sig.as_deref().unwrap_or_default().is_empty() { Key::OfNoConsent } else { Key::OfNoKey }, short(&t0.serving_key)),
        key(got.map(|j| !j.facts.taken), Key::OfCkOpen, Key::OfTaken, String::new()),
        key(got.map(|j| !j.facts.expired), Key::OfCkTime, Key::OfExpired, at_word(t0.expiry)),
        key(Some(true), Key::OfCkPayer, Key::OfCkPayer, if t0.names_paying() { short(&t0.paying_key) } else { crate::window::house::docs::anyone() }),
        key(if fits.is_empty() || (unread && alive == 0) { None } else { Some(alive > 0) }, Key::OfCkCands, Key::OfNoCands, format!("{alive} / {}", t0.candidates.len())),
    ]
}

pub(in crate::window) fn anyone() -> String {
    t(Key::PpAnyone).to_string()
}

pub(super) fn longest(q: &miknah_terms::quote::Quote, members: usize) -> u64 {
    q.ruling_window.saturating_add(if q.auto_accept { 0 } else { q.offer_window }).saturating_mul(members as u64)
}

impl Win {
    pub(super) fn cand_label(&self, address: &str) -> String {
        self.cand_name(address)
    }

    fn doc_now(&self) -> Option<Doc> {
        self.shell.desk.held.docs.doc.clone()
    }

    pub(super) fn doc_title(&self) -> String {
        let h = &self.shell.desk.held.docs;
        match h.at.last() {
            Some(At::Imports) => t(Key::ImTitle).to_string(),
            Some(At::Updates(_)) => t(Key::UpTitle).to_string(),
            Some(At::Batch) => h.batch.title.clone(),
            _ => h.doc.as_ref().map(|d| d.title.clone()).unwrap_or_else(|| t(Key::NavOffers).to_string()),
        }
    }

    fn doc_more(&mut self, ui: &mut egui::Ui, d: &Doc) {
        let id = d.at.id().to_string();
        if matches!(d.at, At::Sent(_)) && self.sent_live(d) {
            let saved = d.field("saved").is_some();
            let asked = key::key(ui, t(Key::TpSaveFile), if saved { Role::Secondary } else { Role::Primary }, !self.shell.tasks.in_flight(crate::task::Kind::Deal)).clicked();
            if let Some(dir) = path_answer(ui.ctx(), egui::Id::new("offer-save"), asked, crate::platform::Pick::Folder) {
                self.step(Step::OfferSave, &[("id", &id), ("out", &dir)]);
            }
        }
        let blocked = if matches!(d.at, At::Offer(_)) && !self.co(d.payload.chain_id) { Some(self.offer_blocked(d)) } else { None };
        let label = t(if self.receipt_approves(d) { Key::RcApproveSign } else { Key::RcSignRow });
        let mut items = Vec::new();
        if let Some(b) = &blocked {
            items.push(menu::Item::Row(menu::Row { label, disabled: b.is_some(), ..Default::default() }));
            items.push(menu::Item::Sep);
        }
        items.extend([menu::row(t(Key::OfUseTpl)), menu::row(t(Key::TermsExport))]);
        let hit = menu::menu_key(ui, "doc-more", t(Key::WlMore), false, 180.0, &items).map(|i| if blocked.is_some() { i } else { i + 2 });
        let out = path_answer(ui.ctx(), egui::Id::new("terms-save"), hit == Some(3), crate::platform::Pick::Folder);
        if let Some(dir) = out {
            self.step(Step::TermsSave, &[("out", &dir)]);
        }
        match hit {
            Some(0) if blocked == Some(None) => self.card_open(Some(Card::Activate { offer: id, title: d.title.clone(), receipt: true })),
            Some(2) => self.step(Step::DocTemplate, &[("id", &id)]),
            _ => {}
        }
    }

    pub(super) fn doc_page(&mut self, ui: &mut egui::Ui) {
        let h = &self.shell.desk.held.docs;
        match h.at.last() {
            Some(At::Batch) => return self.batch_page(ui),
            Some(At::Imports) => return self.imports_page(ui),
            Some(At::Updates(id)) => {
                let id = id.clone();
                return self.updates_page(ui, &id);
            }
            _ => {}
        }
        if let Some(s) = h.lost.clone() {
            if s.name == "E_V_MISSING" {
                card::card(ui, |ui| states::empty(ui, Glyph::Kit, t(Key::DcGone)));
            } else {
                states::err_box(ui, "doc-lost", &refused_line(&s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
            }
            return;
        }
        let Some(d) = self.doc_now() else {
            card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
            return;
        };
        self.shell.doc_look_again(d.at.id());
        match d.at {
            At::Draft(_) => self.draft_page(ui, &d),
            At::Offer(_) => self.offer_page(ui, &d),
            _ => self.sent_page(ui, &d),
        }
    }

    fn doc_hero(&self, ui: &mut egui::Ui, d: &Doc, who: &str) {
        let t0 = &d.payload.terms;
        let coin = self.coin(t0.chain_id, &t0.token);
        let sub = format!("{who} \u{b7} {} \u{b7} {} / {}", self.house_chain_name(t0.chain_id), dec(&t0.fee, &coin), lasts(t0.period));
        let _ = card::hero(ui, &d.title, &sub, false, &[hero_pill(doc_state(d, self.shell.desk.seat() == Seat::Serving))]);
    }

    pub(super) fn party(&self, a: &str) -> String {
        if a.eq_ignore_ascii_case(&self.shell.desk.addr) { t(Key::IdPrimaryThis).to_string() } else { self.shell.name_of(a) }
    }

    pub(super) fn terms_view(&mut self, ui: &mut egui::Ui, d: &Read<'_>) {
        let t0 = &d.terms;
        let coin = self.coin(t0.chain_id, &t0.token);
        let mut copied: Option<String> = None;
        if let Some(body) = &d.body {
            card::section(ui, t(Key::TpBody), "", |ui| {
                if body.trim().is_empty() {
                    card::form(ui, |ui, f| f.note(ui, t(Key::TpNoBody)));
                } else {
                    text_box(ui, "doc-body", body, BODY_H);
                }
            });
        }
        if !t0.annexes.is_empty() {
            let first = t0.claim_types.len();
            card::section(ui, &fill1(Key::TpAnnexesN, &t0.annexes.len().to_string()), "", |ui| {
                card::form(ui, |ui, f| {
                    for (i, a) in t0.annexes.iter().enumerate() {
                        let size = d.enclosures.get(first + i).map_or(0, |b| b.len() as u64);
                        let _ = f.line(ui, Some(card::Lead::Glyph(Glyph::File)), &a.name, &format!("{} \u{b7} {}", size_of(size), short(&a.sha256)), true, false, c(C::Ink), |_| ());
                    }
                });
            });
        }
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                let _ = f.info(ui, t(Key::SetChain), card::Show::Text(&self.house_chain_name(t0.chain_id)));
                copied = f.info(ui, t(Key::SetSecTokens), card::Show::CopyAs(&coin.0, &t0.token)).or(copied.take());
                let _ = f.info(ui, t(Key::CardDues), card::Show::Mono(&dec(&t0.fee, &coin)));
                let _ = f.info(ui, t(Key::CardPeriodLong), card::Show::Text(&lasts(t0.period)));
                let _ = f.info(ui, t(Key::TpTiming), card::Show::Text(t(if t0.in_advance { Key::TpAdvance } else { Key::TpArrears })));
                let _ = f.info(ui, t(Key::TpDue), card::Show::Text(&lasts(t0.due_offset)));
                let _ = f.info(ui, t(Key::CardNotice), card::Show::Text(&fill1(Key::TvPeriodsN, &t0.notice.to_string())));
            });
        });
        card::section(ui, t(Key::TvEscrow), "", |ui| {
            card::form(ui, |ui, f| {
                let extra = amount(&t0.deposit_extra.to_dec(), &coin);
                let _ = f.info(ui, t(Key::OrdersKvBond), card::Show::Mono(&fill2(Key::TvDepositN, &t0.deposit_periods.to_string(), &extra)));
                let _ = f.info(ui, t(Key::TpBond), card::Show::Mono(&dec(&t0.bond, &coin)));
                let _ = f.info(ui, t(Key::TpRowBy), card::Show::Text(t(if t0.serving_row_by == 0 { Key::TpByPayer } else { Key::TpByProvider })));
                let _ = f.info(ui, t(Key::TpRespWindow), card::Show::Text(&lasts(t0.response_window)));
                let _ = f.info(ui, t(Key::TpFollowWindow), card::Show::Text(&lasts(t0.follow_up_window)));
            });
        });
        self.types_view(ui, t0, d.enclosures, &coin);
        if !t0.refs.is_empty() {
            card::section(ui, t(Key::TvRefs), "", |ui| {
                card::form(ui, |ui, f| {
                    for r in &t0.refs {
                        let shown = format!("{} #{}", short(&r.address), r.id);
                        copied = f.info(ui, &self.house_chain_name(r.chain_id), card::Show::CopyAs(&shown, &r.address)).or(copied.take());
                    }
                });
            });
        }
        if !d.compliance.trim().is_empty() {
            card::section(ui, t(Key::TvCompliance), "", |ui| text_box(ui, "doc-compliance", &d.compliance, BODY_H));
        }
        card::section(ui, t(Key::TvParties), "", |ui| {
            card::form(ui, |ui, f| {
                let mut row = |ui: &mut egui::Ui, k: Key, a: &str, own: &str| {
                    let shown = if a.eq_ignore_ascii_case(own) { t(Key::TvSameKey).to_string() } else { self.party(a) };
                    copied = f.info(ui, t(k), card::Show::CopyAs(&shown, a)).or(copied.take());
                };
                row(ui, Key::IdSeatAuthor, &t0.serving_key, "");
                row(ui, Key::TvPayout, &t0.serving_payout, &t0.serving_key);
                row(ui, Key::TvServingFund, &t0.serving_fund, &t0.serving_key);
                if t0.names_paying() {
                    row(ui, Key::IdSeatGrantee, &t0.paying_key, "");
                    row(ui, Key::TpPayerVault, &t0.paying_fund, &t0.paying_key);
                } else {
                    let _ = f.info(ui, t(Key::IdSeatGrantee), card::Show::Empty(&anyone()));
                }
            });
        });
        tell_copied(ui.ctx(), copied);
    }

    fn types_view(&mut self, ui: &mut egui::Ui, t0: &Terms, enclosures: &[Vec<u8>], coin: &(String, Option<u8>)) {
        let side = |x: u64| t(if x == 0 { Key::IdSeatAuthor } else { Key::IdSeatGrantee });
        let make = |i: usize| {
            let x = &t0.claim_types[i];
            let title = x.title.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| fill1(Key::TvTypeN, &(i + 1).to_string()));
            let rung = x.ladder.get(x.no_judge_rung as usize).and_then(|g| g.note.clone()).filter(|_| x.no_judge_rung > 0).unwrap_or_else(|| t(Key::TyNotUpheld).to_string());
            let cells = vec![table::Cell::Text(title), table::Cell::Text(side(x.claimant).to_string()), table::Cell::Text(lasts(x.claim_window)), table::Cell::Text(format!("{} \u{b7} {rung}", fill1(Key::TpRungN, &x.no_judge_rung.to_string()))), table::Cell::Chev];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let cols = [table::col(t(Key::CardClaimType), table::Col::Fr(1.0)), table::col(t(Key::TyClaimant), table::Col::Auto { min: 90.0, max: 140.0 }), table::col(t(Key::TpClaimWindow), table::Col::Auto { min: 90.0, max: 140.0 }), table::col(t(Key::CdNoJudge), table::Col::Fr(1.2)), table::CHEV];
        let generation = listed_gen(self.shell.desk.rows_gen, "doc-types");
        let mut hit = None;
        card::section(ui, t(Key::CardClaimType), "", |ui| {
            hit = table::table_with(ui, "doc-types", table::Spec::new(&cols, generation).head(true).empty(t(Key::TpNoTypes)), t0.claim_types.len(), make).clicked;
        });
        if let Some(kind) = hit.and_then(|i| t0.claim_types.get(i)) {
            let at = hit.unwrap_or_default();
            self.card_open(Some(Card::Ladder(Box::new(super::contracts::Rungs { hash: kind.class_hash.clone(), kind: kind.clone(), at, coin: coin.clone(), text: enclosures.get(at).cloned(), brief: false }))));
        }
        card::group_foot(ui, t(Key::TvNoJudge));
    }

    fn quote_line(&self, q: &miknah_terms::quote::Quote, chain: u64) -> Vec<String> {
        let takes = if q.auto_accept { t(Key::TpAutoAccept).to_string() } else { fill1(Key::OfByHand, &lasts(q.offer_window)) };
        [fill1(Key::TpStandbyN, &percent(q.premium_bps)), fee_formula(q, chain, &self.shell.desk.data), fill1(Key::TpRulingN, &lasts(q.ruling_window)), takes].to_vec()
    }

    pub(super) fn fee_table(&self, ui: &mut egui::Ui, salt: &str, fees: &[In], old: &[In], coin: &(String, Option<u8>), fee: &U256, none: &str) {
        let figure = |v: &In, k: &str| v.get(k).and_then(In::as_str).unwrap_or_default().to_string();
        let standby = |v: &In| U256::from_dec(&figure(v, "dueOf")).and_then(|d| less(&d, fee)).unwrap_or_default();
        let was = |v: &In| old.iter().find(|o| figure(o, "address") == figure(v, "address") && figure(o, "quoteHash") != figure(v, "quoteHash"));
        let shown = |v: &In, k: &str| match (figure(v, k), v.get("now")) {
            (x, _) if !x.is_empty() => amount(&x, coin),
            (_, Some(n)) if !figure(n, k).is_empty() => fill1(Key::HnAboutNow, &amount(&figure(n, k), coin)),
            _ => t(Key::SetNotRead).to_string(),
        };
        let spare = |v: &In| Some(standby(v)).filter(|x| !x.is_empty()).map_or_else(|| t(Key::SetNotRead).to_string(), |x| amount(&x, coin));
        let cell = |now: String, then: Option<String>| match then.filter(|x| *x != now) {
            Some(x) => table::Cell::Two(now, fill1(Key::OsWas, &x)),
            None => table::Cell::Mono(now),
        };
        let make = |i: usize| {
            let v = &fees[i];
            let o = was(v);
            let of = |k: &str| cell(shown(v, k), o.map(|x| shown(x, k)));
            let cells = vec![table::Cell::Text(self.cand_name(&figure(v, "address"))), cell(spare(v), o.map(spare)), of("lf"), of("paying"), of("serving")];
            table::Row { cells, click: false, gone: false, on: o.is_some() }
        };
        let money = table::Col::Auto { min: 84.0, max: 200.0 };
        let cols = [table::col(t(Key::PpCands), table::Col::Fr(1.0)), table::col_r(t(Key::OsStandby), money), table::col_r(t(Key::OrdersKvLf), money), table::col_r(t(Key::CardPayingEscrow), money), table::col_r(t(Key::CardServingEscrow), money)];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{salt}{none}{}{}", fees.iter().map(|f| format!("{}{}", figure(f, "quoteHash"), shown(f, "lf"))).collect::<String>(), old.len()));
        table::table_with(ui, salt, table::Spec::new(&cols, generation).head(true).empty(none), fees.len(), make);
    }

    fn picked(&self, d: &Doc) -> Option<u64> {
        let kept = d.field("pick").and_then(|n| n.parse::<u64>().ok());
        let alone = || {
            let fits = &d.seen.as_ref()?.fits;
            let mut can = (0..fits.len()).filter(|i| fits[*i].choosable() == Some(true));
            can.next().filter(|_| can.next().is_none()).map(|i| i as u64)
        };
        self.shell.desk.held.docs.pick.get(d.at.id()).copied().or(kept).or_else(alone).filter(|n| (*n as usize) < d.payload.terms.candidates.len())
    }

    pub(super) fn activate_args(&self, d: &Doc) -> Option<Vec<(&'static str, String)>> {
        let i = self.picked(d)?;
        let ok = d.seen.as_ref().and_then(|s| s.fits.get(i as usize)).is_some_and(|f| f.choosable() == Some(true));
        ok.then(|| vec![("id", d.at.id().to_string()), ("candidate", (i + 1).to_string())])
    }

    pub(super) fn activate_plan(&mut self, d: &Doc) -> Option<Plan> {
        let args = self.activate_args(d)?;
        self.shell.plan("contract-activate", &args);
        self.shell.planned_for("contract-activate", &args).cloned()
    }

    pub(super) fn fund_at(&mut self, chain: u64) -> String {
        let ours = self.shell.ours();
        let company = ours.as_ref().and_then(|o| o.company.party(chain).map(miknah_standard::company::wallet_of));
        company.or_else(|| ours.and_then(|o| o.ways.ok()).map(|w| w.fund.at)).unwrap_or_default()
    }

    fn receipt_approves(&self, d: &Doc) -> bool {
        let args = self.activate_args(d);
        let plan = args.and_then(|a| self.shell.planned_for("contract-activate", &a)).and_then(|p| p.got.as_ref().ok());
        plan.is_some_and(|v| rows(v, "steps").iter().any(|s| text(s, "step") == "approve" && s.get("done") == Some(&In::Bool(false))))
    }

    fn offer_failed(&self, d: &Doc) -> Option<Check> {
        let t0 = &d.payload.terms;
        let added = self.shell.settings.chain(t0.chain_id).is_some();
        checks_of(d, &self.house_chain_name(t0.chain_id), added).into_iter().find(|x| x.ok == Some(false))
    }

    pub(super) fn offer_blocked(&self, d: &Doc) -> Option<String> {
        if d.kin.newer.is_some() && self.stands_as(d) == Some(Word::Superseded) {
            return Some(t(Key::PpSuperseded).to_string());
        }
        if let Some(x) = self.offer_failed(d) {
            return Some(t(x.fails).to_string());
        }
        let Some(seen) = &d.seen else { return Some(t(Key::OfReading).to_string()) };
        if let Err(e) = &seen.got {
            return Some(refused_line(&crate::house::parts::Said::bad(e.token(), e.detail())));
        }
        let Some(i) = self.picked(d) else { return Some(t(Key::OfPickFirst).to_string()) };
        if let Some(f) = seen.fits.get(i as usize).filter(|f| f.choosable() != Some(true)) {
            return Some(cand_why(f.why().unwrap_or_default()));
        }
        let args = self.activate_args(d)?;
        match self.shell.planned_for("contract-activate", &args) {
            None => Some(t(Key::OfReading).to_string()),
            Some(p @ Plan { got: Err(_), .. }) => p.lack(&self.coin(d.payload.chain_id, &d.payload.terms.token), self.their_fund(d)),
            Some(_) => None,
        }
    }

    fn their_fund<'a>(&self, d: &'a Doc) -> &'a str {
        let fund = &d.payload.terms.serving_fund;
        if d.payload.terms.serving_key.eq_ignore_ascii_case(&self.shell.desk.addr) { "" } else { fund }
    }

    fn stands_as(&self, d: &Doc) -> Option<Word> {
        d.seen.as_ref().and_then(|s| s.got.as_ref().ok()).map(|j| j.word)
    }

    fn offer_page(&mut self, ui: &mut egui::Ui, d: &Doc) {
        let t0 = d.payload.terms.clone();
        let coin = self.coin(t0.chain_id, &t0.token);
        let id = d.at.id().to_string();
        let word = self.stands_as(d);
        let mut goes: Option<(Step, Vec<(&str, String)>)> = None;
        if let Some((_, at)) = d.kin.contract.as_ref().filter(|_| matches!(word, Some(Word::Activated) | None)) {
            let see = states::banner(ui, states::Banner::Ok, &format!("{} \u{b7} {}", t(Key::PpActivated), short(at)), |ui| key::key(ui, t(Key::KtSee), Role::Secondary, true).clicked());
            self.terms_view(ui, &Read::of(d));
            miknah_ui::formparts::page_bar(ui, |ui| self.doc_more(ui, d));
            if see {
                self.contract_go(t0.chain_id, at);
            }
            return;
        }
        let failed = self.offer_failed(d);
        let moved = d.seen.as_ref().is_some_and(|s| !s.fits.is_empty() && s.fits.iter().all(|f| matches!(f.why(), Some("covenantMoved" | "quoteMoved" | "quoteWithdrawn"))));
        if let Some(new) = d.kin.newer.clone().filter(|_| word == Some(Word::Superseded)) {
            if states::banner(ui, states::Banner::Note, t(Key::PpSuperseded), |ui| key::key(ui, t(Key::OfSeeNewer), Role::Secondary, true).clicked()) {
                goes = Some((Step::DocOpen, vec![("kind", "offer".into()), ("id", new)]));
            }
        } else if moved {
            states::banner(ui, states::Banner::Warn, t(Key::OfAskAgain), |_| ());
        } else if let Some(x) = &failed {
            let said = if x.note.is_empty() { t(x.fails).to_string() } else { format!("{} \u{b7} {}", t(x.fails), x.note) };
            states::banner(ui, states::Banner::Bad, &said, |_| ());
        } else if let Some((_, _, title)) = d.kin.twin.as_ref() {
            states::banner(ui, states::Banner::Note, &fill1(Key::OfTwin, title), |_| ());
        } else if let Some((old, came)) = d.kin.older.clone() {
            if states::banner(ui, states::Banner::Note, &fill1(Key::OfSame, &miknah_contracts::when::day(came)), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()) {
                goes = Some((Step::DocOpen, vec![("kind", "offer".into()), ("id", old)]));
            }
        }
        self.doc_hero(ui, d, &self.party(&t0.serving_key));
        let hash = miknah_galeed::hash::hex_encode(&t0.terms_hash);
        let soon = d.seen.is_some() && t0.expiry.saturating_sub(self.shell.desk.pace_now()) < 2 * 86_400;
        let registered = d.payload.sig.as_deref().unwrap_or_default().is_empty();
        let mut copied = None;
        card::form(ui, |ui, f| {
            let by = t(if registered { Key::OfByConsent } else { Key::OfByKey });
            let (a, name) = (t0.serving_key.clone(), self.party(&t0.serving_key));
            copied = f.line(ui, None, t(Key::IdSeatAuthor), by, false, false, c(C::Ink), |ui| copy_as(ui, &name, &a)).1;
            let _ = f.info(ui, t(Key::OrdersFileSheet), card::Show::Text(&format!("{} \u{b7} {}", d.file, size_of(d.bytes))));
            copied = f.info(ui, t(Key::OfDigest), card::Show::CopyAs(&short(&hash), &hash)).or(copied.take());
            let until = at_word(t0.expiry);
            let _ = f.info(ui, t(Key::BoExpiry), if soon { card::Show::Mark(Mark::Warn, &until) } else { card::Show::Text(&until) });
        });
        tell_copied(ui.ctx(), copied);
        self.checks_card(ui, d);
        self.terms_view(ui, &Read::of(d));
        if let Some(step) = self.pick_card(ui, d) {
            goes = Some(step);
        }
        let plan = self.activate_plan(d);
        if let Some(i) = self.picked(d).filter(|i| d.seen.as_ref().and_then(|s| s.fits.get(*i as usize)).is_some_and(|f| f.choosable() == Some(true))) {
            let theirs = plan.as_ref().and_then(|p| if p.got.is_ok() { Some(true) } else { p.purse.as_ref().filter(|(f, _)| f.eq_ignore_ascii_case(self.their_fund(d))).map(|_| false) });
            self.drawn_card(ui, d, i, theirs, &coin);
        }
        let why = self.offer_blocked(d);
        let lack = plan.as_ref().and_then(|p| p.lack(&coin, self.their_fund(d)));
        if let Some(w) = &lack {
            card::section(ui, t(Key::OfLacks), "", |ui| card::form(ui, |ui, f| f.line(ui, Some(card::Lead::Mark(Mark::Warn)), w, "", false, false, c(C::Ink), |_| ())));
        }
        let go = miknah_ui::formparts::page_bar(ui, |ui| {
            let hit = key::show(ui, key::Key::new(t(Key::AcKey), Role::Commit).enabled(why.is_none()).why(why.as_deref().unwrap_or_default())).clicked();
            self.doc_more(ui, d);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, lack.as_deref().unwrap_or_default(), false));
            hit
        });
        if go {
            self.card_open(Some(Card::Activate { offer: id, title: d.title.clone(), receipt: false }));
        }
        if let Some((step, args)) = goes {
            let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(step, &given);
        }
    }

    fn checks_card(&mut self, ui: &mut egui::Ui, d: &Doc) {
        let t0 = &d.payload.terms;
        let added = self.shell.settings.chain(t0.chain_id).is_some();
        let all = checks_of(d, &self.house_chain_name(t0.chain_id), added);
        let bad = all.iter().filter(|x| x.ok == Some(false)).count();
        let unread = all.iter().any(|x| x.ok.is_none());
        let sum = if bad > 0 { fill1(Key::OfCkBad, &bad.to_string()) } else if unread { super::evidence_sheets::not_here(d.seen.is_some()).to_string() } else { t(Key::OfCkAll).to_string() };
        let mark = |x: &Check| match x.ok {
            Some(true) => Mark::Ok,
            Some(false) => Mark::Bad,
            None => Mark::Todo,
        };
        let listed: Vec<(Mark, String, Option<String>)> = all.iter().map(|x| (mark(x), t(x.says).to_string(), Some(x.note.clone()).filter(|n| !n.is_empty()))).collect();
        card::form(ui, |ui, f| {
            f.fold_from(ui, &format!("doc-checks-{}-{}", d.at.id(), bad > 0), t(Key::OfChecks), &sum, bad > 0, |ui, f| f.free(ui, |ui| states::checks(ui, &listed, true)));
        });
    }

    fn pick_card(&mut self, ui: &mut egui::Ui, d: &Doc) -> Option<(Step, Vec<(&'static str, String)>)> {
        let t0 = &d.payload.terms;
        let picked = self.picked(d);
        let mut out = None;
        let mut guild = false;
        let room = ui.available_width() - PICK_SIDE;
        card::section(ui, t(Key::OfPick), "", |ui| {
            card::form(ui, |ui, f| {
                for (i, x) in t0.candidates.iter().enumerate() {
                    let fit = d.seen.as_ref().and_then(|s| s.fits.get(i));
                    let ok = fit.is_some_and(|x| x.choosable() == Some(true));
                    let on = picked == Some(i as u64);
                    let is_guild = matches!(x.who, Who::Guild(_));
                    guild |= on && is_guild;
                    let kind = t(if is_guild { Key::CandsGuild } else { Key::PlCands });
                    let sub = match fit {
                        None => t(Key::OfReading).to_string(),
                        Some(_) if ok => in_lines(ui, &self.quote_line(&x.quote, t0.chain_id), " \u{b7} ", room),
                        Some(x) => cand_why(x.why().unwrap_or_default()),
                    };
                    f.key(("pick", i));
                    let title = format!("{} \u{b7} {kind}", self.cand_name(x.who.address()));
                    let (row, again) = f.line(ui, None, &title, &sub, false, ok, if ok { c(C::Ink) } else { c(C::Ink3) }, |ui| {
                        radio(ui, on, ok);
                        matches!(fit, Some(Fit::Unread(_))) && key::key(ui, t(Key::FlowRetry), Role::Secondary, true).clicked()
                    });
                    if again {
                        self.shell.doc_look();
                    } else if row.clicked() && ok && !on {
                        out = Some((Step::DocPick, vec![("id", d.at.id().to_string()), ("i", i.to_string())]));
                    }
                }
            });
        });
        if guild && t0.chain_id != 1 {
            card::group_foot(ui, t(Key::OfSeedNote));
        }
        let chosen = picked.filter(|_| guild).and_then(|i| Some((t0.candidates.get(i as usize)?, *d.seen.as_ref()?.members.get(i as usize)?)));
        if let Some((x, n)) = chosen.filter(|(_, n)| *n > 0) {
            card::group_foot(ui, &fill1(Key::HnLongest, &lasts(longest(&x.quote, n))));
        }
        out
    }

    fn drawn_card(&mut self, ui: &mut egui::Ui, d: &Doc, pick: u64, theirs: Option<bool>, coin: &(String, Option<u8>)) {
        let t0 = &d.payload.terms;
        let row = miknah_draft::fees::of(t0, Some(pick)).into_iter().next();
        let told = |x: Option<U256>| x.map(|x| x.to_dec()).unwrap_or_default();
        let parts = miknah_terms::fee::escrow(t0, pick).ok();
        let due = row.as_ref().and_then(|r| r.due_of);
        let standby = due.and_then(|x| less(&x, &t0.fee)).unwrap_or_default();
        let fund = self.fund_at(t0.chain_id);
        let share = if t0.serving_row_by == 0 { 2 } else { 1 };
        let moves = t0.candidates.get(pick as usize).is_some_and(|x| !x.quote.direct());
        let drawn = self.activate_args(d).and_then(|a| self.shell.planned_for("contract-activate", &a).and_then(|p| p.got.as_ref().ok()).and_then(|v| v.get("escrow").cloned())).unwrap_or(In::Null);
        let mut copied = None;
        card::section(ui, t(Key::OfDrawn), "", |ui| {
            card::form(ui, |ui, f| {
                if let Some(e) = &parts {
                    let _ = f.info(ui, t(Key::OrdersKvBond), card::Show::Mono(&dec(&e.deposit, coin)));
                    let _ = f.info(ui, t(Key::OfReserve), card::Show::Mono(&dec(&e.reserve, coin)));
                    if let Some(lf) = &e.lf {
                        let mut all = *lf;
                        if share == 2 {
                            all = miknah_standard::ladder::plus(&all, lf);
                        }
                        let _ = f.info(ui, &fill1(Key::OfLitigationN, &share.to_string()), card::Show::Mono(&dec(&all, coin)));
                    }
                }
                let side = |k: &str, known: Option<U256>| match drawn.get(k).and_then(In::as_str).filter(|_| moves) {
                    Some(x) if k == "paying" => fill1(Key::WlAbout, &amount(x, coin)),
                    Some(x) => amount(x, coin),
                    None => whole(&told(known), coin),
                };
                let _ = f.info(ui, t(Key::OfPayerAll), card::Show::Mono(&side("paying", row.as_ref().and_then(|r| r.paying))));
                let _ = f.info(ui, t(Key::OfProviderAll), card::Show::Mono(&side("serving", row.as_ref().and_then(|r| r.serving))));
                if let Some(ok) = theirs.filter(|_| row.as_ref().and_then(|r| r.serving).is_some_and(|x| !x.is_zero())) {
                    let _ = f.info(ui, t(Key::TvServingFund), if ok { card::Show::Mark(Mark::Ok, t(Key::OfEnough)) } else { card::Show::Mark(Mark::Bad, t(Key::OfShort)) });
                }
                let _ = f.info(ui, t(Key::TpPerPeriod), card::Show::Mono(&fill2(Key::OfDueWith, &whole(&told(due), coin), &whole(&standby, coin))));
                let first = if t0.in_advance { t0.due_offset } else { t0.period.saturating_add(t0.due_offset) };
                let _ = f.info(ui, t(Key::OfFirstDue), card::Show::Text(&fill1(Key::OfAfterAccept, &lasts(first))));
                copied = f.info(ui, t(Key::WlVault), card::Show::Short(&fund));
            });
        });
        tell_copied(ui.ctx(), copied);
    }

    fn draft_page(&mut self, ui: &mut egui::Ui, d: &Doc) {
        let t0 = d.payload.terms.clone();
        let id = d.at.id().to_string();
        let coin = self.coin(t0.chain_id, &t0.token);
        let signed = d.field("offer").map(str::to_string);
        if let Some(o) = signed.clone() {
            let go = states::banner(ui, states::Banner::Ok, t(Key::TpSignedBanner), |ui| key::key(ui, t(Key::DcSeeOffer), Role::Secondary, true).clicked());
            if go {
                self.step(Step::DocOpen, &[("kind", "sent"), ("id", &o)]);
                return;
            }
        }
        let payer = if t0.names_paying() { self.party(&t0.paying_key) } else { t(Key::DcAnyPayer).to_string() };
        self.doc_hero(ui, d, &payer);
        let mut copied = None;
        card::form(ui, |ui, f| {
            let sub = t(Key::DcUnsigned);
            copied = f.line(ui, None, t(Key::IdSeatGrantee), sub, false, false, c(C::Ink), |ui| if t0.names_paying() { copy_as(ui, &payer, &t0.paying_key) } else { let _ = paint::text(ui, &anyone(), Type::Note, c(C::Ink3)); None }).1;
            let _ = f.info(ui, t(Key::OrdersFileSheet), card::Show::Text(&format!("{} \u{b7} {}", d.file, size_of(d.bytes))));
            let _ = f.info(ui, t(Key::PpGotAt), card::Show::Text(&at_word(d.came)));
        });
        tell_copied(ui.ctx(), copied);
        self.terms_view(ui, &Read::of(d));
        let picked = self.shell.desk.held.docs.cands.get(&id).cloned().unwrap_or_default();
        let step = self.draft_cands(ui, d, &picked, signed.is_some());
        if signed.is_some() {
            miknah_ui::formparts::page_bar(ui, |ui| self.doc_more(ui, d));
            return;
        }
        let args = super::doc_sheets::sign_args(&super::doc_sheets::SignForm { draft: Some(id.clone()), cands: picked.clone(), ..Default::default() }, &[]);
        let ready = !picked.is_empty();
        if ready {
            self.shell.plan("offer-sign", &args);
        }
        let plan = self.shell.planned_for("offer-sign", &args).cloned();
        if let Some(v) = plan.as_ref().and_then(|p| p.got.as_ref().ok()).filter(|_| ready) {
            card::section(ui, &fill1(Key::OsFees, &coin.0), "", |ui| self.fee_table(ui, "draft-fees", rows(v, "fees"), &[], &coin, &t0.fee, t(Key::OsNoCands)));
        }
        let lack = plan.as_ref().filter(|_| ready).and_then(|p| p.lack(&coin, ""));
        let why = if !ready { Some(t(Key::DcPickFirst).to_string()) } else if plan.is_none() { Some(t(Key::OfReading).to_string()) } else { lack.clone() };
        let (sign, tpl) = miknah_ui::formparts::page_bar(ui, |ui| {
            let sign = key::show(ui, key::Key::new(t(Key::DcSign), Role::Primary).enabled(why.is_none()).why(why.as_deref().unwrap_or_default())).clicked();
            let tpl = key::key(ui, t(Key::DcSaveTpl), Role::Secondary, true).clicked();
            self.doc_more(ui, d);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, lack.as_deref().unwrap_or_default(), false));
            (sign, tpl)
        });
        if let Some((who, on)) = step {
            self.step(Step::DocCand, &[("id", &id), ("a", &who), ("on", if on { "true" } else { "false" })]);
        }
        if tpl {
            self.step(Step::DocTemplate, &[("id", &id)]);
        }
        if sign {
            self.sign_open(super::doc_sheets::SignForm { draft: Some(id), cands: picked, fixed: t0.names_paying().then(|| t0.paying_key.clone()), title: d.title.clone(), ..Default::default() }, t0.chain_id, &t0.token, t0.fee.to_dec());
        }
    }

    fn draft_cands(&mut self, ui: &mut egui::Ui, d: &Doc, picked: &[String], signed: bool) -> Option<(String, bool)> {
        let t0 = &d.payload.terms;
        let h = self.shell.desk.held.cands.clone();
        if h.book.is_none() && !self.shell.tasks.in_flight(crate::task::Kind::Cands) {
            self.shell.cands_read(false);
        }
        let all: Vec<(String, String, bool)> = h.rows.as_ref().and_then(|r| r.as_ref().ok()).map(|r| r.iter().map(|x| (x.row.address.clone(), x.row.label.clone(), x.row.kind == "guild")).collect()).unwrap_or_default();
        let parties: Vec<&str> = std::iter::once(t0.serving_key.as_str()).chain(t0.names_paying().then_some(t0.paying_key.as_str())).collect();
        let asks = miknah_cands::fit::Terms { token: &t0.token, fee: Some(t0.fee), parties: &parties, signed: None };
        let info: Vec<(table::Row, bool, bool)> = all
            .iter()
            .map(|(a, label, guild)| {
                let got = h.seen(a).and_then(|x| x.here(t0.chain_id));
                let fit = got.map_or(Fit::Unread(String::new()), |g| miknah_cands::fit::fit(g, &asks));
                let on = picked.iter().any(|x| x.eq_ignore_ascii_case(a));
                let can = fit == Fit::Choosable;
                let detail = got.and_then(|g| g.as_ref().ok());
                let kind = match detail {
                    Some(miknah_cands::view::Detail::Guild(g)) => fill1(Key::TpGuildMembers, &g.members.len().to_string()),
                    _ => t(if *guild { Key::CandsGuild } else { Key::PlCands }).to_string(),
                };
                let mut cells = vec![table::Cell::Switch(on, (can || on) && !signed), table::Cell::Two(label.clone(), kind)];
                match detail.and_then(|x| x.quote_in(&t0.token)).and_then(|q| q.quote.as_ref().ok()).filter(|_| can) {
                    Some(q) => cells.extend([table::Cell::Two(fill1(Key::TpStandbyN, &percent(q.premium_bps)), fee_formula(q, t0.chain_id, &self.shell.desk.data)), table::Cell::Two(fill1(Key::TpRulingN, &lasts(q.ruling_window)), if q.auto_accept { t(Key::TpAutoAccept).to_string() } else { fill1(Key::TpAcceptN, &lasts(q.offer_window)) })]),
                    None => cells.extend([table::Cell::Text(cand_why(fit.why().unwrap_or_default())), table::Cell::Empty]),
                }
                (table::Row { cells, click: (can || on) && !signed, gone: false, on: false }, on, can || on)
            })
            .collect();
        let cols = [table::col("", table::Col::Px(46.0)), table::col(t(Key::PlCands), table::Col::Fr(1.0)), table::col(t(Key::CandsTabQuotes), table::Col::Fr(1.3)), table::col("", table::Col::Auto { min: 120.0, max: 200.0 })];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("draft-cands{}{}", picked.len(), d.at.id()));
        let mut hit = None;
        card::section(ui, &format!("{} \u{b7} {} / {}", t(Key::TpJudges), picked.len(), miknah_literals::constants::CANDIDATES_MAX), "", |ui| {
            hit = table::table_with(ui, "draft-cands", table::Spec::new(&cols, generation).head(true).empty(t(Key::TpDirEmpty)), info.len(), |i| info[i].0.clone()).clicked;
        });
        hit.filter(|i| info[*i].2 && !signed).map(|i| (all[i].0.clone(), !info[i].1))
    }

    fn sent_live(&self, d: &Doc) -> bool {
        !matches!(self.stands_as(d), Some(Word::Taken | Word::Activated | Word::Expired | Word::Voided | Word::Resigned))
    }

    fn sent_page(&mut self, ui: &mut egui::Ui, d: &Doc) {
        let t0 = d.payload.terms.clone();
        let word = self.stands_as(d);
        let live = self.sent_live(d);
        let payer = if t0.names_paying() { self.party(&t0.paying_key) } else { t(Key::DcAnyPayer).to_string() };
        if let Some(new) = d.field("resigned").map(str::to_string) {
            if states::banner(ui, states::Banner::Note, t(Key::UpNewer), |ui| key::key(ui, t(Key::OfSeeNewer), Role::Secondary, true).clicked()) {
                self.step(Step::DocOpen, &[("kind", "sent"), ("id", &new)]);
            }
        } else if let Some(w) = d.seen.as_ref().and_then(|s| s.wants.iter().find(|w| w.why != miknah_cli::renew::Why::Expiry).cloned()) {
            if states::banner(ui, states::Banner::Warn, &self.cause_word(&w), |ui| key::key(ui, t(Key::UpTitle), Role::Secondary, true).clicked()) {
                self.step(Step::DocOpen, &[("kind", "updates"), ("id", &w.kept())]);
            }
        }
        self.doc_hero(ui, d, &payer);
        let until = at_word(t0.expiry);
        let why = d.seen.as_ref().and_then(|s| s.got.as_ref().err()).map(|e| refused_line(&crate::house::parts::Said::bad(e.token(), e.detail()))).unwrap_or_default();
        let batch = d.field("batch").map(str::to_string);
        let mates: Vec<String> = batch.as_ref().map(|b| self.batch_ids(b)).unwrap_or_default();
        let (mut paste, mut see, mut contract) = (false, false, false);
        card::form(ui, |ui, f| {
            let (lead, head, sub) = match word {
                Some(Word::Taken | Word::Activated) => (Mark::Ok, t(Key::SnTaken).to_string(), d.kin.contract.as_ref().map(|(_, i)| short(i)).unwrap_or_default()),
                Some(Word::Expired) => (Mark::Todo, t(Key::OrdersStateExpired).to_string(), until.clone()),
                Some(Word::Voided) => (Mark::Todo, t(Key::QueueVoided).to_string(), t(Key::SnKeyGone).to_string()),
                Some(Word::Unregistered) => (Mark::Busy, t(Key::PpUnregistered).to_string(), fill1(Key::SnUntil, &until)),
                None if d.seen.is_some() => (Mark::Warn, t(Key::SetNotRead).to_string(), why.clone()),
                None => (Mark::Work, t(Key::OfReading).to_string(), String::new()),
                _ => (Mark::Busy, t(Key::SnWaiting).to_string(), fill1(Key::SnUntil, &until)),
            };
            contract = f.line(ui, Some(card::Lead::Mark(lead)), &head, &sub, false, false, c(C::Ink), |ui| d.kin.contract.is_some() && key::key(ui, t(Key::KtSee), Role::Secondary, true).clicked()).1;
            let _ = f.info(ui, t(Key::TpOfferFile), card::Show::Text(&format!("{} \u{b7} {}", d.file, size_of(d.bytes))));
            let _ = f.info(ui, t(Key::OsConsent), card::Show::Text(t(if d.field("by") == Some("consent") { Key::OfByConsent } else { Key::OsBySig })));
            if mates.len() > 1 {
                see = f.go(ui, t(Key::SnBatch), &fill1(Key::BtN, &mates.len().to_string()), true, "").clicked();
            }
            if live {
                paste = f.go(ui, t(Key::PrTitle), "", true, "").clicked();
            }
        });
        card::section(ui, t(Key::TpJudges), "", |ui| {
            card::form(ui, |ui, f| {
                for (i, x) in t0.candidates.iter().enumerate() {
                    let fit = d.seen.as_ref().and_then(|s| s.fits.get(i));
                    let sub = in_lines(ui, &[fill1(Key::TpStandbyN, &percent(x.quote.premium_bps)), fee_formula(&x.quote, t0.chain_id, &self.shell.desk.data)], " \u{b7} ", ui.available_width() - PICK_SIDE);
                    let _ = f.line(ui, None, &self.cand_name(x.who.address()), &sub, false, false, c(C::Ink), |ui| match fit {
                        None => drop(mark::mark(ui, Mark::Work)),
                        Some(Fit::Choosable) => drop(mark::mark_line(ui, Mark::Ok, t(Key::HomeChoosable), Type::Note, c(C::Ink2))),
                        Some(x) => drop(mark::mark_line(ui, Mark::Warn, &cand_why(x.why().unwrap_or_default()), Type::Note, c(C::Ink2))),
                    });
                }
            });
        });
        self.terms_view(ui, &Read::of(d));
        miknah_ui::formparts::page_bar(ui, |ui| self.doc_more(ui, d));
        if let Some((chain, at)) = d.kin.contract.clone().filter(|_| contract) {
            self.contract_go(chain, &at);
        }
        if paste {
            self.card_open(Some(Card::PasteRcpt { text: String::new() }));
        }
        if see {
            let h = self.shell.docs();
            h.batch = crate::house::docs::Batch { id: batch.unwrap_or_default(), title: d.title.clone(), until: t0.expiry, args: Vec::new(), all: mates.len(), made: mates, left: Vec::new(), why: None };
            self.step(Step::DocOpen, &[("kind", "batch")]);
        }
    }

    pub(super) fn batch_ids(&self, batch: &str) -> Vec<String> {
        let sent = self.shell.desk.held.papers.lists.sent.as_ref().and_then(|r| r.as_ref().ok());
        sent.map(|v| rows(v, "offers").iter().filter(|o| text(o, "batch") == batch).map(|o| text(o, "id")).collect()).unwrap_or_default()
    }

    fn batch_page(&mut self, ui: &mut egui::Ui) {
        let b = self.shell.desk.held.docs.batch.clone();
        let sent = self.shell.desk.held.papers.lists.sent.clone().and_then(Result::ok);
        let offers: Vec<In> = sent.as_ref().map(|v| rows(v, "offers").to_vec()).unwrap_or_default();
        let stop = self.shell.deal_stop().cloned();
        let running = stop.is_some();
        let signed = b.made.len() + stop.as_ref().map_or(0, |s| s.done() as usize);
        let _ = card::hero(ui, &b.title, &fill2(Key::BtSub, &b.all.to_string(), &at_word(b.until)), false, &[]);
        let (mut halt, mut on) = (false, false);
        let more = b.left.len();
        card::form(ui, |ui, f| {
            if let Some(s) = &stop {
                let sub = if s.halted() { t(Key::BtHalting) } else { "" };
                halt = f.line(ui, Some(card::Lead::Mark(Mark::Work)), &fill2(Key::BtSigning, &(signed.max(b.made.len() + 1)).min(b.all).to_string(), &b.all.to_string()), sub, false, false, c(C::Ink), |ui| key::key(ui, t(Key::BtHalt), Role::Secondary, !s.halted()).clicked()).1;
            } else if more > 0 {
                let why = b.why.as_ref().map(refused_line).unwrap_or_default();
                on = f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &fill2(Key::BtDone, &b.made.len().to_string(), &b.all.to_string()), &why, false, false, c(C::Ink), |ui| key::key(ui, &fill1(Key::BtMore, &more.to_string()), Role::Primary, true).clicked()).1;
            } else {
                let _ = f.line(ui, Some(card::Lead::Mark(Mark::Ok)), &fill1(Key::BtSignedN, &b.all.to_string()), "", false, false, c(C::Ink), |_| ());
            }
        });
        let of = |id: &str| offers.iter().find(|o| text(o, "id") == id);
        let known = |id: &str| of(id).is_some_and(|o| o.get("saved") == Some(&In::Bool(true)));
        let marks = b.made.len() > 1;
        let lang = crate::house::papers::tongue();
        let make = |i: usize| {
            if let Some(id) = b.made.get(i) {
                let o = of(id);
                let to = o.map(|o| text(o, "other")).unwrap_or_default();
                let mark = if !marks { String::new() } else if to.is_empty() { id.get(2..8).unwrap_or_default().to_string() } else { to.get(2..10).unwrap_or_default().to_string() };
                let who = if to.is_empty() { format!("{} \u{b7} {}", anyone(), i + 1) } else { self.party(&to) };
                let taken = o.is_some_and(|o| matches!(text(o, "state").as_str(), "taken" | "activated"));
                let (word, tone) = if taken { (Key::PpAccepted, PillTone::Ok) } else if known(id) { (Key::BtSaved, PillTone::Ok) } else { (Key::BtUnsaved, PillTone::Warn) };
                return table::Row { cells: vec![table::Cell::Text(who), table::Cell::Note(miknah_file::names::offer(lang, &b.title, &mark, "")), table::Cell::Pill(t(word).into(), tone), table::Cell::Key(t(Key::TpSaveAs).into())], click: true, gone: false, on: false };
            }
            let to = b.left.get(i - b.made.len()).cloned().unwrap_or_default();
            let who = if to.is_empty() { format!("{} \u{b7} {}", anyone(), i + 1) } else { self.party(to.split('=').next().unwrap_or_default()) };
            let now = running && i + 1 == signed.max(b.made.len() + 1);
            let pill = if now { table::Cell::PillLive(t(Key::BtNow).into(), PillTone::Blue) } else { table::Cell::Pill(t(Key::BtWait).into(), PillTone::Grey) };
            table::Row { cells: vec![table::Cell::Text(who), table::Cell::Note("\u{2014}".into()), pill, table::Cell::Empty], click: false, gone: false, on: false }
        };
        let cols = [table::col(t(Key::IdSeatGrantee), table::Col::Fr(1.0)), table::col(t(Key::OrdersFileSheet), table::Col::Fr(1.4)), table::col(t(Key::SetZkState), table::Col::Auto { min: 96.0, max: 180.0 }), table::col("", table::Col::Auto { min: 72.0, max: 120.0 })];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("batch{signed}{running}{}", b.made.iter().filter(|id| known(id)).count()));
        let hit = table::table_with(ui, "batch", table::Spec::new(&cols, generation).head(true).empty(""), b.made.len() + b.left.len(), make);
        let saved = !b.made.is_empty() && b.made.iter().all(|id| known(id));
        let one = path_answer(ui.ctx(), egui::Id::new("batch-one"), hit.key.is_some(), crate::platform::Pick::Folder);
        if let Some((i, _)) = hit.key {
            let id = b.made.get(i).cloned().unwrap_or_default();
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("batch-one-of"), id));
        }
        let (done, all) = miknah_ui::formparts::page_bar(ui, |ui| {
            let all = !saved && !b.made.is_empty() && key::key(ui, t(Key::DrSavedAll), Role::Primary, !running).clicked();
            let done = key::key(ui, t(Key::WizFinish), if saved { Role::Primary } else { Role::Secondary }, !running).clicked();
            (done, all)
        });
        let every = path_answer(ui.ctx(), egui::Id::new("batch-all"), all, crate::platform::Pick::Folder);
        if let Some(dir) = one {
            let id = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("batch-one-of"))).unwrap_or_default();
            self.step(Step::OfferSave, &[("id", &id), ("out", &dir)]);
        } else if let Some(dir) = every {
            let args: Vec<(&str, &str)> = b.made.iter().map(|id| ("id", id.as_str())).chain([("out", dir.as_str())]).collect();
            self.step(Step::OfferSave, &args);
        } else if let Some(id) = hit.clicked.filter(|_| hit.key.is_none()).and_then(|i| b.made.get(i)) {
            self.step(Step::DocOpen, &[("kind", "sent"), ("id", id)]);
        } else if halt {
            self.step(Step::BatchHalt, &[]);
        } else if on {
            let open = b.left.first().is_some_and(String::is_empty);
            let copies = more.to_string();
            let mut args: Vec<(&str, &str)> = b.args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            if open {
                args.push(("copies", &copies));
            } else {
                args.extend(b.left.iter().map(|x| ("paying", x.as_str())));
            }
            if !b.id.is_empty() {
                args.push(("batch", &b.id));
            }
            args.push(("on", "true"));
            self.step(Step::OfferSign, &args);
        } else if done {
            self.shell.papers().seg = 1;
            self.step(Step::DocOpen, &[("open", "false"), ("all", "true")]);
        }
        if running {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
    }
}

pub(in crate::window) fn copy_as(ui: &mut egui::Ui, shown: &str, whole: &str) -> Option<String> {
    let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(miknah_ui::house::COPY_KEY), egui::Sense::click());
    miknah_ui::icons::glyph_at(ui.painter(), Glyph::Copy, r.center(), miknah_ui::house::COPY_GLYPH, if resp.hovered() { c(C::Ink) } else { c(C::Ink3) });
    let _ = paint::text(ui, shown, Type::Note, c(C::Ink));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked().then(|| {
        ui.ctx().copy_text(whole.to_string());
        whole.to_string()
    })
}

const RADIO: f32 = 16.0;

fn radio(ui: &mut egui::Ui, on: bool, live: bool) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(RADIO), egui::Sense::hover());
    let ink = if on { c(C::Accent) } else if live { c(C::Ink3) } else { c(C::Line) };
    ui.painter().circle_stroke(r.center(), RADIO / 2.0 - 1.0, egui::Stroke::new(1.5_f32, ink));
    if on {
        ui.painter().circle_filled(r.center(), RADIO / 4.0, ink);
    }
}

pub(super) fn fees_of(v: &In) -> (Vec<In>, String) {
    (rows(v, "fees").to_vec(), text(v, "feesDigest"))
}

pub(super) fn chain_of(v: &In) -> u64 {
    number(v, "chainId")
}
