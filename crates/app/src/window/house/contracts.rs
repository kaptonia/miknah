use super::docs::{at_word, copy_as, dec};
use super::dues::period_word;
use super::paper::*;
use super::*;
use crate::house::deals::{judge_name, party};
use crate::house::queue::{act_key, State as Sent};
use crate::house::shell::Seat;
use crate::house::term::{At, Due, Of, Sheet, Tab};
use miknah_cli::standing::{Reads, Standing};
use miknah_contracts::detail::{self, Head};
use miknah_contracts::table::{At as Stood, Row};
use miknah_standard::chain::Live;
use miknah_standard::ladder;
use miknah_standard::periods::Word as Paid;
use miknah_standard::state::{self, Then, Turn, Who, Word};
use miknah_term::amend::Stage;
use miknah_term::pay;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;
use miknah_watch::clock;
use miknah_watch::draw;
use miknah_watch::seat;

type Coin = (String, Option<u8>);

const FACTS_TOP: f32 = 12.0;

pub(in crate::window) fn state_say(w: Word, serving: bool) -> (Key, PillTone) {
    match w {
        Word::Voided => (Key::QueueVoided, PillTone::Grey),
        Word::Released => (Key::KsReleased, PillTone::Grey),
        Word::AcceptOverdue => (Key::KsAcceptLate, PillTone::Warn),
        Word::DrawOverdue => (Key::KsDrawLate, PillTone::Warn),
        Word::ResponseOverdue => (Key::TmSuitRespondLate, PillTone::Warn),
        Word::FollowUpOverdue => (Key::TmSuitFollowLate, PillTone::Warn),
        Word::RulingOverdue => (Key::TmSuitRulingLate, PillTone::Warn),
        Word::NoJudge => (Key::KsNoJudge, PillTone::Warn),
        Word::AwaitingDraw => (Key::AcAwaitsDraw, PillTone::Warn),
        Word::AwaitingAccept => (Key::AcAwaits, PillTone::Blue),
        Word::AwaitingResponse => (Key::TmSuitRespond, PillTone::Warn),
        Word::AwaitingFollowUp => (Key::TmSuitFollow, PillTone::Warn),
        Word::AwaitingRuling => (Key::TmSuitRuling, PillTone::Warn),
        Word::Releasable => (Key::KsReleasable, PillTone::Ok),
        Word::TermEnded => (Key::AmStopped, PillTone::Blue),
        Word::Overdue => (Key::DuOverdue, if serving { PillTone::Warn } else { PillTone::Bad }),
        Word::NoticeGiven => (Key::NoDone, PillTone::Blue),
        Word::ToPay => (Key::KsToPay, PillTone::Blue),
        Word::Active => (Key::KsActive, PillTone::Ok),
    }
}

pub(super) fn named_title(x: Option<&str>) -> String {
    x.filter(|x| !x.trim().is_empty()).unwrap_or(t(Key::Unnamed)).to_string()
}

fn each_then(ui: &mut egui::Ui, f: &mut card::Form, x: &pay::Each, c: &Coin) {
    if let Some((n, dues)) = &x.then {
        let _ = f.info(ui, &fill1(Key::KfEachFrom, &(n + 1).to_string()), card::Show::Mono(&dec(dues, c)));
    }
}

pub(super) fn fee_line(dues: &U256, period: u64, c: &Coin) -> String {
    format!("{} / {}", dec(dues, c), lasts(period))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Press {
    File,
    Respond(u64),
    Follow(u64),
    Offer(u64),
    EndClaim(u64),
    EvidenceFor(u64),
    See(usize),
    Type(usize),
    Settle,
    Draw,
    Release,
    Released,
    Pay,
    Amend(u64),
    Once(u64),
    Draft,
    Paste,
    Evidence,
    Dossier,
    Pack,
    Export,
    Docs,
    Complain,
    Notice,
    Bench,
    Terms,
    Tab(Tab),
    Credit(u64),
}

pub(super) struct Shown<'a> {
    pub(super) k: &'a Of,
    pub(super) s: &'a Standing,
    pub(super) l: Live,
    word: Word,
    turn: Turn,
    then: Option<Then>,
    pub(super) c: Coin,
    pub(super) me: Party,
}

pub(super) fn more_to_come(ui: &mut egui::Ui) {
    card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
}

impl Win {
    pub(super) fn contracts_keys(&mut self, ui: &mut egui::Ui) {
        let rows = self.shell.deals().table.clone();
        let rows = rows.as_ref().and_then(|r| r.as_ref().ok());
        let live = self.shell.write_why(crate::house::shell::Write::Local).is_none() && !self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let asked = key::key(ui, t(Key::KtImport), Role::Secondary, live).clicked();
        self.import_file(ui, "contract-import", asked);
        let count = |done: bool| rows.filter(|t| t.whole()).map(|t| t.rows.iter().filter(|r| r.done() == done).count());
        let cells = [seg::Cell { text: t(Key::KtLive), count: count(false) }, seg::Cell { text: t(Key::KtDone), count: count(true) }];
        let at = self.shell.deals().seg;
        if let Some(i) = seg::seg(ui, "contracts-seg", &cells, at) {
            self.shell.deals().seg = i;
            self.shell.desk.rows_gen += 1;
        }
    }

    pub(super) fn import_file(&mut self, ui: &egui::Ui, id: &str, asked: bool) {
        if let Some(p) = path_answer(ui.ctx(), egui::Id::new(id), asked, crate::platform::Pick::File) {
            self.step(Step::DocImport, &[("file", &p)]);
        }
    }

    pub(super) fn unread_chains(&self) -> Option<String> {
        self.unread_line(&self.shell.desk.held.deals.table.as_ref()?.as_ref().ok()?.read)
    }

    pub(super) fn unread_line(&self, r: &Reads) -> Option<String> {
        let names: Vec<String> = r.unread.iter().map(|(x, _)| self.house_chain_name(*x)).collect();
        (!names.is_empty()).then(|| fill1(Key::DuUnread, &names.join(t(Key::ListJoin))))
    }

    pub(super) fn still_reads(&self, kind: crate::task::Kind, r: &Reads) -> bool {
        self.shell.tasks.in_flight(kind) && !r.reading.is_empty()
    }

    pub(super) fn contracts_page(&mut self, ui: &mut egui::Ui) {
        let (seg_at, got) = (self.shell.deals().seg, self.shell.desk.held.deals.table.clone());
        let table = match got {
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
            Some(Err(s)) => {
                states::err_box(ui, "contracts", &crate::house::docs::refused_line(&s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            Some(Ok(t)) => t,
        };
        if let Some(line) = self.unread_chains() {
            states::banner(ui, states::Banner::Warn, &line, |_| ());
        }
        let mut q = self.shell.deals().q.clone();
        if input::search(ui, &mut q, t(Key::KtSearch), ui.available_width()).changed() {
            self.shell.deals().q = q.clone();
        }
        let me = party(self.shell.desk.seat());
        let serving = me == Party::Serving;
        let said = |r: &Row| [named_title(r.title.as_deref()), self.shell.name_of(&r.other), r.other.clone(), r.instance.clone(), self.house_chain_name(r.chain)];
        let hit = |r: &&Row| miknah_contracts::table::hit(&q, &said(r).iter().map(String::as_str).collect::<Vec<_>>());
        let rows: Vec<&Row> = table.rows.iter().filter(|r| miknah_contracts::table::on_tab(r.done(), Some(if seg_at == 0 { "active" } else { "done" }))).filter(hit).collect();
        let cols = [
            table::col(t(Key::QueueColContract), table::Col::Fr(1.6)),
            table::col(t(if serving { Key::IdSeatGrantee } else { Key::IdSeatAuthor }), table::Col::Fr(1.0)),
            table::col_r(t(Key::CardDues), table::Col::Auto { min: 120.0, max: 240.0 }),
            table::col(t(Key::KtDue), table::Col::Auto { min: 110.0, max: 150.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 112.0, max: 180.0 }),
            table::CHEV,
        ];
        let words: Vec<(String, PillTone, Option<u64>)> = rows.iter().map(|r| self.row_word(r, me)).collect();
        let make = |i: usize| {
            let (r, (word, tone, due)) = (rows[i], &words[i]);
            let c = self.coin(r.chain, &r.token);
            let unread = r.token.is_empty() && matches!(r.at, Stood::Ended(_));
            let fee = r.dues.as_ref().filter(|_| !unread).map_or_else(|| if unread { t(Key::SetNotRead) } else { "\u{2014}" }.to_string(), |d| if r.period == 0 { dec(d, &c) } else { fee_line(d, r.period, &c) });
            let cells = vec![
                table::Cell::Two(named_title(r.title.as_deref()), miknah_cli::book::number_of(r.chain, &r.instance)),
                table::Cell::Text(if r.other.is_empty() { "\u{2014}".into() } else { self.shell.name_of(&r.other) }),
                table::Cell::Mono(fee),
                table::Cell::Mono(due.map_or_else(|| "\u{2014}".to_string(), at_word)),
                table::Cell::Pill(word.clone(), *tone),
                table::Cell::Chev,
            ];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let empty = t(if !q.trim().is_empty() {
            Key::KtNoHitHere
        } else if !table.whole() {
            Key::KtUnreadAll
        } else if seg_at == 0 {
            Key::KtNoneLive
        } else {
            Key::KtNoneDone
        });
        let reading = self.still_reads(crate::task::Kind::Contracts, &table.read);
        if reading && rows.is_empty() {
            more_to_come(ui);
            return;
        }
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{seg_at}{q}{words:?}"));
        let hit = table::table_with(ui, "contracts", table::Spec::new(&cols, generation).head(true).empty(empty), rows.len(), make).clicked;
        if reading && table.read.reading.iter().any(|c| !rows.iter().any(|r| r.chain == *c)) {
            more_to_come(ui);
        }
        if let Some(r) = hit.and_then(|i| rows.get(i)) {
            let (chain, contract) = (r.chain, r.instance.clone());
            self.contract_go(chain, &contract);
        }
    }

    pub(super) fn contract_go(&mut self, chain: u64, instance: &str) {
        self.step(Step::TermOpen, &[("form", "contract"), ("chain", &chain.to_string()), ("contract", instance)]);
    }

    pub(super) fn row_word(&self, r: &Row, me: Party) -> (String, PillTone, Option<u64>) {
        match (&r.at, r.word(me)) {
            (_, Some(w)) => {
                let (k, tone) = state_say(w, me == Party::Serving);
                (t(k).to_string(), tone, r.deadline())
            }
            (Stood::Pending, _) => (t(Key::NavQueue).to_string(), PillTone::Blue, None),
            (Stood::Reading, _) if self.shell.tasks.in_flight(crate::task::Kind::Contracts) => (t(Key::OfReading).to_string(), PillTone::Grey, None),
            _ => (t(Key::SetNotRead).to_string(), PillTone::Grey, None),
        }
    }

    pub(super) fn term_absent(&mut self, ui: &mut egui::Ui, k: &Of, e: &crate::house::parts::Said) {
        if e.name == "E_CONTRACT_PENDING" {
            let title = self.shell.desk.held.deals.row(k).and_then(|r| r.title.clone());
            let _ = card::hero(ui, &named_title(title.as_deref()), &miknah_cli::book::number_of(k.chain, &k.contract), false, &[card::HeroPill { words: t(Key::NavQueue).to_string(), tone: PillTone::Blue, live: true }]);
            let mut open = false;
            card::form(ui, |ui, f| {
                f.summary(ui, Glyph::Receipt, card::Tint::Blue, t(Key::NavQueue), None, t(Key::DzPending), |ui| open = key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked());
            });
            if open {
                self.step(Step::Page, &[("to", crate::house::seam::PAGE_QUEUE)]);
            }
        } else if e.name == miknah_cli::book::E_CONTRACT_NONE || e.name == "E_A1_CODEHASH" {
            let mut import = false;
            let sub = if e.name == miknah_cli::book::E_CONTRACT_NONE { String::new() } else { crate::house::docs::refused_line(e) };
            card::form(ui, |ui, f| import = f.act(ui, t(Key::AmNoContract), &sub, key::Key::new(t(Key::KtImport), Role::Secondary)).clicked());
            self.import_file(ui, "absent-import", import);
        } else {
            states::err_box(ui, "term-lost", &crate::house::docs::refused_line(e), "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail));
        }
    }

    pub(super) fn contract_page(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let l = s.at_now();
        let me = party(self.shell.desk.seat());
        let (word, turn, then) = s.word_now(me);
        let c = self.term_coin(s);
        let x = Shown { k, s, l, word, turn, then, c, me };
        let (w, tone) = state_say(word, me == Party::Serving);
        let mut sub = format!("{} \u{b7} {}", miknah_cli::book::number_of(s.chain, &s.instance), fee_line(&pay::each(&s.deal, &x.l).dues, s.deal.offer().period, &x.c));
        let live = s.in_flight.is_some() && s.live.status.phase == 2;
        let mut pills = vec![card::HeroPill { words: t(w).to_string(), tone, live }];
        if s.read.stale() {
            let at = s.read.wall;
            sub = format!("{sub} \u{b7} {}", fill1(Key::KdReadAt, &miknah_contracts::when::minute(at)));
            pills.push(card::HeroPill { words: t(Key::KdStale).to_string(), tone: PillTone::Grey, live: false });
        }
        if s.read.single {
            pills.push(card::HeroPill { words: t(Key::KdSingle).to_string(), tone: PillTone::Grey, live: false });
        }
        let _ = card::hero(ui, &named_title(Some(&s.title)), &sub, false, &pills);
        if s.company && x.l.status.phase < 3 {
            states::banner(ui, states::Banner::Note, t(Key::CoBar), |_| ());
        }
        let labels = [t(Key::CandsTabOverview), t(Key::KdPeriods), t(Key::CardSeq), t(Key::CardClaim), t(Key::PlCands), t(Key::CandsTabRecords), t(Key::KdFees), t(Key::BoTabMessages)];
        let at = self.shell.term().tab;
        let now = Tab::ALL.iter().position(|t| *t == at).unwrap_or_default();
        let (unread, muted) = self.shell.desk.held.post.mail().map_or((0, false), |m| if m.set.as_ref().is_some_and(|s| s.on) { (m.unread_in(k), m.muted(k)) } else { (0, false) });
        if let Some(i) = tab_strip(ui, &labels, now, unread, muted) {
            self.step(Step::ContractsTab, &[("tab", Tab::ALL[i].word())]);
        }
        let press = match at {
            Tab::Overview => self.overview(ui, &x),
            Tab::Periods => self.periods_tab(ui, &x),
            Tab::Amendments => self.amends_tab(ui, &x),
            Tab::Claims => self.claims_tab(ui, &x),
            Tab::Judge => self.judge_tab(ui, &x),
            Tab::Records => self.records_tab(ui, &x),
            Tab::Fees => {
                fees_tab(ui, &x);
                None
            }
            Tab::Messages => {
                self.chat_tab(ui, k, s);
                None
            }
        };
        if let Some(p) = press {
            self.pressed(ui, k, s, p);
        }
        self.pack_save(ui, k, false);
    }

    fn pack_save(&mut self, ui: &egui::Ui, k: &Of, asked: bool) {
        if let Some(dir) = path_answer(ui.ctx(), egui::Id::new("contract-pack"), asked, crate::platform::Pick::Folder) {
            self.step(Step::PackSave, &[("contract", &k.contract), ("chain", &k.chain.to_string()), ("out", &dir)]);
        }
    }

    fn pressed(&mut self, ui: &egui::Ui, k: &Of, s: &Standing, p: Press) {
        let chain = k.chain.to_string();
        let on = [("contract", k.contract.as_str()), ("chain", chain.as_str())];
        let with = |k: &'static str, v: &'static str| [on[0], on[1], (k, v)];
        match p {
            Press::File => self.step(Step::TermOpen, &with("form", "file")),
            Press::Respond(n) => self.shell.term_sheet(Sheet::Respond { of: k.clone(), claim: n }),
            Press::Follow(n) => self.shell.term_sheet(Sheet::Follow { of: k.clone(), claim: n }),
            Press::Offer(n) => self.shell.term_sheet(Sheet::Settle { of: k.clone(), claim: n }),
            Press::EndClaim(n) => self.shell.term_sheet(Sheet::Due { of: k.clone(), due: Due::Claim(n) }),
            Press::EvidenceFor(n) => self.step(Step::EvidenceOpen, &[on[0], on[1], ("form", "commit"), ("claim", &(n + 1).to_string())]),
            Press::See(i) => {
                if let Some(o) = s.offers.get(i) {
                    self.shell.term_sheet(Sheet::Accept { of: k.clone(), text: o.text.clone() });
                }
            }
            Press::Type(i) => self.shell.term_sheet(Sheet::Type { of: k.clone(), at: i }),
            Press::Settle => self.shell.term_sheet(Sheet::Due { of: k.clone(), due: Due::Advance }),
            Press::Draw if s.word_now(party(self.shell.desk.seat())).2.is_some_and(Then::ends_it) => self.shell.term_sheet(Sheet::Due { of: k.clone(), due: Due::Redraw }),
            Press::Draw => self.step(Step::Redraw, &on),
            Press::Release => self.shell.term_sheet(Sheet::Release { of: k.clone(), theirs: None }),
            Press::Released => {
                let theirs = self.stands(k).ok().and_then(|s| s.release_theirs.clone());
                self.shell.term_sheet(Sheet::Release { of: k.clone(), theirs });
            }
            Press::Pay => self.shell.term_sheet(Sheet::Pay(k.clone())),
            Press::Notice => self.shell.term_sheet(Sheet::Notice(k.clone())),
            Press::Amend(seq) => {
                let at = At::Amend(k.clone(), seq);
                self.step(Step::TermOpen, &[("form", at.word()), ("id", &at.id())]);
            }
            Press::Once(i) => self.shell.term_sheet(Sheet::Due { of: k.clone(), due: Due::Once(i) }),
            Press::Credit(n) => self.shell.term_sheet(Sheet::Due { of: k.clone(), due: Due::Credit(n) }),
            Press::Draft => self.step(Step::TermOpen, &with("form", "amend-new")),
            Press::Bench => self.step(Step::TermOpen, &with("form", "bench")),
            Press::Terms => self.step(Step::TermOpen, &with("form", "terms")),
            Press::Tab(x) => self.step(Step::ContractsTab, &[("tab", x.word())]),
            Press::Paste => self.step(Step::EvidenceOpen, &with("form", "paste")),
            Press::Evidence => self.step(Step::EvidenceOpen, &with("form", "commit")),
            Press::Dossier => match s.shelf.iter().rev().find(|e| e.current && s.handed.iter().any(|h| h.manifest.eq_ignore_ascii_case(&e.manifest))) {
                Some(x) => self.step(Step::EvidenceOpen, &[on[0], on[1], ("form", "delivery"), ("manifest", &x.manifest)]),
                None => self.step(Step::EvidenceOpen, &with("form", "dossier")),
            },
            Press::Pack => self.pack_save(ui, k, true),
            Press::Export => self.step(Step::ExOne, &[("contract", &k.contract), ("chain", &k.chain.to_string())]),
            Press::Docs => {
                let dir = self.shell.export_dir();
                self.card_open(Some(super::card_sheets::Card::DocsOut { of: k.clone(), on: [true; 4], dir }));
            }
            Press::Complain => {
                let (dir, title) = (self.shell.export_dir(), s.title.clone());
                self.shell.exports().written = None;
                self.shell.plan_forget();
                self.card_open(Some(super::card_sheets::Card::Complain(Box::new(super::complaint::Form { of: k.clone(), title, dir, ..Default::default() }))));
            }
        }
    }

    fn suit_line(x: &Shown<'_>) -> Option<String> {
        let (d, l) = (&x.s.deal, &x.l);
        let mine = |n: u64| l.claims.get(n as usize).is_some_and(|c| miknah_claims::view::mine(l, c, x.me));
        let sum = |n: u64| l.claims.get(n as usize).and_then(|c| miknah_claims::tick::ending(d, l, c)).and_then(|e| e.executed).unwrap_or(U256::ZERO);
        let line = match (x.word, x.then) {
            (Word::ResponseOverdue, Some(Then::Executes { claim, rung })) => fill2(if mine(claim) { Key::SuLateGets } else { Key::SuLatePays }, &rung.to_string(), &dec(&sum(claim), &x.c)),
            (Word::FollowUpOverdue, Some(Then::Lapses { claim })) => t(if mine(claim) { Key::SuLapsesMine } else { Key::SuLapsesTheirs }).to_string(),
            (Word::NoJudge, Some(Then::Defaults { claim, rung })) => {
                let (n, amount) = ((claim + 1).to_string(), sum(claim));
                if amount.is_zero() { fill1(Key::SuDefaultZero, &n) } else { miknah_vault::lang::fill3(if mine(claim) { Key::SuDefaultGets } else { Key::SuDefaultPays }, &n, &rung.to_string(), &dec(&amount, &x.c)) }
            }
            (Word::RulingOverdue, then) => t(match then {
                Some(Then::NoJudge) => Key::SuRuleNone,
                Some(Then::LastDrawLeavesNone | Then::LastDrawVoids) => Key::SuRuleSpent,
                _ => Key::SuRuleRedraw,
            }).to_string(),
            (Word::AwaitingResponse | Word::AwaitingFollowUp | Word::AwaitingRuling, _) => {
                let (i, c) = miknah_claims::tick::pressing(l, x.word, x.turn.until)?;
                let line = fill2(Key::SuWaits, &(i + 1).to_string(), &x.turn.until.map(at_word).unwrap_or_default());
                if miknah_claims::tick::lapses_unpaid(d, l, c) { format!("{line} \u{b7} {}", t(Key::SuLapsing)) } else { line }
            }
            _ => return None,
        };
        Some(line)
    }

    pub(super) fn settling(&self, k: &Of, s: &Standing) -> String {
        let me = party(self.shell.desk.seat());
        let (word, turn, then) = s.word_now(me);
        let x = Shown { k, s, l: s.at_now(), word, turn, then, c: self.term_coin(s), me };
        Self::suit_line(&x).unwrap_or_else(|| what_follows(&x.l, word, then))
    }

    pub(super) fn suit_banner(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let me = party(self.shell.desk.seat());
        let (word, turn, then) = s.word_now(me);
        let x = Shown { k, s, l: s.at_now(), word, turn, then, c: self.term_coin(s), me };
        let suits = matches!(word, Word::AwaitingResponse | Word::AwaitingFollowUp | Word::AwaitingRuling | Word::ResponseOverdue | Word::FollowUpOverdue | Word::RulingOverdue);
        let Some(line) = Self::suit_line(&x).filter(|_| suits) else { return };
        let said = format!("{} \u{b7} {line}", t(state_say(word, me == Party::Serving).0));
        if states::banner(ui, states::Banner::Warn, &said, |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()) {
            self.shell.contract_open(k.clone(), Tab::Claims);
        }
    }

    fn pressing(x: &Shown<'_>) -> Option<u64> {
        miknah_claims::tick::pressing(&x.l, x.word, x.turn.until).map(|(i, _)| i as u64)
    }

    fn waits_for(&self, x: &Shown<'_>) -> String {
        let (s, l, c) = (x.s, &x.l, &x.c);
        let st = &l.status;
        let period = |n: u64| ((n + 1).to_string(), at_word(u64::try_from(ladder::due_at(&s.deal, l, n)).unwrap_or(u64::MAX)));
        let owed = s.owed.iter().fold(U256::ZERO, |a, b| ladder::plus(&a, &b.amount));
        let closed = s.records.lines.iter().rev().find(|r| matches!(r.name, miknah_contracts::record::Name::Voided { .. } | miknah_contracts::record::Name::Released { .. })).and_then(|r| r.at).map_or_else(|| t(Key::SetNotRead).to_string(), at_word);
        let plus_owed = |line: String| if owed.is_zero() { line } else { fill2(Key::KwOwed, &line, &dec(&owed, c)) };
        if let Some(line) = Self::suit_line(x) {
            return line;
        }
        match x.word {
            Word::Voided => plus_owed(fill1(Key::KwVoidedAt, &closed)),
            Word::Released => plus_owed(closed),
            Word::AcceptOverdue | Word::DrawOverdue => what_follows(l, x.word, x.then),
            Word::AwaitingDraw if st.phase == 1 => self.draw_line(x),
            Word::AwaitingDraw if state::draw_may_fail(l) && x.then == Some(Then::Redraw) => t(Key::KwDrawMayFail).to_string(),
            Word::AwaitingDraw => what_follows(l, x.word, x.then),
            Word::AwaitingAccept => fill2(Key::KwAccepting, &l.standing_seat().map(|j| judge_name(&self.shell, &j.judge)).unwrap_or_default(), &x.turn.until.map(at_word).unwrap_or_default()),
            Word::Releasable => {
                let to = miknah_term::end::back(&s.deal, l, &s.owes);
                if x.me == Party::Serving { fill1(Key::KwReleasePays, &dec(&to.serving(), c)) } else { fill1(Key::KwReleaseBack, &dec(&to.paying(), c)) }
            }
            Word::TermEnded | Word::NoJudge if last_late(x).is_some() => fill1(Key::KwLastLate, &last_late(x).map(at_word).unwrap_or_default()),
            Word::NoJudge if file_by(x).is_some() => fill1(Key::KwMayFile, &file_by(x).map(at_word).unwrap_or_default()),
            Word::TermEnded | Word::NoJudge => fill1(Key::KwReleasableFrom, &at_word(state::release_from(l, st.t_stop))),
            Word::Overdue => {
                let (n, at) = period(st.settled);
                fill2(if x.me == Party::Paying { Key::KwStillPay } else if miknah_claims::file::may_for_unpaid(l, x.me) { Key::KwUnpaidFile } else { Key::KwPeriodDue }, &n, &at)
            }
            Word::NoticeGiven => fill2(Key::KwLastEnds, &(st.last_period + 1).to_string(), &at_word(st.t_stop)),
            Word::ToPay => {
                let (n, at) = period(st.settled);
                fill2(Key::KwPeriodDue, &n, &at)
            }
            _ if state::period_open(&s.deal, l) => {
                let (n, at) = period(st.settled);
                fill2(Key::KwPeriodDue, &n, &at)
            }
            _ => fill1(Key::KwSince, &miknah_contracts::when::day(st.t0)),
        }
    }

    fn draw_line(&self, x: &Shown<'_>) -> String {
        let by = clock::draw_by(&x.l, x.s.read.block_ms).map(at_word).unwrap_or_default();
        let held = self.shell.desk.held.deals.draws.get(&(x.s.chain, x.k.contract.clone()));
        if x.s.gas.as_deref() == Some("0") {
            return fill2(Key::KwDrawGas, &self.house_chain_name(x.s.chain), &by);
        }
        if let Some(w) = self.shell.write_why(crate::house::shell::Write::Chain(x.s.chain)) {
            return fill2(Key::KwDrawWhy, &w, &by);
        }
        match held.and_then(|d| d.why.as_ref()) {
            Some(w) => fill2(Key::KwDrawWhy, &crate::house::docs::refused_line(w), &by),
            None if x.then.is_some_and(Then::ends_it) => fill2(Key::KwAccepting, &what_follows(&x.l, x.word, x.then), &by),
            None => fill1(if held.is_some() && !draw::yields(&x.l, party(self.shell.desk.seat()), x.s.read.block_ms) { Key::KwDrawing } else { Key::KwDueAt }, &by),
        }
    }

    fn head_key(&self, x: &Shown<'_>) -> Option<(String, Role, Press)> {
        let to_sign = x.s.links.iter().find(|a| a.stage == Stage::ToSign && !a.overtaken).map(|a| a.seq);
        let pays = pay::next(&x.s.deal, &x.l).filter(|_| x.me == Party::Paying && !matches!(x.word, Word::AwaitingAccept)).map(|r| r.n);
        Some(match x.word {
            Word::AcceptOverdue | Word::DrawOverdue => (t(Key::BoActAdvance).into(), Role::Guide, Press::Settle),
            Word::RulingOverdue => (t(Key::BoActAdvance).into(), Role::Guide, Press::Settle),
            Word::ResponseOverdue | Word::FollowUpOverdue | Word::NoJudge if ended_claim(x).is_some() => (t(Key::BoActAdvance).into(), Role::Guide, Press::EndClaim(ended_claim(x)?)),
            Word::AwaitingResponse if x.turn.who == Who::Me => (t(Key::ActContest).into(), Role::Guide, Press::Respond(Self::pressing(x)?)),
            Word::AwaitingFollowUp if x.turn.who == Who::Me => (t(Key::ActFollowUp).into(), Role::Guide, Press::Follow(Self::pressing(x)?)),
            Word::AwaitingRuling => (t(Key::OrdersEvidenceKey).into(), Role::Guide, Press::EvidenceFor(Self::pressing(x)?)),
            Word::AwaitingResponse | Word::AwaitingFollowUp => (t(Key::ActSettle).into(), Role::Secondary, Press::Offer(Self::pressing(x)?)),
            Word::AwaitingDraw => (t(Key::ActDraw).into(), Role::Guide, Press::Draw),
            Word::Releasable => (t(Key::ActRelease).into(), Role::Guide, Press::Release),
            Word::TermEnded | Word::NoJudge | Word::Overdue | Word::NoticeGiven | Word::ToPay if pays.is_some() && x.l.status.open_claims == 0 => (fill1(Key::ActPayPeriod, &(pays? + 1).to_string()), Role::Guide, Press::Pay),
            Word::Overdue if miknah_claims::file::may_for_unpaid(&x.l, x.me) => (t(Key::ActFileClaim).into(), Role::Secondary, Press::File),
            Word::TermEnded | Word::NoJudge if miknah_claims::file::may_any(&x.l, x.me) => (t(Key::ActFileClaim).into(), Role::Secondary, Press::File),
            Word::Active | Word::NoticeGiven => (t(Key::KkSeeAmend).into(), Role::Secondary, Press::Amend(to_sign?)),
            Word::Released | Word::Voided => (t(Key::IdExportGroup).into(), Role::Secondary, Press::Export),
            _ => return None,
        })
    }

    fn overview(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let (s, l, c) = (x.s, &x.l, &x.c);
        let st = &l.status;
        let serving = x.me == Party::Serving;
        let (word, tone) = state_say(x.word, serving);
        let warn = matches!(tone, PillTone::Warn | PillTone::Bad);
        let (glyph, tint) = if st.phase == 3 { (Glyph::Ok, card::Tint::Ok) } else if warn { (Glyph::Warn, card::Tint::Warn) } else { (Glyph::Receipt, card::Tint::Blue) };
        let sub = match &s.in_flight {
            Some((_, what)) if st.phase != 3 => fill1(Key::KwSent, t(act_key(what))),
            _ => self.waits_for(x),
        };
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Deal) || self.shell.tasks.in_flight(crate::task::Kind::Draw);
        let head = self.head_key(x);
        let mut out = None;
        let next = pay::next(&s.deal, l);
        let judge = self.judge_line(l);
        if x.me == Party::Paying && state::owes_at_release(&s.deal, l) {
            states::banner(ui, states::Banner::Warn, t(Key::KwUrge), |_| ());
        }
        card::form(ui, |ui, f| {
            f.summary(ui, glyph, tint, t(word), None, &sub, |ui| {
                if let Some((label, role, p)) = &head {
                    let waits = *p == Press::Pay && s.paying == next.map(|n| n.n) || of_claims(*p) && s.in_flight.is_some();
                    if key::show(ui, key::Key::new(label, *role).enabled(!busy && !waits).why(if waits { t(Key::WlFlowWait) } else { "" })).clicked() {
                        out = Some(*p);
                    }
                }
            });
            let each = pay::each(&s.deal, l);
            let dues = dec(&each.dues, c);
            let closed = s.records.lines.iter().rev().find(|r| matches!(r.name, miknah_contracts::record::Name::Voided { .. } | miknah_contracts::record::Name::Released { .. })).and_then(|r| r.at).map(miknah_contracts::when::day).unwrap_or_default();
            let (label, value) = match next {
                _ if st.phase == 3 => (t(Key::KfEndedOn).to_string(), closed),
                Some(n) => (fill1(Key::KfPeriodDue, &(n.n + 1).to_string()), at_word(n.due)),
                None => (t(Key::KfSettled).to_string(), st.settled.to_string()),
            };
            f.facts(ui, &[(t(Key::TpPerPeriod), card::Fact::Text(&dues)), (t(Key::PlCands), card::Fact::Text(&judge)), (&label, card::Fact::Mono(&value))]);
            each_then(ui, f, &each, c);
            if st.phase == 3 {
                let [a, b, j] = &l.paid_out;
                let _ = f.info(ui, t(Key::CardDid), card::Show::Text(&miknah_vault::lang::fill3(Key::KfPaidOut, &dec(a, c), &dec(b, c), &dec(j, c))));
            }
        });
        self.co_made(ui, s);
        self.notes(ui, x, &mut out);
        self.basics(ui, x, &mut out);
        self.collects(ui, x, busy, &mut out);
        self.underway(ui, x);
        self.ends(ui, x);
        self.actions(ui, x, head.as_ref().map(|h| h.2), busy, &mut out);
        self.contract_details(ui, x);
        out
    }

    fn notes(&mut self, ui: &mut egui::Ui, x: &Shown<'_>, out: &mut Option<Press>) {
        let s = x.s;
        let live = x.l.running();
        let (sign, register): (Vec<_>, Vec<_>) = s.links.iter().filter(|a| live && !a.overtaken && matches!(a.stage, Stage::ToSign | Stage::ToRegister)).partition(|a| a.stage == Stage::ToSign);
        let stale = self.dossier_stale(x);
        let offered: Vec<(usize, &miknah_cli::settles::Offered)> = s.offers.iter().enumerate().filter(|(_, o)| !o.mine && miknah_claims::settle::stands(&x.l, &o.terms)).collect();
        let released = s.release_theirs.is_some();
        if sign.is_empty() && register.is_empty() && offered.is_empty() && !stale && !released {
            return;
        }
        card::form(ui, |ui, f| {
            if released && f.line(ui, Some(card::Lead::Mark(Mark::Warn)), t(Key::ReOtherSigned), "", false, false, c(C::Ink), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()).1 {
                *out = Some(Press::Released);
            }
            for (i, o) in offered {
                f.key(("offered", i));
                let say = fill2(Key::SuOfferSay, &dec(&o.terms.amount, &x.c), &at_word(o.terms.expiry));
                if f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &fill1(Key::SuOfferGotN, &(o.terms.claim + 1).to_string()), &say, false, false, c(C::Ink), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()).1 {
                    *out = Some(Press::See(i));
                }
            }
            for a in sign {
                f.key(("sign", a.seq));
                let note = a.envelope.as_ref().map(|e| miknah_amend::compose::note_of(&e.document)).unwrap_or_default();
                if f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &fill1(Key::KnToSign, &a.seq.to_string()), &note, false, false, c(C::Ink), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()).1 {
                    *out = Some(Press::Amend(a.seq));
                }
            }
            for a in register {
                f.key(("register", a.seq));
                if f.line(ui, Some(card::Lead::Mark(Mark::Warn)), &fill1(Key::KnToRegister, &a.seq.to_string()), t(Key::KnEndsReg), false, false, c(C::Ink), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()).1 {
                    *out = Some(Press::Amend(a.seq));
                }
            }
            if stale && f.line(ui, Some(card::Lead::Mark(Mark::Warn)), t(Key::JgHandNew), t(Key::JgHandNewSay), false, false, c(C::Ink), |ui| key::key(ui, t(Key::ImSee), Role::Secondary, true).clicked()).1 {
                *out = Some(Press::Dossier);
            }
        });
    }

    fn dossier_stale(&self, x: &Shown<'_>) -> bool {
        let Some(j) = x.l.standing_seat().filter(|_| x.l.status.phase != 3) else { return false };
        let gone_to = x.s.shelf.iter().rev().filter(|e| e.dossier).find_map(|e| e.exported.as_deref());
        gone_to.is_some_and(|to| !to.eq_ignore_ascii_case(&j.judge))
    }

    pub(super) fn dossier_sent(s: &Standing, me: Party) -> Option<&miknah_cli::evidence::Shelved> {
        let on_chain = |m: &str| s.handed.iter().any(|h| h.by == me && h.manifest.eq_ignore_ascii_case(m));
        s.shelf.iter().rev().find(|e| e.dossier && on_chain(&e.manifest))
    }

    fn judge_line(&self, l: &Live) -> String {
        let named = |k: Key| l.standing_seat().map(|j| fill1(k, &judge_name(&self.shell, &j.judge))).unwrap_or_else(|| "\u{2014}".to_string());
        match seat::at(l) {
            seat::At::Accepted => named(Key::KbAccepted),
            seat::At::AwaitingAccept => named(Key::KbNotYet),
            seat::At::AwaitingDraw => t(Key::AcAwaitsDraw).to_string(),
            seat::At::None if l.status.no_judge => t(Key::KsNoJudge).to_string(),
            seat::At::None => seat::shown(l).map_or_else(|| "\u{2014}".to_string(), |j| if j.accepted != 0 { fill1(Key::KbAccepted, &judge_name(&self.shell, &j.judge)) } else { judge_name(&self.shell, &j.judge) }),
        }
    }

    fn basics(&mut self, ui: &mut egui::Ui, x: &Shown<'_>, out: &mut Option<Press>) {
        let (s, l) = (x.s, &x.l);
        let other = miknah_contracts::table::other_of(&l.serving, &l.paying, x.me).to_string();
        let label = self.shell.desk.held.book.as_ref().and_then(|b| b.label(&other)).unwrap_or_default().to_string();
        let judge = self.judge_line(l);
        let mut party_row = false;
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                party_row = Self::party_row(ui, f, t(if x.me == Party::Serving { Key::IdSeatGrantee } else { Key::IdSeatAuthor }), &other, &label);
                let copied = f.info(ui, t(Key::AcAt), card::Show::CopyAs(&short(&s.instance), &s.instance));
                let _ = f.info(ui, t(Key::SetNetwork), card::Show::Text(&fill2(Key::KbChain, &self.house_chain_name(s.chain), &s.chain.to_string())));
                if f.go(ui, t(Key::PlCands), &judge, true, "").clicked() {
                    *out = Some(Press::Bench);
                }
                if f.go(ui, t(Key::EvTerms), "", true, "").clicked() {
                    *out = Some(Press::Terms);
                }
                if f.go(ui, t(Key::PlHistory), "", true, "").clicked() {
                    *out = Some(Press::Tab(Tab::Records));
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        if party_row {
            self.party_open(&other, &label);
        }
    }

    fn collects(&mut self, ui: &mut egui::Ui, x: &Shown<'_>, busy: bool, out: &mut Option<Press>) {
        let (s, c) = (x.s, &x.c);
        let mut sweep = None;
        if !s.owed.is_empty() {
            card::section(ui, t(Key::KcCollect), "", |ui| {
                card::form(ui, |ui, f| {
                    for o in &s.owed {
                        f.key(("owed", &o.who));
                        if f.act(ui, &dec(&o.amount, c), &fill1(Key::KcHeldFor, &short(&o.who)), key::Key::new(t(Key::BoActSweep), Role::Secondary).enabled(!busy)).clicked() {
                            sweep = Some(o.who.clone());
                        }
                    }
                });
            });
        }
        if let Some(who) = sweep {
            self.shell.term_sheet(Sheet::Due { of: x.k.clone(), due: Due::Sweep(who) });
        }
        let Some(stray) = pay::stray(&s.deal, &x.l) else { return };
        card::section(ui, t(Key::KcStray), "", |ui| {
            card::form(ui, |ui, f| {
                let n = (stray.row.n + 1).to_string();
                let sub = if stray.enough() { String::new() } else { fill2(Key::KcOwes, &n, &dec(&stray.row.total, c)) };
                let word = fill1(Key::CardCreditN, &n);
                if f.act(ui, &dec(&stray.spare, c), &sub, key::Key::new(&word, Role::Secondary).enabled(stray.enough() && !busy).why(if stray.enough() { "" } else { t(Key::KcLess) })).clicked() {
                    *out = Some(Press::Credit(stray.row.n));
                }
            });
        });
    }

    fn underway(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) {
        let tag = miknah_cli::book::contract_record(x.s.chain, &x.s.instance);
        let mine: Vec<_> = self.shell.desk.sh.queue.as_ref().map(|q| q.list().iter().filter(|r| r.contract.as_deref() == Some(tag.as_str()) && r.listed()).cloned().collect()).unwrap_or_default();
        let armed = x.s.records.lines.iter().any(|r| r.also.iter().chain([&r.name]).any(|n| matches!(n, miknah_contracts::record::Name::DrawArmed { .. })));
        let seated = x.s.records.lines.iter().rposition(|r| r.tx.is_some() && r.also.iter().chain([&r.name]).any(|n| matches!(n, miknah_contracts::record::Name::Seated)));
        let drawn = seated.filter(|_| armed && x.l.status.phase < 3 && !x.l.status.pending_draw && x.l.standing_seat().is_some());
        if mine.is_empty() && drawn.is_none() {
            return;
        }
        let (mut open, mut see) = (None, None);
        card::section(ui, t(Key::KpProgress), "", |ui| {
            card::form(ui, |ui, f| {
                for r in &mine {
                    f.key(("tx", &r.tx));
                    let lead = if r.state == Sent::Waiting { Mark::Busy } else { Mark::Bad };
                    let sub = format!("{} \u{b7} {}", t(r.state.pill()), short(&r.tx));
                    if f.line(ui, Some(card::Lead::Mark(lead)), t(act_key(&r.what)), &sub, false, true, c(C::Ink), |_| ()).0.clicked() {
                        open = Some(r.tx.clone());
                    }
                }
                if let Some(i) = drawn {
                    let judge = x.l.standing_seat().map(|j| judge_name(&self.shell, &j.judge)).unwrap_or_default();
                    if f.line(ui, Some(card::Lead::Mark(Mark::Ok)), t(Key::KpDrawn), &judge, false, false, c(C::Ink), |ui| key::key(ui, t(Key::KpSeeTx), Role::Secondary, true).clicked()).1 {
                        see = x.s.records.lines.get(i).cloned();
                    }
                }
            });
        });
        if let Some(tx) = open {
            self.step(Step::Page, &[("to", crate::house::seam::PAGE_QUEUE)]);
            self.step(Step::QueueOpen, &[("tx", &tx)]);
        }
        if let Some(line) = see {
            self.shell.term_sheet(Sheet::Event { of: x.k.clone(), line: Box::new(line) });
        }
    }

    fn ends(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) {
        let rows = detail::ends(&x.s.deal, &x.l);
        card::section(ui, t(Key::KeWhere), "", |ui| {
            let mut copied = None;
            card::form(ui, |ui, f| {
                for r in &rows {
                    let k = match r.head {
                        Head::ServingPayout => Key::TvPayout,
                        Head::ServingFund => Key::TvServingFund,
                        Head::PayingFund => Key::TpPayerVault,
                    };
                    let got = f.line(ui, None, t(k), "", false, false, c(C::Ink), |ui| {
                        mark::pill(ui, t(if r.follows { Key::KeFollows } else { Key::KeFixed }), if r.follows { PillTone::Blue } else { PillTone::Grey });
                        copy_as(ui, &self.shell.name_of(&r.address), &r.address)
                    });
                    copied = got.1.or(copied.take());
                }
            });
            tell_copied(ui.ctx(), copied);
        });
    }

    fn actions(&mut self, ui: &mut egui::Ui, x: &Shown<'_>, head: Option<Press>, busy: bool, out: &mut Option<Press>) {
        let (s, l, c) = (x.s, &x.l, &x.c);
        let st = &l.status;
        let mut rows: Vec<(String, String, bool, &str, Press)> = Vec::new();
        let mut add = |title: String, value: String, on: bool, why: &'static str, p: Press| {
            if head != Some(p) {
                rows.push((title, value, on, why, p));
            }
        };
        let live = st.phase == 2;
        if let Some(n) = pay::next(&s.deal, l).filter(|_| x.me == Party::Paying) {
            let waits = s.paying == Some(n.n);
            add(fill1(Key::ActPayPeriod, &(n.n + 1).to_string()), dec(&n.total, c), !waits, if waits { t(Key::WlFlowWait) } else { "" }, Press::Pay);
        }
        for o in pay::sums(l).iter().filter(|o| o.ready) {
            add(fill1(Key::KaOnce, &dec(&o.amount, c)), String::new(), true, "", Press::Once(o.index));
        }
        if live && miknah_claims::file::may_any(l, x.me) {
            add(t(Key::ActFileClaim).into(), String::new(), s.in_flight.is_none(), if s.in_flight.is_some() { t(Key::WlFlowWait) } else { "" }, Press::File);
        }
        if matches!(x.word, Word::AcceptOverdue | Word::DrawOverdue) {
            add(t(Key::BoActAdvance).into(), String::new(), true, "", Press::Settle);
        }
        if st.pending_draw && x.word != Word::DrawOverdue {
            add(t(Key::ActDraw).into(), String::new(), true, "", Press::Draw);
        }
        if live {
            if l.running() {
                add(t(Key::KaDraft).into(), String::new(), true, "", Press::Draft);
            }
            add(t(if state::releasable(l) { Key::ActRelease } else { Key::ReSign }).into(), String::new(), true, "", Press::Release);
            add(t(Key::KaPaste).into(), String::new(), true, "", Press::Paste);
        }
        if st.phase < 3 && !st.no_judge {
            add(t(Key::OrdersEvidenceKey).into(), String::new(), true, "", Press::Evidence);
        }
        add(t(Key::IdExportGroup).into(), String::new(), s.payload.is_some(), t(Key::TvNoFile), Press::Export);
        if s.payload.is_some() {
            add(t(Key::KaPack).into(), String::new(), true, "", Press::Pack);
            add(t(Key::ExDocs).into(), String::new(), true, "", Press::Docs);
        }
        if st.phase < 3 && !st.no_judge && s.payload.is_some() && !Self::dossier_sent(x.s, x.me).is_some_and(|e| e.current) {
            add(t(Key::AcDossier).into(), String::new(), true, "", Press::Dossier);
        }
        if !miknah_cli::export::judges(l).is_empty() && !s.company {
            add(t(Key::OrdersComplain).into(), String::new(), true, "", Press::Complain);
        }
        if !rows.is_empty() {
            card::section(ui, t(Key::QueueColAct), "", |ui| {
                card::form(ui, |ui, f| {
                    for (title, value, on, why, p) in &rows {
                        f.key(("act", title));
                        if f.go(ui, title, value, *on && !busy, why).clicked() {
                            *out = Some(*p);
                        }
                    }
                });
            });
        }
        if live && !st.last_set {
            card::form(ui, |ui, f| {
                if f.danger(ui, t(Key::ActTerminate)).clicked() {
                    *out = Some(Press::Notice);
                }
            });
        }
    }

    fn contract_details(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) {
        let (s, l) = (x.s, &x.l);
        let hex = |b: &[u8]| miknah_standard::order::hex_of(b);
        let mut rows = vec![(t(Key::KiContract), kv::Val::Mono(hex(&s.deal.id))), (t(Key::AcAt), kv::Val::Mono(s.instance.clone())), (t(Key::KiOther), kv::Val::Mono(miknah_contracts::table::other_of(&l.serving, &l.paying, x.me).to_string()))];
        if let Some(j) = l.standing_seat() {
            rows.push((t(Key::KiJudge), kv::Val::Mono(j.judge.clone())));
        }
        rows.extend([
            (t(Key::CardCoinAt), kv::Val::Mono(s.deal.offer().token.clone())),
            (t(Key::KiOffer), kv::Val::Mono(hex(&s.deal.offer_digest()))),
            (t(Key::OfDigest), kv::Val::Mono(hex(&s.deal.offer().terms_hash))),
            (t(Key::KiCode), kv::Val::Mono(miknah_literals::constants::PROXY_CODE_HASH.to_string())),
        ]);
        let mut copied = None;
        self.term_details(ui, "contract-details", &rows, miknah_literals::constants::explorer_of(s.chain, &s.instance), &mut copied);
        tell_copied(ui.ctx(), copied);
    }

    fn periods_tab(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let (s, l, c) = (x.s, &x.l, &x.c);
        let st = &l.status;
        if st.phase == 1 || st.t0 == 0 {
            card::form(ui, |ui, f| f.note(ui, t(Key::PlBegin)));
            return None;
        }
        let next = pay::next(&s.deal, l).filter(|_| x.me == Party::Paying);
        let last = if st.last_set { format!("#{}", st.last_period + 1) } else { t(Key::PlNotSet).to_string() };
        card::form(ui, |ui, f| {
            ui.add_space(FACTS_TOP);
            let (n, long) = (st.settled.to_string(), lasts(s.deal.offer().period));
            f.facts(ui, &[(t(Key::KfSettled), card::Fact::Text(&n)), (t(Key::CardLast), card::Fact::Text(&last)), (t(Key::CardPeriodLong), card::Fact::Text(&long)), (t(Key::TpTiming), card::Fact::Text(t(if s.deal.offer().in_advance { Key::TpAdvance } else { Key::TpArrears })))]);
        });
        let cols = [
            table::col(t(Key::CardPeriod), table::Col::Auto { min: 44.0, max: 64.0 }),
            table::col(t(Key::PeStarts), table::Col::Auto { min: 96.0, max: 120.0 }),
            table::col(t(Key::DuDue), table::Col::Auto { min: 110.0, max: 150.0 }),
            table::col_r(t(Key::PlAmount), table::Col::Fr(1.0)),
            table::col_r(t(Key::CardStandby), table::Col::Auto { min: 90.0, max: 140.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 104.0, max: 160.0 }),
            table::CHEV,
        ];
        let rows: Vec<_> = s.periods.iter().map(|(p, _)| p).collect();
        let sending = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let words: Vec<Paid> = rows.iter().map(|p| crate::house::term::word_at(&s.deal, l, p)).collect();
        let make = |i: usize| {
            let p = rows[i];
            let (w, tone) = period_word(words[i]);
            let pays = next.is_some_and(|n| n.n == p.n);
            let last = if pays && s.paying != Some(p.n) && !sending { table::Cell::Key(t(Key::ActPay).to_string()) } else if pays { table::Cell::Note(t(Key::ActPay).to_string()) } else { table::Cell::Pill(t(w).to_string(), tone) };
            let standby = p.standby.filter(|x| !x.is_zero()).map_or_else(|| "\u{2014}".to_string(), |x| dec(&x, c));
            let cells = vec![table::Cell::Mono(format!("#{}", p.n + 1)), table::Cell::Mono(miknah_contracts::when::day(p.starts)), table::Cell::Mono(at_word(p.due_at)), table::Cell::Mono(dec(&p.dues, c)), table::Cell::Mono(standby), last, table::Cell::Chev];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{sending}{words:?}{:?}", s.paying));
        let hit = table::table_with(ui, "contract-periods", table::Spec::new(&cols, generation).head(true).empty(t(Key::HomeNone)), rows.len(), make);
        let own = &l.items.own;
        if !own.is_empty() {
            let titles = super::dues::own_titles(s);
            card::section(ui, t(Key::PeOwnItem), "", |ui| {
                card::form(ui, |ui, f| {
                    for (i, o) in own.iter().enumerate() {
                        let name = titles.get(i).cloned().flatten().unwrap_or_else(|| t(Key::AmItem).to_string());
                        let _ = f.info(ui, &name, card::Show::Text(&miknah_vault::lang::fill3(Key::PlOwnSay, &dec(&o.amount, c), &lasts(o.period), &miknah_contracts::when::day(o.start))));
                    }
                });
            });
        }
        if hit.key.is_some() {
            return Some(Press::Pay);
        }
        if let Some(p) = hit.clicked.and_then(|i| rows.get(i)) {
            let at = At::Period(x.k.clone(), p.n);
            self.step(Step::TermOpen, &[("form", at.word()), ("id", &at.id())]);
        }
        None
    }

    fn amends_tab(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let (s, l, c) = (x.s, &x.l, &x.c);
        let can = l.running();
        let (mut out, mut import) = (None, false);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if can {
                card::group_head(ui, t(Key::MdChain), |ui| {
                    if key::key(ui, t(Key::KaDraft), Role::Secondary, true).clicked() {
                        out = Some(Press::Draft);
                    }
                    import = key::key(ui, t(Key::MdIn), Role::Plain, true).clicked();
                });
            } else {
                card::group_title(ui, t(Key::MdChain));
            }
            let cols = [
                table::col("#", table::Col::Auto { min: 36.0, max: 56.0 }),
                table::col(t(Key::DataContent), table::Col::Fr(1.0)),
                table::col(t(Key::MdDate), table::Col::Auto { min: 96.0, max: 130.0 }),
                table::col(t(Key::SetZkState), table::Col::Auto { min: 112.0, max: 180.0 }),
                table::CHEV,
            ];
            let day = |x: Option<u64>| x.map(miknah_contracts::when::day).unwrap_or_default();
            let opened = s.records.lines.iter().find(|r| matches!(r.name, miknah_contracts::record::Name::Activated { .. })).and_then(|r| r.at);
            let make = |i: usize| {
                let cells = if i == 0 {
                    vec![table::Cell::Mono("#0".into()), table::Cell::Two(t(Key::MdOriginal).into(), fill1(Key::MdEach, &dec(&s.deal.offer().fee, c))), table::Cell::Mono(day(opened)), table::Cell::Pill(t(Key::AcLive).into(), PillTone::Grey), table::Cell::Chev]
                } else {
                    let a = &s.links[i - 1];
                    let (w, tone) = super::amend::stage_say(a);
                    let doc = a.envelope.as_ref();
                    let note = doc.map(|e| miknah_amend::compose::note_of(&e.document)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| t(Key::CardSeq).to_string());
                    let items = doc.map(|e| e.amendment.items.iter().map(|i| super::amend::item_say(i, c)).collect::<Vec<_>>().join(t(Key::ListJoin))).unwrap_or_default();
                    let when = a.landed.as_ref().and_then(|x| x.at).or(Some(a.made).filter(|m| *m > 0));
                    vec![table::Cell::Mono(format!("#{}", a.seq)), table::Cell::Two(note, items), table::Cell::Mono(day(when)), table::Cell::Pill(t(w).into(), tone), table::Cell::Chev]
                };
                table::Row { cells, click: true, gone: false, on: false }
            };
            let generation = listed_gen(self.shell.desk.rows_gen, &format!("amends{}", s.links.len()));
            match table::table_with(ui, "contract-amends", table::Spec::new(&cols, generation).head(true), s.links.len() + 1, make).clicked {
                Some(0) => out = Some(Press::Terms),
                Some(i) => out = Some(Press::Amend(s.links[i - 1].seq)),
                None => {}
            }
        });
        self.import_file(ui, "contract-amend-import", import);
        card::form(ui, |ui, f| {
            ui.add_space(FACTS_TOP);
            let each = pay::each(&s.deal, l);
            let (a, b, d, n) = (dec(&each.dues, c), dec(&l.head.counted, c), dec(&l.escrow.deposit_target, c), fill1(Key::TvPeriodsN, &l.head.notice.to_string()));
            f.facts(ui, &[(t(Key::MdNow), card::Fact::Text(&a)), (t(Key::MdCounted), card::Fact::Text(&b)), (t(Key::MdTarget), card::Fact::Text(&d)), (t(Key::CardNotice), card::Fact::Text(&n))]);
            each_then(ui, f, &each, c);
        });
        out
    }

    fn judge_tab(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let (s, l, c0) = (x.s, &x.l, &x.c);
        let st = &l.status;
        let guild = s.deal.by_guild();
        let mut out = None;
        let picked = s.deal.picked();
        let chosen = judge_name(&self.shell, if guild { &picked.guild } else { &picked.judge });
        let judge = seat::shown(l);
        card::section(ui, t(Key::JgStanding), "", |ui| {
            card::form(ui, |ui, f| {
                let _ = f.info(ui, t(if guild { Key::CandsGuild } else { Key::PlCands }), card::Show::Text(&chosen));
                if guild {
                    let who = match judge {
                        Some(j) => judge_name(&self.shell, &j.judge),
                        None if st.no_judge => t(if state::spent(l) { Key::JgSpent } else { Key::KsNoJudge }).to_string(),
                        None => t(if st.phase == 3 { Key::KtDone } else { Key::AcAwaitsDraw }).to_string(),
                    };
                    let _ = f.info(ui, t(Key::JgMember), card::Show::Text(&who));
                }
                let said = judge.map(|j| if j.accepted != 0 { (Mark::Ok, fill1(Key::JgAcceptedAt, &at_word(j.accepted))) } else { (Mark::Todo, fill1(Key::JgNotBefore, &at_word(j.window_end))) });
                let _ = match &said {
                    _ if st.no_judge => f.info(ui, t(Key::SetZkState), card::Show::Mark(Mark::Warn, t(Key::KsNoJudge))),
                    Some((m, w)) => f.info(ui, t(Key::SetZkState), card::Show::Mark(*m, w)),
                    None => f.info(ui, t(Key::SetZkState), card::Show::Empty("\u{2014}")),
                };
                let (standby, ruling) = seat::credited(l);
                if l.standing_seat().is_some() {
                    let _ = f.info(ui, t(Key::JgStandby), card::Show::Mono(&dec(&standby, c0)));
                }
                let _ = f.info(ui, t(Key::JgRuling), card::Show::Mono(&dec(&ruling, c0)));
            });
        });
        let q = &s.deal.quote;
        card::section(ui, t(Key::JgQuote), "", |ui| {
            card::form(ui, |ui, f| {
                quote_rows(ui, f, s, &self.shell.desk.data);
                let _ = f.info(ui, t(Key::CandsQAccept), card::Show::Text(t(if q.auto_accept { Key::TpAutoAccept } else { Key::TpManual })));
                let cap = if q.amount_cap.is_zero() { t(Key::CdNoLimit).to_string() } else { dec(&q.amount_cap, c0) };
                let _ = f.info(ui, t(Key::CdCap), card::Show::Text(&cap));
            });
        });
        self.evidence_list(ui, x, &mut out);
        self.seal_card(ui, x);
        if st.phase < 3 && !st.no_judge {
            let last = Self::dossier_sent(x.s, x.me);
            let word = t(match last {
                None => Key::JgUndelivered,
                Some(e) if !e.current || self.dossier_stale(x) => Key::JgUpdated,
                Some(_) => Key::JgDelivered,
            });
            card::section(ui, t(Key::QueueColAct), "", |ui| {
                card::form(ui, |ui, f| {
                    if f.go(ui, t(Key::OrdersEvidenceKey), "", true, "").clicked() {
                        out = Some(Press::Evidence);
                    }
                    if f.go(ui, t(Key::AcDossier), word, s.payload.is_some(), t(Key::TvNoFile)).clicked() {
                        out = Some(Press::Dossier);
                    }
                });
            });
        }
        if !miknah_cli::export::judges(l).is_empty() && !s.company {
            card::form(ui, |ui, f| {
                if f.go(ui, t(Key::OrdersComplain), "", true, "").clicked() {
                    out = Some(Press::Complain);
                }
            });
        }
        let seats = seat::claimed(l);
        if !seats.is_empty() {
            card::section(ui, t(Key::JgSeats), "", |ui| {
                let cols = [table::col(t(Key::CardClaim), table::Col::Auto { min: 72.0, max: 120.0 }), table::col(t(Key::PlCands), table::Col::Fr(1.0)), table::col(t(Key::SetZkState), table::Col::Auto { min: 104.0, max: 160.0 })];
                let make = |i: usize| {
                    let (at, claim, w) = seats[i];
                    let (k, tone) = match w {
                        seat::Claimed::Seated => (Key::JgSeated, PillTone::Grey),
                        seat::Claimed::Disputed => (Key::JgDisputed, PillTone::Warn),
                        seat::Claimed::Ruled => (Key::OrdersWordRuled, PillTone::Grey),
                        seat::Claimed::Resigned => (Key::JgResigned, PillTone::Grey),
                        seat::Claimed::Lapsed => (Key::JgLapsed, PillTone::Grey),
                        seat::Claimed::Closed => (Key::JgClosed, PillTone::Grey),
                    };
                    table::Row { cells: vec![table::Cell::Mono(format!("#{}", claim + 1)), table::Cell::Text(judge_name(&self.shell, &l.seats[at].judge)), table::Cell::Pill(t(k).into(), tone)], click: false, gone: false, on: false }
                };
                let generation = listed_gen(self.shell.desk.rows_gen, &format!("{seats:?}"));
                table::table_with(ui, "contract-claim-seats", table::Spec::new(&cols, generation).head(true), seats.len(), make);
            });
        }
        out
    }

    fn evidence_list(&mut self, ui: &mut egui::Ui, x: &Shown<'_>, out: &mut Option<Press>) {
        let s = x.s;
        let can = x.l.status.phase < 3 && !x.l.status.no_judge;
        let mut open = None;
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if can {
                if card::group_head(ui, t(Key::OrdersEvidence), |ui| key::key(ui, t(Key::OrdersEvidenceKey), Role::Secondary, true).clicked()) {
                    *out = Some(Press::Evidence);
                }
            } else {
                card::group_title(ui, t(Key::OrdersEvidence));
            }
            if s.handed.is_empty() && s.records.elsewhere == 0 {
                card::card(ui, |ui| states::empty(ui, Glyph::Kit, t(Key::JgNoEvidence)));
                return;
            }
            card::form(ui, |ui, f| {
                for h in s.handed.iter().rev() {
                    f.key(("handed", &h.tx, &h.manifest));
                    let own = s.shelf.iter().find(|e| h.by == x.me && e.manifest.eq_ignore_ascii_case(&h.manifest));
                    let kind = t(if own.is_some_and(|e| e.dossier) { Key::AcDossierRow } else { Key::OrdersEvidence });
                    let head = if h.by == x.me { fill1(Key::JgMine, kind) } else { format!("{kind} \u{b7} {}", t(if h.by == Party::Serving { Key::IdSeatAuthor } else { Key::IdSeatGrantee })) };
                    let mut sub: Vec<String> = Vec::new();
                    sub.extend(own.and_then(|e| e.claim).map(|n| fill1(Key::CardClaimN, &(n + 1).to_string())));
                    let place = self.shell.desk.held.post.mail().and_then(|m| m.place(s.chain, &s.instance, &h.manifest)).filter(|_| own.is_some());
                    sub.extend(own.map(|e| match place.map_or(0, |p| p.messages) {
                        0 => fill1(Key::BoFilesN, &e.files.to_string()),
                        n => super::chat::counted(n, (e.files as u64).saturating_sub(1)),
                    }));
                    sub.extend(place.map(|p| crate::house::post::words::told(p.at, p.was)).filter(|w| !w.is_empty()));
                    let at = s.records.lines.iter().find(|r| r.tx.as_deref() == Some(h.tx.as_str())).and_then(|r| r.at).map(at_word).unwrap_or_default();
                    let (row, ()) = f.line(ui, None, &head, &sub.join(" \u{b7} "), false, own.is_some(), c(C::Ink), |ui| drop(paint::text(ui, &at, Type::MonoSmall, c(C::Ink2))));
                    if own.is_some() && row.clicked() {
                        open = Some(h.manifest.clone());
                    }
                }
                if s.records.elsewhere > 0 {
                    let _ = f.line(ui, None, &fill1(Key::JgElsewhere, &s.records.elsewhere.to_string()), "", false, false, c(C::Ink3), |_| ());
                }
            });
        });
        if let Some(m) = open {
            self.step(Step::EvidenceOpen, &[("contract", &x.k.contract), ("chain", &x.k.chain.to_string()), ("form", "one"), ("manifest", &m)]);
        }
    }

    fn seal_card(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) {
        let s = x.s;
        let mine: Vec<&str> = s.handed.iter().filter(|h| h.by == x.me).map(|h| h.manifest.as_str()).collect();
        let last = s.shelf.iter().rev().find(|e| mine.iter().any(|m| m.eq_ignore_ascii_case(&e.manifest))).cloned();
        let judge = x.l.standing_seat().map(|j| j.judge.clone());
        let key = judge.as_ref().and_then(|j| self.shell.judge_key(s.chain, j));
        let mut seal = false;
        card::section(ui, t(Key::SealSection), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let Some(_) = &judge else { return f.info(ui, t(Key::PlCands), card::Show::Empty(t(if x.l.status.no_judge { Key::CdNoJudgeLeft } else if x.l.status.phase == 3 { Key::KtDone } else { Key::AcAwaitsDraw }))) };
                let shown = key.as_ref().map(|k| k.as_ref().map(String::as_str).map_err(|w| *w));
                let copied = super::evidence_sheets::key_show(ui, f, shown);
                let why = match (&key, &last) {
                    (Some(Err(w)), _) => super::evidence_sheets::key_why(w),
                    (_, None) => t(Key::JgNoneSent).to_string(),
                    (None, _) => t(Key::OfReading).to_string(),
                    _ => String::new(),
                };
                seal = f.act(ui, t(Key::JgSealed), &why, key::Key::new(t(Key::SealExportKey), Role::Secondary).enabled(why.is_empty()).why(&why)).clicked();
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        if let Some(e) = last.filter(|_| seal) {
            self.step(Step::EvidenceOpen, &[("contract", &x.k.contract), ("chain", &x.k.chain.to_string()), ("form", "seal"), ("manifest", &e.manifest)]);
        }
    }

    fn records_tab(&mut self, ui: &mut egui::Ui, x: &Shown<'_>) -> Option<Press> {
        let all = &x.s.records.lines;
        let cols = [table::col(t(Key::PeTime), table::Col::Auto { min: 120.0, max: 160.0 }), table::col(t(Key::RcEvent), table::Col::Fr(1.0)), table::col(t(Key::SendTx), table::Col::Auto { min: 110.0, max: 160.0 }), table::CHEV];
        let at = |i: usize| all.len() - 1 - i;
        let make = |i: usize| {
            let r = &all[at(i)];
            let tx = r.tx.as_deref().map_or_else(|| "\u{2014}".to_string(), short);
            table::Row { cells: vec![table::Cell::Mono(r.at.map_or_else(|| t(Key::SetNotRead).to_string(), at_word)), table::Cell::Text(event_say(&r.name)), table::Cell::Mono(tx), table::Cell::Chev], click: r.tx.is_some(), gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("records{}", all.len()));
        let hit = table::table_with(ui, "contract-records", table::Spec::new(&cols, generation).head(true).empty(t(Key::HomeNone)), all.len(), make).clicked;
        if let Some(i) = hit.filter(|i| all[at(*i)].tx.is_some()) {
            self.shell.term_sheet(Sheet::Event { of: x.k.clone(), line: Box::new(all[at(i)].clone()) });
        }
        None
    }

    pub(super) fn event_sheet(&mut self, ctx: &egui::Context, of: &Of, r: &miknah_contracts::record::Line) -> Option<super::card_sheets::Go> {
        use super::card_sheets::Go;
        let Some(tx) = r.tx.clone() else { return Some(Go::Close) };
        let url = miknah_literals::constants::explorer_tx(of.chain, &tx);
        let mut link = false;
        let out = sheet::show(ctx, sheet::Spec::new("event", tk::SHEET_W), &mut (), |ui, ()| {
            Self::sheet_head(ui, &event_say(&r.name), "");
            let copied = fields::rows(ui, |ui, f| {
                if !r.also.is_empty() {
                    let all: Vec<String> = std::iter::once(&r.name).chain(&r.also).map(event_say).collect();
                    let _ = f.info(ui, t(Key::RcDetails), card::Show::Text(&all.join(t(Key::ListJoin))));
                }
                let _ = f.info(ui, t(Key::PeTime), card::Show::Mono(&r.at.map_or_else(|| t(Key::SetNotRead).to_string(), at_word)));
                let _ = f.info(ui, t(Key::PeBlock), card::Show::Mono(&r.block.map(|b| b.to_string()).unwrap_or_default()));
                if url.is_some() {
                    link = f.go(ui, t(Key::OrdersExplorer), "", true, "").clicked();
                }
                let (detail, widest) = detail_rows_of(ui, &[(t(Key::WlHash), kv::Val::Mono(tx.clone()))]);
                f.details(ui, "event-details", t(Key::SetEvidence), &detail, widest)
            });
            tell_copied(ui.ctx(), copied);
        }, |ui, ()| (key::key(ui, t(Key::RcCopy), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::ToastClose), true)));
        if out.foot.0 {
            ctx.copy_text(tx.clone());
            tell_copied(ctx, Some(tx));
        }
        if let Some(u) = url.filter(|_| link) {
            self.open_link(&u);
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }
}

fn tab_strip(ui: &mut egui::Ui, labels: &[&str], now: usize, unread: usize, muted: bool) -> Option<usize> {
    let font = egui::FontId::new(Type::Body.size(), miknah_ui::fonts::strong());
    let wide = |l: &&str| ui.painter().layout_no_wrap(l.to_string(), font.clone(), egui::Color32::BLACK).size().x + 2.0 + tk::S5;
    let widths: Vec<f32> = labels.iter().map(wide).collect();
    let need = widths.iter().sum::<f32>() + if unread > 0 { tk::S6 } else { 0.0 };
    let strip = |ui: &mut egui::Ui| super::chatcard::tabs_with_unread(ui, "contract-tabs", labels, now, unread, muted);
    if need <= ui.available_width() + tk::S5 {
        return strip(ui);
    }
    let at = ui.cursor().min;
    let room = egui::Rect::from_min_max(at, egui::pos2(ui.clip_rect().right(), ui.clip_rect().bottom().max(at.y)));
    let mut wide = ui.new_child(egui::UiBuilder::new().max_rect(room));
    let bars = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
    let was_id = ui.id().with("contract-tab-was");
    let seen = room.width().round() as u32;
    let turned = ui.ctx().data_mut(|d| d.get_temp::<(usize, u32)>(was_id).is_none_or(|w| w != (now, seen)).then(|| d.insert_temp(was_id, (now, seen)))).is_some();
    let hit = miknah_ui::scroll::nested(&mut wide, egui::ScrollArea::horizontal().id_salt("contract-tab-strip").auto_shrink([false, true]).scroll_bar_visibility(bars), |ui| {
        ui.set_min_width(need);
        let from = ui.cursor().min;
        let hit = strip(ui);
        if turned {
            let left = from.x + widths[..now].iter().sum::<f32>();
            let beside = tk::S6;
            ui.scroll_to_rect(egui::Rect::from_min_max(egui::pos2(left - beside, from.y), egui::pos2(left + widths[now] + beside, from.y + 1.0)), None);
        }
        hit
    })
    .inner;
    ui.allocate_space(egui::vec2(ui.available_width(), (wide.min_rect().height() - ui.spacing().item_spacing.y).max(0.0)));
    hit
}

fn of_claims(p: Press) -> bool {
    matches!(p, Press::File | Press::Respond(_) | Press::Follow(_) | Press::Offer(_) | Press::EndClaim(_) | Press::Settle)
}

fn ended_claim(x: &Shown<'_>) -> Option<u64> {
    match x.then? {
        Then::Executes { claim, .. } | Then::Lapses { claim } | Then::Defaults { claim, .. } => Some(claim),
        _ => None,
    }
}

fn last_late(x: &Shown<'_>) -> Option<u64> {
    state::last_after_window(&x.s.deal, &x.l).filter(|_| x.me == Party::Serving)
}

fn file_by(x: &Shown<'_>) -> Option<u64> {
    let mine = x.l.types.iter().filter(|k| x.l.stopped() && state::may_file_type(&x.l, x.me, k));
    mine.map(|k| state::filing_ends(&x.l, k)).min()
}

pub(super) fn what_follows(l: &Live, word: Word, then: Option<Then>) -> String {
    let line = |k: Key| t(k).to_string();
    let over = |k: Key| if l.stopped() { line(k) } else { fill1(Key::KwAndEnds, t(k)) };
    match (word, then) {
        (Word::DrawOverdue, _) => line(Key::KwDrawVoid),
        (Word::AwaitingDraw, Some(Then::LastDrawVoids)) => line(Key::KwDrawEnds),
        (Word::AwaitingDraw, Some(Then::LastDrawLeavesNone | Then::NoJudge)) => over(Key::KwDrawNone),
        (Word::AwaitingDraw, _) => line(Key::KwDrawNext),
        (_, Some(Then::Void)) => line(Key::KwAcceptVoid),
        (_, Some(Then::LastDrawVoids)) => line(Key::KwAcceptLast),
        (_, Some(Then::LastDrawLeavesNone)) => over(Key::KwAcceptNone),
        (_, Some(Then::NoJudge)) => over(Key::KwAcceptGone),
        _ => line(Key::KwAcceptDraw),
    }
}

pub(super) fn quote_rows(ui: &mut egui::Ui, f: &mut card::Form, s: &Standing, data: &str) {
    let q = &s.deal.quote;
    let _ = f.info(ui, t(Key::CardStandby), card::Show::Text(&fill1(Key::CdStandbyOf, &percent(q.premium_bps))));
    let _ = f.info(ui, t(Key::OrdersKvLf), card::Show::Text(&fee_formula(&s.deal.settled_quote().unwrap_or_else(|| q.clone()), s.chain, data)));
    let _ = f.info(ui, t(Key::CandsQRuling), card::Show::Text(&lasts(q.ruling_window)));
    let _ = f.info(ui, t(Key::LapseOfferWindowName), card::Show::Text(&lasts(q.offer_window)));
}

pub(super) fn event_say(n: &miknah_contracts::record::Name) -> String {
    use miknah_contracts::record::Name as N;
    let one = |k: Key| t(k).to_string();
    let nth = |k: Key, v: &[u64], first: u64| fill1(k, &v.iter().map(|n| (n + first).to_string()).collect::<Vec<_>>().join(t(Key::ListJoin)));
    match n {
        N::Activated { in_force: true } => one(Key::RvInForceToo),
        N::Activated { .. } => one(Key::ActActivate),
        N::Released { no_judge: false } => one(Key::ActRelease),
        N::Released { .. } => one(Key::RvReleasedNone),
        N::Voided { declined: true } => one(Key::RvVoidedDeclined),
        N::Voided { .. } => one(Key::RvVoided),
        N::Paid { periods, credited } => nth(if *credited { Key::RvPaidCredited } else { Key::RvPaid }, periods, 1),
        N::Registered(v) => nth(Key::RvRegistered, v, 0),
        N::Filed(v) => nth(Key::RvFiled, v, 1),
        N::Contested(v) => nth(Key::RvContested, v, 1),
        N::FollowedUp(v) => nth(Key::RvFollowed, v, 1),
        N::ClaimsEnded(v) => {
            let say = |e: &miknah_contracts::record::Ended| {
                let n = (e.claim + 1).to_string();
                match e.outcome {
                    1 => fill1(Key::RvClaimPaid, &n),
                    2 => fill1(Key::RvClaimExecuted, &n),
                    3 => fill2(Key::RvClaimRuled, &n, &e.rung.to_string()),
                    4 => fill1(Key::RvClaimSettled, &n),
                    5 => fill1(Key::RvClaimLapsed, &n),
                    _ => fill1(Key::RvClaimDefault, &n),
                }
            };
            v.iter().map(say).collect::<Vec<_>>().join(t(Key::ListJoin))
        }
        N::OnceCredited => one(Key::RvOnce),
        N::Noticed(Party::Serving) => one(Key::RvNoticeServing),
        N::Noticed(Party::Paying) => one(Key::RvNoticePaying),
        N::Evidence => one(Key::RvEvidence),
        N::NoJudge { left: true } => one(Key::RvNoJudgeLeft),
        N::NoJudge { .. } => one(Key::RvNoJudgeDrawn),
        N::JudgeLeft { redraw: true } => one(Key::RvJudgeLeftDraw),
        N::JudgeLeft { .. } => one(Key::RvJudgeLeft),
        N::InForce => one(Key::RvInForce),
        N::Seated => one(Key::RvSeated),
        N::SeatedAsNamed => one(Key::RvSeatNamed),
        N::SeatedForFiled => one(Key::RvSeatFiled),
        N::SeatedForClaims => one(Key::RvSeatedClaims),
        N::DrawArmed { declined: true } => one(Key::RvArmedDeclined),
        N::DrawArmed { .. } => one(Key::RvArmed),
        N::ByDeposit => one(Key::RvByDeposit),
        N::NewJudge => one(Key::RvNewJudge),
        N::Withdrawn => one(Key::RvWithdrawn),
        N::StandbySettled => one(Key::RvStandby),
        N::TermStopped { no_judge } => one(if *no_judge { Key::RvTermJudge } else { Key::RvTermClaim }),
        N::Other => one(Key::RvOther),
    }
}

fn fees_tab(ui: &mut egui::Ui, x: &Shown<'_>) {
    let (s, l, c) = (x.s, &x.l, &x.c);
    let e = &l.escrow;
    card::section(ui, t(Key::TpEscrow), "", |ui| {
        card::form(ui, |ui, f| {
            let _ = f.info(ui, t(Key::OrdersKvBond), card::Show::Mono(&fill2(Key::FeOf, &dec(&e.deposit, c), &dec(&e.deposit_target, c))));
            let _ = f.info(ui, t(Key::OfReserve), card::Show::Mono(&dec(&e.reserve, c)));
            let _ = f.info(ui, t(Key::TpBond), card::Show::Mono(&fill2(Key::FeOf, &dec(&e.bond, c), &dec(&e.bond_target, c))));
            let _ = f.info(ui, t(Key::FeRowPaying), card::Show::Mono(&dec(&e.row_paying, c)));
            let _ = f.info(ui, t(if s.deal.offer().serving_row_by == 0 { Key::FeRowByPayer } else { Key::FeRowServing }), card::Show::Mono(&dec(&e.row_serving, c)));
            for (k, v) in [(Key::FeLocked, &e.locked), (Key::FeOnceHeld, &e.once_held), (Key::FeStandbyHeld, &e.standby_held)] {
                if !v.is_zero() {
                    let _ = f.info(ui, t(k), card::Show::Mono(&dec(v, c)));
                }
            }
        });
    });
    card::section(ui, t(Key::AmEach), "", |ui| {
        card::form(ui, |ui, f| {
            let (bps, each) = (s.deal.quote.premium_bps, pay::each(&s.deal, l));
            let _ = f.info(ui, t(Key::TpPerPeriod), card::Show::Mono(&dec(&each.dues, c)));
            each_then(ui, f, &each, c);
            let _ = f.info(ui, t(Key::CardStandby), card::Show::Mono(&fill2(Key::FeStandbyOf, &dec(&ladder::bps(&each.dues, bps), c), &percent(bps))));
            let _ = f.info(ui, t(Key::AmLf), card::Show::Mono(&dec(&e.lf, c)));
        });
    });
    card::section(ui, t(Key::FePaidOut), "", |ui| {
        card::form(ui, |ui, f| {
            for (k, v) in [Key::FeServing, Key::FePaying, Key::FeJudge].into_iter().zip(&l.paid_out) {
                let _ = f.info(ui, t(k), card::Show::Mono(&dec(v, c)));
            }
        });
    });
}

#[derive(Clone, Debug)]
pub(in crate::window) struct Rungs {
    pub kind: miknah_terms::doc::ClaimType,
    pub at: usize,
    pub coin: Coin,
    pub text: Option<Vec<u8>>,
    pub hash: String,
    pub brief: bool,
}

fn rung_say(g: &miknah_terms::doc::Rung, c: &Coin) -> String {
    let mut p: Vec<String> = Vec::new();
    for (k, bps) in [(Key::TvUnpaid, g.unpaid_bps), (Key::TvNoticeOf, g.notice_bps)] {
        p.extend((bps > 0).then(|| fill1(k, &percent(bps))));
    }
    p.extend((g.periods > 0).then(|| fill1(Key::TvDues, &g.periods.to_string())));
    for (k, bps) in [(Key::TvEscrowOf, g.escrow_bps), (Key::TvPrepaid, g.prepaid_bps)] {
        p.extend((bps > 0).then(|| fill1(k, &percent(bps))));
    }
    p.extend((!g.fixed.is_zero()).then(|| dec(&g.fixed, c)));
    format!("{} \u{b7} {}", p.join(t(Key::TvPlus)), t(if g.fee_bearer == 0 { Key::TvFeeClaimant } else { Key::TvFeeRespondent }))
}

impl Win {
    pub(super) fn ladder_sheet(&mut self, ctx: &egui::Context, r: &Rungs) -> Option<super::card_sheets::Go> {
        use super::card_sheets::Go;
        let x = &r.kind;
        let title = x.title.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| fill1(Key::TvTypeN, &(r.at + 1).to_string()));
        let side = t(if x.claimant == 0 { Key::IdSeatAuthor } else { Key::IdSeatGrantee });
        let out = sheet::show(ctx, sheet::Spec::new(if r.brief { "type-view" } else { "ladder" }, tk::SHEET_WIDE), &mut (), |ui, ()| {
            Self::sheet_head(ui, &title, &fill2(Key::TvWithin, side, &lasts(x.claim_window)));
            fields::rows(ui, |ui, f| {
                for (i, g) in x.ladder.iter().enumerate() {
                    f.key(("rung", i));
                    let note = g.note.clone().filter(|n| !n.trim().is_empty());
                    let say = if i == 0 { String::new() } else { rung_say(g, &r.coin) };
                    let head = note.clone().unwrap_or_else(|| if i == 0 { t(Key::TyNotUpheld).to_string() } else { say.clone() });
                    let sub = if note.is_some() { say } else { String::new() };
                    let _ = f.line(ui, None, &format!("{} \u{b7} {head}", fill1(Key::TpRungN, &i.to_string())), &sub, false, false, c(C::Ink), |ui| {
                        if i as u64 == x.no_judge_rung {
                            mark::pill(ui, t(Key::CdNoJudge), PillTone::Blue);
                        }
                    });
                }
            });
            if x.ladder.iter().any(|g| g.unpaid_bps > 0 || g.prepaid_bps > 0) {
                card::group_foot(ui, t(Key::TyTimed));
            }
            if let Some(b) = &r.text {
                card::section(ui, t(Key::TvClassDoc), "", |ui| text_box(ui, "class-doc", &String::from_utf8_lossy(b), 200.0));
            }
            if r.brief {
                return;
            }
            fields::stack(ui, |ui, st| {
                st.field(ui, t(Key::TvClassHash), None, None, |ui, w| {
                    let copied = card::whole(ui, &r.hash, w);
                    tell_copied(ui.ctx(), copied);
                });
            });
        }, |ui, ()| (r.text.is_some() && key::key(ui, t(Key::TvClassSave), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::ToastClose), true)));
        if let Some(dir) = path_answer(ctx, egui::Id::new("class-save"), out.foot.0, crate::platform::Pick::Folder) {
            let name = format!("class-{}.md", r.at);
            self.lay_file(&dir, &name, r.text.as_deref().unwrap_or_default());
            self.lay_mark(&dir, &name);
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn lay_file(&mut self, dir: &str, name: &str, bytes: &[u8]) {
        let at = std::path::Path::new(dir).join(name);
        let toast = match miknah_file::documents::lay(&at, bytes) {
            Ok(()) => crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head: t(Key::BtSaved).to_string(), next: at.display().to_string(), detail: None },
            Err(e) => {
                let e = miknah_cli::fault::Fault::from(e);
                crate::house::shell::Toast::refused(&crate::house::parts::Said::bad(e.token(), e.detail()))
            }
        };
        self.shell.desk.sh.toast(toast);
    }

    fn lay_mark(&mut self, dir: &str, name: &str) {
        if self.shell.desk.seat() == Seat::Paying {
            self.shell.mark_received(&std::path::Path::new(dir).join(name));
        }
    }

    pub(super) fn terms_page(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let document = s.payload.as_ref().map(|p| &p.document);
        let mut asked = false;
        Self::hero_beside(ui, &named_title(Some(&s.title)), &miknah_cli::book::number_of(s.chain, &s.instance), &[], |ui| asked = document.is_some() && key::key(ui, t(Key::TermsExport), Role::Secondary, true).clicked());
        if let (Some(dir), Some(d)) = (path_answer(ui.ctx(), egui::Id::new("contract-terms"), asked, crate::platform::Pick::Folder), document) {
            self.lay_file(&dir, "terms.md", d);
            self.lay_mark(&dir, "terms.md");
        }
        let seq = s.live.head.seq;
        if seq > 0 {
            let mut go = false;
            card::form(ui, |ui, f| go = f.go(ui, &fill1(Key::TvChanged, &seq.to_string()), "", true, "").clicked());
            if go {
                self.step(Step::TermOpen, &[("form", "contract"), ("contract", &k.contract), ("chain", &k.chain.to_string()), ("tab", Tab::Amendments.word())]);
            }
        }
        match &s.payload {
            Some(p) => {
                let cells = miknah_terms::compose::cells_of(&p.document).unwrap_or_default();
                let word = |k: &str| miknah_terms::compose::text_in(&cells, k).unwrap_or_default().to_string();
                self.terms_view(ui, &super::docs::Read { terms: p.terms.clone(), body: Some(word("body")), compliance: word("compliance_md"), enclosures: &p.enclosures });
            }
            None => {
                let mut import = false;
                card::section(ui, t(Key::TpBody), "", |ui| {
                    card::form(ui, |ui, f| import = f.act(ui, t(Key::TvNoFile), t(Key::TvFromChain), key::Key::new(t(Key::KtImport), Role::Secondary)).clicked());
                });
                self.import_file(ui, "terms-import", import);
                self.terms_view(ui, &super::docs::Read { terms: from_chain(s), body: None, compliance: String::new(), enclosures: &[] });
            }
        }
        let offer = s.deal.offer();
        let pick = s.deal.terms.pick;
        let serving = self.shell.desk.seat() == Seat::Serving;
        let mut open = None;
        card::section(ui, t(Key::TpJudges), "", |ui| {
            card::form(ui, |ui, f| {
                for (i, x) in offer.candidates.iter().enumerate() {
                    let address = if miknah_standard::order::is_zero(&x.judge) { &x.guild } else { &x.judge };
                    f.key(("cand", i));
                    let known = serving && self.shell.desk.held.cands.rows.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|r| r.iter().any(|r| r.row.address.eq_ignore_ascii_case(address)));
                    let (row, ()) = f.line(ui, None, &judge_name(&self.shell, address), "", false, known, c(C::Ink), |ui| {
                        if i as u64 == pick {
                            mark::pill(ui, t(Key::TvPicked), PillTone::Ok);
                        } else {
                            let _ = paint::text(ui, t(Key::TvNotPicked), Type::Note, c(C::Ink3));
                        }
                    });
                    if known && row.clicked() {
                        open = Some(address.clone());
                    }
                }
            });
        });
        let hex = |b: &[u8]| miknah_standard::order::hex_of(b);
        details_card(ui, "terms-details", &[(t(Key::OfDigest), kv::Val::Mono(hex(&offer.terms_hash))), (t(Key::KiOffer), kv::Val::Mono(hex(&s.deal.offer_digest()))), (t(Key::AcAt), kv::Val::Mono(s.instance.clone()))]);
        if let Some(a) = open {
            self.step(Step::Page, &[("to", crate::house::seam::PAGE_CANDS)]);
            self.step(Step::CandOpen, &[("a", &a)]);
        }
    }
}

fn from_chain(s: &Standing) -> miknah_terms::doc::Terms {
    let o = s.deal.offer();
    let fee = o.fee;
    miknah_terms::doc::Terms {
        chain_id: s.chain,
        serving_key: o.serving_key.clone(),
        serving_payout: o.serving_payout.clone(),
        serving_fund: o.serving_fund.clone(),
        paying_key: s.deal.terms.paying_key.clone(),
        paying_fund: s.deal.terms.paying_fund.clone(),
        token: o.token.clone(),
        fee,
        period: o.period,
        in_advance: o.in_advance,
        due_offset: o.due_offset,
        deposit_periods: o.deposit_periods,
        deposit_extra: o.deposit_extra.clone(),
        bond: o.bond,
        notice: o.notice,
        serving_row_by: o.serving_row_by,
        response_window: o.response_window,
        follow_up_window: o.follow_up_window,
        claim_types: o.claim_types.clone(),
        nonce: o.nonce,
        expiry: o.expiry,
        terms_hash: o.terms_hash,
        block: miknah_galeed::Value::Null,
        logic: String::new(),
        candidates: Vec::new(),
        annexes: Vec::new(),
        refs: Vec::new(),
    }
}
