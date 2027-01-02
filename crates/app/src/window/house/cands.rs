use super::card_sheets::Card;
use super::paper::*;
use super::*;
use crate::house::cands::{absent_words, law_word, state_word, At};
use miknah_cands::judge::{Attempt, JudgeView, Undecided, RESIGNATION};
use miknah_cands::guild::GuildView;
use miknah_cands::lapse::{Case, Outcome};
use miknah_cands::quote::Row as QuoteRow;
use miknah_cands::state::State;
use miknah_cands::table::{pointer_of, Row};
use miknah_cands::view::{Detail, Seen};

const WORDS_MAX_H: f32 = 260.0;
const EXAMPLE: u64 = 1_000;

pub(in crate::window) fn state_tone(s: State) -> PillTone {
    match s {
        State::Unread | State::Paused | State::NoGuildLane | State::NoQuote => PillTone::Grey,
        State::Malformed | State::Unreachable | State::Failed | State::Closed | State::NoCovenant => PillTone::Bad,
        State::HandedOn | State::NeedsResign | State::WindowShort | State::Undecided => PillTone::Warn,
        State::Selectable => PillTone::Ok,
    }
}

fn is_guild(kind: &str) -> bool {
    kind == miknah_cands::table::Side::Guild.word()
}

pub(super) fn day(at: Option<u64>) -> String {
    at.map(miknah_contracts::when::day).unwrap_or_default()
}

fn attempts_line(a: &[Attempt]) -> String {
    a.iter().map(|x| format!("{} \u{b7} {}", x.to, fill1(Key::CandsAtBlock, &x.block.to_string()))).collect::<Vec<_>>().join("\n")
}

fn members_word(n: usize) -> String {
    fill1(Key::CdMembersN, &n.to_string())
}

impl Win {
    pub(super) fn cands_keys(&mut self, ui: &mut egui::Ui) {
        let guild = self.shell.cands().guild;
        let live = self.shell.write_why(crate::house::shell::Write::Local).is_none();
        let word = t(if guild { Key::CandsAddGuild } else { Key::CandsAddJudge });
        if key::key(ui, word, Role::Primary, live).clicked() {
            self.card_open(Some(Card::CandAdd { guild, at: String::new(), label: String::new() }));
        }
        let cells = [seg::Cell { text: t(Key::CdJudges), count: None }, seg::Cell { text: t(Key::CdGuilds), count: None }];
        if let Some(i) = seg::seg(ui, "cands-seg", &cells, usize::from(guild)) {
            self.shell.cands().guild = i == 1;
            self.shell.desk.rows_gen += 1;
        }
    }

    fn cand_sub(&self, seen: Option<&Seen>, row: &Row) -> String {
        let h = &self.shell.desk.held.cands;
        let guild = is_guild(&row.row.kind);
        let mut parts = Vec::new();
        parts.extend(h.from.iter().any(|(a, _)| *a == row.row.address).then(|| t(Key::CdFromOffer).to_string()));
        parts.extend(row.flaw.clone());
        match seen.and_then(Seen::best).map(|(_, g)| g) {
            None => {}
            Some(Err(a)) => parts.push(absent_words(a, guild).1),
            Some(Ok(d)) => {
                parts.push(match d {
                    Detail::Judge(j) => format!("{} \u{b7} {}", law_word(d), t(if j.accepting { Key::CandsAccepting } else { Key::CandsClosedPill })),
                    Detail::Guild(g) => format!("{} \u{b7} {}", members_word(g.members.len()), t(Key::GoodsGuildPool)),
                });
                parts.extend((!d.current().eq_ignore_ascii_case(&row.row.address)).then(|| fill1(Key::CandsMovedTo, &short(d.current()))));
            }
        }
        let owing = h.owing(&row.row.address);
        parts.extend((!owing.is_empty()).then(|| fill1(Key::CdStale, &owing.join(t(Key::ListJoin)))));
        parts.join(" \u{b7} ")
    }

    pub(super) fn cands_page(&mut self, ui: &mut egui::Ui) {
        let rows = match self.shell.cands().rows.clone() {
            Some(Ok(rows)) => rows,
            Some(Err(s)) => {
                states::err_box(ui, "cands", t(Key::CandsTableFailed), t(Key::CdListBadNext), t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
        };
        let h = self.shell.desk.held.cands.clone();
        if let Some(Err(s)) = &h.book {
            states::err_box(ui, "cands-read", &crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
        }
        let mine: Vec<&Row> = rows.iter().filter(|r| is_guild(&r.row.kind) == h.guild).collect();
        let cols = [table::col(t(if h.guild { Key::CandsGuild } else { Key::PlCands }), table::Col::Fr(1.0)), table::col(t(Key::SetZkState), table::Col::Auto { min: 150.0, max: 280.0 }), table::CHEV];
        let make = |i: usize| {
            let r = mine[i];
            let s = h.state(&r.row.address);
            let sub = self.cand_sub(h.seen(&r.row.address), r);
            let two = if sub.is_empty() { short(&r.row.address) } else { format!("{} \u{b7} {sub}", short(&r.row.address)) };
            table::Row { cells: vec![table::Cell::Two(r.row.label.clone(), two), table::Cell::Pill(t(state_word(s)).to_string(), state_tone(s)), table::Cell::Chev], click: true, gone: false, on: false }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, if h.guild { "guild" } else { "judge" });
        let hit = table::table_with(ui, "cands", table::Spec::new(&cols, generation).head(true).empty(t(Key::HomeNone)), mine.len(), make).clicked;
        if let Some(r) = hit.and_then(|i| mine.get(i)) {
            let a = r.row.address.clone();
            self.step(Step::CandOpen, &[("a", &a)]);
        }
    }

    pub(super) fn cand_title(&self) -> String {
        let h = &self.shell.desk.held.cands;
        let Some(at) = &h.open else { return t(Key::NavCands).to_string() };
        let label = h.rows.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.iter().find(|r| r.row.address.eq_ignore_ascii_case(&at.address))).map(|r| r.row.label.clone());
        match self.member_of(at) {
            Some((name, _)) => name,
            None => label.unwrap_or_else(|| t(Key::NavCands).to_string()),
        }
    }

    fn cand_hero(&mut self, ui: &mut egui::Ui, title: &str, sub: &str, pills: &[card::HeroPill]) {
        let reading = self.shell.tasks.in_flight(crate::task::Kind::Cands);
        let phase = if reading { Phase::Busy { frac: None } } else { Phase::Idle };
        let mut read = false;
        Self::hero_beside(ui, title, sub, &[], |ui| {
            read = key::show(ui, key::Key::new(t(Key::LeftRefresh), Role::Secondary).enabled(!reading).phase(phase)).clicked();
            for p in pills {
                let size = egui::vec2(mark::pill_w(ui, &p.words, false), tk::KEY_H);
                ui.allocate_ui_with_layout(size, egui::Layout::left_to_right(egui::Align::Center), |ui| mark::pill(ui, &p.words, p.tone));
            }
        });
        if read {
            self.step(Step::CandsRead, &[("told", "true")]);
        }
    }

    fn member_of(&self, at: &At) -> Option<(String, miknah_cands::guild::Member)> {
        if at.member.is_empty() {
            return None;
        }
        let (_, Ok(Detail::Guild(g))) = self.shell.desk.held.cands.seen(&at.address)?.best()? else { return None };
        let m = g.members.iter().find(|m| m.current.eq_ignore_ascii_case(&at.member))?;
        Some((m.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| short(&m.current)), m.clone()))
    }

    pub(super) fn cand_page(&mut self, ui: &mut egui::Ui) {
        let h = self.shell.desk.held.cands.clone();
        let Some(at) = h.open.clone() else { return };
        let Some(row) = h.rows.as_ref().and_then(|r| r.as_ref().ok()).and_then(|r| r.iter().find(|r| r.row.address.eq_ignore_ascii_case(&at.address))).cloned() else {
            card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Scale), t(Key::CandsRemoved)));
            return;
        };
        if let Some((name, m)) = self.member_of(&at) {
            self.member_page(ui, &name, &m);
            return;
        }
        let guild = is_guild(&row.row.kind);
        let kind = t(if guild { Key::CandsGuild } else { Key::PlCands });
        let s = h.state(&row.row.address);
        let pill = |s: State| card::HeroPill { words: t(state_word(s)).to_string(), tone: state_tone(s), live: false };
        let Some((chain, got)) = h.seen(&row.row.address).and_then(|x| x.best().cloned()) else {
            self.cand_hero(ui, &row.row.label, kind, &[pill(State::Unread)]);
            if self.shell.tasks.in_flight(crate::task::Kind::Cands) {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
            }
            self.cand_tail(ui, &row, false);
            return;
        };
        let d = match got {
            Ok(d) => d,
            Err(a) => {
                let (word, say) = absent_words(&a, guild);
                let handed = matches!(a, miknah_cands::fault::Absent::Succeeded { .. });
                card::hero(ui, &row.row.label, kind, false, &[card::HeroPill { words: word.clone(), tone: if handed { PillTone::Warn } else { PillTone::Bad }, live: false }]);
                let raw = format!("{} \u{b7} {}", a.name(), a.detail());
                states::err_box(ui, "cand-absent", if handed { &say } else { &word }, t(if handed { Key::CdHandedNext } else { Key::CandsAbsentNext }), t(Key::U3RawError), &format!("{say}\n{raw}"));
                let at = if guild { pointer_of(chain, &row.row.address) } else { row.row.address.clone() };
                let mut rows = vec![(t(if guild { Key::CandsPointer } else { Key::Address }), kv::Val::Mono(at))];
                if let miknah_cands::fault::Absent::Succeeded { to, block } = &a {
                    rows.push((t(Key::CandsSuccessor), kv::Val::Mono(format!("{to} \u{b7} {}", fill1(Key::CandsAtBlock, &block.to_string())))));
                }
                details_card(ui, "cand-absent-raw", &rows);
                self.cand_tail(ui, &row, true);
                return;
            }
        };
        if let Some((on, token)) = &at.quote {
            self.lapse_page(ui, &row, guild, *on, token);
            return;
        }
        let (sub, head) = match &d {
            Detail::Judge(j) => (format!("{kind} \u{b7} {}", law_word(&d)), if j.accepting { card::HeroPill { words: t(Key::CandsAccepting).into(), tone: PillTone::Ok, live: false } } else { card::HeroPill { words: t(Key::CandsPaused).into(), tone: PillTone::Grey, live: false } }),
            Detail::Guild(g) => (format!("{kind} \u{b7} {}", members_word(g.members.len())), pill(s)),
        };
        self.cand_hero(ui, &row.row.label, &sub, &[head]);
        let labels = [t(Key::CandsTabOverview), t(Key::CandsLaw), t(Key::CandsTabQuotes), t(if guild { Key::CandsTabMembers } else { Key::CandsTabRecords })];
        if let Some(i) = seg::tabs(ui, "cand-tabs", &labels, h.tab) {
            self.shell.cands().tab = i;
        }
        match (h.tab, &d) {
            (0, _) => {
                self.cand_basics(ui, &row, &d, h.seen(&row.row.address));
                self.cand_tail(ui, &row, false);
            }
            (1, _) => cand_law(ui, &d),
            (2, _) => {
                let quotes: Vec<QuoteRow> = h.seen(&row.row.address).map(|x| x.quotes().cloned().collect()).unwrap_or_default();
                self.cand_quotes(ui, &row, guild, &quotes);
            }
            (_, Detail::Judge(j)) => cand_records(ui, j),
            (_, Detail::Guild(g)) => self.cand_members(ui, &row, g),
        }
    }

    fn cand_tail(&mut self, ui: &mut egui::Ui, row: &Row, renames: bool) {
        if self.shell.desk.held.cands.from.iter().any(|(a, _)| *a == row.row.address) {
            return;
        }
        let (mut rename, mut remove) = (false, false);
        card::form(ui, |ui, f| {
            rename = renames && f.go(ui, t(Key::CandsRename), "", true, "").clicked();
            remove = f.danger(ui, t(Key::CandsRemoveDots)).clicked();
        });
        if rename {
            self.card_open(Some(Card::CandName { address: row.row.address.clone(), label: row.row.label.clone() }));
        }
        if remove {
            let used = self.cand_used(&row.row.address);
            self.card_open(Some(Card::CandDel { address: row.row.address.clone(), label: row.row.label.clone(), used }));
        }
    }

    fn cand_used(&self, address: &str) -> usize {
        let (data, me, seat, now) = (self.shell.desk.data.clone(), self.shell.desk.addr.clone(), self.shell.desk.seat(), self.shell.desk.pace_now());
        let Ok(session) = self.shell.desk.session.fork() else { return 0 };
        crate::house::refresh::ctx_of(session, &data, &me, seat, now).ok().and_then(|c| miknah_cli::cands::used(&c, address).ok()).unwrap_or_default()
    }

    fn cand_basics(&mut self, ui: &mut egui::Ui, row: &Row, d: &Detail, seen: Option<&Seen>) {
        let nets: Vec<String> = seen.map(|x| x.on.iter().filter(|(_, g)| g.is_ok()).map(|(ch, _)| self.house_chain_name(*ch)).collect()).unwrap_or_default();
        let (name, home) = match d {
            Detail::Judge(j) => (&j.name, &j.home),
            Detail::Guild(g) => (&g.name, &g.home),
        };
        let (mut rename, mut link, mut add) = (false, false, JudgePress::default());
        let who = d.current().to_ascii_lowercase();
        let audit = self.shell.desk.held.cands.audits.get(&row.row.address.to_ascii_lowercase()).cloned();
        let auditing = self.shell.tasks.in_flight(crate::task::Kind::Audit);
        if matches!(d, Detail::Judge(_)) && audit.is_none() && !auditing && seen.is_some() {
            self.shell.cand_audit(&row.row.address, false);
        }
        let _ = who;
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                rename = f.go(ui, t(Key::IdLabel), &row.row.label, true, "").clicked();
                let _ = f.info(ui, t(Key::GoodsName), card::Show::Text(name.as_deref().unwrap_or("\u{b7}")));
                let mut copied = f.info(ui, t(Key::Address), card::Show::Short(d.current()));
                if let Some(h) = home {
                    link = link_row(ui, f, t(Key::CandsHome), h);
                }
                if !nets.is_empty() {
                    let _ = f.line(ui, None, t(Key::CandsPractice), "", false, false, c(C::Ink), |ui| {
                        for n in nets.iter().rev() {
                            mark::pill(ui, n, PillTone::Grey);
                        }
                    });
                }
                match d {
                    Detail::Judge(j) => add = judge_rows(ui, f, j, d, &|ch| self.house_chain_name(ch), audit.as_ref(), auditing),
                    Detail::Guild(g) => {
                        let _ = f.info(ui, t(Key::CandsWay), card::Show::Text(t(Key::CandsPoolWay)));
                        let _ = f.info(ui, t(Key::CandsPanel), card::Show::Text(&members_word(g.members.len())));
                        match &g.covenant {
                            Some(c) => {
                                let v = c.version.map_or_else(|| t(Key::CandsUnreadNoVersion).to_string(), |v| fill1(Key::CandsVersion, &v.to_string()));
                                let _ = f.info(ui, t(Key::CandsGuildLaw), card::Show::Text(&format!("{v} \u{b7} {}", fill1(Key::CandsPublished, &day(g.published)))));
                            }
                            None => drop(f.info(ui, t(Key::CandsGuildLaw), card::Show::Empty(t(Key::CandsNoGuildLaw)))),
                        }
                        let rows = [(t(Key::CandsPointer), kv::Val::Mono(g.pointer.clone()))];
                        let (detail, widest) = detail_rows_of(ui, &rows);
                        copied = f.details(ui, "cand-guild-raw", t(Key::SetEvidence), &detail, widest).or(copied);
                    }
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        cand_walk(ui, row, d);
        let (note, beyond) = match d {
            Detail::Judge(j) => (&j.note_md, &j.beyond),
            Detail::Guild(g) => (&g.note_md, &g.beyond),
        };
        if let Some(n) = note.as_ref().filter(|n| !n.trim().is_empty()) {
            card::section(ui, t(if matches!(d, Detail::Judge(_)) { Key::JudgeNote } else { Key::CandsGuildWords }), "", |ui| text_box(ui, "cand-note", n, WORDS_MAX_H));
        }
        if !beyond.is_empty() {
            let refs: Vec<(&str, kv::Val)> = beyond.iter().map(|(k, v)| (k.as_str(), kv::Val::Mono(v.clone()))).collect();
            card::section(ui, t(Key::CandsBeyond), "", |ui| details_list(ui, "cand-beyond", &refs));
        }
        let owing = self.shell.desk.held.cands.owing(&row.row.address);
        let mut offers = false;
        if !owing.is_empty() {
            offers = states::banner(ui, states::Banner::Warn, &fill1(Key::CdStale, &owing.join(t(Key::ListJoin))), |ui| key::key(ui, t(Key::CdViewOffers), Role::Secondary, true).clicked());
        }
        if rename {
            self.card_open(Some(Card::CandName { address: row.row.address.clone(), label: row.row.label.clone() }));
        }
        if let Some(h) = home.as_ref().filter(|_| link) {
            self.open_link(h);
        }
        tell_copied(ui.ctx(), add.copied.take());
        if add.audit {
            self.step(Step::CandAudit, &[("a", &row.row.address)]);
        }
        if add.chain.is_some() {
            self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS), ("section", "network")]);
        }
        if offers {
            self.shell.papers().seg = 1;
            self.step(Step::Page, &[("to", crate::house::seam::PAGE_PAPERS)]);
        }
    }

    fn cand_quotes(&mut self, ui: &mut egui::Ui, row: &Row, guild: bool, quotes: &[QuoteRow]) {
        if quotes.is_empty() {
            card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Scale), t(Key::CandsNoQuote)));
            return;
        }
        let mut open = None;
        for q in quotes {
            let coin = self.coin(q.chain, &q.token);
            let title = format!("{} \u{b7} {}", coin.0, self.house_chain_name(q.chain));
            let x = match &q.quote {
                Ok(x) => x,
                Err(e) => {
                    states::err_box(ui, &format!("quote-{}-{}", q.chain, q.token), t(Key::CandsQuoteBad), "", t(Key::U3RawError), e);
                    continue;
                }
            };
            let unit = coin.1.map(|d| miknah_literals::units::units_of(&EXAMPLE.to_string(), d).unwrap_or_default()).and_then(|r| miknah_terms::u256::U256::from_dec(&r));
            let foot = unit.as_ref().map(|u| fill1(Key::CandsQExampleAt, &amount(&u.to_dec(), &coin))).unwrap_or_default();
            card::section(ui, &title, &foot, |ui| {
                card::form(ui, |ui, f| {
                    let with = |head: String, eg: Option<miknah_terms::u256::U256>| eg.map_or(head.clone(), |e| format!("{head} \u{b7} {} {}", t(Key::CandsQExample), amount(&e.to_dec(), &coin)));
                    let standby = unit.as_ref().and_then(|u| miknah_terms::fee::premium_on(x, u).ok());
                    let _ = f.info(ui, t(Key::CardStandby), card::Show::Text(&with(fill1(Key::CdStandbyOf, &percent(x.premium_bps)), standby)));
                    let _ = f.info(ui, t(Key::OrdersKvLf), card::Show::Text(&with(fee_formula(x, q.chain, &self.shell.desk.data), unit.as_ref().filter(|_| x.direct()).map(|u| miknah_terms::fee::litigation(x, u)))));
                    let _ = f.info(ui, t(Key::LapseOfferWindowName), card::Show::Text(&lasts(x.offer_window)));
                    let _ = f.info(ui, t(Key::CandsQRuling), card::Show::Text(&lasts(x.ruling_window)));
                    f.key(("lapse", q.chain, &q.token));
                    if f.go(ui, t(Key::CdNoJudge), t(if guild { Key::CdRedraw } else { Key::CdNoJudgeLeft }), true, "").clicked() {
                        open = Some((q.chain, q.token.clone()));
                    }
                    let cap = if x.amount_cap.to_dec() == "0" { t(Key::CdNoLimit).to_string() } else { amount(&x.amount_cap.to_dec(), &coin) };
                    let _ = f.info(ui, t(Key::CdCap), card::Show::Text(&cap));
                    let takes = if x.auto_accept { t(Key::CdAuto).to_string() } else { fill1(Key::CdAnswersIn, &lasts(x.offer_window)) };
                    let _ = f.info(ui, t(Key::CandsQAccept), card::Show::Text(&takes));
                });
            });
        }
        if let Some((chain, token)) = open {
            self.step(Step::CandOpen, &[("a", &row.row.address), ("chain", &chain.to_string()), ("token", &token)]);
        }
    }

    fn cand_members(&mut self, ui: &mut egui::Ui, row: &Row, g: &GuildView) {
        let make = |i: usize| {
            let m = &g.members[i];
            let at = if m.current.eq_ignore_ascii_case(&m.listed) { m.listed.clone() } else { format!("{} \u{2192} {}", m.listed, m.current) };
            let text = m.name.as_ref().filter(|n| !n.trim().is_empty()).map_or(at.clone(), |n| format!("{n} \u{b7} {at}"));
            table::Row { cells: vec![table::Cell::Text(text), table::Cell::Chev], click: true, gone: false, on: false }
        };
        let cols = [table::col("", miknah_ui::house::REST), table::CHEV];
        let hit = table::table_with(ui, "guild-members", table::Spec::new(&cols, self.shell.desk.rows_gen), g.members.len(), make).clicked;
        if let Some(m) = hit.and_then(|i| g.members.get(i)) {
            self.step(Step::CandOpen, &[("a", &row.row.address), ("member", &m.current)]);
        }
    }

    fn member_page(&mut self, ui: &mut egui::Ui, name: &str, m: &miknah_cands::guild::Member) {
        card::hero(ui, name, t(Key::PlCands), false, &[]);
        let mut link = false;
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let _ = f.info(ui, t(Key::GoodsName), card::Show::Text(m.name.as_deref().unwrap_or("\u{b7}")));
                let copied = f.info(ui, t(Key::Address), card::Show::Short(&m.current));
                if let Some(h) = &m.home {
                    link = link_row(ui, f, t(Key::CandsHome), h);
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        let mut rows = Vec::new();
        if !m.current.eq_ignore_ascii_case(&m.listed) {
            rows.push((t(Key::CandsTrail), kv::Val::Mono(format!("{}\n{}", m.listed, m.current))));
        }
        if !m.attempts.is_empty() {
            rows.push((t(Key::CandsAttempts), kv::Val::Mono(attempts_line(&m.attempts))));
        }
        if !rows.is_empty() {
            card::section(ui, t(Key::CandsTrail), "", |ui| details_list(ui, "member-trail", &rows));
        }
        if let Some(n) = m.note_md.as_ref().filter(|n| !n.trim().is_empty()) {
            card::section(ui, t(Key::JudgeNote), "", |ui| text_box(ui, "member-note", n, WORDS_MAX_H));
        }
        if let Some(h) = m.home.as_ref().filter(|_| link) {
            self.open_link(h);
        }
    }

    fn lapse_page(&mut self, ui: &mut egui::Ui, row: &Row, guild: bool, chain: u64, token: &str) {
        let title = format!("{} \u{b7} {}", t(if guild { Key::CandsGuild } else { Key::PlCands }), row.row.label);
        card::hero(ui, &title, t(Key::CdNoJudge), false, &[]);
        let quotes = self.shell.desk.held.cands.seen(&row.row.address).map(|x| x.quotes().cloned().collect::<Vec<_>>()).unwrap_or_default();
        let Some(q) = quotes.into_iter().find(|q| q.chain == chain && q.token.eq_ignore_ascii_case(token)).and_then(|q| q.quote.ok()) else {
            card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Scale), t(Key::CandsNoQuote)));
            return;
        };
        let members = self.shell.desk.held.cands.seen(&row.row.address).and_then(|x| x.here(chain)).and_then(|g| g.as_ref().ok()).map_or(0, |d| if let miknah_cands::view::Detail::Guild(g) = d { g.panel.as_ref().map_or(0, |p| p.members.len()) } else { 0 });
        let word = |o: Outcome| t(match o {
            Outcome::Void => Key::CdVoided,
            Outcome::Redraw => Key::CdRedraw,
            Outcome::Stopped => Key::CdTermStops,
            Outcome::DefaultRung => Key::CdDefaultRung,
        });
        card::section(ui, t(Key::CdCases), "", |ui| {
            card::form(ui, |ui, f| {
                for k in Case::ALL {
                    let (head, sub) = match k {
                        Case::NotAccepted => (fill1(Key::CdCaseOffer, &lasts(q.offer_window)), t(if guild { Key::CdCaseOfferGuild } else { Key::CdCaseOfferJudge })),
                        Case::Resigned => (t(Key::CdCaseResign).to_string(), t(if guild { Key::CdCaseResignGuild } else { Key::CdDefaultClose })),
                        Case::NoRuling => (fill1(Key::CdCaseSilent, &lasts(q.ruling_window)), t(if guild { Key::CdNextHears } else { Key::CdDefaultClose })),
                        Case::Exhausted => (t(Key::CdCaseDry).to_string(), t(Key::CdDefaultClose)),
                        Case::FiledAlone => (t(Key::CdCaseAlone).to_string(), t(Key::CdCaseAloneSay)),
                    };
                    if k == Case::FiledAlone && members > 0 {
                        let say = fill1(if q.auto_accept { Key::HnLongestAuto } else { Key::HnLongestHand }, &members.to_string());
                        let _ = f.line(ui, None, t(Key::HnLongestRow), &say, false, false, c(C::Ink), |ui| paint::text(ui, &lasts(super::docs::longest(&q, members)), Type::Note, c(C::Ink2)));
                    }
                    let _ = f.line(ui, None, &head, sub, false, false, c(C::Ink), |ui| paint::text(ui, word(k.outcome(guild)), Type::Note, c(C::Ink2)));
                }
            });
        });
        details_card(ui, "lapse-raw", &[("offerWindow", kv::Val::Mono(q.offer_window.to_string())), ("rulingWindow", kv::Val::Mono(q.ruling_window.to_string()))]);
    }
}

#[derive(Default)]
struct JudgePress {
    chain: Option<u64>,
    audit: bool,
    copied: Option<String>,
}

fn audit_word(label: &str) -> &'static str {
    t(match label {
        "COMPLETE" => Key::AuditComplete,
        "GAPS" => Key::AuGaps,
        "UNPROVEN" | "UNAVAILABLE" => Key::AuUnproven,
        "BROKEN_CHAIN" => Key::AuBroken,
        _ => Key::AuNone,
    })
}

fn audit_line(a: Option<&crate::house::cands::Audit>, running: bool, head: &str) -> String {
    let Some(a) = a.filter(|a| a.pressed) else { return head.to_string() };
    let said = match &a.got {
        None if running => t(Key::AuditRunning).to_string(),
        None => return head.to_string(),
        Some(Err(s)) => fill1(Key::AuFailed, &crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail)),
        Some(Ok(x)) => {
            let counts = crate::lang::filln(Key::AuCounts, &[audit_word(&x.label), &x.entries.to_string(), &x.discarded.to_string(), &x.unchecked.to_string()]);
            let word = if x.unread.is_empty() { counts } else { format!("{counts} \u{b7} {}", fill1(Key::AuUnread, &x.unread.iter().map(u64::to_string).collect::<Vec<_>>().join(t(Key::ListJoin)))) };
            match x.reached.iter().map(|(_, b)| *b).max() {
                Some(b) => format!("{word} \u{b7} {}", fill1(Key::AuReached, &b.to_string())),
                None => word,
            }
        }
    };
    format!("{head} \u{b7} {said}")
}

fn judge_rows(ui: &mut egui::Ui, f: &mut card::Form, j: &JudgeView, d: &Detail, chain: &dyn Fn(u64) -> String, audit: Option<&crate::house::cands::Audit>, auditing: bool) -> JudgePress {
    let mut press = JudgePress::default();
    let law = match (j.law(), j.version) {
        (Ok(()), Some(v)) => fill1(Key::CandsVersion, &v.to_string()),
        _ => law_word(d),
    };
    let _ = f.info(ui, t(Key::CandsLaw), card::Show::Text(&format!("{law} \u{b7} {}", fill1(Key::CandsPublished, &day(j.published)))));
    let _ = f.info(ui, t(Key::CandsAccept), card::Show::Text(t(if j.accepting { Key::CandsAccepting } else { Key::CandsPaused })));
    let key = audit.and_then(|a| a.got.as_ref()).map(|g| match g {
        Ok(x) => x.key.as_ref().map(|b| b.recipient().to_string()).map_err(|(no, _)| no.word()),
        Err(_) => Err(miknah_claims::recipient::No::Unread.word()),
    });
    press.copied = super::evidence_sheets::key_show(ui, f, key.as_ref().map(|k| k.as_ref().map(String::as_str).map_err(|w| *w)));
    let list = |ch: &[u64]| ch.iter().map(|x| chain(*x)).collect::<Vec<_>>().join(t(Key::ListJoin));
    let of = |u: &Undecided| match u {
        Undecided::Unadded(v) => format!("{} \u{b7} {}", t(Key::CdFirstUnread), list(v)),
        Undecided::Unread(v) => format!("{} \u{b7} {}", t(Key::CdChainUnread), list(v)),
        Undecided::Unproved(n) => fill1(Key::CdUnproved, &n.to_string()),
        Undecided::Stopped(n) => fill1(Key::CdStopped, &n.to_string()),
        Undecided::Absent => t(Key::CdNotInLedger).to_string(),
    };
    let stands = match &j.ledger {
        Err(e) => format!("{} \u{b7} {e}", t(Key::CandsAvailBad)),
        Ok(l) if l.broken => t(Key::ErrEACTLEDGERBROKEN).to_string(),
        Ok(l) if l.guild_track => t(Key::ErrEACTGUILDTRACK).to_string(),
        Ok(l) => match (&l.undecided, j.law()) {
            (Some(u), _) => format!("{} \u{b7} {}", t(Key::LedgerUndecided), of(u)),
            (None, Ok(())) => t(Key::CandsAvailOk).to_string(),
            (None, Err(u)) => format!("{} \u{b7} {}", t(Key::CandsAvailBad), crate::house::cands::unread_word(&u)),
        },
    };
    f.key("ledger");
    press.audit = f.act(ui, t(Key::CandsLedger), &audit_line(audit, auditing, &stands), key::Key::new(t(Key::AuditKey), Role::Secondary).enabled(!auditing)).clicked();
    for ch in j.ledger.as_ref().map(|l| l.unadded.clone()).unwrap_or_default() {
        let name = chain(ch);
        f.key(("unadded", ch));
        if f.act(ui, t(Key::CdFirstUnread), &format!("{name} \u{b7} {}", fill1(Key::ChainNumbered, &ch.to_string())), key::Key::new(&fill1(Key::LedgerAddChain, &name), Role::Secondary)).clicked() {
            press.chain = Some(ch);
        }
    }
    let latest = match &j.records {
        Err(_) => t(Key::CandsRecordsDown).to_string(),
        Ok(v) => v.last().map_or_else(|| t(Key::BoRecordNone).to_string(), |r| format!("{} \u{b7} {}", day(r.at), record_word(r.kind))),
    };
    let _ = f.info(ui, t(Key::CandsLatest), card::Show::Text(&latest));
    press
}

fn record_word(kind: &str) -> &'static str {
    t(if kind == RESIGNATION { Key::CdResigned } else { Key::CdRuling })
}

fn cand_walk(ui: &mut egui::Ui, row: &Row, d: &Detail) {
    let Detail::Judge(j) = d else { return };
    let mut rows = Vec::new();
    if !j.trail.is_empty() {
        let mut hops = vec![row.row.address.clone()];
        for a in j.trail.iter().chain([&j.address]) {
            if !hops.iter().any(|h| h.eq_ignore_ascii_case(a)) {
                hops.push(a.clone());
            }
        }
        rows.push((t(Key::CandsTrail), kv::Val::Mono(hops.join("\n"))));
    }
    if !j.attempts.is_empty() {
        rows.push((t(Key::CandsAttempts), kv::Val::Mono(attempts_line(&j.attempts))));
    }
    if !rows.is_empty() {
        card::section(ui, t(Key::CandsTrail), "", |ui| details_list(ui, "judge-trail", &rows));
    }
}

fn cand_law(ui: &mut egui::Ui, d: &Detail) {
    let none = |ui: &mut egui::Ui, k: Key| card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Scale), t(k)));
    match d {
        Detail::Judge(j) => match &j.text {
            Some(x) => {
                card::section(ui, &law_word(d), "", |ui| text_whole(ui, x));
                details_card(ui, "judge-law-raw", &[("amanahHash", kv::Val::Mono(j.amanah.clone()))]);
            }
            None => none(ui, Key::CandsNoLawText),
        },
        Detail::Guild(g) => match &g.covenant {
            None => none(ui, Key::CandsNoGuildLaw),
            Some(x) => {
                match &x.text {
                    Ok(body) => card::section(ui, &x.version.map_or_else(|| t(Key::CandsGuildLaw).to_string(), |v| format!("{} v{v}", t(Key::CandsGuildLaw))), "", |ui| text_whole(ui, body)),
                    Err(e) => states::err_box(ui, "guild-law", t(Key::CandsLawDown), "", t(Key::U3RawError), e),
                }
                details_card(ui, "guild-law-raw", &[("sha256", kv::Val::Mono(x.sha256.clone()))]);
            }
        },
    }
}

fn cand_records(ui: &mut egui::Ui, j: &JudgeView) {
    match &j.records {
        Err(e) => states::err_box(ui, "cand-records", t(Key::CandsRecordsDown), "", t(Key::U3RawError), e),
        Ok(v) if v.is_empty() => card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Scale), t(Key::BoRecordNone))),
        Ok(v) => card::form(ui, |ui, f| {
            for r in v.iter().rev() {
                f.key(("record", &r.tx, r.kind));
                let _ = f.info(ui, &day(r.at), card::Show::Text(&format!("{} \u{b7} {}", short(&r.instance), record_word(r.kind))));
            }
        }),
    }
}
