use super::card_sheets::{Card, Go};
use super::*;
use crate::house::purse::{is_eth, text, FlowKey, Go as FlowGo, ETH};
use miknah_literals::constants as k7;
use miknah_literals::ethbridge as eb;
use miknah_literals::json::In;
use miknah_terms::u256::U256;
use miknah_wallet::cross::Way;
use miknah_ui::menu::{Item, Row as MenuRow};

pub(super) const FIND_FROM: [u64; 3] = [10, 8_453, 42_161];
const DEADLINE_W: f32 = 150.0;
const HEX_HINT: &str = "0x\u{2026}";
const DAY: u64 = 86_400;

type Args = Vec<(&'static str, String)>;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct SendForm {
    chain: u64,
    token: String,
    amount: String,
    to: String,
    again: String,
    pick: Option<(String, String)>,
    all: bool,
}

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct SwapForm {
    chain: u64,
    pay: String,
    get: String,
    amount: String,
    slip: u32,
    mins: u32,
    gasless: Option<bool>,
    flips: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct CrossForm {
    from: u64,
    to: u64,
    token: String,
    amount: String,
    all: bool,
    flips: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub(in crate::window) struct TxFilter {
    q: String,
    from: String,
    to: String,
}

impl TxFilter {
    pub(super) fn last_month(now: u64) -> TxFilter {
        let day = miknah_contracts::when::day;
        TxFilter { q: String::new(), from: day(now.saturating_sub(30 * DAY)), to: day(now) }
    }

    fn finds(&self, x: &miknah_wallet::tx::Tx) -> bool {
        let q = self.q.trim().to_lowercase();
        let held = q.is_empty() || x.hash.contains(&q) || crate::house::purse::kind_word(x).to_lowercase().contains(&q) || x.title.as_ref().is_some_and(|t| t.to_lowercase().contains(&q));
        held && miknah_contracts::when::within(x.at, Some(&self.from), Some(&self.to))
    }
}

impl SendForm {
    pub(super) fn of(chain: u64, token: &str) -> SendForm {
        SendForm { chain, token: token.to_string(), ..SendForm::default() }
    }
}

fn listed(chain: u64) -> Vec<String> {
    k7::network_of(chain).map(|n| n.tokens.iter().map(|t| t.address.to_ascii_lowercase()).collect()).unwrap_or_default()
}

fn usdc_of(chain: u64) -> Option<String> {
    k7::cctp_at(chain).map(|c| c.usdc.to_ascii_lowercase()).or_else(|| listed(chain).into_iter().next())
}

impl SwapForm {
    pub(super) fn on(chain: u64) -> SwapForm {
        SwapForm { chain, pay: ETH.into(), get: usdc_of(chain).unwrap_or_default(), slip: k7::SLIPPAGE_DEFAULT_BPS, mins: k7::DEADLINE_DEFAULT_MINS, ..SwapForm::default() }
    }

    pub(super) fn gas_free(chain: u64) -> SwapForm {
        SwapForm { pay: usdc_of(chain).unwrap_or_default(), get: ETH.into(), gasless: Some(true), ..SwapForm::on(chain) }
    }

    pub(super) fn again(sh: &crate::shell::Shell, r: &miknah_wallet::flows::Row) -> SwapForm {
        let f = &r.flow;
        let coin = |x: &str| if is_eth(x) { ETH.to_string() } else { x.to_ascii_lowercase() };
        let decimals = if is_eth(&f.coin) { Some(k7::NATIVE_DECIMALS) } else { miknah_cli::book::coin(f.from, &f.coin, &sh.desk.data).1 };
        let amount = decimals.map(|d| miknah_literals::units::units_text(&f.amount, d, false)).unwrap_or_default();
        SwapForm { pay: coin(&f.coin), get: coin(f.kept(miknah_wallet::flows::KEEP_GET).unwrap_or_default()), amount, ..SwapForm::on(f.from) }
    }

    fn turn(&mut self) {
        let was = format!("{}{}>{}", self.chain, self.pay, self.get);
        flipped(&mut self.flips, was, format!("{}{}>{}", self.chain, self.get, self.pay), &mut self.amount);
        std::mem::swap(&mut self.pay, &mut self.get);
        self.gasless = None;
    }
}

fn flipped(kept: &mut Vec<(String, String)>, was: String, now: String, amount: &mut String) {
    kept.retain(|(k, _)| *k != was);
    kept.push((was, std::mem::take(amount)));
    *amount = kept.iter().find(|(k, _)| *k == now).map(|(_, v)| v.clone()).unwrap_or_default();
}

fn takes(from: u64, to: u64, token: &str) -> bool {
    way_of(from, to, token).is_some()
}

fn way_of(from: u64, to: u64, token: &str) -> Option<Way> {
    miknah_wallet::cross::way(Some(token).filter(|t| !is_eth(t)), from, to)
}

fn named(chain: u64, token: &str) -> Option<&'static str> {
    let is = |a: &str| a.eq_ignore_ascii_case(token);
    if k7::cctp_at(chain).is_some_and(|c| is(c.usdc)) {
        return Some("USDC");
    }
    if is(k7::OP_OLD_USDT) {
        return Some("USDT");
    }
    k7::network_of(chain)?.tokens.iter().find(|t| is(t.address)).map(|t| t.symbol)
}

fn lane_tokens(from: u64) -> Vec<String> {
    let mut out: Vec<String> = k7::lane_coins(from).into_iter().map(str::to_ascii_lowercase).collect();
    let back = listed(from).into_iter().filter(|t| eb::withdraw_targets(from).into_iter().any(|to| way_of(from, to, t) == Some(Way::Home)));
    out.extend(back.filter(|t| !out.contains(t)).collect::<Vec<_>>());
    out
}

pub(super) fn first_cross(home: &[u64], wallet: Option<&crate::house::purse::Wallet>) -> Option<CrossForm> {
    let mut all: Vec<(u64, u64, String, U256)> = Vec::new();
    for from in home {
        for token in lane_tokens(*from) {
            let to = home.iter().copied().filter(|to| takes(*from, *to, &token)).min_by_key(|to| way_of(*from, *to, &token) == Some(Way::Home));
            all.extend(to.map(|to| {
                let have = wallet.and_then(|w| w.have(*from, &token)).unwrap_or(U256::ZERO);
                (*from, to, token.clone(), have)
            }));
        }
    }
    let best = all.iter().map(|x| x.3).max_by(U256::cmp_u)?;
    all.into_iter().find(|x| x.3 == best).map(|(from, to, token, _)| CrossForm { from, to, token, ..CrossForm::default() })
}

pub(super) fn eth_targets(home: &[u64], from: u64) -> Vec<u64> {
    let mut out = crate::ethbridge::targets(home, from);
    out.extend(eb::withdraw_targets(from).into_iter().filter(|t| home.contains(t)));
    out
}

pub(super) fn eth_to(home: &[u64], from: u64) -> Option<u64> {
    eth_targets(home, from).first().copied().or_else(|| crate::ethbridge::to_of(home, from))
}

pub(super) fn eth_word(home: &[u64], from: u64) -> Key {
    match eth_targets(home, from).as_slice() {
        _ if !eb::withdraw_targets(from).is_empty() => Key::WdToMain,
        [to] if *to == eb::TO_OP.to => Key::FlowToOp,
        _ => Key::FlowToL2,
    }
}

impl CrossForm {
    pub(super) fn eth(from: u64, to: u64) -> CrossForm {
        CrossForm { from, to, ..CrossForm::default() }
    }

    fn turn(&mut self) {
        let was = format!("{}>{}", self.from, self.to);
        flipped(&mut self.flips, was, format!("{}>{}", self.to, self.from), &mut self.amount);
        self.all = false;
        std::mem::swap(&mut self.from, &mut self.to);
        self.keep_coin(self.to);
    }

    fn keep_coin(&mut self, was: u64) {
        let all = lane_tokens(self.from);
        if all.contains(&self.token) && was == self.from {
            return;
        }
        let same = named(was, &self.token).and_then(|n| all.iter().find(|t| named(self.from, t) == Some(n)));
        self.token = same.or_else(|| all.iter().find(|t| takes(self.from, self.to, t))).or_else(|| all.first()).cloned().unwrap_or_default();
    }

    fn args(&self) -> Args {
        let mut a: Args = vec![("from-chain", self.from.to_string()), ("to-chain", self.to.to_string())];
        if !is_eth(&self.token) {
            a.push(("token", self.token.clone()));
        }
        if !(self.all && is_eth(&self.token)) {
            a.push(("amount-text", self.amount.trim().to_string()));
        }
        a
    }
}

pub(super) fn mark_of(m: crate::ethbridge::LineMark) -> Mark {
    match m {
        crate::ethbridge::LineMark::Busy => Mark::Busy,
        crate::ethbridge::LineMark::Ok => Mark::Ok,
        crate::ethbridge::LineMark::Warn => Mark::Warn,
    }
}

pub(super) fn flow_keys(ui: &mut egui::Ui, keys: &[FlowKey]) -> Option<FlowGo> {
    let mut hit = None;
    for k in keys.iter().rev() {
        let role = if k.primary { Role::Commit } else { Role::Secondary };
        if key::show(ui, key::Key::new(&k.word, role).enabled(k.why.is_none()).why(k.why.as_deref().unwrap_or(""))).clicked() && k.why.is_none() {
            hit = Some(k.go.clone());
        }
    }
    hit
}

struct Typed {
    raw: Option<U256>,
    bad: bool,
}

struct Pick {
    token: String,
    name: String,
    trail: String,
}

fn coin_items<'a>(all: &'a [Pick], on: &str) -> Vec<Item<'a>> {
    all.iter().map(|p| Item::Row(MenuRow { label: &p.name, trail: &p.trail, check: Some(p.token.eq_ignore_ascii_case(on)), ..Default::default() })).collect()
}

struct Net {
    chain: u64,
    name: String,
    sub: String,
}

fn net_items(all: &[Net], on: u64) -> Vec<Item<'_>> {
    all.iter().map(|n| Item::Row(MenuRow { label: &n.name, sub: &n.sub, check: Some(n.chain == on), ..Default::default() })).collect()
}

fn bridge_name(chain: u64) -> &'static str {
    match chain {
        10 => "OP",
        8_453 => "Base",
        _ => "Arbitrum",
    }
}

fn private_node(chain: u64) -> Option<String> {
    let host = k7::swap_at(chain)?.private?;
    let nodes = miknah_literals::factory::row_of(chain)?.nodes;
    nodes.iter().find(|u| miknah_chain::seam::parse_url(u).is_ok_and(|x| x.host.eq_ignore_ascii_case(host))).map(|u| (*u).to_string())
}

pub(super) fn refused_as(name: &str) -> String {
    crate::house::refusal::line(crate::lang::lang(), name, "")
}

fn percent(bps: u32) -> String {
    format!("{}.{}%", bps / 100, bps % 100 / 10)
}

fn rate(out: &U256, out_d: u8, amount: &U256, in_d: u8, get: &str, pay: &str) -> Option<String> {
    let f = |x: &U256, d: u8| x.to_dec().parse::<f64>().ok().map(|v| v / 10f64.powi(i32::from(d)));
    let (o, a) = (f(out, out_d)?, f(amount, in_d)?);
    if o <= 0.0 || a <= 0.0 {
        return None;
    }
    let word = |x: f64| if x >= 1.0 {
        let text = format!("{x:.2}");
        let (int, frac) = text.split_once('.').unwrap_or((&text, "00"));
        format!("{}.{frac}", miknah_literals::units::units_text(int, 0, true))
    } else {
        format!("{x:.6}")
    };
    Some(if o >= a { format!("1 {pay} \u{2248} {} {get}", word(o / a)) } else { format!("1 {get} \u{2248} {} {pay}", word(a / o)) })
}

impl Win {
    fn have(&self, chain: u64, token: &str) -> Option<U256> {
        self.shell.desk.held.purse.wallet()?.have(chain, token)
    }

    fn decimals_of(&self, chain: u64, token: &str) -> Option<u8> {
        if is_eth(token) {
            return Some(k7::NATIVE_DECIMALS);
        }
        miknah_cli::book::coin(chain, token, &self.shell.desk.data).1.or_else(|| self.shell.desk.held.purse.wallet()?.decimals(chain, token))
    }

    fn typed(&self, chain: u64, token: &str, amount: &str) -> Typed {
        let a = amount.trim();
        let raw = self.decimals_of(chain, token).and_then(|d| miknah_literals::units::units_of(a, d).ok()).and_then(|x| U256::from_dec(&x));
        Typed { bad: !a.is_empty() && raw.is_none(), raw: raw.filter(|_| !a.is_empty()) }
    }

    fn plain(&self, chain: u64, token: &str, raw: &U256) -> String {
        self.decimals_of(chain, token).map(|d| miknah_literals::units::units_text(&raw.to_dec(), d, false)).unwrap_or_default()
    }

    fn units(&self, chain: u64, token: &str, raw: &U256) -> String {
        crate::house::coin::figure(&raw.to_dec(), self.decimals_of(chain, token))
    }

    fn sum_of(&self, chain: u64, token: &str, raw: &U256) -> String {
        crate::house::coin::amount(&raw.to_dec(), self.decimals_of(chain, token), &self.shell.coin_word(chain, token))
    }

    fn eth_free(&self, chain: u64, gas: u64) -> Option<U256> {
        let w = self.shell.desk.held.purse.wallet()?;
        let (have, fee) = (w.have(chain, ETH)?, miknah_wallet::send::of_wei(w.fee(chain, gas)?.saturating_mul(5) / 4));
        let (left, under) = have.overflowing_sub(&fee);
        Some(if under { U256::ZERO } else { left })
    }

    fn nets(&self) -> Vec<Net> {
        let one = |c: u64| Net { chain: c, name: self.house_chain_name(c), sub: fill1(if miknah_vault::chains::is_wallet(&self.shell.settings, c) { Key::WlChainWallet } else { Key::ChainNumbered }, &c.to_string()) };
        self.home_chains().into_iter().map(one).collect()
    }

    fn coins_on(&self, chain: u64) -> Vec<Pick> {
        let rows = miknah_vault::tokens::on_chain(&miknah_vault::tokens::shared(&self.shell.desk.data), chain);
        let tokens = std::iter::once(ETH.to_string()).chain(rows.into_iter().map(|t| t.address.to_ascii_lowercase()));
        tokens.map(|token| Pick { name: self.shell.coin_word(chain, &token), trail: self.have(chain, &token).map(|x| crate::house::coin::figure_tip(crate::lang::lang(), &x.to_dec(), self.decimals_of(chain, &token).map(u64::from)).shown).unwrap_or_default(), token }).collect()
    }

    fn cost(&self, chain: u64, gas: u64) -> Option<kv::Val> {
        self.shell.desk.held.purse.wallet()?.fee(chain, gas).map(|f| kv::Val::Amount(self.fee_said(chain, f)))
    }

    pub(super) fn fee_said(&self, chain: u64, wei: u128) -> miknah_ui::layer::Amount {
        let most = fill1(Key::CardAbout, &crate::house::queue::eth(&wei.to_string()));
        self.in_usd(chain, wei).map_or_else(|| miknah_ui::layer::Amount::new(most.clone(), most.clone()), |shown| miknah_ui::layer::Amount::new(shown, most.clone()))
    }

    fn in_usd(&self, chain: u64, wei: u128) -> Option<String> {
        let cents = self.shell.desk.held.purse.wallet()?.cents(chain, wei)?;
        Some(super::wallet::usd(&miknah_wallet::send::of_wei(cents)))
    }

    fn sheet_line(&self) -> Option<String> {
        self.shell.desk.held.said.as_ref().map(|s| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail))
    }

    pub(super) fn receive_word(&self) -> Key {
        if self.shell.desk.seat() == crate::house::shell::Seat::Paying { Key::WlReceive } else { Key::WlIn }
    }

    pub(super) fn receive_sheet(&mut self, ctx: &egui::Context) -> Option<Go> {
        let (me, word) = (self.shell.desk.addr.clone(), t(Key::Address));
        let title = t(self.receive_word());
        let plate = 200.0;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("wallet-receive", miknah_ui::house::address_face_w(ctx, word, plate)),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, title, "");
                miknah_ui::house::address_face(ui, word, &me, "", plate, |ui| super::card_sheets::qr_plate(ui, &format!("ethereum:{me}")));
            },
            |ui, ()| (foot_leave(ui, t(Key::ToastClose), true), key::key(ui, t(Key::IdDoCopy), Role::Secondary, true).clicked()),
        );
        let (close, copied) = out.foot;
        if copied {
            ctx.copy_text(me.clone());
            tell_copied(ctx, Some(me));
        }
        (close || out.esc).then_some(Go::Close)
    }

    fn address_picks(&self) -> Vec<(bool, String, String)> {
        let me = &self.shell.desk.addr;
        let seat = |r: miknah_vault::roles::Role| t(if r == miknah_vault::roles::Role::Author { Key::IdSeatAuthor } else { Key::IdSeatGrantee });
        let rows = self.shell.identities.as_ref().map(|r| r.rows.clone()).unwrap_or_default();
        let mut out: Vec<(bool, String, String)> = rows.iter().flat_map(|row| miknah_vault::roles::Role::ALL.into_iter().filter_map(move |s| Some((true, row.current(s)?.hex(), format!("{} \u{b7} {}", row.label, seat(s)))))).filter(|(_, a, _)| !a.eq_ignore_ascii_case(me)).collect();
        let book = self.shell.desk.held.book.as_ref().and_then(|b| b.entries.as_ref()).and_then(|e| e.as_ref().ok());
        out.extend(book.into_iter().flatten().map(|e| (false, e.address.clone(), e.label.clone())));
        out
    }

    pub(super) fn send_sheet(&mut self, ctx: &egui::Context, mut f: SendForm) -> Option<Go> {
        let was = format!("{f:?}");
        let native = is_eth(&f.token);
        let coin = self.shell.coin_word(f.chain, &f.token);
        let have = self.have(f.chain, &f.token);
        let free = if native { self.eth_free(f.chain, crate::house::purse::NATIVE_GAS) } else { have };
        let typed = self.typed(f.chain, &f.token, &f.amount);
        let over = matches!((&typed.raw, &have), (Some(x), Some(h)) if x.cmp_u(h).is_gt());
        let to = f.to.trim().to_string();
        let shaped = miknah_galeed::hexform::is_hex20(&to.to_ascii_lowercase());
        let picks = self.address_picks();
        let serving = self.shell.desk.seat() == crate::house::shell::Seat::Serving;
        let vouched = picks.iter().any(|(_, a, _)| a.eq_ignore_ascii_case(&to));
        let twice = serving && shaped && !vouched;
        let differ = twice && !f.again.trim().is_empty() && !f.again.trim().eq_ignore_ascii_case(&to);
        let gas = if native { crate::house::purse::NATIVE_GAS } else { crate::house::purse::TOKEN_GAS };
        let fee = self.cost(f.chain, gas);
        let dry = !native && self.eth_free(f.chain, gas).is_some_and(|x| x.is_zero());
        let busy = self.card_busy();
        let why = self.shell.write_why(crate::house::shell::Write::Chain(f.chain));
        let ready = !busy && why.is_none() && !over && !dry && typed.raw.is_some_and(|x| !x.is_zero()) && shaped && (!twice || !f.again.trim().is_empty() && !differ);
        let shorts: Vec<String> = picks.iter().map(|(_, a, _)| miknah_contracts::table::short(a)).collect();
        let mut items: Vec<Item> = Vec::new();
        for (i, (seat, _, name)) in picks.iter().enumerate() {
            if i == 0 || picks[i - 1].0 != *seat {
                if i > 0 {
                    items.push(Item::Sep);
                }
                items.push(Item::Head(t(if *seat { Key::WlSegSeats } else { Key::NavAddrbook })));
            }
            items.push(Item::Row(if *seat { MenuRow { label: name, sub: &shorts[i], ..Default::default() } } else { MenuRow { label: name, trail: &shorts[i], ..Default::default() } }));
        }
        let rows_at: Vec<usize> = items.iter().enumerate().filter(|(_, x)| matches!(x, Item::Row(_))).map(|(i, _)| i).collect();
        let said = self.shell.desk.held.said.clone();
        let chain_name = self.house_chain_name(f.chain);
        let (mut all, mut picked) = (false, None);
        let word = t(Key::WlCommon);
        let width = miknah_ui::house::address_face_w(ctx, t(Key::Address), 0.0).max(tk::SHEET_W);
        let (_, hit, back) = Self::sheet_pick(ctx, "wallet-send", width, |ui, keys| {
            Self::sheet_head(ui, &fill1(Key::WlSendCoin, &coin), &chain_name);
            fields::stack(ui, |ui, st| {
                let told = over.then_some((t(Key::ErrESWAPOVER), true));
                let changed = st.field(ui, t(Key::OrdersAmount), None, told, |ui, w| {
                    let inner = |ui: &mut egui::Ui| {
                        let hit = fields::inner_key(ui, t(Key::WlMax), None).clicked();
                        let _ = paint::text(ui, &coin, Type::Note, c(C::Ink2));
                        ui.add_space(tk::S1);
                        hit
                    };
                    let (r, hit) = fields::joined(ui, &mut f.amount, "0", w, fields::Look { mono: true, bad: over || typed.bad, ..Default::default() }, Some(inner));
                    all = hit == Some(true);
                    r.changed()
                });
                f.all &= !changed;
                let shown = f.pick.as_ref().filter(|(a, _)| a.eq_ignore_ascii_case(&to)).map(|(_, s)| (s.as_str(), false));
                let told = if to.is_empty() || shaped { shown } else { Some((t(Key::FaultWhatAddressShape), true)) };
                picked = st.field(ui, t(Key::WlTo), None, told, |ui, w| {
                    let look = fields::Look { mono: true, bad: !to.is_empty() && !shaped, ..Default::default() };
                    let menu = (!picks.is_empty()).then_some(|ui: &mut egui::Ui| miknah_ui::menu::inner_menu_key(ui, "wallet-common", word, miknah_ui::house::MENU_PICK_W, &items));
                    fields::joined(ui, &mut f.to, HEX_HINT, w, look, menu).1.flatten()
                });
                if twice {
                    st.field(ui, t(Key::WlToAgain), None, differ.then_some((t(Key::ErrEP7AGAIN), true)), |ui, w| fields::line(ui, &mut f.again, HEX_HINT, w, fields::Look { mono: true, bad: differ, ..Default::default() }));
                }
            });
            let mut rows: Vec<(&str, kv::Val)> = Vec::new();
            rows.extend(have.as_ref().map(|h| (t(Key::WlHave), kv::Val::mono(self.shell.figure(f.chain, &f.token, &h.to_dec())))));
            rows.extend(fee.clone().map(|w| (t(if native { Key::WlFeeKept } else { Key::WlFee }), w)));
            if !rows.is_empty() {
                miknah_ui::house::notes(ui, |ui| kv::kv(ui, &rows));
            }
            Self::sheet_said(ui, "wallet-send-said", said.as_ref());
            if dry && said.is_none() {
                Self::fee_way(ui, f.chain);
            }
            Self::sheet_keys(keys, t(Key::CfBack), Some((t(Key::WlSend), Role::Commit, ready)));
            keys.note = if dry { crate::fill!(Key::FlowNoGasWhyHere; chain_name) } else { why.clone().unwrap_or_default() };
        });
        if all {
            match free {
                Some(x) if !x.is_zero() => {
                    f.amount = self.plain(f.chain, &f.token, &x);
                    f.all = true;
                }
                _ => self.shell.desk.held.said = Some(crate::house::parts::Said::bad(if native { miknah_wallet::send::E_NO_ETH } else { miknah_wallet::send::E_NO_TOKEN }, "")),
            }
        }
        if let Some((seat, a, name)) = picked.and_then(|i| rows_at.iter().position(|r| *r == i)).and_then(|n| picks.get(n)) {
            f.to = a.clone();
            f.again.clear();
            f.pick = Some((a.clone(), fill1(if *seat { Key::WlFromSeat } else { Key::WlFromBook }, name)));
        }
        if format!("{f:?}") != was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Send(Box::new(f.clone())));
        }
        if back {
            return Some(Go::Close);
        }
        (hit == Some(0)).then(|| {
            let mut args: Args = vec![("chain", f.chain.to_string()), ("to", to)];
            if !native {
                args.push(("token", f.token.clone()));
            }
            if !(native && f.all) {
                args.push(("amount-text", f.amount.trim().to_string()));
            }
            if twice {
                args.push(("to-again", f.again.trim().to_string()));
            }
            Go::Step(Step::WlSend, args)
        })
    }

    pub(super) fn swap_sheet(&mut self, ctx: &egui::Context, mut f: SwapForm) -> Option<Go> {
        use miknah_wallet::swap::{route, Route};
        let was = format!("{f:?}");
        let some = |x: &str| (!is_eth(x)).then(|| x.to_string());
        let way = route(f.chain, some(&f.pay).as_deref(), some(&f.get).as_deref());
        let same = f.pay.eq_ignore_ascii_case(&f.get);
        let wrap = matches!(way, Route::Wrap | Route::Unwrap);
        let typed = self.typed(f.chain, &f.pay, &f.amount);
        let raw = typed.raw.filter(|x| !x.is_zero());
        let have = self.have(f.chain, &f.pay);
        let eth = self.have(f.chain, ETH);
        let offered = miknah_wallet::gasless::offered(f.chain, some(&f.pay).as_deref(), some(&f.get).as_deref()) && !self.shell.settings.test_mode();
        let free = offered && f.gasless.unwrap_or_else(|| eth.is_some_and(|x| x.is_zero()));
        let coin_arg = |x: &str| if is_eth(x) { k7::FLOW_COIN_NATIVE.to_string() } else { x.to_string() };
        let quoted = raw.filter(|_| !same && (way == Route::Pool)).map(|x| {
            let mut args: Args = vec![("chain", f.chain.to_string()), ("from-token", coin_arg(&f.pay)), ("to-token", coin_arg(&f.get)), ("amount", x.to_dec()), ("slippage-bps", f.slip.to_string())];
            if free {
                args.push(("gasless", "true".into()));
            }
            self.shell.quote("wallet-quote", &args)
        });
        let asking = matches!(quoted, Some(None));
        let quote = quoted.flatten();
        let q = quote.as_ref().and_then(|q| q.got.as_ref().ok());
        let refused = quote.as_ref().and_then(|q| q.got.as_ref().err()).map(|s| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail));
        let num = |path: &str| q.map(|v| text(v, path)).and_then(|x| U256::from_dec(&x));
        let out = if wrap { raw } else { num("quote.out") };
        let least = if wrap { raw } else { num("quote.minOut") };
        let (pay_word, get_word) = (self.shell.coin_word(f.chain, &f.pay), self.shell.coin_word(f.chain, &f.get));
        let legs = q.map(|v| text(v, "quote.legs")).and_then(|x| x.parse::<u64>().ok()).unwrap_or(1);
        let no_mev = q.is_some_and(|v| !text(v, "quote.viaGone").is_empty()) && !free;
        let fee = if wrap { self.shell.desk.held.purse.wallet().and_then(|w| w.fee(f.chain, k7::SWAP_APPROVE_GAS)) } else { q.map(|v| text(v, "fee")).and_then(|x| x.parse::<u128>().ok()) };
        let need = fee.map(|x| miknah_wallet::send::of_wei(x)).map(|x| if is_eth(&f.pay) { miknah_standard::ladder::plus(&x, &raw.unwrap_or(U256::ZERO)) } else { x });
        let dry = !free && matches!((&need, &eth), (Some(n), Some(e)) if n.cmp_u(e).is_gt()) && raw.is_some();
        let over = matches!((&raw, &have), (Some(x), Some(h)) if x.cmp_u(h).is_gt());
        let busy = self.card_busy();
        let flying = self.shell.desk.held.purse.flows().iter().any(|r| matches!(r.flow.kind.as_str(), k7::FLOW_SWAP | k7::FLOW_GASLESS) && r.flow.from == f.chain && !matches!(r.state, miknah_wallet::flows::State::Filled | miknah_wallet::flows::State::Expired) && !(r.flow.kind == k7::FLOW_SWAP && !free && r.flow.coin.eq_ignore_ascii_case(&coin_arg(&f.pay)) && matches!(r.state, miknah_wallet::flows::State::Approved | miknah_wallet::flows::State::Failed)));
        let half = self.shell.desk.held.said.is_some() && self.shell.desk.held.purse.flows().iter().any(|r| r.flow.kind == k7::FLOW_SWAP && r.flow.from == f.chain && r.state == miknah_wallet::flows::State::Approved);
        let stop = match way {
            Route::NoContract | Route::NoWeth => Some(refused_as("E_SWAP_NO_CONTRACT")),
            Route::Same => Some(t(Key::WlSameCoins).to_string()),
            _ if flying && !wrap => Some(refused_as("E_SWAP_IN_FLIGHT")),
            _ if over => Some(t(Key::ErrESWAPOVER).to_string()),
            _ if dry && way == Route::Unwrap => Some(refused_as("E_UNWRAP_FEE")),
            _ => refused.or_else(|| self.shell.write_why(crate::house::shell::Write::Chain(f.chain))),
        };
        let nets: Vec<Net> = self.nets();
        let coins = self.coins_on(f.chain);
        let pays: Vec<&Pick> = coins.iter().filter(|p| self.have(f.chain, &p.token).is_some_and(|x| !x.is_zero())).collect();
        let pays: Vec<Pick> = pays.into_iter().map(|p| Pick { token: p.token.clone(), name: p.name.clone(), trail: p.trail.clone() }).collect();
        let none = [Item::Row(MenuRow { label: t(Key::WlNoCoin), disabled: true, ..Default::default() })];
        let pay_items = if pays.is_empty() { none.to_vec() } else { coin_items(&pays, &f.pay) };
        let get_items = coin_items(&coins, &f.get);
        let net_rows = net_items(&nets, f.chain);
        let mins: Vec<String> = k7::DEADLINE_MINS.iter().map(|m| fill1(Key::MinutesN, &m.to_string())).collect();
        let min_items: Vec<Item> = mins.iter().zip(k7::DEADLINE_MINS).map(|(w, m)| Item::Row(MenuRow { label: w, check: Some(m == f.mins), ..Default::default() })).collect();
        let shown = |x: &U256, token: &str| self.sum_of(f.chain, token, x);
        let mut rows: Vec<(&str, kv::Val)> = Vec::new();
        if free {
            if let Some(v) = q {
                rows.extend(out.as_ref().map(|x| (t(Key::CandsTabQuotes), kv::Val::text(shown(x, ETH)))));
                rows.extend(least.as_ref().map(|x| (t(Key::WlMinGet), kv::Val::text(shown(x, ETH)))));
                rows.extend(num("quote.serviceFee").map(|x| (t(Key::GlServiceFee), kv::Val::text(fill1(Key::GlServiceFeeValue, &self.units(f.chain, &f.pay, &x))))));
                rows.extend(text(v, "quote.validTo").parse::<u64>().ok().map(|x| (t(Key::BoExpiry), kv::Val::text(miknah_contracts::when::minute(x)))));
                rows.push((t(Key::FlowRoute), kv::Val::text(t(Key::GlVia))));
            }
        } else if wrap && raw.is_some() {
            rows.push((t(Key::CandsTabQuotes), kv::Val::text(format!("1 {pay_word} = 1 {get_word}"))));
            rows.push((t(Key::FlowRoute), kv::Val::text(t(Key::WlRouteWrap))));
        } else if let (Some(v), Some(o), Some(a)) = (q, &out, &raw) {
            let units = (self.decimals_of(f.chain, &f.get).unwrap_or_default(), self.decimals_of(f.chain, &f.pay).unwrap_or_default());
            rows.extend(rate(o, units.0, a, units.1, &get_word, &pay_word).map(|w| (t(Key::CandsTabQuotes), kv::Val::text(w))));
            rows.extend(text(v, "quote.impactBps").parse::<u32>().ok().filter(|b| *b >= 100).map(|b| (t(Key::WlImpact), kv::Val::Mark(Mark::Warn, fill1(Key::WlAbout, &percent(b))))));
            rows.extend(least.as_ref().map(|x| (t(Key::WlMinGet), kv::Val::text(shown(x, &f.get)))));
            if !is_eth(&f.pay) {
                let sum = shown(a, &f.pay);
                let said = match (text(v, "approval.method").as_str(), v.get("approval").and_then(|x| x.get("reset")) == Some(&In::Bool(true))) {
                    ("none", _) => t(Key::WlApproveNone).to_string(),
                    ("permit", _) => fill1(Key::WlApprovePermit, &sum),
                    (_, true) => fill1(Key::WlApproveReset, &sum),
                    _ => fill1(Key::WlApproveOnly, &sum),
                };
                rows.push((t(Key::WlKindApprove), kv::Val::text(said)));
            }
            let via = text(v, "quote.via");
            rows.push((t(Key::FlowRoute), kv::Val::text(if via.is_empty() { t(Key::WlRouteSwap).to_string() } else { fill1(Key::WlRouteSwapOne, k7::swap_at(f.chain).and_then(|x| x.private).unwrap_or(&via)) })));
        }
        rows.extend(fee.filter(|_| !free).map(|x| (t(Key::WlFee), kv::Val::Amount(self.fee_said(f.chain, x)))));
        let shown_out = match &out {
            Some(x) => self.units(f.chain, &f.get, x),
            None if asking => "\u{2026}".into(),
            None => "0".into(),
        };
        let ready = !busy && stop.is_none() && !dry && raw.is_some() && (wrap || q.is_some()) && !same;
        let note = match () {
            () if stop.is_some() => stop.clone().unwrap_or_default(),
            () if dry => crate::fill!(Key::FlowNoGasWhyHere; self.house_chain_name(f.chain)),
            () if free => t(Key::GlFoot).to_string(),
            () if no_mev => String::new(),
            () if legs == 2 => t(Key::WlSwapNote2).to_string(),
            () if legs == 3 => t(Key::WlSwapNote3).to_string(),
            () => String::new(),
        };
        let said = self.shell.desk.held.said.clone();
        let (mut all, mut pay_pick, mut get_pick, mut turn, mut net_pick, mut min_pick, mut slip_pick, mut toggled) = (false, None, None, false, None, None, None, false);
        let spec = sheet::Spec::new("wallet-swap", miknah_ui::metrics::MODAL_WIDE_W);
        let chain_name = self.house_chain_name(f.chain);
        let have_said = have.as_ref().map(|h| fill1(Key::WlAvailableOf, &self.shell.figure(f.chain, &f.pay, &h.to_dec()))).unwrap_or_default();
        let (_, hit, back) = Self::sheet_pick_as(ctx, spec, |ui, keys| {
            Self::sheet_head(ui, t(Key::WlSwap), "");
            if no_mev {
                states::banner(ui, states::Banner::Warn, t(Key::WlNoMev), |_| {});
            }
            fields::stack(ui, |ui, st| {
                st.field(ui, t(Key::SetChain), None, None, |ui, _| net_pick = miknah_ui::house::select(ui, "wallet-swap-chain", &chain_name, !busy, &net_rows));
                let ((a, p), g, x) = miknah_ui::house::pair(
                    ui,
                    "wallet-swap",
                    t(Key::WlFlip),
                    !busy,
                    |ui| {
                        miknah_ui::house::leg(ui, t(Key::WlKindPay), &have_said, |ui, room| miknah_ui::house::figure_edit(ui, "wallet-swap-pay", &mut f.amount, "0", room, !busy), |ui| {
                            let pick = miknah_ui::house::coin_chip(ui, "wallet-swap-pay", &pay_word, !busy, &pay_items);
                            (miknah_ui::house::link(ui, t(Key::WlMax), !busy && have.is_some_and(|h| !h.is_zero())), pick)
                        })
                        .1
                    },
                    |ui| miknah_ui::house::leg(ui, t(Key::WlGet), "", |ui, room| miknah_ui::house::figure_shown(ui, &shown_out, room), |ui| miknah_ui::house::coin_chip(ui, "wallet-swap-get", if same { "\u{2014}" } else { &get_word }, !busy, &get_items)).1,
                );
                (all, pay_pick, get_pick, turn) = (a, p, g, x);
                if !wrap && way == Route::Pool {
                    let at = k7::SLIPPAGE_BPS.iter().position(|b| *b == f.slip).unwrap_or(0);
                    (slip_pick, min_pick) = st.pair_w(
                        ui,
                        DEADLINE_W,
                        |ui, st| st.field(ui, t(Key::WlSlip), None, None, |ui, _| miknah_ui::house::slider(ui, "wallet-swap-slip", k7::SLIPPAGE_BPS.len(), at, |i| k7::SLIPPAGE_BPS.get(i).map(|b| percent(*b)).unwrap_or_default())),
                        |ui, st| st.field(ui, t(Key::WlDeadline), None, None, |ui, _| miknah_ui::house::select(ui, "wallet-swap-mins", &fill1(Key::MinutesN, &f.mins.to_string()), !busy, &min_items)),
                    );
                }
            });
            if offered {
                card::form(ui, |ui, form| {
                    form.key("wallet-gasless");
                    toggled = form.switch(ui, t(Key::GlSwitch), t(Key::GlTakesFee), free, !busy);
                });
            }
            if free {
                states::hint(ui, t(Key::GlCanSee));
            }
            if !rows.is_empty() {
                kv::kv(ui, &rows);
            }
            if dry && said.is_none() {
                Self::fee_way(ui, f.chain);
            }
            if half {
                states::hint(ui, t(Key::FlowHalfSwap));
            }
            Self::sheet_said(ui, "wallet-swap-said", said.as_ref());
            let word = match way {
                _ if free => t(Key::GlSign).to_string(),
                Route::Wrap => t(Key::WlKindWrap).to_string(),
                Route::Unwrap => t(Key::WlKindUnwrap).to_string(),
                _ if legs > 1 => fill1(Key::WlSwapLegs, &legs.to_string()),
                _ => t(Key::WlSwap).to_string(),
            };
            if no_mev {
                Self::sheet_keys_n(keys, t(Key::CfBack), &[(t(Key::WlByTable), Role::Commit, ready), (t(Key::WlAddBack), Role::Secondary, true)]);
            } else {
                Self::sheet_keys(keys, t(Key::CfBack), Some((&word, Role::Commit, ready)));
            }
            keys.note = note.clone();
        });
        if let Some(n) = net_pick.and_then(|i| nets.get(i)).filter(|n| n.chain != f.chain) {
            f = SwapForm { slip: f.slip, mins: f.mins, ..SwapForm::on(n.chain) };
        }
        if let Some(p) = pay_pick.and_then(|i| pays.get(i)) {
            f.pay = p.token.clone();
            f.gasless = None;
        }
        if let Some(p) = get_pick.and_then(|i| coins.get(i)) {
            f.get = p.token.clone();
            f.gasless = None;
        }
        if turn {
            f.turn();
        }
        if let Some(b) = slip_pick.and_then(|i| k7::SLIPPAGE_BPS.get(i)) {
            f.slip = *b;
        }
        if let Some(m) = min_pick.and_then(|i| k7::DEADLINE_MINS.get(i)) {
            f.mins = *m;
        }
        if toggled {
            f.gasless = Some(!free);
        }
        if all {
            let most = if is_eth(&f.pay) { self.eth_free(f.chain, k7::SWAP_GAS_FLOOR) } else { have };
            match most {
                Some(x) if !x.is_zero() => f.amount = self.plain(f.chain, &f.pay, &x),
                _ => self.shell.desk.held.said = Some(crate::house::parts::Said::bad(miknah_wallet::send::E_NO_ETH, "")),
            }
        }
        if format!("{f:?}") != was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Swap(Box::new(f.clone())));
        }
        if back {
            return Some(Go::Close);
        }
        if hit == Some(1) {
            if let Some(url) = private_node(f.chain) {
                self.typed.node_new.insert(f.chain, url);
            }
            self.net_page();
            return None;
        }
        (hit == Some(0)).then(|| {
            let mut args: Args = vec![("chain", f.chain.to_string()), ("amount", raw.unwrap_or(U256::ZERO).to_dec())];
            match way {
                Route::Wrap => return Go::Step(Step::WlWrap, args),
                Route::Unwrap => return Go::Step(Step::WlUnwrap, args),
                _ => {}
            }
            args.extend([("from-token", coin_arg(&f.pay)), ("to-token", coin_arg(&f.get)), ("slippage-bps", f.slip.to_string())]);
            args.extend(least.map(|x| ("min-out", x.to_dec())));
            if free {
                args.push(("gasless", "true".into()));
            } else {
                args.push(("deadline-mins", f.mins.to_string()));
                if no_mev {
                    args.push(("via", miknah_wallet::swap::VIA_TABLE.into()));
                }
            }
            Go::Step(Step::WlSwap, args)
        })
    }

    fn cross_rows(&self, f: &CrossForm, q: Option<&In>) -> Vec<(String, kv::Val)> {
        let (from, to) = (self.house_chain_name(f.from), self.house_chain_name(f.to));
        let row = |k: Key, v: String| (t(k).to_string(), kv::Val::text(v));
        let way = way_of(f.from, f.to, &f.token);
        let back = way == Some(Way::Home);
        let coin = self.shell.coin_word(f.from, &f.token);
        let legs: Vec<Key> = q.and_then(|v| v.get("calls")).and_then(In::as_arr).unwrap_or(&[]).iter().filter_map(|x| match text(x, "kind").as_str() {
            miknah_wallet::flows::STEP_RESET => Some(Key::XLegReset),
            miknah_wallet::flows::STEP_APPROVE => Some(Key::WlKindApprove),
            miknah_wallet::flows::STEP_BURN => Some(Key::XLegBurn),
            miknah_wallet::flows::STEP_DEPOSIT => Some(Key::FlowDepositKey),
            _ => None,
        }).collect();
        let named = legs.iter().map(|k| t(*k)).collect::<Vec<_>>().join(t(Key::ListJoin));
        let bridge = |c: u64| fill1(Key::FlowRouteOf, bridge_name(c));
        let mut out = Vec::new();
        if back {
            out.push(row(Key::FlowRoute, bridge(f.from)));
            if let Some(v) = q {
                let days = text(v, "claimAfter").parse::<u64>().unwrap_or_default().div_ceil(DAY);
                out.push(row(Key::FlowArrive, fill1(Key::WdArriveDays, &days.to_string())));
                out.push(row(Key::FlowTxs, crate::fill!(Key::WdTxs; from, to)));
                let eth = |k: &str| crate::house::queue::eth(&text(v, k));
                out.push((fill1(Key::WdL1, &to), kv::Val::text(crate::fill!(Key::WdL1Value; eth("l1Have"), eth("l1Need")))));
            }
        } else if is_eth(&f.token) {
            let arb = crate::ethbridge::arb(f.from, f.to);
            out.push(row(Key::FlowRoute, bridge(f.to)));
            out.push(row(Key::FlowArrive, t(if arb { Key::FlowArriveArb } else { Key::FlowArriveOp }).to_string()));
            out.push(row(Key::FlowTxs, fill1(Key::FlowTxsOne, &from)));
        } else if way == Some(Way::Circle) {
            out.push(row(Key::FlowRoute, t(Key::XRouteCctp).to_string()));
            out.push(row(Key::FlowArrive, t(Key::XArriveCctp).to_string()));
            if !legs.is_empty() {
                out.push(row(Key::FlowTxs, crate::fill!(Key::XTxsCctp; from, legs.len().to_string(), named, to)));
            }
            out.push(row(Key::FlowClaim, fill1(Key::XClaimGas, &to)));
        } else {
            out.push(row(Key::FlowRoute, bridge(f.to)));
            out.push(row(Key::FlowArrive, crate::fill!(Key::XArriveDep; to, coin)));
            if !legs.is_empty() {
                out.push(row(Key::FlowTxs, crate::fill!(Key::XTxsDep; from, legs.len().to_string(), named)));
            }
        }
        if let Some(fee) = q.and_then(|v| text(v, "fee").parse::<u128>().ok()) {
            out.push((t(Key::WlFee).to_string(), kv::Val::Amount(self.fee_said(f.from, fee))));
        }
        out
    }

    fn route_note(&self, from: u64) -> Option<String> {
        let name = self.house_chain_name(from);
        let lanes = lane_tokens(from);
        let others = self.coins_on(from).iter().any(|p| !is_eth(&p.token) && !lanes.contains(&p.token) && self.have(from, &p.token).is_some_and(|x| !x.is_zero()));
        let eth = !eb::targets(from).is_empty() || !eb::withdraw_targets(from).is_empty();
        let head = match (eth, others) {
            (true, false) => return None,
            (true, true) => Key::XOthersNoLane,
            (false, true) => Key::XEthOthersNoLane,
            (false, false) => Key::XEthNoLane,
        };
        let via = k7::cctp_at(from).is_some() && k7::swap_at(from).is_some();
        let gap = if crate::lang::lang() == crate::lang::Lang::Zh { "" } else { " " };
        Some(if via { format!("{}{gap}{}", fill1(head, &name), t(Key::XViaSwapUsdc)) } else { fill1(head, &name) })
    }

    pub(super) fn cross_sheet(&mut self, ctx: &egui::Context, mut f: CrossForm) -> Option<Go> {
        let was = format!("{f:?}");
        let way = way_of(f.from, f.to, &f.token);
        let (has_lane, back_lane) = (way.is_some(), way == Some(Way::Home));
        let typed = self.typed(f.from, &f.token, &f.amount);
        let raw = typed.raw.filter(|x| !x.is_zero());
        let have = self.have(f.from, &f.token);
        let over = matches!((&raw, &have), (Some(x), Some(h)) if x.cmp_u(h).is_gt());
        let quote = raw.filter(|_| has_lane && !over).and_then(|_| self.shell.quote("wallet-bridge", &f.args()));
        let q = quote.as_ref().and_then(|q| q.got.as_ref().ok());
        let refused = quote.as_ref().and_then(|q| q.got.as_ref().err()).cloned();
        let dry = refused.as_ref().is_some_and(|s| s.name == crate::house::refusal::NO_FEE || s.name == miknah_wallet::send::E_NO_ETH);
        let half = self.shell.desk.held.purse.flows().iter().find(|r| r.state == miknah_wallet::flows::State::Approved && r.flow.from == f.from && r.flow.coin.eq_ignore_ascii_case(&f.token) && r.flow.kind != k7::FLOW_SWAP).map(|r| t(if r.flow.kind == k7::FLOW_CCTP { Key::FlowHalfBurn } else { Key::FlowHalfDeposit }));
        let cctp = way == Some(Way::Circle);
        let approve = q.and_then(|v| v.get("calls")).and_then(In::as_arr).is_none_or(|c| c.len() > 1);
        let stop = match () {
            () if !has_lane => Some(t(Key::XNoLane).to_string()),
            () if half.is_some() => half.map(str::to_string),
            () if over => Some(t(Key::ErrESWAPOVER).to_string()),
            () if dry => Some(crate::fill!(Key::FlowNoGasWhyHere; self.house_chain_name(f.from))),
            () => refused.as_ref().map(|s| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail)).or_else(|| self.shell.write_why(crate::house::shell::Write::Chain(f.from))),
        };
        let gas = if cctp { self.have(f.to, ETH) } else { None };
        let to_name = self.house_chain_name(f.to);
        let claim = self.shell.desk.held.purse.wallet().and_then(|w| w.fee(f.to, k7::CLAIM_GAS)).map(miknah_wallet::send::of_wei);
        let banner = match (cctp, &gas, &claim) {
            (false, ..) => None,
            (true, None, _) => Some((fill1(Key::XGasUnread, &to_name), false)),
            (true, Some(g), _) if g.is_zero() => Some((fill1(Key::XGasNone, &to_name), true)),
            (true, Some(g), Some(n)) if g.cmp_u(n).is_lt() => Some((fill1(Key::XGasShort, &to_name), true)),
            _ => None,
        };
        let brings = eb::lane(1, f.to).is_some() && self.home_chains().contains(&1);
        let rows = self.cross_rows(&f, q);
        let coins: Vec<Pick> = {
            let lanes = lane_tokens(f.from);
            self.coins_on(f.from).into_iter().filter(|p| !is_eth(&p.token) && (lanes.contains(&p.token) || self.have(f.from, &p.token).is_some_and(|x| !x.is_zero()))).collect()
        };
        let nets = self.nets();
        let (from_items, to_items, items) = (net_items(&nets, f.from), net_items(&nets, f.to), coin_items(&coins, &f.token));
        let coin = self.shell.coin_word(f.from, &f.token);
        let have_said = have.as_ref().map(|h| fill1(Key::WlAvailableOf, &self.shell.figure(f.from, &f.token, &h.to_dec()))).unwrap_or_default();
        let busy = self.card_busy();
        let word = match (cctp, back_lane, approve) {
            _ if !has_lane => t(Key::XCross).to_string(),
            (true, _, true) => t(Key::XApproveCross).to_string(),
            (true, ..) => t(Key::XCross).to_string(),
            (_, true, _) => t(Key::WdKey).to_string(),
            (_, _, true) => t(Key::XApproveDeposit).to_string(),
            _ => fill1(Key::XDeposit, &to_name),
        };
        let ready = !busy && stop.is_none() && raw.is_some() && q.is_some();
        let note = stop.clone().filter(|_| has_lane && raw.is_some() || half.is_some()).unwrap_or_else(|| if back_lane { t(Key::WdFoot).to_string() } else { String::new() });
        let route_note = self.route_note(f.from);
        let eth_lane = !eth_targets(&self.home_chains(), f.from).is_empty();
        let from_name = self.house_chain_name(f.from);
        let said = self.shell.desk.held.said.clone();
        let (mut a, mut b, mut turn, mut all, mut pick, mut bring, mut net) = (None, None, false, false, None, false, false);
        let spec = sheet::Spec::new("wallet-cross", miknah_ui::metrics::MODAL_WIDE_W);
        let (_, hit, back) = Self::sheet_pick_as(ctx, spec, |ui, keys| {
            Self::sheet_head(ui, t(Key::XCross), "");
            fields::stack(ui, |ui, _| {
                (a, b, turn) = miknah_ui::house::pair(
                    ui,
                    "wallet-cross",
                    t(Key::WlFlip),
                    !busy,
                    |ui| miknah_ui::house::chain_leg(ui, "wallet-cross-from", t(Key::FlowFrom), &from_name, !busy, &from_items),
                    |ui| miknah_ui::house::chain_leg(ui, "wallet-cross-to", t(Key::FlowTo), &to_name, !busy, &to_items),
                );
                (all, pick) = miknah_ui::house::leg(
                    ui,
                    t(Key::OrdersAmount),
                    &have_said,
                    |ui, room| {
                        if miknah_ui::house::figure_edit(ui, "wallet-cross-amount", &mut f.amount, "0", room, !busy).changed() {
                            f.all = false;
                        }
                    },
                    |ui| {
                        let pick = miknah_ui::house::coin_chip(ui, "wallet-cross-coin", &coin, !busy, &items);
                        (miknah_ui::house::link(ui, t(Key::WlMax), !busy && have.is_some_and(|h| !h.is_zero())), pick)
                    },
                )
                .1;
            });
            if has_lane {
                let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                miknah_ui::house::notes(ui, |ui| kv::kv(ui, &refs));
            } else {
                states::banner(ui, states::Banner::Note, t(Key::XNoLane), |_| {});
            }
            if let Some((w, short)) = &banner {
                bring = states::banner(ui, states::Banner::Warn, w, |ui| *short && brings && key::key(ui, t(Key::XBringEth), Role::Secondary, true).clicked());
            }
            if dry && said.is_none() {
                Self::fee_way(ui, f.from);
            }
            if let Some(n) = &route_note {
                states::hint(ui, n);
            }
            net = eth_lane && miknah_ui::house::quiet_link(ui, t(Key::XEthLine));
            Self::sheet_said(ui, "wallet-cross-said", said.as_ref());
            Self::sheet_keys(keys, t(Key::CfBack), Some((&word, Role::Commit, ready)));
            keys.note = note.clone();
        });
        if bring {
            let to = f.to;
            self.net_page();
            return Some(Go::Next(Card::EthBridge(Box::new(CrossForm::eth(1, to)))));
        }
        if net {
            self.net_page();
            return None;
        }
        if let Some(n) = a.and_then(|i| nets.get(i)).map(|n| n.chain).filter(|n| *n != f.from) {
            let was = f.from;
            if f.to == n {
                f.to = f.from;
            }
            (f.from, f.amount, f.all) = (n, String::new(), false);
            f.keep_coin(was);
        }
        if let Some(n) = b.and_then(|i| nets.get(i)).map(|n| n.chain).filter(|n| *n != f.to) {
            if f.from == n {
                f.from = f.to;
                f.keep_coin(n);
            }
            f.to = n;
        }
        if turn {
            f.turn();
        }
        if let Some(p) = pick.and_then(|i| coins.get(i)) {
            f.token = p.token.clone();
        }
        if all {
            if let Some(x) = have.filter(|x| !x.is_zero()) {
                f.amount = self.plain(f.from, &f.token, &x);
            }
        }
        if format!("{f:?}") != was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Cross(Box::new(f.clone())));
        }
        if back {
            return Some(Go::Close);
        }
        (hit == Some(0)).then(|| Go::Step(Step::WlBridge, f.args()))
    }

    pub(super) fn eth_why(&self, from: u64, to: u64) -> Option<String> {
        if !self.home_chains().contains(&to) {
            return Some(fill1(Key::FlowAddTo, &crate::house::coin::chain_name(to, None)));
        }
        let flying = self.shell.desk.held.purse.flows().iter().any(|r| r.flow.kind == k7::FLOW_ETH_DEPOSIT && r.flow.from == from && r.flow.to == to);
        flying.then(|| t(Key::FlowInFlight).to_string())
    }

    pub(super) fn eth_sheet(&mut self, ctx: &egui::Context, mut f: CrossForm) -> Option<Go> {
        let was = format!("{f:?}");
        self.shell.wallet_turn();
        let home = self.home_chains();
        let word = eth_word(&home, f.from);
        let leaves = word == Key::WdToMain;
        let targets = eth_targets(&home, f.from);
        let typed = self.typed(f.from, ETH, &f.amount);
        let raw = typed.raw.filter(|x| !x.is_zero());
        let have = self.have(f.from, ETH);
        let free = self.eth_free(f.from, k7::TOKEN_DEPOSIT_GAS);
        let over = !f.all && matches!((&raw, &have), (Some(x), Some(h)) if x.cmp_u(h).is_gt());
        let lane_why = self.eth_why(f.from, f.to);
        let quote = raw.filter(|_| !over && lane_why.is_none()).and_then(|_| self.shell.quote("wallet-bridge", &f.args()));
        let q = quote.as_ref().and_then(|q| q.got.as_ref().ok());
        let refused = quote.as_ref().and_then(|q| q.got.as_ref().err()).cloned();
        let stop = lane_why.or_else(|| over.then(|| t(Key::ErrESWAPOVER).to_string())).or_else(|| refused.as_ref().map(|s| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail))).or_else(|| self.shell.write_why(crate::house::shell::Write::Chain(f.from)));
        let title = match word {
            Key::WdToMain => Key::WdSheetTitle,
            Key::FlowToOp => Key::FlowSheetTitle,
            _ => Key::FlowSheetTitleL2,
        };
        let nets: Vec<Net> = self.nets().into_iter().filter(|n| targets.contains(&n.chain)).collect();
        let items = net_items(&nets, f.to);
        let to_name = crate::house::coin::chain_name(f.to, None);
        let busy = self.card_busy();
        let short = refused.as_ref().is_some_and(|s| s.name == "E_FLOW_L1_SHORT").then_some(1);
        let rows: Vec<(String, kv::Val)> = [(t(Key::FlowFrom).to_string(), kv::Val::text(self.house_chain_name(f.from))), (t(Key::FlowTo).to_string(), kv::Val::text(to_name.clone()))].into_iter().chain(self.cross_rows(&f, q)).collect();
        let said = self.shell.desk.held.said.clone();
        let have_said = have.as_ref().map(|h| fill1(Key::WlAvailableOf, &crate::house::queue::eth(&h.to_dec()))).unwrap_or_default();
        let ready = !busy && stop.is_none() && raw.is_some() && q.is_some();
        let (mut all, mut pick) = (false, None);
        let (_, hit, back) = Self::sheet_pick(ctx, "eth-bridge", tk::SHEET_W, |ui, keys| {
            Self::sheet_head(ui, t(title), "");
            fields::stack(ui, |ui, st| {
                if nets.len() > 1 {
                    st.field(ui, t(Key::FlowTo), None, None, |ui, _| pick = miknah_ui::house::select(ui, "eth-bridge-to", &to_name, !busy, &items));
                }
                let changed = st.field(ui, t(Key::OrdersAmount), None, Some((&have_said, false)), |ui, w| {
                    let inner = |ui: &mut egui::Ui| {
                        let hit = fields::inner_key(ui, t(Key::WlMax), None).clicked();
                        let _ = paint::text(ui, k7::NATIVE_SYMBOL, Type::Note, c(C::Ink2));
                        ui.add_space(tk::S1);
                        hit
                    };
                    let (r, hit) = fields::joined(ui, &mut f.amount, "0", w, fields::Look { mono: true, bad: over || typed.bad, ..Default::default() }, Some(inner));
                    all = hit == Some(true);
                    r.changed()
                });
                f.all &= !changed;
            });
            let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            kv::kv(ui, &refs);
            Self::sheet_said(ui, "eth-bridge-said", said.as_ref());
            if let Some(on) = short.filter(|_| said.is_none()) {
                Self::fee_way(ui, on);
            }
            Self::sheet_keys(keys, t(Key::CfBack), Some((t(if leaves { Key::WdKey } else { Key::FlowDepositKey }), Role::Commit, ready)));
            keys.note = stop.clone().filter(|_| raw.is_some()).unwrap_or_else(|| if leaves { t(Key::WdFoot).to_string() } else { String::new() });
        });
        if all {
            if let Some(x) = free.filter(|x| !x.is_zero()) {
                f.amount = self.plain(f.from, ETH, &x);
                f.all = true;
            }
        }
        if let Some(n) = pick.and_then(|i| nets.get(i)) {
            f.to = n.chain;
        }
        if format!("{f:?}") != was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::EthBridge(Box::new(f.clone())));
        }
        if back {
            return Some(Go::Close);
        }
        (hit == Some(0)).then(|| Go::Step(Step::WlBridge, f.args()))
    }

    pub(super) fn find_sheet(&mut self, ctx: &egui::Context, mut from: u64, mut tx: String) -> Option<Go> {
        let busy = self.card_busy();
        let said = self.sheet_line();
        let nets = self.nets();
        let items = net_items(&nets, from);
        let name = self.house_chain_name(from);
        let given = tx.trim().to_ascii_lowercase();
        let shaped = miknah_galeed::hexform::is_hex32(&given);
        let mut pick = None;
        let (changed, go, back) = Self::sheet_go(ctx, "wallet-find", tk::SHEET_WIDE, (t(Key::FindGo), Role::Commit, shaped && !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::FindTitle), t(Key::FindSub));
            fields::stack(ui, |ui, st| {
                st.field(ui, t(Key::FindSource), None, None, |ui, _| pick = miknah_ui::house::select(ui, "wallet-find-from", &name, !busy, &items));
                st.field(ui, t(Key::WlHash), None, said.as_deref().map(|s| (s, true)), |ui, w| fields::line(ui, &mut tx, HEX_HINT, w, fields::Look { mono: true, bad: said.is_some(), ..Default::default() })).changed()
            })
        });
        let picked = pick.and_then(|i| nets.get(i)).map(|n| n.chain).filter(|n| *n != from);
        if changed || picked.is_some() {
            from = picked.unwrap_or(from);
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Find { from, tx });
        }
        if go {
            return Some(Go::Step(Step::WlFind, vec![("tx", given), ("from-chain", from.to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn flow_sheet(&mut self, ctx: &egui::Context, id: &str) -> Option<Go> {
        let row = self.shell.desk.held.purse.flow(id).cloned();
        let view = row.as_ref().map(|r| self.shell.flow_view(r));
        let url = row.as_ref().and_then(|r| r.explorer.clone());
        let (mut open, mut copied) = (false, None);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("wallet-flow", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                let (Some(r), Some(v)) = (&row, &view) else {
                    Self::sheet_head(ui, t(Key::WlFlowOne), "");
                    fields::rows(ui, |ui, f| f.note(ui, t(Key::WlFlowGone)));
                    return;
                };
                Self::sheet_head(ui, &v.head, "");
                ui.horizontal_top(|ui| {
                    let _ = mark::mark(ui, mark_of(v.mark));
                    ui.add_space(tk::S2);
                    let _ = ui.add(egui::Label::new(egui::RichText::new(&v.sub).font(Type::Strong.font()).color(c(C::Ink))).wrap());
                });
                fields::rows(ui, |ui, f| {
                    if r.flow.from == r.flow.to {
                        let _ = f.info(ui, t(Key::SetChain), card::Show::Text(&self.house_chain_name(r.flow.from)));
                    } else {
                        let _ = f.info(ui, t(Key::FlowFrom), card::Show::Text(&self.house_chain_name(r.flow.from)));
                        let _ = f.info(ui, t(Key::FlowTo), card::Show::Text(&self.house_chain_name(r.flow.to)));
                    }
                    let _ = f.info(ui, t(Key::OrdersAmount), card::Show::Mono(&self.shell.flow_amount(r)));
                    let _ = f.info(ui, t(Key::WlStarted), card::Show::Mono(&miknah_contracts::when::minute(r.flow.began)));
                    open = url.is_some() && f.go(ui, t(Key::OrdersExplorer), "", true, "").clicked();
                    let mut rows = vec![(t(Key::QueueSentFrom), kv::Val::mono(r.flow.key.clone()))];
                    rows.extend(r.flow.steps.iter().rev().find(|s| !s.tx.is_empty()).map(|s| (t(Key::WlHash), kv::Val::mono(s.tx.clone()))));
                    let (detail, widest) = detail_rows_of(ui, &rows);
                    copied = f.details(ui, "wallet-flow-detail", t(Key::SetEvidence), &detail, widest);
                });
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        tell_copied(ctx, copied);
        if let Some(u) = url.filter(|_| open) {
            self.open_link(&u);
        }
        (out.foot || out.esc).then_some(Go::Close)
    }

    fn tx_title(&self, x: &miknah_wallet::tx::Tx) -> String {
        let kind = crate::house::purse::kind_word(x);
        x.title.as_ref().map_or_else(|| kind.clone(), |t| format!("{kind} \u{b7} {t}"))
    }

    pub(super) fn txs_sheet(&mut self, ctx: &egui::Context, mut f: TxFilter) -> Option<Go> {
        let was = (f.q.clone(), f.from.clone(), f.to.clone());
        let found: Vec<miknah_wallet::tx::Tx> = self.shell.desk.held.purse.txs().iter().filter(|x| f.finds(x)).cloned().collect();
        let now = self.shell.desk.now();
        let cols = [table::col("", table::Col::Px(miknah_ui::house::COL_TIME)), table::col("", miknah_ui::house::REST), table::col_r("", table::Col::Auto { min: miknah_ui::house::COL_AMOUNT, max: f32::MAX }), table::CHEV];
        let generation = listed_gen(self.shell.desk.rows_gen, &format!("{}{}{}", f.q, f.from, f.to));
        let mut open = None;
        let out = sheet::show(
            ctx,
            sheet::Spec::new("wallet-txs-more", PICK_WIDE_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::WlTxMore), "");
                let mut range = (f.from.clone(), f.to.clone());
                search_row(ui, "wallet-txs-search", &mut f.q, t(Key::WlTxSearch), &mut range, now);
                (f.from, f.to) = range;
                let make = |i: usize| {
                    let x = &found[i];
                    table::Row { cells: vec![table::Cell::Mono(miknah_contracts::when::short(x.at)), table::Cell::Text(self.tx_title(x)), table::Cell::Mono(self.tx_amount(x)), table::Cell::Chev], click: true, ..Default::default() }
                };
                open = table::table_with(ui, "wallet-txs-more-rows", table::Spec::new(&cols, generation).empty(t(Key::HomeNone)), found.len(), make).clicked;
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        if let Some(x) = open.and_then(|i| found.get(i)) {
            return Some(Go::Next(Card::TxOne { hash: x.hash.clone() }));
        }
        if was != (f.q.clone(), f.from.clone(), f.to.clone()) {
            self.hx.up.card = Some(Card::TxMore(Box::new(f)));
        }
        (out.foot || out.esc).then_some(Go::Close)
    }

    pub(super) fn tx_sheet(&mut self, ctx: &egui::Context, hash: &str) -> Option<Go> {
        let Some(x) = self.shell.desk.held.purse.txs().iter().find(|x| x.hash == hash).cloned() else { return Some(Go::Close) };
        let swapped = x.what == miknah_wallet::tx::GASLESS;
        let state = match x.state.as_str() {
            miknah_cli::send::INCLUDED if swapped => (Key::WlTxGasless, Mark::Ok),
            miknah_cli::send::INCLUDED => (Key::WlMined, Mark::Ok),
            miknah_cli::send::REVERTED => (Key::WlReverted, Mark::Warn),
            miknah_cli::send::LOST => (Key::LostHead, Mark::Warn),
            _ => (Key::QueueWaiting, Mark::Busy),
        };
        let mut rows: Vec<(&str, kv::Val)> = Vec::new();
        let amount = match (&x.bought, swapped) {
            (Some(got), true) => crate::fill!(Key::WlTxPaidGot; self.tx_amount(&x), crate::house::queue::eth(got)),
            _ => self.tx_amount(&x),
        };
        rows.push((t(Key::OrdersAmount), kv::Val::text(amount)));
        match (&x.service_fee, &x.fee, swapped) {
            (Some(fee), _, true) => rows.push((t(Key::GlServiceFee), kv::Val::text(fill1(Key::GlServiceFeeValue, &self.units(x.chain, x.token.as_deref().unwrap_or(ETH), &U256::from_dec(fee).unwrap_or(U256::ZERO)))))),
            (_, Some(fee), _) => {
                let shown = crate::house::queue::eth(fee);
                let usd = fee.parse::<u128>().ok().filter(|_| !x.partial).and_then(|w| self.in_usd(x.chain, w));
                rows.push((t(Key::WlFee), match usd {
                    Some(u) => kv::Val::Amount(miknah_ui::layer::Amount::new(u, shown)),
                    None => kv::Val::text(if x.partial { fill1(Key::WlFeePartial, &shown) } else { shown }),
                }));
            }
            _ => rows.push((t(Key::WlFee), kv::Val::text("\u{2014}"))),
        }
        rows.push((t(Key::SetZkState), kv::Val::Mark(state.1, t(state.0).to_string())));
        if swapped {
            rows.push((t(Key::FlowRoute), kv::Val::text(t(Key::GlVia))));
        }
        let url = k7::explorer_tx(x.chain, &x.hash).filter(|_| !swapped);
        let (mut open, mut copied) = (false, None);
        let (title, net) = (self.tx_title(&x), self.house_chain_name(x.chain));
        let out = sheet::show(
            ctx,
            sheet::Spec::new("wallet-tx", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, &title, &net);
                let _ = paint::text(ui, &miknah_contracts::when::minute(x.at), Type::Mono, c(C::Ink2));
                kv::kv(ui, &rows);
                fields::rows(ui, |ui, f| {
                    open = url.is_some() && f.go(ui, t(Key::OrdersExplorer), "", true, "").clicked();
                    let mut more = vec![(t(Key::WlHash), kv::Val::mono(x.hash.clone()))];
                    if !swapped {
                        more.push((t(Key::WlFrom), kv::Val::mono(x.from.clone())));
                    }
                    let (detail, widest) = detail_rows_of(ui, &more);
                    copied = f.details(ui, "wallet-tx-detail", t(Key::SetEvidence), &detail, widest);
                });
            },
            |ui, ()| (foot_leave(ui, t(Key::ToastClose), true), key::key(ui, t(Key::RcCopy), Role::Secondary, true).clicked()),
        );
        if out.foot.1 {
            ctx.copy_text(x.hash.clone());
            copied = Some(x.hash.clone());
        }
        tell_copied(ctx, copied);
        if let Some(u) = url.filter(|_| open) {
            self.open_link(&u);
        }
        (out.foot.0 || out.esc).then_some(Go::Close)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USDC1: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
    const USDT10: &str = k7::OP_OLD_USDT;

    #[test]
    fn a_direction_turned_twice_has_its_amount_back() {
        let mut f = SwapForm { amount: "5".into(), ..SwapForm::on(1) };
        f.turn();
        assert_eq!((f.pay.as_str(), f.get.as_str(), f.amount.as_str()), (USDC1, ETH, ""));
        f.amount = "7".into();
        f.turn();
        assert_eq!((f.amount.as_str(), f.pay.as_str()), ("5", ETH), "victim: one who looks at the other direction and has to type his amount again");
        f.turn();
        assert_eq!(f.amount, "7");
    }

    #[test]
    fn the_first_crossing_offered_is_the_one_there_is_money_for() {
        assert!(first_cross(&[1], None).is_none(), "one chain crosses nowhere");
        let f = first_cross(&[1, 10], None).expect("a lane");
        assert!(takes(f.from, f.to, &f.token));
        assert!(takes(10, 1, USDT10) && !takes(1, 42_161, "0xdac17f958d2ee523a2206206994597c13d831ec7"));
    }

    #[test]
    fn turning_a_crossing_round_swaps_the_chains_and_keeps_the_coin() {
        let of = |from, to, token: &str| CrossForm { from, to, token: token.into(), ..CrossForm::default() };
        let usdc = |c| usdc_of(c).expect("a USDC");
        let mut f = of(1, 10, USDC1);
        f.turn();
        assert_eq!((f.from, f.to, f.token.clone(), way_of(10, 1, &f.token)), (10, 1, usdc(10), Some(Way::Circle)), "victim: one who turns the sheet round to bring his USDC back and sends USDT by a road of seven days");
        f.turn();
        assert_eq!((f.from, f.token.as_str()), (1, USDC1));
        let mut t = of(1, 10, "0xdac17f958d2ee523a2206206994597c13d831ec7");
        t.turn();
        assert_eq!(t.token, USDT10.to_ascii_lowercase());
        let mut b = of(1, 10, USDC1);
        (b.from, b.to) = (8_453, 10);
        b.keep_coin(1);
        assert_eq!(b.token, usdc(8_453));
    }

    #[test]
    fn eth_goes_from_mainnet_to_the_chains_at_home_and_back_from_op_and_base() {
        assert_eq!((eth_word(&[1, 10], 1), eth_word(&[1, 10, 8_453], 1), eth_word(&[1, 10], 10)), (Key::FlowToOp, Key::FlowToL2, Key::WdToMain));
        assert_eq!((eth_to(&[1, 10], 10), eth_targets(&[1, 10], 1)), (Some(1), vec![10]));
        assert!(eth_to(&[42_161], 42_161).is_none());
    }

    #[test]
    fn the_private_node_offered_back_is_the_one_the_chain_ships_with() {
        assert_eq!(private_node(1).as_deref(), Some("https://rpc.mevblocker.io"));
        assert_eq!(private_node(10), None);
    }

    #[test]
    fn a_rate_is_told_from_the_dearer_coin() {
        let n = U256::from_u64;
        assert_eq!(rate(&n(3_000_000), 6, &n(1_000_000_000_000_000_000), 18, "USDC", "ETH").as_deref(), Some("1 ETH \u{2248} 3.00 USDC"));
        assert_eq!(rate(&n(1_000_000_000_000_000_000), 18, &n(3_000_000), 6, "ETH", "USDC").as_deref(), Some("1 ETH \u{2248} 3.00 USDC"));
        assert_eq!(rate(&n(3_412_600_000), 6, &n(1_000_000_000_000_000_000), 18, "USDC", "ETH").as_deref(), Some("1 ETH \u{2248} 3,412.60 USDC"));
        assert_eq!(rate(&n(0), 6, &n(1), 18, "a", "b"), None);
    }
}
