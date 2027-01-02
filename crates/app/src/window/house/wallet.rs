use super::card_sheets::Card;
use super::*;
use crate::house::ours::Fund;
use crate::house::purse::{Go as FlowGo, ETH};
use miknah_terms::u256::U256;
use miknah_ui::icons::Glyph;
use miknah_wallet::balance::{OnChain, Read};

fn short(a: &str) -> String {
    miknah_contracts::table::short(a)
}

const COIN_W: f32 = 88.0;
const FIG_W: f32 = 112.0;
const LAST_W: f32 = 120.0;
const WIDE: f32 = 640.0;
const TOP: usize = 3;
const TXS_SHOWN: usize = 20;
const FIGURE: f32 = 30.0;
const SMALL_LINE: f32 = 18.0;

pub(super) struct Money {
    title: String,
    sub: String,
    key: Option<String>,
    figure: String,
    small: Vec<(String, String)>,
    note: Option<String>,
    lines: usize,
}

pub(super) fn usd(cents: &U256) -> String {
    format!("\u{2248} ${}", miknah_standard::worth::usd_text(cents))
}

fn money_card(ui: &mut egui::Ui, m: &Money) -> bool {
    let mut hit = false;
    let small = |ui: &mut egui::Ui, words: &str, strong: bool, ink: C| {
        let family = if strong { miknah_ui::fonts::medium() } else { egui::FontFamily::Proportional };
        ui.label(egui::RichText::new(words).font(egui::FontId::new(13.0, family)).color(c(ink)));
    };
    card::form(ui, |ui, f| {
        f.summary(ui, Glyph::Vault, card::Tint::Blue, &m.title, None, &m.sub, |ui| hit = m.key.as_ref().is_some_and(|k| key::key(ui, k, Role::Secondary, true).clicked()));
        f.free(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = tk::S2;
                ui.label(egui::RichText::new(&m.figure).font(egui::FontId::new(FIGURE, miknah_ui::fonts::strong())).color(c(C::Ink)));
                ui.label(egui::RichText::new("USD").font(egui::FontId::new(14.0, miknah_ui::fonts::medium())).color(c(C::Ink2)));
            });
            let line = |ui: &mut egui::Ui, add: &dyn Fn(&mut egui::Ui)| {
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), SMALL_LINE), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_min_height(SMALL_LINE);
                    add(ui);
                });
            };
            line(ui, &|ui| {
                ui.spacing_mut().item_spacing.x = tk::S1;
                for (i, (k, v)) in m.small.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(tk::S2);
                    }
                    small(ui, k, false, C::Ink2);
                    small(ui, v, true, C::Ink);
                }
            });
            if m.lines > 1 {
                line(ui, &|ui| small(ui, m.note.as_deref().unwrap_or(""), false, C::WarnInk));
            }
        });
    });
    hit
}

struct Sums {
    total: U256,
    unpriced: usize,
    held: U256,
    free: U256,
    top: Vec<(u64, U256)>,
    cut: bool,
}

pub(super) fn whole(w: &crate::house::purse::Wallet) -> (String, usize) {
    let s = sums(&w.chains.iter().collect::<Vec<_>>());
    (if s.cut { "--".to_string() } else { usd(&s.total) }, s.unpriced)
}

fn sums(all: &[&OnChain]) -> Sums {
    let plus = miknah_standard::ladder::plus;
    let read = || all.iter().filter_map(|x| x.got.as_ref().ok());
    let mut top: Vec<(u64, U256)> = all.iter().map(|x| (x.chain, x.cents())).filter(|(_, c)| !c.is_zero()).collect();
    top.truncate(TOP);
    let unpriced = |r: &Read| miknah_standard::worth::total(r.coins.iter().filter(|c| c.have.is_ok()).map(|c| &c.worth)).1;
    Sums {
        total: all.iter().fold(U256::ZERO, |x, c| plus(&x, &c.cents())),
        unpriced: read().map(unpriced).sum(),
        held: read().fold(U256::ZERO, |x, r| plus(&x, &r.held_cents)),
        free: read().fold(U256::ZERO, |x, r| plus(&x, &r.free_cents)),
        top,
        cut: all.iter().any(|x| !x.whole()),
    }
}

impl Win {
    fn retry_wallet(&mut self) {
        self.shell.purse().wallet = None;
    }

    pub(super) fn wallet_page(&mut self, ui: &mut egui::Ui) {
        let Some(ours) = self.shell.ours() else { return };
        let ways = match ours.ways {
            Ok(w) => w,
            Err(s) => {
                states::err_box(ui, "wallet-ways", &crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
        };
        if !self.shell.tasks.in_flight(crate::task::Kind::Funds) && self.shell.funds_want() {
            self.step(Step::FundsRead, &[]);
        }
        self.shell.wallet_turn();
        let live = self.shell.write_why(crate::house::shell::Write::Local).is_none() && !self.shell.tasks.in_flight(crate::task::Kind::Settings);
        let mut open: Option<Card> = None;
        let held = self.shell.desk.held.purse.wallet.clone();
        let read = held.as_ref().and_then(|w| w.as_ref().ok()).cloned();
        let mut all: Vec<&OnChain> = read.as_ref().map(|w| w.chains.iter().collect()).unwrap_or_default();
        all.sort_by(|a, b| b.cents().cmp_u(&a.cents()));
        let paying = self.shell.desk.seat() == crate::house::shell::Seat::Paying;
        self.unread_banner(ui, &all);
        match &held {
            None => card::card(ui, |ui| states::skeleton_lines(ui, &[miknah_ui::house::SKEL_FIG, miknah_ui::house::SKEL_MID])),
            Some(Err(e)) => {
                states::err_box(ui, "wallet-unread", &crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail));
                if key::key(ui, t(Key::FlowRetry), Role::Secondary, true).clicked() {
                    self.retry_wallet();
                }
            }
            Some(Ok(_)) => self.top_cards(ui, &all, &ways, paying, &mut open),
        }
        self.flows_section(ui, &mut open);
        self.co_wallets(ui, live, &mut open);
        let mut order: Vec<(u64, bool)> = all.iter().map(|x| (x.chain, x.trade)).collect();
        let traded = miknah_vault::chains::trade_chains(&self.shell.settings);
        order.extend(self.shell.settings.chains.iter().map(|c| c.chain_id).filter(|c| !all.iter().any(|x| x.chain == *c)).map(|c| (c, traded.contains(&c))));
        for (chain, trade) in order {
            let on = all.iter().find(|x| x.chain == chain).copied();
            let by = self.co(chain);
            if trade && !by {
                self.vault_group(ui, chain, &ways.fund, live, on, &mut open);
            } else {
                let empty = on.and_then(|x| x.got.as_ref().ok()).is_some_and(|r| r.native == "0" && r.coins.iter().all(|c| c.have.as_ref().is_ok_and(|h| h == "0")));
                if !paying && empty && !by {
                    continue;
                }
                card::group_head(ui, &self.house_chain_name(chain), |_| ());
                if on.is_none() {
                    card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                }
            }
            if let Some(x) = on {
                self.own_group(ui, x, trade && ways.fund.own && !by, paying, &mut open);
            }
        }
        self.ways_section(ui, &ways, live, paying, &mut open);
        self.formers_section(ui, &all);
        if paying {
            self.txs_section(ui, &mut open);
        }
        if let Some(c) = open {
            if let Card::Allow { chain, token, .. } = &c {
                self.step(Step::FundOpen, &[("chain", &chain.to_string()), ("token", token)]);
            }
            self.card_open(Some(c));
        }
    }

    fn unread_banner(&mut self, ui: &mut egui::Ui, all: &[&OnChain]) {
        let mut said: Vec<String> = Vec::new();
        for x in &self.shell.settings.chains {
            let why = if x.nodes.is_empty() {
                Some(t(Key::WlAddNodesFirst).to_string())
            } else {
                all.iter().any(|r| r.chain == x.chain_id && r.got.is_err()).then(|| fill1(Key::SyncReadFailOn, &self.house_chain_name(x.chain_id)))
            };
            said.extend(why.filter(|w| !said.contains(w)));
        }
        if said.is_empty() {
            return;
        }
        let between = if crate::lang::lang() == crate::lang::Lang::Zh { ";" } else { "; " };
        if states::banner(ui, states::Banner::Warn, &said.join(between), |ui| key::key(ui, t(Key::FlowToNet), Role::Secondary, true).clicked()) {
            self.net_page();
        }
    }

    fn top_cards(&mut self, ui: &mut egui::Ui, all: &[&OnChain], ways: &miknah_fundset::ways::Ways, paying: bool, open: &mut Option<Card>) {
        let s = sums(all);
        let own = ways.fund.own;
        let payout = ways.payout.as_ref().is_none_or(|p| p.own);
        let (first, second) = if paying { (true, own) } else { (payout, own) };
        let warn = (s.unpriced > 0).then(|| fill1(Key::WlUnpricedN, &s.unpriced.to_string()));
        let figure = |x: &U256| if s.cut { "--".to_string() } else { usd(x) };
        let me = self.shell.desk.addr.clone();
        let named = self.shell.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x.label.clone())).filter(|l| paying && !l.trim().is_empty()).unwrap_or_else(|| short(&me));
        let receive = Some(t(self.receive_word()).to_string());
        let lines = if warn.is_some() { 2 } else { 1 };
        let mut cards = Vec::new();
        if first {
            let small = s.top.iter().map(|(c, x)| (self.house_chain_name(*c), usd(x))).collect();
            cards.push(Money { title: t(if paying { Key::WlTokensTotal } else { Key::WlAvailTotal }).into(), sub: format!("{} \u{b7} {named}", t(Key::WlCurrent)), key: receive.clone(), figure: figure(&s.total), small, note: warn, lines });
        }
        if second {
            let small = vec![(t(Key::WlFree).to_string(), figure(&s.free))];
            cards.push(Money { title: t(Key::WlEscrowed).into(), sub: format!("{} \u{b7} {}", t(Key::WlOwnVault), short(&ways.fund.at)), key: receive.filter(|_| !first), figure: figure(&s.held), small, note: None, lines });
        }
        let hit = match cards.len() {
            0 => false,
            1 => money_card(ui, &cards[0]),
            n => card::grid2(ui, "wallet-top", n, |ui, i| money_card(ui, &cards[i])).into_iter().any(|x| x),
        };
        if hit {
            *open = Some(Card::Receive);
        }
    }

    pub(super) fn wallet_keys(&mut self, ui: &mut egui::Ui) {
        let home = self.home_chains();
        if home.iter().any(|c| super::wallet_sheets::FIND_FROM.contains(c)) {
            let word = t(Key::FindTitle);
            if miknah_ui::menu::menu_key(ui, "wallet-more", t(Key::WlMore), false, miknah_ui::house::MENU_PICK_W, &[miknah_ui::menu::row(word)]) == Some(0) {
                let from = home.iter().copied().find(|c| super::wallet_sheets::FIND_FROM.contains(c)).unwrap_or_default();
                self.card_open(Some(Card::Find { from, tx: String::new() }));
            }
        }
        let swaps = home.iter().copied().find(|c| miknah_literals::constants::swap_at(*c).is_some());
        let none = super::wallet_sheets::refused_as("E_SWAP_NO_CONTRACT");
        if key::show(ui, key::Key::new(t(Key::WlSwap), Role::Secondary).enabled(swaps.is_some()).why(if swaps.is_some() { "" } else { &none })).clicked() {
            if let Some(chain) = swaps {
                self.card_open(Some(Card::Swap(Box::new(super::wallet_sheets::SwapForm::on(chain)))));
            }
        }
        let lane = super::wallet_sheets::first_cross(&home, self.shell.desk.held.purse.wallet().map(AsRef::as_ref));
        let why = if self.shell.settings.test_mode() { t(Key::XTestMode) } else { t(Key::XOneChain) };
        if key::show(ui, key::Key::new(t(Key::XCross), Role::Secondary).enabled(lane.is_some()).why(if lane.is_some() { "" } else { why })).clicked() {
            if let Some(f) = lane {
                self.card_open(Some(Card::Cross(Box::new(f))));
            }
        }
    }

    pub(super) fn home_chains(&self) -> Vec<u64> {
        self.shell.settings.chains.iter().map(|c| c.chain_id).collect()
    }

    pub(super) fn flow_pressed(&mut self, go: FlowGo) {
        match go {
            FlowGo::Do(step, args) => {
                let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
                self.step(step, &given);
            }
            FlowGo::Net => self.net_page(),
            FlowGo::Look => self.shell.purse().ways_due = true,
            FlowGo::Swap(id) => {
                let form = self.shell.desk.held.purse.flow(&id).map(|r| super::wallet_sheets::SwapForm::again(&self.shell, r));
                if let Some(f) = form {
                    self.card_open(Some(Card::Swap(Box::new(f))));
                }
            }
        }
    }

    pub(super) fn net_page(&mut self) {
        self.card_open(None);
        self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS), ("section", "network")]);
    }

    fn flows_section(&mut self, ui: &mut egui::Ui, open: &mut Option<Card>) {
        let rows: Vec<crate::house::purse::FlowView> = self.shell.desk.held.purse.flows().iter().filter(|r| !crate::house::purse::on_net(r)).map(|r| self.shell.flow_view(r)).collect();
        if rows.is_empty() {
            return;
        }
        let lit = self.shell.desk.held.purse.lit.clone();
        let mut press = None;
        card::section(ui, t(Key::WlFlowsHead), "", |ui| {
            card::form(ui, |ui, f| {
                for v in &rows {
                    f.key(("wallet-flow", &v.id));
                    let ink = if lit.as_deref() == Some(v.id.as_str()) { c(C::Accent) } else { c(C::Ink) };
                    let (row, hit) = f.line(ui, Some(card::Lead::Mark(super::wallet_sheets::mark_of(v.mark))), &v.head, &v.sub, false, true, ink, |ui| super::wallet_sheets::flow_keys(ui, &v.keys));
                    match hit {
                        Some(go) => press = Some(go),
                        None if row.clicked() => *open = Some(Card::FlowOne { id: v.id.clone() }),
                        None => {}
                    }
                }
            });
        });
        if let Some(go) = press {
            self.flow_pressed(go);
        }
    }

    fn own_group(&mut self, ui: &mut egui::Ui, x: &OnChain, in_vault: bool, paying: bool, open: &mut Option<Card>) {
        let r = match &x.got {
            Ok(r) => r,
            Err((name, detail)) => {
                if !x.trade || !in_vault {
                    states::err_box(ui, &format!("wallet-own-{}", x.chain), &crate::house::refusal::line(crate::lang::lang(), name, detail), "", t(Key::U3RawError), &format!("{name} \u{b7} {detail}"));
                }
                return;
            }
        };
        if x.trade && !paying {
            self.stand_card(ui, x.chain, r);
        }
        let why = self.shell.write_why(crate::house::shell::Write::Chain(x.chain));
        let vaulted: Vec<&str> = if in_vault { r.fund.as_ref().and_then(|f| f.as_ref().ok()).map(|g| g.coins.iter().filter(|c| c.held.as_ref().is_ok_and(|h| h.balance != "0" || h.allowance != "0")).map(|c| c.token.as_str()).collect()).unwrap_or_default() } else { Vec::new() };
        let held: Vec<&miknah_wallet::balance::Coin> = r.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|h| h != "0") && !vaulted.iter().any(|v| v.eq_ignore_ascii_case(&c.token))).collect();
        let failed: Vec<String> = r.coins.iter().filter(|c| c.have.as_ref().is_err_and(|(n, _)| n != miknah_vault::tokens::R_NO_CODE)).map(|c| if c.label.is_empty() { short(&c.token) } else { c.label.clone() }).collect();
        let send = |token: &str| Card::Send(Box::new(super::wallet_sheets::SendForm::of(x.chain, token)));
        if paying && !held.is_empty() {
            if let Some(token) = self.coin_table(ui, x.chain, &held, why.is_none()) {
                *open = Some(send(&token));
            }
        }
        card::form(ui, |ui, f| {
            let mut rows: Vec<(String, String, bool, String)> = vec![(ETH.to_string(), miknah_literals::constants::NATIVE_SYMBOL.to_string(), r.native != "0", r.native.clone())];
            if !paying {
                rows.extend(held.iter().map(|c| (c.token.clone(), self.shell.coin_word(x.chain, &c.token), true, c.have.clone().unwrap_or_default())));
            }
            for (token, name, some, raw) in &rows {
                f.key(("wallet-coin", x.chain, token));
                let shown = self.tip_of(x.chain, token, raw);
                let hit = f.line(ui, None, name, "", false, false, c(C::Ink), |ui| {
                    let off = if !*some { Some(t(Key::WlZero).to_string()) } else { why.clone() };
                    let hit = key::show(ui, key::Key::new(t(Key::WlSend), Role::Secondary).enabled(off.is_none()).why(off.as_deref().unwrap_or(""))).clicked();
                    let label = ui.label(egui::RichText::new(&shown.shown).font(Type::Mono.font()).color(c(C::Ink)));
                    let _ = miknah_ui::layer::amount_tip(label, &shown);
                    hit
                });
                if hit.1 {
                    *open = Some(send(token));
                }
            }
            if !failed.is_empty() {
                let _ = f.info(ui, t(Key::WlUnread), card::Show::Mark(Mark::Warn, &failed.join(t(Key::ListJoin))));
            }
        });
        self.owed_card(ui, x.chain, r);
    }

    fn tip_of(&self, chain: u64, token: &str, raw: &str) -> miknah_ui::layer::Amount {
        let decimals = if token == ETH { Some(miknah_literals::constants::NATIVE_DECIMALS) } else { miknah_cli::book::coin(chain, token, &self.shell.desk.data).1 };
        crate::house::coin::figure_tip(crate::lang::lang(), raw, decimals.map(u64::from))
    }

    fn coin_table(&self, ui: &mut egui::Ui, chain: u64, held: &[&miknah_wallet::balance::Coin], live: bool) -> Option<String> {
        let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
        let cols = [table::col(t(Key::SetSecTokens), miknah_ui::house::REST), table::col_r(t(Key::PlStepBalance), auto(LAST_W)), table::col_r(t(Key::WlUsd), auto(LAST_W)), table::col_r("", auto(miknah_ui::house::COL_NARROW))];
        let make = |i: usize| {
            let x = held[i];
            let worth = match &x.worth {
                miknah_standard::worth::Worth::Cents(n) => table::Cell::Mono(usd(n)),
                miknah_standard::worth::Worth::Unpriced(_) => table::Cell::Pill(t(Key::WlUnpriced).to_string(), PillTone::Warn),
            };
            let send = if live { table::Cell::Key(t(Key::WlSend).to_string()) } else { table::Cell::Empty };
            table::Row { cells: vec![table::Cell::Text(self.shell.coin_word(chain, &x.token)), table::Cell::Amount(self.tip_of(chain, &x.token, x.have.as_deref().unwrap_or("0"))), worth, send], ..Default::default() }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, "own");
        table::table_with(ui, &format!("wallet-own-{chain}"), table::Spec::new(&cols, generation).head(true), held.len(), make).key.map(|(i, _)| held[i].token.clone())
    }

    fn stand_card(&self, ui: &mut egui::Ui, chain: u64, r: &Read) {
        let waiting = match &r.waiting {
            Ok(w) if w.is_empty() => return,
            Ok(w) => w,
            Err((n, d)) => {
                card::form(ui, |ui, f| f.info(ui, t(Key::WlWaiting), card::Show::Mark(Mark::Warn, &crate::house::refusal::line(crate::lang::lang(), n, d))));
                return;
            }
        };
        let mut tokens: Vec<&str> = waiting.iter().map(|w| w.token.as_str()).collect();
        tokens.dedup();
        let free = |token: &str| r.fund.as_ref().and_then(|f| f.as_ref().ok()).and_then(|g| g.coins.iter().find(|c| c.token.eq_ignore_ascii_case(token))).and_then(|c| c.held.as_ref().ok()).and_then(|h| U256::from_dec(&h.free));
        card::form(ui, |ui, f| {
            for token in &tokens {
                let of: Vec<&miknah_wallet::balance::Waiting> = waiting.iter().filter(|w| w.token == *token).collect();
                f.key(("wallet-stands", chain, token));
                let Some(free) = free(token) else {
                    let _ = f.info(ui, &self.shell.coin_word(chain, token), card::Show::Text(super::home::NO_FIGURE));
                    continue;
                };
                let covers = covered(&free, &of.iter().filter_map(|w| U256::from_dec(&w.stake)).collect::<Vec<_>>());
                let (mark, words) = if covers == of.len() { (Mark::Ok, fill1(Key::WlStands, &covers.to_string())) } else { (Mark::Warn, crate::fill!(Key::WlStandsShort; covers.to_string(), of.len().to_string())) };
                let _ = f.info(ui, &self.shell.coin_word(chain, token), card::Show::Mark(mark, &words));
            }
            f.fold(ui, &format!("wallet-stand-{chain}"), t(Key::WlWaiting), "", |ui, f| {
                for w in waiting {
                    let title = if w.title.is_empty() { short(&w.id) } else { w.title.clone() };
                    let _ = f.info(ui, &title, card::Show::Mono(&self.shell.figure(chain, &w.token, &w.stake)));
                }
            });
        });
    }

    fn owed_card(&mut self, ui: &mut egui::Ui, chain: u64, r: &Read) {
        let owed = match &r.owed {
            Ok(o) if o.is_empty() => return,
            Ok(o) => o,
            Err((n, d)) => {
                card::form(ui, |ui, f| f.info(ui, t(Key::FlowClaim), card::Show::Mark(Mark::Warn, &crate::house::refusal::line(crate::lang::lang(), n, d))));
                return;
            }
        };
        let why = self.shell.write_why(crate::house::shell::Write::Chain(chain)).or_else(|| self.shell.sending().then(|| t(Key::WlFlowWait).to_string()));
        let mut hit = None;
        card::form(ui, |ui, f| {
            for x in owed {
                f.key(("wallet-owed", &x.instance, &x.who));
                let title = if x.title.is_empty() { short(&x.instance) } else { x.title.clone() };
                let sub = crate::fill!(Key::WlOwedSub; self.shell.figure(chain, &x.token, &x.amount), short(&x.who));
                let k = key::Key::new(t(Key::FlowClaim), Role::Secondary).enabled(why.is_none()).why(why.as_deref().unwrap_or(""));
                if f.act(ui, &title, &sub, k).clicked() {
                    hit = Some((x.instance.clone(), x.who.clone(), (chain, x.token.clone(), title.clone())));
                }
            }
        });
        if let Some((contract, who, on)) = hit {
            self.card_open(Some(Card::Take { step: Step::WlSweep, args: vec![("contract", contract), ("chain", chain.to_string()), ("who", who)], on, watch: Default::default() }));
        }
    }

    fn formers_section(&mut self, ui: &mut egui::Ui, all: &[&OnChain]) {
        let rows: Vec<(u64, &miknah_wallet::balance::Former)> = all.iter().filter_map(|x| Some((x.chain, x.got.as_ref().ok()?.formers.as_ref().ok()?))).flat_map(|(c, f)| f.iter().map(move |f| (c, f))).collect();
        let unread: Vec<u64> = all.iter().filter(|x| x.got.as_ref().is_ok_and(|r| r.formers.is_err())).map(|x| x.chain).collect();
        if rows.is_empty() && unread.is_empty() {
            return;
        }
        let mut hit = None;
        card::section(ui, t(Key::WlFormerHead), "", |ui| {
            card::form(ui, |ui, f| {
                for (chain, x) in &rows {
                    f.key(("wallet-former", &x.key, chain));
                    let held: Vec<String> = x.coins.iter().map(|(token, raw)| self.shell.figure(*chain, token.as_deref().unwrap_or(ETH), raw)).collect();
                    let title = if all.len() > 1 { format!("{} \u{b7} {}", short(&x.key), self.house_chain_name(*chain)) } else { short(&x.key) };
                    let why = self.shell.write_why(crate::house::shell::Write::Chain(*chain)).or_else(|| self.shell.sending().then(|| t(Key::WlFormerWait).to_string()));
                    let k = key::Key::new(t(Key::CardFormerMove), Role::Secondary).enabled(why.is_none()).why(why.as_deref().unwrap_or(""));
                    if f.act(ui, &title, &held.join(t(Key::ListJoin)), k).clicked() {
                        hit = Some((*chain, x.key.clone()));
                    }
                }
                for chain in &unread {
                    let _ = f.info(ui, &self.house_chain_name(*chain), card::Show::Mark(Mark::Warn, t(Key::SyncNever)));
                }
            });
        });
        if let Some((chain, former)) = hit {
            let on = (chain, ETH.to_string(), short(&former));
            self.card_open(Some(Card::Take { step: Step::WlFormerMove, args: vec![("former", former), ("chain", chain.to_string())], on, watch: Default::default() }));
        }
    }

    fn txs_section(&mut self, ui: &mut egui::Ui, open: &mut Option<Card>) {
        let held = self.shell.desk.held.purse.ways.clone();
        card::section(ui, t(Key::WlTxsHead), "", |ui| match &held {
            None => card::card(ui, |ui| states::skeleton_lines(ui, &[miknah_ui::house::SKEL_LONG, miknah_ui::house::SKEL_MID])),
            Some(Err(e)) => states::err_box(ui, "wallet-txs", &crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail), "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail)),
            Some(Ok(w)) => {
                let shown = &w.txs[..w.txs.len().min(TXS_SHOWN)];
                let more = w.txs.len() > TXS_SHOWN;
                let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
                let cols = [table::col(t(Key::PeTime), table::Col::Px(miknah_ui::house::COL_TIME)), table::col(t(Key::QueueColContract), miknah_ui::house::REST), table::col(t(Key::WlColKind), auto(COIN_W)), table::col_r(t(Key::OrdersAmount), auto(LAST_W)), table::CHEV];
                let make = |i: usize| {
                    let Some(x) = shown.get(i) else {
                        return table::Row { cells: vec![table::Cell::Empty, table::Cell::Text(t(Key::WlTxMore).to_string()), table::Cell::Empty, table::Cell::Empty, table::Cell::Chev], click: true, ..Default::default() };
                    };
                    let title = x.title.clone().unwrap_or_else(|| "\u{2014}".into());
                    table::Row { cells: vec![table::Cell::Mono(miknah_contracts::when::short(x.at)), table::Cell::Text(title), table::Cell::Short(crate::house::purse::kind_word(x)), table::Cell::Mono(self.tx_amount(x)), table::Cell::Chev], click: true, ..Default::default() }
                };
                let generation = listed_gen(self.shell.desk.rows_gen, "txs");
                match table::table_with(ui, "wallet-txs", table::Spec::new(&cols, generation).head(true).empty(t(Key::HomeNone)), shown.len() + usize::from(more), make).clicked {
                    Some(i) if i < shown.len() => *open = Some(Card::TxOne { hash: shown[i].hash.clone() }),
                    Some(_) => *open = Some(Card::TxMore(Box::new(super::wallet_sheets::TxFilter::last_month(self.shell.desk.now())))),
                    None => {}
                }
            }
        });
    }

    pub(super) fn tx_amount(&self, x: &miknah_wallet::tx::Tx) -> String {
        match &x.amount {
            Some(raw) if raw != "0" => self.shell.figure(x.chain, x.token.as_deref().unwrap_or(ETH), raw),
            _ => "\u{2014}".to_string(),
        }
    }

    fn ways_section(&mut self, ui: &mut egui::Ui, ways: &miknah_fundset::ways::Ways, live: bool, paying: bool, open: &mut Option<Card>) {
        let (mut fund_flip, mut payout_flip) = (false, false);
        card::section(ui, t(if paying { Key::WlVault } else { Key::WlFundGroup }), t(Key::WlFundFoot), |ui| {
            let copied = card::form(ui, |ui, f| {
                f.key("fund-own");
                fund_flip = f.switch(ui, t(if paying { Key::WlOwnVaultPaying } else { Key::WlOwnSwitch }), "", ways.fund.own, live);
                let Some(p) = &ways.payout else { return None };
                f.key("payout-own");
                payout_flip = f.switch(ui, t(Key::WlPayoutOwn), "", p.own, live);
                if p.own {
                    return None;
                }
                f.key("payout-at");
                let mut copied = None;
                let _ = f.line(ui, None, t(Key::SetPayout), "", false, false, c(C::Ink), |ui| {
                    let word = if p.kept.is_empty() { Key::PaySetPayout } else { Key::ExChange };
                    if key::key(ui, t(word), Role::Secondary, live).clicked() {
                        *open = Some(Card::Payout { text: String::new(), again: String::new() });
                    }
                    if p.kept.is_empty() {
                        paint::text(ui, t(Key::SetNone), Type::Note, c(C::Ink3));
                    } else {
                        copied = copy_mono(ui, &p.kept);
                    }
                });
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        let to = |on: bool| if on { "false" } else { "true" };
        if fund_flip {
            self.step(Step::FundSet, &[("own", to(ways.fund.own))]);
        }
        if payout_flip {
            self.step(Step::PayoutSet, &[("own", to(ways.payout.as_ref().is_some_and(|p| p.own)))]);
        }
    }

    fn vault_group(&mut self, ui: &mut egui::Ui, chain: u64, fund: &miknah_fundset::ways::Place, live: bool, on: Option<&OnChain>, open: &mut Option<Card>) {
        let name = self.house_chain_name(chain);
        let seat_to = |open: &mut Option<Card>| *open = Some(Card::Fund { text: fund.kept.clone() });
        if fund.at.is_empty() {
            card::group_head(ui, &name, |_| ());
            card::form(ui, |ui, f| {
                if f.act(ui, t(Key::WlVault), "", key::Key::new(t(Key::WlVaultSetKey), Role::Primary).enabled(live)).clicked() {
                    seat_to(open);
                }
            });
            return;
        }
        let read: Option<Fund> = self.shell.desk.held.funds.as_ref().and_then(|all| all.iter().find(|f| f.chain == chain)).cloned();
        let bare = self.shell.settings.chain(chain).is_none_or(|c| c.nodes.is_empty());
        let got = read.as_ref().and_then(|f| f.got.as_ref().ok());
        let pill = match got {
            _ if fund.own => Some((t(Key::WlOwnNoBind), PillTone::Ok)),
            Some(g) if g.bound => Some((t(Key::WlVaultBound), PillTone::Ok)),
            Some(_) => Some((t(Key::WlVaultUnbound), PillTone::Warn)),
            None => None,
        };
        let sub = format!("{} {}", t(Key::WlVault), short(&fund.at));
        let change = card::chain_head(ui, &name, &sub, pill.as_slice(), |ui| !fund.own && key::key(ui, t(Key::ExChange), Role::Secondary, live).clicked());
        if change {
            seat_to(open);
        }
        let coins = match &read {
            Some(Fund { got: Err(e), .. }) => {
                let w = crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail);
                states::err_box(ui, &format!("wallet-unread-{chain}"), &w, "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail));
                return;
            }
            Some(Fund { got: Ok(g), .. }) => &g.coins,
            None if bare => {
                card::form(ui, |ui, f| f.note(ui, t(Key::SyncNoEndpoints)));
                return;
            }
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
        };
        let escrow = on.and_then(|x| x.got.as_ref().ok()).map(|r| &r.held);
        let locked = |token: &str| escrow.and_then(|h| h.as_ref().ok()).and_then(|h| h.iter().find(|(k, _)| k.eq_ignore_ascii_case(token))).map(|(_, a)| a.to_dec());
        let rows: Vec<&miknah_cli::funds::Coin> = coins.iter().filter(|c| c.held.as_ref().map_or_else(|(n, _)| n != miknah_vault::tokens::R_NO_CODE, |h| h.balance != "0" || h.allowance != "0" || fund.own && locked(&c.token).is_some())).collect();
        let at = |token: &str| Card::Allow { chain, token: token.to_string(), text: None };
        if !fund.own && got.is_some_and(|g| !g.bound) {
            let first = coins.iter().filter(|c| c.held.is_ok()).max_by_key(|c| rows.iter().any(|r| r.token == c.token));
            let hit = states::banner(ui, states::Banner::Warn, t(Key::WlVaultBindFirst), |ui| key::key(ui, t(Key::WlVaultBind), Role::Secondary, live && first.is_some()).clicked());
            if let Some(c) = first.filter(|_| hit) {
                *open = Some(at(&c.token));
            }
        }
        if rows.is_empty() {
            card::form(ui, |ui, f| f.note(ui, t(Key::WlVaultNoGoods)));
            return;
        }
        let fit = |min: f32| table::Col::Auto { min, max: f32::MAX };
        let wide = ui.available_width() >= WIDE;
        let mut cols = vec![table::col(t(Key::SetSecTokens), miknah_ui::house::REST)];
        if wide {
            cols.push(table::col_r(t(Key::WlFree), fit(FIG_W)));
        }
        if wide && fund.own {
            cols.push(table::col_r(t(Key::WlEscrowed), fit(FIG_W)));
        }
        cols.extend([table::col_r(t(Key::PlStepBalance), fit(if wide { FIG_W } else { COIN_W })), table::col_r(t(Key::WlAllowance), fit(if wide { LAST_W } else { COIN_W })), table::col_r("", fit(miknah_ui::house::COL_NARROW))]);
        if fund.own {
            cols.push(table::col_r("", fit(miknah_ui::house::COL_NARROW)));
        }
        let data = self.shell.desk.data.clone();
        let sends = self.shell.write_why(crate::house::shell::Write::Chain(chain)).is_none();
        let make = |i: usize| {
            let x = rows[i];
            let (coin, decimals) = miknah_cli::book::coin(chain, &x.token, &data);
            let tip = |raw: &str| table::Cell::Amount(crate::house::coin::figure_tip(crate::lang::lang(), raw, decimals.map(u64::from)));
            let h = match &x.held {
                Ok(h) => h,
                Err((n, d)) => {
                    let mut cells = vec![table::Cell::Text(coin), table::Cell::Note(crate::house::refusal::line(crate::lang::lang(), n, d))];
                    cells.resize(cols.len(), table::Cell::Empty);
                    return table::Row { cells, ..Default::default() };
                }
            };
            let allowed = if miknah_cli::book::unlimited(&h.allowance) { table::Cell::Text(t(Key::WlUnlimited).to_string()) } else { tip(&h.allowance) };
            let press = |on: bool, k: Key| if on { table::Cell::Key(t(k).to_string()) } else { table::Cell::Empty };
            let mut cells = vec![table::Cell::Text(coin)];
            if wide {
                cells.push(tip(&h.free));
            }
            if wide && fund.own {
                cells.push(match escrow {
                    Some(Ok(_)) => tip(&locked(&x.token).unwrap_or_else(|| "0".into())),
                    Some(Err(_)) => table::Cell::Text("--".into()),
                    None => table::Cell::Empty,
                });
            }
            cells.extend([tip(&h.balance), allowed, press(live, Key::WlAdjustKey)]);
            if fund.own {
                cells.push(press(sends && h.balance != "0", Key::WlSend));
            }
            table::Row { cells, ..Default::default() }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &fund.at);
        let hit = table::table_with(ui, &format!("wallet-{chain}"), table::Spec::new(&cols, generation).head(true), rows.len(), make);
        if let Some((i, col)) = hit.key {
            *open = Some(if fund.own && col + 1 == cols.len() { Card::Send(Box::new(super::wallet_sheets::SendForm::of(chain, &rows[i].token))) } else { at(&rows[i].token) });
        }
        self.reserve_rows(ui, chain, fund, &rows);
    }

    fn reserve_rows(&self, ui: &mut egui::Ui, chain: u64, fund: &miknah_fundset::ways::Place, rows: &[&miknah_cli::funds::Coin]) {
        let me = crate::house::deals::party(self.shell.desk.seat());
        let table = self.shell.desk.held.deals.table.as_ref().and_then(|t| t.as_ref().ok());
        let of = |c: &miknah_cli::funds::Coin| table.and_then(|t| miknah_contracts::table::reserve(&t.rows, me, chain, &fund.at, &c.token)).filter(|x| !x.is_zero()).map(|x| (c.token.clone(), c.held.as_ref().ok().and_then(|h| miknah_terms::u256::U256::from_dec(&h.free)), x));
        let all: Vec<_> = rows.iter().filter_map(|c| of(c)).collect();
        if all.is_empty() {
            return;
        }
        card::form(ui, |ui, f| {
            for (token, free, sum) in &all {
                let low = free.as_ref().is_some_and(|x| x.cmp_u(sum).is_lt());
                let shown = super::docs::dec(sum, &self.coin(chain, token));
                f.key(("reserve", token));
                let _ = f.with(ui, t(Key::WlReserve), if low { t(Key::WlReserveLow) } else { "" }, |ui| {
                    let _ = paint::text(ui, &shown, Type::Mono, c(C::Ink));
                    if low {
                        let _ = mark::mark(ui, Mark::Warn);
                    }
                });
            }
        });
    }
}

fn covered(free: &U256, stakes: &[U256]) -> usize {
    let mut sum = U256::ZERO;
    stakes.iter().take_while(|x| {
        sum = miknah_standard::ladder::plus(&sum, x);
        !sum.cmp_u(free).is_gt()
    })
    .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_offers_covered_are_those_the_vault_can_pay_for_one_after_another() {
        let n = U256::from_u64;
        assert_eq!(covered(&n(10), &[n(4), n(4), n(4)]), 2, "victim: one told all his offers stand and whose third cannot be activated");
        assert_eq!((covered(&n(12), &[n(4), n(4), n(4)]), covered(&n(0), &[n(1)]), covered(&n(0), &[])), (3, 0, 0));
    }
}
