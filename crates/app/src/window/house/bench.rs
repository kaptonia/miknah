use super::cands::day;
use super::dues::named;
use super::paper::*;
use super::*;
use crate::house::deals::judge_name;
use crate::house::term::Of;
use miknah_cands::bound::Bound;
use miknah_cands::view::Detail;
use miknah_cli::standing::Standing;
use miknah_watch::seat;

const WORDS_MAX_H: f32 = 260.0;

struct Who {
    name: Option<String>,
    home: Option<String>,
    note: Option<String>,
}

impl Win {
    pub(super) fn addresses_page(&mut self, ui: &mut egui::Ui) {
        self.addrbook_page(ui);
        let met = self.own_book().map(|b| b.met(&self.shell.desk.book_q)).unwrap_or_default();
        let unread = self.unread_chains();
        if met.is_empty() && unread.is_none() {
            return;
        }
        let mut add = None;
        card::section(ui, t(Key::BookMet), "", |ui| {
            if let Some(line) = &unread {
                states::banner(ui, states::Banner::Warn, line, |_| ());
            }
            if met.is_empty() {
                return;
            }
            card::form(ui, |ui, f| {
                for h in &met {
                    f.key(("met", &h.entry.address));
                    let of = h.orders.first().map(|o| fill1(Key::BookRelated, &o.number)).unwrap_or_default();
                    if f.act(ui, &short(&h.entry.address), &of, key::Key::new(t(Key::BookAdd), Role::Secondary)).clicked() {
                        add = Some(h.entry.address.clone());
                    }
                }
            });
        });
        if let Some(a) = add {
            self.shell.desk.book_bad = None;
            self.shell.desk.book_form = Some(crate::house::addrbook::Form { to: a, ..crate::house::addrbook::Form::of(crate::house::addrbook::Mode::Add, "") });
        }
    }

    fn who(&self, picked: &str, judge: &str, guild: bool) -> Option<Who> {
        let (_, d) = self.shell.desk.held.cands.seen(picked)?.best()?;
        match d.as_ref().ok()? {
            Detail::Guild(g) if guild => {
                let m = g.members.iter().find(|m| m.current.eq_ignore_ascii_case(judge) || m.listed.eq_ignore_ascii_case(judge))?;
                Some(Who { name: m.name.clone(), home: None, note: None })
            }
            Detail::Judge(j) if !guild => Some(Who { name: j.name.clone(), home: j.home.clone(), note: j.note_md.clone() }),
            _ => None,
        }
    }

    pub(super) fn bench_page(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing) {
        let l = s.at_now();
        let guild = s.deal.by_guild();
        let picked = s.deal.picked().clone();
        let chosen = if guild { picked.guild.clone() } else { picked.judge.clone() };
        let label = judge_name(&self.shell, &chosen);
        let judge = seat::shown(&l).map(|j| j.judge.clone());
        self.shell.bench_reads();
        let (word, tone) = match seat::at(&l) {
            seat::At::Accepted => (Key::BnAccepted, PillTone::Ok),
            seat::At::AwaitingAccept => (Key::AcAwaits, PillTone::Warn),
            seat::At::None if l.status.no_judge => (Key::KsNoJudge, PillTone::Grey),
            seat::At::None if l.status.phase == 3 => (Key::KtDone, PillTone::Grey),
            _ => (Key::AcAwaitsDraw, PillTone::Warn),
        };
        let known = judge.as_deref().and_then(|j| self.who(&chosen, j, guild));
        let name = match &judge {
            Some(j) => known.as_ref().and_then(|w| w.name.clone()).filter(|n| guild && !n.trim().is_empty()).unwrap_or_else(|| judge_name(&self.shell, j)),
            None => label.clone(),
        };
        let sub = match (&judge, guild) {
            (Some(_), true) => fill1(Key::BnDrawnBy, &label),
            (Some(_), false) => t(Key::BnThis).to_string(),
            (None, true) => fill1(Key::CaseNotDrawn, &label),
            (None, false) => String::new(),
        };
        let _ = card::hero(ui, &name, &sub, false, &[card::HeroPill { words: t(word).to_string(), tone, live: false }]);
        let labels = [t(Key::CandsTabOverview), t(Key::CandsLaw), t(Key::CandsTabQuotes)];
        let at = self.shell.term().bench_tab;
        if let Some(i) = seg::tabs(ui, "bench-tabs", &labels, at) {
            self.shell.term().bench_tab = i;
        }
        match at {
            0 => self.bench_basics(ui, k.chain, &chosen, &label, judge.as_deref(), guild, known),
            1 => self.bench_law(ui, &chosen, guild, &miknah_standard::order::hex_of(&picked.amanah_hash)),
            _ => self.bench_quote(ui, k, s, &chosen, guild),
        }
    }

    fn bench_basics(&mut self, ui: &mut egui::Ui, chain: u64, chosen: &str, label: &str, judge: Option<&str>, guild: bool, known: Option<Who>) {
        let listed = self.shell.desk.held.cands.rows.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|r| r.iter().any(|r| r.row.address.eq_ignore_ascii_case(chosen)));
        let (mut open, mut link, mut person) = (false, false, false);
        let mail = judge.and_then(|j| self.shell.judge_key(chain, j));
        let home = known.as_ref().and_then(|w| w.home.clone());
        card::section(ui, t(Key::GoodsBasics), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let guild_row = |ui: &mut egui::Ui, f: &mut card::Form| {
                    if listed {
                        f.go(ui, t(Key::CandsGuild), label, true, "").clicked()
                    } else {
                        let _ = f.info(ui, t(Key::CandsGuild), card::Show::Text(label));
                        false
                    }
                };
                let Some(j) = judge else {
                    open = guild && guild_row(ui, f);
                    return f.info(ui, t(Key::PlCands), card::Show::Empty(t(Key::ErrEJUDGENONE)));
                };
                match &known {
                    Some(w) => {
                        let name = named(w.name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or(&short(j)));
                        if listed {
                            person = f.go(ui, t(Key::GoodsName), &name, true, "").clicked();
                        } else {
                            let _ = f.info(ui, t(Key::GoodsName), card::Show::Text(&name));
                        }
                    }
                    None => drop(f.info(ui, t(Key::GoodsName), card::Show::Empty(t(Key::CaseJudgeCardUnread)))),
                }
                let copied = f.info(ui, t(Key::KiJudge), card::Show::CopyAs(&short(j), j));
                if let Some(h) = &home {
                    link = link_row(ui, f, t(Key::CandsHome), h);
                }
                if guild {
                    open |= guild_row(ui, f);
                }
                let shown = mail.as_ref().map(|k| k.as_ref().map(String::as_str).map_err(|w| *w));
                super::evidence_sheets::key_show(ui, f, shown).or(copied)
            });
            tell_copied(ui.ctx(), copied);
        });
        if let Some(n) = known.and_then(|w| w.note).filter(|n| !n.trim().is_empty()) {
            card::section(ui, t(Key::JudgeNote), "", |ui| text_box(ui, "bench-note", &n, WORDS_MAX_H));
        }
        if let Some(h) = home.filter(|_| link) {
            self.open_link(&h);
        }
        if person {
            let member = judge.filter(|_| guild).unwrap_or_default();
            self.bench_directory(chosen, member, None);
        } else if open {
            self.bench_directory(chosen, "", None);
        }
    }

    fn bench_directory(&mut self, chosen: &str, member: &str, quote: Option<(u64, &str)>) {
        self.step(Step::Page, &[("to", crate::house::seam::PAGE_CANDS)]);
        match quote {
            Some((chain, token)) => self.step(Step::CandOpen, &[("a", chosen), ("chain", &chain.to_string()), ("token", token)]),
            None => self.step(Step::CandOpen, &[("a", chosen), ("member", member)]),
        }
    }

    fn bench_law(&mut self, ui: &mut egui::Ui, chosen: &str, guild: bool, bound: &str) {
        let got = self.shell.bench_chosen().and_then(|x| self.shell.desk.held.cands.bound(&x.key()).cloned());
        let reading = self.shell.tasks.in_flight(crate::task::Kind::Cands);
        let title = fill1(Key::BnBound, t(if guild { Key::CandsGuildLaw } else { Key::BnJudgeLaw }));
        let mut rows = vec![(t(Key::BnFingerprint), kv::Val::Mono(bound.to_string()))];
        let none = |ui: &mut egui::Ui, k: Key, raw: &str| states::err_box(ui, "bench-law", t(k), "", t(Key::U3RawError), raw);
        match got {
            Some(Bound::Held(x)) => {
                card::section(ui, &title, "", |ui| text_whole(ui, &x.text));
                rows.extend(x.version.map(|v| (t(Key::Version), kv::Val::Mono(v.to_string()))));
                rows.extend(x.published.map(|p| (t(Key::BnPublished), kv::Val::Text(day(Some(p))))));
            }
            Some(Bound::Missing) => none(ui, if guild { Key::BnLawNoneGuild } else { Key::BnLawNone }, ""),
            Some(Bound::Discarded) => none(ui, Key::BnLawOut, ""),
            None | Some(Bound::Unread(_)) if reading => card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO)),
            None => none(ui, Key::BnLawGone, ""),
            Some(Bound::Unread(why)) => none(ui, Key::BnLawGone, &why),
        }
        rows.push((t(Key::BnBy), kv::Val::Mono(chosen.to_string())));
        details_card(ui, "bench-law-details", &rows);
    }

    fn bench_quote(&mut self, ui: &mut egui::Ui, k: &Of, s: &Standing, chosen: &str, guild: bool) {
        let c = self.term_coin(s);
        let listed = self.shell.desk.held.cands.rows.as_ref().and_then(|r| r.as_ref().ok()).is_some_and(|r| r.iter().any(|r| r.row.address.eq_ignore_ascii_case(chosen)));
        let mut open = false;
        card::section(ui, t(Key::BnQuotesAt), "", |ui| {
            card::form(ui, |ui, f| {
                super::contracts::quote_rows(ui, f, s, &c);
                let word = t(if guild && !miknah_standard::state::spent(&s.live) { Key::CdRedraw } else { Key::CdNoJudgeLeft });
                if listed {
                    open = f.go(ui, t(Key::CdNoJudge), word, true, "").clicked();
                } else {
                    let _ = f.info(ui, t(Key::CdNoJudge), card::Show::Text(word));
                }
            });
        });
        details_card(ui, "bench-quote-details", &[(t(Key::BnQuoteHash), kv::Val::Mono(miknah_standard::order::hex_of(&s.deal.picked().quote_hash)))]);
        if open {
            self.bench_directory(chosen, "", Some((k.chain, &s.deal.offer().token)));
        }
    }
}
