use super::card_sheets::{is_address, Card, Go};
use super::docs::at_word;
use super::paper::*;
use super::*;
use crate::house::company::{item_key, Done, Told};

fn spell(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    let zh = crate::lang::lang() == crate::lang::Lang::Zh;
    let part = |n: u64, zh_unit: &str, en_unit: &str| (n > 0).then(|| if zh { format!("{n} {zh_unit}") } else { format!("{n} {en_unit}") });
    let all: Vec<String> = [part(d, "天", "d"), part(h, "小时", "h"), part(m, "分钟", "min")].into_iter().flatten().take(2).collect();
    match all.is_empty() {
        true if zh => format!("{secs} 秒"),
        true => format!("{secs} s"),
        false => all.join(" "),
    }
}

impl Win {
    pub(super) fn co(&self, chain: u64) -> bool {
        self.shell.acts_for(Some(chain))
    }

    pub(super) fn co_word<'a>(&self, by: bool, word: &'a str) -> &'a str {
        if by { t(Key::CoExport) } else { word }
    }

    fn co_told(&self, chain: u64) -> Option<Result<Told, crate::house::parts::Said>> {
        self.shell.desk.held.company.seen.as_ref()?.iter().find(|s| s.chain == chain).map(|s| s.got.clone())
    }

    fn co_chains(&self) -> Vec<u64> {
        miknah_vault::chains::trade_chains(&self.shell.settings)
    }

    pub(super) fn set_company(&mut self, ui: &mut egui::Ui) {
        if self.shell.ours().is_none() {
            return;
        }
        let m = self.shell.mode();
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Settings) || self.shell.tasks.in_flight(crate::task::Kind::Company);
        if self.shell.company().owed && !busy {
            self.shell.company_look(false);
        }
        let live = self.shell.unlocked();
        let home = m.at.first().map(|(c, _)| *c);
        let told = home.and_then(|c| self.co_told(c));
        let note = match &told {
            _ if busy => t(Key::CoChecking).to_string(),
            Some(Err(s)) => format!("{} \u{b7} {}", t(Key::SetCoShut), crate::house::docs::refused_line(s)),
            _ if m.on => t(Key::SetCoOnNote).to_string(),
            Some(Ok(x)) => fill1(Key::CoReady, &spell(x.bound)),
            None => t(Key::SetCoOffNote).to_string(),
        };
        let (mut flip, mut check, mut addr, mut heir, mut again) = (false, false, None, false, false);
        stagger(ui, 0, |ui| {
            card::form(ui, |ui, f| {
                f.key("co-mode");
                flip = f.switch(ui, t(Key::SetCompanyMode), &note, m.on, live && !busy);
                f.key("co-time");
                check = f.switch(ui, t(Key::SetCoTime), "", m.check, live && !busy);
            });
        });
        stagger(ui, 1, |ui| {
            card::section(ui, t(Key::SetCoAddress), "", |ui| {
                card::form(ui, |ui, f| {
                    for chain in self.co_chains() {
                        f.key(("co-at", chain));
                        let at = m.on_chain(chain).map(short).unwrap_or_else(|| t(Key::SetNone).to_string());
                        if f.act(ui, &self.house_chain_name(chain), &at, key::Key::new(t(Key::ExChange), Role::Secondary).enabled(live && !busy)).clicked() {
                            addr = Some(chain);
                        }
                    }
                });
            });
        });
        if m.on && !m.at.is_empty() {
            stagger(ui, 2, |ui| card::form(ui, |ui, f| heir = f.go(ui, t(Key::CoHeir), "", true, "").clicked()));
        }
        let mut copied = None;
        if let Some(Ok(x)) = &told {
            let at = self.shell.desk.held.company.at;
            stagger(ui, 3, |ui| {
                card::form(ui, |ui, f| {
                    let _ = f.fold(ui, "co-details", t(Key::SetEvidence), "", |ui, f| {
                        let _ = f.info(ui, t(Key::SetCoBound), card::Show::Text(&spell(x.bound)));
                        let a = f.info(ui, t(Key::SetCoWallet), card::Show::CopyAs(&short(&x.wallet), &x.wallet));
                        let b = f.info(ui, t(Key::SetCoLedger), card::Show::CopyAs(&short(&x.ledger), &x.ledger));
                        let _ = f.info(ui, t(Key::CoLastAt), card::Show::Mono(&at_word(at)));
                        copied = a.or(b);
                        again = f.act(ui, "", "", key::Key::new(t(Key::SetCoRecheck), Role::Secondary).enabled(live && !busy)).clicked();
                    });
                });
            });
        }
        tell_copied(ui.ctx(), copied);
        let open_at = |chain: u64| Card::CoAddr { chain, text: m.on_chain(chain).unwrap_or_default().to_string() };
        if flip {
            match home {
                Some(chain) => self.step(Step::CoMode, &[("chain", &chain.to_string()), ("on", if m.on { "false" } else { "true" })]),
                None => {
                    let first = self.co_chains().first().copied();
                    self.card_open(first.map(open_at));
                }
            }
        }
        if check {
            self.step(Step::CoTime, &[("on", if m.check { "false" } else { "true" })]);
        }
        if let Some(chain) = addr {
            self.card_open(Some(open_at(chain)));
        }
        if heir {
            self.card_open(home.map(|chain| Card::CoHeir { chain, new: false, text: String::new() }));
        }
        if again {
            self.step(Step::CoCheck, &[]);
        }
    }

    pub(super) fn co_addr(&mut self, ctx: &egui::Context, chain: u64, mut text: String) -> Option<Go> {
        let (said, busy, name) = (self.shell.desk.held.said.clone(), self.card_busy(), self.house_chain_name(chain));
        let good = is_address(&text) && !miknah_standard::order::is_zero(text.trim());
        let bad = !text.trim().is_empty() && !good;
        let (changed, go, back) = Self::sheet_go(ctx, "co-addr", tk::SHEET_W, (t(Key::SetCoOpenBtn), Role::Primary, good && !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::SetCoAddress), &name);
            let look = fields::Look { mono: true, bad, ..Default::default() };
            let changed = fields::stack(ui, |ui, st| st.field(ui, t(Key::Address), None, None, |ui, w| fields::line(ui, &mut text, "0x\u{2026}", w, look))).changed();
            Self::sheet_said(ui, "co-addr-said", said.as_ref());
            changed
        });
        if changed {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::CoAddr { chain, text: text.clone() });
        }
        if go {
            return Some(Go::Step(Step::CoMode, vec![("chain", chain.to_string()), ("on", "true".into()), ("company", text.trim().to_ascii_lowercase())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn co_time(&mut self, ctx: &egui::Context, item: &str, left: u64, bound: u64, was: Option<Box<Card>>) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let line = miknah_vault::lang::fill3(Key::CoShort, t(item_key(item)), &spell(left), &spell(bound));
        let ((), go, back) = Self::sheet_go(ctx, crate::house::company::SHEET, tk::SHEET_W, (t(Key::CoAnyway), Role::Commit, !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::SetCoTime), "");
            states::banner(ui, states::Banner::Warn, &line, |_| ());
            states::hint(ui, t(Key::CoStates));
            Self::sheet_said(ui, "co-time-said", said.as_ref());
        });
        if go {
            return Some(Go::Step(Step::CoLate, Vec::new()));
        }
        if back {
            self.shell.company().wait = None;
            return Some(was.map_or(Go::Close, |c| Go::Next(*c)));
        }
        None
    }

    pub(super) fn co_done(&mut self, ctx: &egui::Context, d: &Done) -> Option<Go> {
        let name = std::path::Path::new(&d.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut copied = None;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("co-done", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::CoExported), &d.title);
                card::form(ui, |ui, f| {
                    copied = f.line(ui, None, t(Key::CoFolder), &name, true, false, c(C::Ink), |ui| copy_mono_at(ui, &d.folder)).1;
                    for o in &d.others {
                        f.key(("co-other", o));
                        let n = std::path::Path::new(o).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        copied = f.line(ui, None, t(Key::CoFolder), &n, true, false, c(C::Ink), |ui| copy_mono_at(ui, o)).1.or(copied.take());
                    }
                    let _ = f.fold(ui, "co-files", t(Key::DxFiles), &fill1(Key::RoCopiesN, &d.files.len().to_string()), |ui, f| {
                        for (n, w) in &d.files {
                            f.key(("co-file", n));
                            let _ = f.info(ui, n, card::Show::Text(w));
                        }
                    });
                    if let Some((_, left)) = &d.item {
                        let (l, late) = (fill1(Key::CoLeft, &spell(*left)), fill1(Key::CoLeftLate, &spell(*left)));
                        let _ = f.info(ui, t(Key::CoLimit), if d.late { card::Show::Mark(Mark::Warn, &late) } else { card::Show::Text(&l) });
                    }
                });
                states::hint(ui, t(if d.next { Key::CoNext } else { Key::CoVote }));
            },
            |ui, ()| (key::key(ui, t(Key::ReShow), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::WizFinish), true)),
        );
        tell_copied(ctx, copied);
        if out.foot.0 {
            self.reveal(&d.folder);
        }
        (out.foot.1 || out.esc).then_some(Go::Close)
    }

    pub(super) fn co_heir(&mut self, ctx: &egui::Context, chain: u64, new: bool, mut text: String) -> Option<Go> {
        self.shell.company_leaving(chain);
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let left = self.shell.desk.held.company.leaving.clone().filter(|(c, _)| *c == chain).map(|(_, r)| r);
        let good = is_address(&text) && !miknah_standard::order::is_zero(text.trim());
        let bad = !text.trim().is_empty() && !good;
        let read = new || matches!(left, Some(Ok(_)));
        let why = if !good { t(Key::SetCoAddrEmpty) } else if !read { t(Key::OfReading) } else { "" };
        let name = self.house_chain_name(chain);
        let mut side = usize::from(new);
        let (typed, go, back) = Self::sheet_go(ctx, "co-heir", tk::SHEET_W, (t(Key::CoExport), Role::Commit, good && read && !busy, why), busy, |ui| {
            Self::sheet_head(ui, t(Key::CoHeir), &name);
            let look = fields::Look { mono: true, bad, ..Default::default() };
            let typed = fields::stack(ui, |ui, st| {
                st.field(ui, t(Key::CoHeirWho), None, None, |ui, _| {
                    let cells = [Key::CoHeirOld, Key::CoHeirNew].map(|k| seg::Cell { text: t(k), count: None });
                    if let Some(i) = seg::seg(ui, "co-heir-side", &cells, side) {
                        side = i;
                    }
                });
                st.field(ui, t(if new { Key::CoHeirWas } else { Key::CoHeirTo }), None, None, |ui, w| fields::line(ui, &mut text, "0x\u{2026}", w, look)).changed()
            });
            if !new {
                fields::rows(ui, |ui, f| match &left {
                    None => drop(f.info(ui, t(Key::RoActive), card::Show::Empty(t(Key::OfReading)))),
                    Some(Err(s)) => drop(f.info(ui, t(Key::RoActive), card::Show::Mark(Mark::Warn, &crate::house::docs::refused_line(s)))),
                    Some(Ok((n, waits))) => {
                        let (a, b) = (fill1(Key::CoLiveN, &n.to_string()), fill1(Key::CoWaitingN, &waits.to_string()));
                        let _ = f.info(ui, t(Key::RoActive), if *n > 0 { card::Show::Mark(Mark::Warn, &a) } else { card::Show::Empty(t(Key::Nothing)) });
                        let _ = f.info(ui, t(Key::CoWaiting), if *waits > 0 { card::Show::Mark(Mark::Warn, &b) } else { card::Show::Empty(t(Key::Nothing)) });
                    }
                });
            }
            states::hint(ui, t(if new { Key::CoHeirNewSay } else { Key::CoHeirOldSay }));
            Self::sheet_said(ui, "co-heir-said", said.as_ref());
            typed
        });
        if typed || side != usize::from(new) {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::CoHeir { chain, new: side == 1, text: text.clone() });
        }
        if go {
            return Some(Go::Step(Step::CoSucceed, vec![("chain", chain.to_string()), (if new { "was" } else { "to" }, text.trim().to_ascii_lowercase())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn co_sheet_turn(&mut self) -> bool {
        let Some(s) = self.shell.company().sheet.take() else { return false };
        let was = self.hx.up.card.clone().map(Box::new);
        self.card_open(Some(match s {
            crate::house::company::Sheet::Time { item, left, bound } => Card::CoTime { item, left, bound, was },
            crate::house::company::Sheet::Done(d) => Card::CoDone(d),
        }));
        true
    }

    pub(super) fn co_wallets(&mut self, ui: &mut egui::Ui, live: bool, open: &mut Option<Card>) {
        let m = self.shell.mode();
        let funds = self.shell.desk.held.funds.clone().unwrap_or_default();
        let mut bind = None;
        for (chain, at) in m.at.iter().filter(|_| m.on) {
            let wallet = miknah_standard::company::wallet_of(at);
            let got = funds.iter().find(|f| f.chain == *chain).map(|f| f.got.clone());
            let bound = matches!(&got, Some(Ok(g)) if g.bound);
            let mut copied = None;
            card::section(ui, &fill1(Key::CoWalletOn, &self.house_chain_name(*chain)), "", |ui| {
                card::form(ui, |ui, f| {
                    f.key(("co-wallet", chain));
                    let row = f.line(ui, None, t(Key::Address), "", false, false, c(C::Ink), |ui| {
                        if matches!(got, Some(Ok(_))) && !bound && key::key(ui, t(Key::WlVaultBind), Role::Secondary, live).clicked() {
                            bind = Some(*chain);
                        }
                        if matches!(got, Some(Ok(_))) {
                            mark::pill(ui, t(if bound { Key::CoBound } else { Key::WlVaultUnbound }), if bound { PillTone::Ok } else { PillTone::Warn });
                        }
                        super::docs::copy_as(ui, &short(&wallet), &wallet)
                    });
                    copied = row.1;
                    match &got {
                        None => drop(f.info(ui, t(Key::PlStepBalance), card::Show::Empty(t(Key::OfReading)))),
                        Some(Err(s)) => drop(f.info(ui, t(Key::PlStepBalance), card::Show::Mark(Mark::Warn, &crate::house::docs::refused_line(s)))),
                        Some(Ok(g)) => {
                            for x in g.coins.iter().filter_map(|x| x.held.as_ref().ok().map(|h| (x, h))) {
                                let (coin, h) = x;
                                let co = self.coin(*chain, &coin.token);
                                if h.balance == "0" && h.allowance == "0" && !co.0.eq_ignore_ascii_case("USDC") {
                                    continue;
                                }
                                let dec = |raw: &str| miknah_terms::u256::U256::from_dec(raw).map(|x| super::docs::dec(&x, &co)).unwrap_or_default();
                                let allowed = if miknah_cli::book::unlimited(&h.allowance) { t(Key::CdNoLimit).to_string() } else { dec(&h.allowance) };
                                f.key(("co-coin", chain, &coin.token));
                                let hit = f.line(ui, None, &co.0, &fill1(Key::CoAllowN, &allowed), false, false, c(C::Ink), |ui| {
                                    let hit = key::key(ui, t(Key::WlAdjustKey), Role::Secondary, live).clicked();
                                    let _ = paint::text(ui, &dec(&h.balance), Type::Mono, c(C::Ink));
                                    hit
                                });
                                if hit.1 {
                                    *open = Some(Card::Allow { chain: *chain, token: coin.token.clone(), text: None });
                                }
                            }
                        }
                    }
                });
            });
            tell_copied(ui.ctx(), copied);
        }
        if m.on && !m.at.is_empty() {
            card::group_foot(ui, t(Key::CoWalletOnly));
        }
        if let Some(chain) = bind {
            self.step(Step::CoBind, &[("chain", &chain.to_string())]);
        }
    }

    pub(super) fn co_made(&mut self, ui: &mut egui::Ui, s: &miknah_cli::standing::Standing) {
        if s.proposals.is_empty() {
            return;
        }
        let mut show = None;
        card::section(ui, t(Key::CoProposal), "", |ui| {
            card::form(ui, |ui, f| {
                for p in &s.proposals {
                    f.key(("proposal", &p.id));
                    if f.line(ui, None, &fill1(Key::CoMade, &p.name), &at_word(p.at), false, false, c(C::Ink), |ui| key::key(ui, t(Key::ReShow), Role::Secondary, true).clicked()).1 {
                        show = Some(p.folder.clone());
                    }
                }
            });
        });
        if let Some(at) = show {
            self.reveal(&at);
        }
    }
}

fn copy_mono_at(ui: &mut egui::Ui, v: &str) -> Option<String> {
    let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(miknah_ui::house::COPY_KEY), egui::Sense::click());
    miknah_ui::icons::glyph_at(ui.painter(), Glyph::Copy, r.center(), miknah_ui::house::COPY_GLYPH, if resp.hovered() { c(C::Ink) } else { c(C::Ink3) });
    miknah_ui::layer::tip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), v).clicked().then(|| {
        ui.ctx().copy_text(v.to_string());
        v.to_string()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_time_left_is_said_with_its_two_largest_parts() {
        miknah_vault::testing::fresh();
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!((super::spell(3 * 86_400 + 7_200 + 60), super::spell(660)), ("3 天 2 小时".to_string(), "11 分钟".to_string()));
        crate::lang::set(crate::lang::Lang::En);
        assert_eq!(super::spell(86_400 + 1_800), "1 d 30 min");
    }
}
