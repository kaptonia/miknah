use super::contracts::more_to_come;
use super::docs::{at_word, dec};
use super::paper::*;
use super::*;
use crate::house::docs::refused_line;
use crate::house::term::{At, Of};
use miknah_cli::standing::{Due, Dues};
use miknah_standard::ladder;
use miknah_standard::periods::Word;
use miknah_terms::u256::U256;
use std::sync::Arc;

pub(super) fn period_word(w: Word) -> (Key, PillTone) {
    match w {
        Word::Paid => (Key::DuPaid, PillTone::Ok),
        Word::ByDeposit => (Key::PeByDeposit, PillTone::Ok),
        Word::ByClaim => (Key::PeByClaim, PillTone::Ok),
        Word::WrittenOff => (Key::PeWrittenOff, PillTone::Grey),
        Word::Future => (Key::PeFuture, PillTone::Grey),
        Word::Open => (Key::DuPayable, PillTone::Blue),
        Word::Overdue => (Key::DuOverdue, PillTone::Bad),
        Word::Beyond => (Key::PeBeyond, PillTone::Grey),
    }
}

pub(super) fn named(title: &str) -> String {
    if title.trim().is_empty() { t(Key::Unnamed).to_string() } else { title.to_string() }
}

impl Win {
    fn dues_now(&self) -> Option<Arc<Dues>> {
        self.shell.desk.held.term.dues.as_ref().and_then(|r| r.as_ref().ok()).cloned()
    }

    pub(super) fn dues_keys(&mut self, ui: &mut egui::Ui) {
        let d = self.dues_now();
        let count = |f: fn(&Dues) -> usize| d.as_ref().filter(|d| d.read.whole()).map(|d| f(d));
        let cells = [seg::Cell { text: t(Key::DuToPay), count: count(|d| d.open.len()) }, seg::Cell { text: t(Key::DuPaid), count: count(|d| d.paid.len()) }];
        let at = self.shell.term().seg;
        if let Some(i) = seg::seg(ui, "dues-seg", &cells, at) {
            self.shell.term().seg = i;
            self.shell.desk.rows_gen += 1;
        }
    }

    pub(super) fn dues_page(&mut self, ui: &mut egui::Ui) {
        let (seg_at, got) = (self.shell.term().seg, self.shell.desk.held.term.dues.clone());
        let d = match got {
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
            Some(Err(s)) => {
                states::err_box(ui, "dues", &refused_line(&s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            Some(Ok(d)) => d,
        };
        let pressed = ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let d = self.shell.term().dues_drawn.take().filter(|_| pressed).unwrap_or(d);
        self.shell.term().dues_drawn = Some(d.clone());
        if let Some(line) = self.unread_line(&d.read) {
            states::banner(ui, states::Banner::Warn, &line, |_| ());
        }
        let reading = self.still_reads(crate::task::Kind::Dues, &d.read);
        if reading && if seg_at == 0 { d.open.is_empty() } else { d.paid.is_empty() } {
            more_to_come(ui);
            return;
        }
        if seg_at == 0 { self.dues_open(ui, &d) } else { self.dues_paid(ui, &d) }
        if reading {
            more_to_come(ui);
        }
    }

    fn pay_waits(&self, x: &Due) -> bool {
        let tag = miknah_cli::book::contract_record(x.chain, &x.instance);
        let sent = |q: &crate::house::queue::View| q.waiting().iter().any(|r| r.what == "pay" && r.contract.as_deref() == Some(tag.as_str()) && r.period == Some(x.row.n));
        x.waits || self.shell.desk.held.term.since(x) || self.shell.desk.sh.queue.as_ref().is_some_and(sent)
    }

    fn dues_open(&mut self, ui: &mut egui::Ui, d: &Dues) {
        let shown: &[Due] = &d.open;
        let cols = [
            table::col(t(Key::QueueColContract), table::Col::Fr(1.4)),
            table::col(t(Key::IdSeatAuthor), table::Col::Fr(1.0)),
            table::col(t(Key::DuDue), table::Col::Auto { min: 110.0, max: 160.0 }),
            table::col_r(t(Key::OrdersAmount), table::Col::Auto { min: 120.0, max: 200.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 104.0, max: 160.0 }),
            table::col("", table::Col::Auto { min: 72.0, max: 120.0 }),
        ];
        let sending = self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let waits: Vec<bool> = shown.iter().map(|x| self.pay_waits(x)).collect();
        let blocked = |i: usize| waits[i];
        let make = |i: usize| {
            let x = &shown[i];
            let c = self.coin(x.chain, &x.token);
            let (word, tone) = period_word(crate::house::term::due_word(x.overdue));
            let last = if blocked(i) || sending { table::Cell::Note(t(Key::ActPay).to_string()) } else { table::Cell::Key(t(Key::ActPay).to_string()) };
            let cells = vec![table::Cell::Two(named(&x.title), fill1(Key::CardPeriodN, &(x.row.n + 1).to_string())), table::Cell::Text(self.shell.name_of(&x.serving)), table::Cell::Mono(at_word(x.row.due)), table::Cell::Mono(dec(&x.row.total, &c)), table::Cell::Pill(t(word).to_string(), tone), last];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("dues{sending}{:?}", shown.iter().zip(&waits).map(|(x, w)| (&x.instance, x.row, x.overdue, w)).collect::<Vec<_>>()));
        let hit = table::table_with(ui, "dues", table::Spec::new(&cols, generation).head(true).empty(t(if d.read.whole() { Key::DuNone } else { Key::KtUnreadAll })), shown.len(), make);
        if let Some(x) = hit.key.and_then(|(i, _)| shown.get(i)) {
            self.shell.term_sheet(crate::house::term::Sheet::Pay(Of::new(x.chain, &x.instance)));
        } else if let Some(x) = hit.clicked.and_then(|i| shown.get(i)) {
            self.period_open(x.chain, &x.instance, x.row.n);
        }
        if waits.contains(&true) {
            card::group_foot(ui, t(Key::WlFlowWait));
        }
    }

    fn period_open(&mut self, chain: u64, contract: &str, n: u64) {
        let at = At::Period(Of::new(chain, contract), n);
        self.step(Step::TermOpen, &[("form", at.word()), ("id", &at.id())]);
    }

    fn dues_paid(&mut self, ui: &mut egui::Ui, d: &Dues) {
        let shown: &[miknah_cli::standing::Paid] = &d.paid;
        let cols = [
            table::col(t(Key::QueueColContract), table::Col::Fr(1.4)),
            table::col(t(Key::IdSeatAuthor), table::Col::Fr(1.0)),
            table::col(t(Key::DuPaidAt), table::Col::Auto { min: 110.0, max: 160.0 }),
            table::col_r(t(Key::OrdersAmount), table::Col::Auto { min: 120.0, max: 200.0 }),
            table::col(t(Key::SetZkState), table::Col::Auto { min: 104.0, max: 160.0 }),
        ];
        let make = |i: usize| {
            let x = &shown[i];
            let c = self.coin(x.chain, &x.token);
            let when = x.at.map_or_else(|| t(Key::SetNotRead).to_string(), at_word);
            let cells = vec![table::Cell::Two(named(&x.title), fill1(Key::CardPeriodN, &(x.n + 1).to_string())), table::Cell::Text(self.shell.name_of(&x.serving)), table::Cell::Mono(when), table::Cell::Mono(dec(&x.total, &c)), table::Cell::Pill(t(Key::DuPaid).to_string(), PillTone::Ok)];
            table::Row { cells, click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("dues-paid{}", shown.len()));
        let hit = table::table_with(ui, "dues-paid", table::Spec::new(&cols, generation).head(true).empty(t(if d.read.whole() { Key::HomeNone } else { Key::KtUnreadAll })), shown.len(), make).clicked;
        if let Some(x) = hit.and_then(|i| shown.get(i)) {
            self.period_open(x.chain, &x.instance, x.n);
        }
    }

    pub(super) fn term_title(&self) -> String {
        let h = &self.shell.desk.held.term;
        if matches!(h.at.last(), Some(At::Terms(_))) {
            return t(Key::EvTerms).to_string();
        }
        h.at.last().and_then(|a| h.stands(a.of())).map(|s| named(&s.title)).unwrap_or_else(|| t(Key::QueueColContract).to_string())
    }

    pub(super) fn term_page(&mut self, ui: &mut egui::Ui) {
        let Some(at) = self.shell.desk.held.term.at.last().cloned() else { return };
        let s = match self.stands(at.of()) {
            Ok(s) => s,
            Err(None) => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
            Err(Some(_)) => {
                if let Some(Err(e)) = self.shell.desk.held.term.look(at.of()).cloned() {
                    self.term_absent(ui, at.of(), &e);
                }
                return;
            }
        };
        self.write_banner(ui, at.of().chain, s.gas.as_deref() == Some("0"));
        if !matches!(at, At::Contract(_) | At::Bench(_) | At::Terms(_)) {
            self.suit_banner(ui, &s);
        }
        match &at {
            At::Contract(k) => self.contract_page(ui, k, &s),
            At::Bench(k) => self.bench_page(ui, k, &s),
            At::Terms(k) => self.terms_page(ui, k, &s),
            At::Period(k, n) => self.period_page(ui, k, *n, &s),
            At::Amend(k, seq) => self.amend_page(ui, k, *seq, &s),
            At::Draft(k) => self.amend_draft(ui, k, &s),
        }
    }

    fn suit_banner(&self, ui: &mut egui::Ui, s: &miknah_cli::standing::Standing) {
        use miknah_standard::state::{Who, Word as At};
        let (now, turn, _) = s.word_now(crate::house::deals::party(self.shell.desk.seat()));
        let (word, late) = match now {
            At::AwaitingResponse => (Key::TmSuitRespond, false),
            At::AwaitingFollowUp => (Key::TmSuitFollow, false),
            At::AwaitingRuling => (Key::TmSuitRuling, false),
            At::ResponseOverdue => (Key::TmSuitRespondLate, true),
            At::FollowUpOverdue => (Key::TmSuitFollowLate, true),
            At::RulingOverdue => (Key::TmSuitRulingLate, true),
            _ => return,
        };
        let seat = self.shell.desk.seat().name();
        let verbs: Vec<String> = turn.acts.iter().filter(|a| !matches!(a, miknah_standard::gate::Name::Settle)).flat_map(|a| miknah_cli::contracts::verb_of(*a)).map(|v| format!("{seat}-{v}")).collect();
        let (verbs, until) = (verbs.join(t(Key::ListJoin)), turn.until.map(at_word));
        let said = match (turn.who, until) {
            (Who::Me, Some(u)) => miknah_vault::lang::fill3(Key::TmSuitStep, t(word), &u, &verbs),
            (Who::Me | Who::Anyone, _) if late => fill2(Key::TmSuitStepLate, t(word), &verbs),
            (_, Some(u)) => fill2(Key::TmSuitWait, t(word), &u),
            _ => t(word).to_string(),
        };
        states::banner(ui, states::Banner::Warn, &said, |_| ());
    }

    fn write_banner(&mut self, ui: &mut egui::Ui, chain: u64, no_gas: bool) {
        let name = self.house_chain_name(chain);
        if no_gas {
            states::banner(ui, states::Banner::Warn, &fill1(Key::KNoGas, &name), |_| ());
        } else if self.shell.desk.sh.on(chain).is_some_and(|o| o.failed.is_some()) {
            states::banner(ui, states::Banner::Warn, &fill1(Key::TmNotRead, &name), |_| ());
        }
    }

    pub(super) fn term_sub(&self, s: &miknah_cli::standing::Standing) -> String {
        format!("{} \u{b7} {}", named(&s.title), miknah_cli::book::number_of(s.chain, &s.instance))
    }

    fn period_page(&mut self, ui: &mut egui::Ui, k: &Of, n: u64, s: &miknah_cli::standing::Standing) {
        let (d, l) = (&s.deal, &s.at_now());
        let c = self.term_coin(s);
        let paying = self.shell.desk.seat() == crate::house::shell::Seat::Paying;
        let Some((p, landed)) = crate::house::term::period(s, n) else {
            card::card(ui, |ui| states::empty(ui, Glyph::File, t(Key::PeNone)));
            return;
        };
        let p = miknah_standard::periods::Period { word: crate::house::term::word_at(d, l, &p), ..p };
        let (word, tone) = period_word(p.word);
        let next = miknah_term::pay::next(d, l);
        let mine = paying && next.is_some_and(|x| x.n == n);
        let first = next.filter(|x| paying && x.n < n && matches!(p.word, Word::Open | Word::Overdue));
        let standby = p.standby.unwrap_or(U256::ZERO);
        let total = ladder::plus(&p.dues, &standby);
        let settled = matches!(p.word, Word::Paid | Word::ByClaim | Word::WrittenOff) || p.word == Word::ByDeposit && landed.is_some();
        let _ = card::hero(ui, &fill1(Key::CardPeriodN, &(n + 1).to_string()), &self.term_sub(s), false, &[card::HeroPill { words: t(word).to_string(), tone, live: false }]);
        let when = |x: &Option<miknah_cli::standing::Landed>| x.as_ref().map_or(String::new(), |x| x.at.map_or_else(|| t(Key::SetNotRead).to_string(), at_word));
        let (glyph, tint, head, sub) = match p.word {
            _ if mine => (if p.word == Word::Overdue { Glyph::Warn } else { Glyph::Receipt }, if p.word == Word::Overdue { card::Tint::Warn } else { card::Tint::Blue }, t(word).to_string(), fill2(Key::PePayBefore, &at_word(p.due_at), &dec(&total, &c))),
            _ if first.is_some() => (Glyph::Warn, card::Tint::Warn, fill1(Key::PeFirst, &(first.map_or(0, |x| x.n) + 1).to_string()), fill1(Key::PeBefore, &at_word(p.due_at))),
            Word::ByDeposit if !settled => (Glyph::Warn, card::Tint::Warn, t(Key::PeFromDeposit).to_string(), t(Key::PeAnyCall).to_string()),
            _ if settled => (Glyph::Ok, card::Tint::Ok, t(word).to_string(), when(&landed)),
            Word::Overdue => (Glyph::Warn, card::Tint::Warn, t(word).to_string(), fill1(Key::DuDueAt, &at_word(p.due_at))),
            Word::Future => (Glyph::Receipt, card::Tint::Blue, t(word).to_string(), fill1(Key::DateRangeFrom, &at_word(p.starts))),
            _ => (Glyph::Receipt, card::Tint::Blue, t(word).to_string(), fill1(Key::PeBefore, &at_word(p.due_at))),
        };
        let waits = s.paying == Some(n);
        let live = !waits && !self.shell.tasks.in_flight(crate::task::Kind::Deal);
        let mut go = false;
        card::form(ui, |ui, f| {
            f.summary(ui, glyph, tint, &head, None, &sub, |ui| {
                go = mine && key::show(ui, key::Key::new(t(Key::ActPay), Role::Commit).enabled(live).why(if waits { t(Key::WlFlowWait) } else { "" })).clicked();
            });
        });
        if go {
            self.shell.term_sheet(crate::house::term::Sheet::Pay(k.clone()));
        }
        let ends = if l.status.last_set && n == l.status.last_period { l.status.t_stop } else { u64::try_from(ladder::starts(d, l, n + 1)).unwrap_or(u64::MAX) };
        card::section(ui, t(Key::CardPeriod), "", |ui| {
            card::form(ui, |ui, f| {
                let _ = f.info(ui, t(Key::PeStarts), card::Show::Mono(&at_word(p.starts)));
                let _ = f.info(ui, t(Key::PeEnds), card::Show::Mono(&at_word(ends)));
                let _ = f.info(ui, t(Key::DuDue), card::Show::Mono(&at_word(p.due_at)));
                let _ = f.info(ui, t(Key::TpTiming), card::Show::Text(t(if d.offer().in_advance { Key::TpAdvance } else { Key::TpArrears })));
                if l.status.last_set && n == l.status.last_period {
                    let _ = f.info(ui, t(Key::CardLast), card::Show::Mark(Mark::Ok, t(Key::PeYes)));
                }
            });
        });
        let titles = own_titles(s);
        card::section(ui, t(Key::PeAmount), "", |ui| {
            card::form(ui, |ui, f| {
                let _ = f.info(ui, t(Key::PeBase), card::Show::Mono(&dec(&ladder::base_of(l, n), &c)));
                for u in ladder::own_in(d, l, n) {
                    let name = titles.get(u.item).cloned().flatten().unwrap_or_else(|| t(Key::PeOwnItem).to_string());
                    let name = if u.count > 1 { format!("{name} \u{d7} {}", u.count) } else { name };
                    let _ = f.info(ui, &name, card::Show::Mono(&dec(&u.amount, &c)));
                }
                let _ = f.info(ui, t(Key::CardStandby), card::Show::Mono(&if standby.is_zero() { "\u{2014}".to_string() } else { dec(&standby, &c) }));
                let _ = f.info(ui, t(Key::CardTotal), card::Show::Mono(&dec(&total, &c)));
            });
        });
        let mut copied = None;
        if settled {
            let how = match p.word {
                Word::ByDeposit => Key::PeHowDeposit,
                Word::ByClaim => Key::PeHowClaim,
                Word::WrittenOff => Key::PeHowOff,
                _ => Key::PeHowPaid,
            };
            card::section(ui, t(Key::PeSettled), "", |ui| {
                card::form(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::CandsWay), card::Show::Text(t(how)));
                    let _ = f.info(ui, t(Key::PeTime), card::Show::Mono(&when(&landed)));
                    let _ = f.info(ui, t(Key::OrdersAmount), card::Show::Mono(&dec(&p.short.map_or(total, |x| total.overflowing_sub(&x).0), &c)));
                    if let Some(x) = &p.short {
                        let _ = f.info(ui, t(Key::PeShort), card::Show::Mark(Mark::Warn, &dec(x, &c)));
                    }
                    if let Some(x) = &landed {
                        copied = f.info(ui, t(Key::WlHash), card::Show::CopyAs(&short(&x.tx), &x.tx));
                    }
                });
            });
        }
        let mut rows = vec![(t(Key::PeIndex), kv::Val::Mono(n.to_string())), (t(Key::PeStartTime), kv::Val::Mono(p.starts.to_string())), (t(Key::AcAt), kv::Val::Mono(s.instance.clone()))];
        if let Some(x) = &landed {
            rows.extend([(t(Key::WlHash), kv::Val::Mono(x.tx.clone())), (t(Key::PeBlock), kv::Val::Mono(x.block.to_string()))]);
        }
        self.term_details(ui, "period-details", &rows, landed.as_ref().and_then(|x| miknah_literals::constants::explorer_tx(s.chain, &x.tx)), &mut copied);
        tell_copied(ui.ctx(), copied);
    }

    pub(super) fn term_details(&mut self, ui: &mut egui::Ui, id: &str, rows: &[(&str, kv::Val)], url: Option<String>, copied: &mut Option<String>) {
        let mut out = false;
        card::form(ui, |ui, f| {
            out = url.is_some() && f.go(ui, t(Key::OrdersExplorer), "", true, "").clicked();
            let (detail, widest) = detail_rows_of(ui, rows);
            if let Some(x) = f.details(ui, id, t(Key::SetEvidence), &detail, widest) {
                *copied = Some(x);
            }
        });
        if let Some(u) = url.filter(|_| out) {
            self.open_link(&u);
        }
    }
}

pub(super) fn own_titles(s: &miknah_cli::standing::Standing) -> Vec<Option<String>> {
    use miknah_amend::doc::Form;
    let docs = s.links.iter().filter(|l| l.stage == miknah_term::amend::Stage::Registered);
    let mut out = Vec::new();
    for l in docs {
        let Some(e) = &l.envelope else { return Vec::new() };
        out.extend(e.amendment.items.iter().filter(|i| matches!(i.form, Form::Own { .. })).map(|i| i.title.clone()));
    }
    out
}
