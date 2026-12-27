use super::card_sheets::Card;
use super::*;
use crate::house::ours::Fund;

fn short(a: &str) -> String {
    miknah_contracts::table::short(a)
}

const COIN_W: f32 = 88.0;
const FIG_W: f32 = 112.0;
const LAST_W: f32 = 120.0;

impl Win {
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
        let live = self.shell.write_why(crate::house::shell::Write::Local).is_none() && !self.shell.tasks.in_flight(crate::task::Kind::Settings);
        let mut open: Option<Card> = None;
        let chains = miknah_vault::chains::trade_chains(&self.shell.settings);
        for chain in chains {
            self.vault_group(ui, chain, &ways.fund, live, &mut open);
        }
        let paying = self.shell.desk.seat() == crate::house::shell::Seat::Paying;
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
                        open = Some(Card::Payout { text: String::new(), again: String::new() });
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
        if let Some(c) = open {
            if let Card::Allow { chain, token, .. } = &c {
                self.step(Step::FundOpen, &[("chain", &chain.to_string()), ("token", token)]);
            }
            self.card_open(Some(c));
        }
    }

    fn vault_group(&mut self, ui: &mut egui::Ui, chain: u64, fund: &miknah_fundset::ways::Place, live: bool, open: &mut Option<Card>) {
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
        let rows: Vec<&miknah_cli::funds::Coin> = coins.iter().filter(|c| c.held.as_ref().map_or_else(|(n, _)| n != miknah_vault::tokens::R_NO_CODE, |h| h.balance != "0" || h.allowance != "0")).collect();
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
        let cols = [
            table::col(t(Key::SetSecTokens), table::Col::Px(COIN_W)),
            table::col_r(t(Key::WlFree), fit(FIG_W)),
            table::col_r(t(Key::PlStepBalance), fit(FIG_W)),
            table::col_r(t(Key::WlAllowance), fit(LAST_W)),
            table::col("", miknah_ui::house::REST),
            table::col_r("", fit(miknah_ui::house::COL_NARROW)),
        ];
        let data = self.shell.desk.data.clone();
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
            let allowed = if h.allowance.len() >= 77 { table::Cell::Text(t(Key::WlUnlimited).to_string()) } else { tip(&h.allowance) };
            let adjust = if live { table::Cell::Key(t(Key::WlAdjustKey).to_string()) } else { table::Cell::Empty };
            table::Row { cells: vec![table::Cell::Text(coin), tip(&h.free), tip(&h.balance), allowed, table::Cell::Empty, adjust], ..Default::default() }
        };
        let generation = listed_gen(self.shell.desk.rows_gen, &fund.at);
        let hit = table::table_with(ui, &format!("wallet-{chain}"), table::Spec::new(&cols, generation).head(true), rows.len(), make);
        if let Some((i, _)) = hit.key {
            *open = Some(at(&rows[i].token));
        }
    }
}
