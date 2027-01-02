use core::cmp::Ordering::{Greater, Less};

use miknah_amend::chain::{register, Ground, Head as Before};
use miknah_amend::doc::Amendment;
use miknah_amend::token::Token;
use miknah_chain::view;
use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_terms::derive::{Action, Party};
use miknah_terms::fee::{escrow_of, Escrow, Held};
use miknah_terms::u256::U256;

use crate::abi::Val;
use crate::call;
use crate::chain::{live, Asked, Claim, Live, Standing};
use crate::consent::{act_digest, fund_now, key_of, Consenting};
use crate::fault::{self, Fault, Refusal, Words, R};
use crate::feed::{self, Seen};
use crate::gas;
use crate::gate::{Act, Filing, Name};
use crate::ladder::{self, landing, Overdue};
use crate::order::{is_zero, panel_of, Deal, Frozen, Init};
use crate::named;
use crate::periods;
use crate::present;
use crate::sol;
use crate::state::{claim_due, claimant, draw_lapsed, releasable, seat_due};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Party,
    pub fund: String,
    pub amount: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    pub act: Name,
    pub moves: Vec<Move>,
    pub pushes: u64,
    pub route: bool,
    pub overdue: Option<Overdue>,
    pub idle: bool,
}

struct Desk<'a> {
    asked: Asked<'a>,
    d: &'a Deal,
    act: Name,
    from: &'a str,
    moves: Vec<Move>,
    only_named: bool,
}

impl Desk<'_> {
    fn sums(&self, text: impl Into<String>, sums: &[U256]) -> Words {
        Words::of(text, self.d.chain, &self.d.offer().token, sums)
    }

    fn no<T>(&self, name: &'static str, why: impl Into<Words>) -> R<T> {
        Err(Fault::refused(name, None, Some(self.act), why))
    }

    fn need(&self, held: bool, name: &'static str, why: impl Into<Words>) -> R<()> {
        if held { Ok(()) } else { self.no(name, why) }
    }

    fn is_from(&self, who: &str) -> bool {
        self.from.eq_ignore_ascii_case(who)
    }

    fn pull(&mut self, side: Party, fund: &str, amount: U256) -> R<()> {
        if amount.is_zero() {
            return Ok(());
        }
        let token = &self.d.offer().token;
        let before = self.moves.iter().filter(|m| m.fund.eq_ignore_ascii_case(fund)).fold(U256::ZERO, |s, m| ladder::plus(&s, &m.amount));
        let want = ladder::plus(&before, &amount);
        if self.only_named {
            self.moves.push(Move { from: side, fund: fund.to_string(), amount });
            return Ok(());
        }
        let (has, allowed) = (self.asked.balance(token, fund)?, self.asked.allowance(token, fund)?);
        if has.cmp_u(&want) == Less || allowed.cmp_u(&want) == Less  {
            let side = side.name();
            return self.no("TransferFailed", self.sums(format!("{side} 金库 {fund} 余额 {{0}} 额度 {{1}} 要 {{2}}"), &[has, allowed, want]));
        }
        self.moves.push(Move { from: side, fund: fund.to_string(), amount });
        Ok(())
    }

    fn party(&self, l: &Live) -> R<()> {
        self.need(self.is_from(&l.serving) || self.is_from(&l.paying), "NotParty", format!("{} 不是任何一方的现行钥", self.from))
    }

    fn consented(&self, l: &Live, p: Party, digest: [u8; 32], slot: &[u8]) -> R<bool> {
        Consenting { key: key_of(self.d, p), current: l.current(p), digest, slot, sender: self.from }.given(&self.asked)
    }

    fn one_side(&self, l: &Live, p: Party, a: &Action, slot: &[u8]) -> R<()> {
        self.need(self.consented(l, p, act_digest(self.d, a), slot)?, "BadConsent", format!("{} 的同意不成立", p.name()))
    }

    fn both_sides(&self, l: &Live, digest: [u8; 32], serving: &[u8], paying: &[u8]) -> R<()> {
        self.need(self.consented(l, Party::Serving, digest, serving)?, "BadServingSig", "服务方的同意不成立")?;
        self.need(self.consented(l, Party::Paying, digest, paying)?, "BadPayingSig", "付款方的同意不成立")
    }

    fn claim<'l>(&self, l: &'l Live, n: u64) -> R<&'l Claim> {
        match usize::try_from(n).ok().and_then(|i| l.claims.get(i)) {
            Some(c) => Ok(c),
            None => self.no("BadClaim", format!("没有第 {n} 起索赔")),
        }
    }

    fn claim_at<'l>(&self, l: &'l Live, n: u64, step: u64) -> R<&'l Claim> {
        let c = self.claim(l, n)?;
        self.need(c.step == step, "NotOpen", format!("第 {n} 起索赔在第 {} 步", c.step))?;
        let (until, what) = if step == 1 { (c.respond_by, "应诉窗") } else { (c.follow_by, "跟进窗") };
        self.need(l.now.timestamp <= until, "WindowClosed", format!("{what} 止于 {until}"))?;
        Ok(c)
    }

    fn period(&self, l: &Live, n: u64) -> R<(U256, U256)> {
        let s = &l.status;
        self.need(n == s.settled && periods::begun(self.d, l, n), "BadPeriod", format!("第 {n} 期:下一未结的是第 {} 期", s.settled))?;
        let dues = ladder::dues_of(self.d, l, n, n);
        let standby = ladder::standby(self.d, l, &dues);
        self.need(!dues.overflowing_add(&standby).1, "FeeOverflow", "期费加待命费超出范围")?;
        Ok((dues, standby))
    }
}

fn guard_of(t: &Token) -> u8 {
    match t {
        Token::ChainSeq => 1,
        Token::ChainPrev => 2,
        Token::ChainItems => 4,
        Token::ChainDues => 5,
        Token::ChainDeposit => 6,
        Token::ChainBond => 7,
        Token::ChainCap => 8,
        Token::ChainOverflow => 9,
        _ => 3,
    }
}

pub struct Nets {
    pub paying_in: U256,
    pub serving_in: U256,
}

pub fn amended(d: &Deal, l: &Live, a: &Amendment) -> Result<Option<Nets>, u8> {
    let figures = figures(d, l, a)?;
    let brought = |x: Option<miknah_amend::wide::Wide>| x.map(|x| x.or_zero().narrow().unwrap_or(U256::MAX));
    Ok(brought(figures.paying_net).zip(brought(figures.serving_net)).map(|(paying_in, serving_in)| Nets { paying_in, serving_in }))
}

pub fn figures(d: &Deal, l: &Live, a: &Amendment) -> Result<miknah_amend::chain::Figures, u8> {
    let o = d.offer();
    let quote = d.settled_quote().unwrap_or_else(|| d.quote.clone());
    let rows = |n: u64| ladder::times(&l.escrow.lf, &U256::from_u64(n));
    let (paying_rows, serving_rows) = if o.serving_row_by == 0 { (2, 0) } else { (1, 1) };
    let before = Before {
        seq: l.head.seq,
        hash: l.head.hash,
        dues: l.head.dues,
        own: l.items.own.iter().map(|x| (x.amount, x.period)).collect(),
        refs: u64::MAX,
        paying_total: Some(ladder::plus(&ladder::plus(&l.escrow.deposit, &l.escrow.reserve), &rows(paying_rows))),
        serving_total: Some(ladder::plus(&l.escrow.bond, &rows(serving_rows))),
    };
    let bare = Amendment { refs_add: Vec::new(), refs_remove: Vec::new(), ..a.clone() };
    let ground = Ground { quote: &quote, period: o.period, in_advance: o.in_advance, serving_row_by: o.serving_row_by };
    register(&ground, &before, &bare).map(|(_, f)| f).map_err(|t| guard_of(&t))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Priced {
    Direct,
    At(Frozen),
    Stale(String),
    Overflow,
}

struct Price {
    value: U256,
    decimals: u64,
}

fn price_of(net: &Net, at: u64, now: u64, source: &str, max_stale: u64) -> R<Result<Price, String>> {
    if is_zero(source) {
        return Ok(Ok(Price { value: U256::ONE, decimals: 0 }));
    }
    let r = match feed::observe(net, at, source)? {
        Seen::Anomaly(why) => return Ok(Err(why)),
        Seen::Round(r) => r,
    };
    let value = U256::from_dec(&r.answer).filter(|v| !v.is_zero() && v.0[2] == 0 && v.0[3] == 0);
    Ok(match value {
        Some(value) if r.updated_at <= now && feed::fresh_enough(&r.answer, r.updated_at, now, max_stale) => Ok(Price { value, decimals: r.decimals }),
        _ => Err(format!("价源 {source} 的答是 {},更新于 {},此刻 {now},至多旧 {max_stale} 秒", r.answer, r.updated_at)),
    })
}

fn decimals_of(net: &Net, at: u64, token: &str) -> R<Option<u64>> {
    let got = match crate::chain::call_raw(net, token, &call::feed_decimals()?, at) {
        Ok(b) => b.value,
        Err(f) if crate::chain::reverted(&f) => return Ok(None),
        Err(f) => return Err(f),
    };
    let word = got.get(..32).and_then(|w| <[u8; 32]>::try_from(w).ok()).map(|w| U256::from_be(&w));
    Ok(word.filter(|n| n.cmp_u(&U256::from_u64(DECIMALS_MAX)) != Greater).map(|n| n.0[0]))
}

const DECIMALS_MAX: u64 = 36;

fn scaled(x: U256, places: u64) -> Option<U256> {
    (0..places).try_fold(x, |x, _| x.mul_wide(&U256::from_u64(10)).narrow())
}

fn places_of(net: &Net, d: &Deal, at: u64) -> R<Option<(u64, u64)>> {
    Ok(decimals_of(net, at, &d.offer().token)?.zip(decimals_of(net, at, &d.quote.fee_unit)?))
}

fn ratio_at(token: &Price, unit: &Price, (token_places, unit_places): (u64, u64)) -> Option<(U256, U256)> {
    let (up, down) = (token.decimals + token_places, unit.decimals + unit_places);
    if up >= down { scaled(unit.value, up - down).map(|n| (n, token.value)) } else { scaled(token.value, down - up).map(|n| (unit.value, n)) }
}

pub fn ratio_of(net: &Net, d: &Deal, price_token: &U256, price_unit: &U256, at: u64) -> R<Option<(U256, U256)>> {
    let feed = |source: &str, value: &U256| -> R<Option<Price>> {
        if is_zero(source) {
            return Ok(Some(Price { value: U256::ONE, decimals: 0 }));
        }
        Ok(decimals_of(net, at, source)?.map(|decimals| Price { value: *value, decimals }))
    };
    let (Some(token), Some(unit), Some(places)) = (feed(&d.quote.feed_token, price_token)?, feed(&d.quote.feed_unit, price_unit)?, places_of(net, d, at)?) else { return Ok(None) };
    Ok(ratio_at(&token, &unit, places).filter(|(n, m)| !n.is_zero() && !m.is_zero()))
}

pub fn price(net: &Net, d: &Deal, now: u64, at: u64) -> R<Priced> {
    let q = &d.quote;
    if q.direct() {
        return Ok(Priced::Direct);
    }
    let token = match price_of(net, at, now, &q.feed_token, q.max_stale)? {
        Ok(p) => p,
        Err(why) => return Ok(Priced::Stale(why)),
    };
    let unit = match price_of(net, at, now, &q.feed_unit, q.max_stale)? {
        Ok(p) => p,
        Err(why) => return Ok(Priced::Stale(why)),
    };
    let Some(places) = places_of(net, d, at)? else {
        return Ok(Priced::Stale("结算币或参照币答不出精度".into()));
    };
    let ratio = ratio_at(&token, &unit, places);
    let carry = |v: &U256| if v.is_zero() { Some(U256::ZERO) } else { ratio.and_then(|(n, m)| ladder::mul_div_up(v, &n, &m)) };
    Ok(match (carry(&q.fee_fixed), carry(&q.fee_min), carry(&q.fee_max), carry(&q.amount_cap)) {
        (Some(fixed), Some(min), Some(max), Some(cap)) => Priced::At(Frozen { fixed, min, max, cap }),
        _ => Priced::Overflow,
    })
}

pub fn opening_escrow(net: &Net, d: &Deal, at: u64) -> R<Option<Escrow>> {
    let frozen = match price(net, d, view::now(net, at)?.0.timestamp, at)? {
        Priced::Direct => None,
        Priced::At(f) => Some(f),
        Priced::Stale(_) | Priced::Overflow => return Ok(None),
    };
    Ok(head_escrow(&Deal { frozen, ..d.clone() }).and_then(Result::ok))
}

pub fn head_escrow(d: &Deal) -> Option<Result<Escrow, ()>> {
    let (o, q) = (d.offer(), d.settled_quote()?);
    Some(escrow_of(&Held { quote: &q, fee: &o.fee, counted: &o.fee, deposit_periods: o.deposit_periods, deposit_extra: &o.deposit_extra, bond: &o.bond, serving_row_by: o.serving_row_by }).map_err(|_| ()))
}

fn opening(k: &mut Desk<'_>, net: &Net, i: &Init) -> R<()> {
    let d = k.d;
    let o = d.offer();
    if i.terms != d.terms || i.quote != d.quote.bytes {
        return Err(Fault::Form("激活的条款与报价不是这一份合同的".into()));
    }
    match k.asked.standing(&d.instance)? {
        Standing::Ours => {
            let s = crate::chain::status_of(&k.asked.one(&d.instance, call::view(&sol::STATUS, &[])?)?)?;
            k.need(s.phase == 0, "AlreadyInitialized", "合同已经激活")?;
        }
        Standing::Absent => {}
        Standing::Other(got) => return Err(Fault::CodeHash { want: k7::PROXY_CODE_HASH.to_string(), got }),
    }
    let (now, _) = view::now(net, k.asked.at)?;
    k.need(!crate::offered::expired(now.timestamp, o.expiry), "Expired", format!("要约止于 {},此刻 {}", o.expiry, now.timestamp))?;
    let (serving, paying) = (k.asked.current(&o.serving_key)?, k.asked.current(&d.terms.paying_key)?);
    let picked = d.picked();
    if !d.by_guild() {
        let judge = k.asked.current(&picked.judge)?;
        k.need(judge != serving && judge != paying, "PartyJudge", "判官与一方是同一条记录")?;
    }
    k.need(d.quote.token.eq_ignore_ascii_case(&o.token), "BadQuote", "报价的结算币不是条款的")?;
    let serving_side = Consenting { key: &o.serving_key, current: &serving, digest: d.offer_digest(), slot: &i.serving, sender: k.from };
    k.need(serving_side.opens(&k.asked)?, "BadServingSig", "服务方对要约的同意不成立")?;
    let paying_side = Consenting { key: &d.terms.paying_key, current: &paying, digest: d.contract_digest(), slot: &i.paying, sender: k.from };
    k.need(paying_side.opens(&k.asked)?, "BadPayingSig", "付款方对合同的同意不成立")?;
    let priced = price(net, d, now.timestamp, k.asked.at)?;
    if matches!(priced, Priced::Direct | Priced::At(_)) {
        for (who, key, fund) in [("服务方", &o.serving_key, &o.serving_fund), ("付款方", &d.terms.paying_key, &d.terms.paying_fund)] {
            k.need(fund.eq_ignore_ascii_case(key) || k.asked.bound(key, fund)?, "FundUnbound", format!("{who} 金库 {fund} 没有绑定"))?;
        }
    }
    k.need(!k.asked.taken(&o.struct_hash())?, "OfferTaken", "这份要约已开过一份合同")?;
    let frozen = match priced {
        Priced::Stale(why) => return k.no("RateStale", why),
        Priced::Overflow => return k.no("FeeOverflow", "换算后的数额超出范围"),
        Priced::At(f) => Some(f),
        Priced::Direct => None,
    };
    let d = &Deal { frozen, ..d.clone() };
    let held = match head_escrow(d) {
        Some(Ok(held)) => held,
        _ => return k.no("FeeOverflow", "托管的数额超出范围"),
    };
    let cap = d.settled_quote().map_or(U256::ZERO, |q| q.amount_cap);
    k.need(cap.is_zero() || o.fee.cmp_u(&cap) != Greater, "OverCap", k.sums("期费 {0} 上限 {1}", &[o.fee, cap]))?;
    if d.by_guild() {
        frozen_panel(k, net, i, &picked.guild, &picked.amanah_hash)?;
    } else if !i.members.is_empty() || !i.amanah_hashes.is_empty() {
        return Err(Fault::refused("BadTerms", Some(21), Some(k.act), "指名判官而带了名册"));
    }
    let end = |fund: &str, key: &str, current: &str| if fund.eq_ignore_ascii_case(key) { current.to_string() } else { fund.to_string() };
    let (from_paying, from_serving) = (end(&d.terms.paying_fund, &d.terms.paying_key, &paying), end(&o.serving_fund, &o.serving_key, &serving));
    k.pull(Party::Paying, &from_paying, held.paying_total.unwrap_or(U256::ZERO))?;
    k.pull(Party::Serving, &from_serving, held.serving_total.unwrap_or(U256::ZERO))
}

fn frozen_panel(k: &Desk<'_>, net: &Net, i: &Init, guild: &str, word: &[u8; 32]) -> R<()> {
    let hash = |h: &str| crate::order::b32_of("身份值", h).map(Val::B32);
    let [members, words] = panel_of(&i.members, &i.amanah_hashes)?;
    let hashes = Val::Tuple(vec![hash(k7::PROXY_CODE_HASH)?, hash(k7::PANEL_INITCODE_HASH)?, hash(k7::PANEL_CODE_HASH)?]);
    let key = |a: &str| crate::order::address("钥", a);
    let data = call::view(&sol::VERIFIER_PANEL, &[key(guild)?, hashes, members, words, Val::B32(*word), key(&k.d.offer().serving_key)?, key(&k.d.terms.paying_key)?])?;
    match view::preview(net, k.from, k7::VERIFIER, &crate::order::hex_of(&data), k.asked.at)? {
        Ok(_) => Ok(()),
        Err(r) => {
            let r = Refusal::of(&r, Some(k.act));
            Err(Fault::refused(r.name, r.arg, Some(k.act), "名册的预查"))
        }
    }
}

fn filing(k: &mut Desk<'_>, l: &Live, filings: &[Filing]) -> R<()> {
    k.party(l)?;
    k.need(!filings.is_empty(), "BadClaim", "一起也没有给")?;
    let mut filed = Vec::new();
    for f in filings {
        let Some(t) = usize::try_from(f.claim_type).ok().and_then(|t| l.types.get(t)) else { return k.no("BadClaim", format!("没有第 {} 种类型", f.claim_type)) };
        k.need(f.rung != 0 && f.rung < t.ladder.len() as u64, "RungOutOfRange", format!("第 {} 阶", f.rung))?;
        k.need(!t.filed && !filed.contains(&f.claim_type), "TypeFiled", format!("第 {} 种类型已起诉过", f.claim_type))?;
        let until = l.status.t_stop.saturating_add(t.claim_window);
        k.need(!l.stopped() || l.now.timestamp <= until, "WindowClosed", format!("索赔窗止于 {until}"))?;
        let side = if t.claimant == 0 { Party::Serving } else { Party::Paying };
        k.one_side(l, side, &Action::FileClaim { claim_type: f.claim_type, rung: f.rung }, &f.sig)?;
        filed.push(f.claim_type);
    }
    Ok(())
}

fn locking(k: &mut Desk<'_>, l: &Live, c: &Claim, side: u64) -> R<()> {
    if l.status.no_judge {
        return Ok(());
    }
    let Some(lock) = ladder::lock(k.d, l, side, &c.demand) else { return Ok(()) };
    let p = if side == 0 { Party::Serving } else { Party::Paying };
    k.pull(p, fund_now(k.d, l, p), lock.from_fund)
}

fn drawing(k: &Desk<'_>, l: &Live, members: &[String], words: &[[u8; 32]]) -> R<bool> {
    let s = &l.status;
    k.need(s.pending_draw, "NotPendingDraw", "没有待抽的签")?;
    let late = s.phase == 1 && l.now.timestamp > s.draw_deadline && l.now.block > s.draw_block + 1;
    k.need(!late, "NotPendingDraw", "抽签期限已过,改由到期结清推进")?;
    let hash = miknah_terms::derive::keccak(&crate::abi::encode(&panel_of(members, words)?));
    k.need(hash == l.panel.hash, "PanelMismatch", "名册不是冻结的那一份")?;
    k.need(l.now.block > s.draw_block, "DrawPending", format!("第 {} 块之后可以抽", s.draw_block))?;
    if is_zero(&l.panel.router) {
        return Ok(false);
    }
    let gas = crate::chain::number(&sol::ROUTE_GAS, &k.asked.one(&k.d.instance, call::view(&sol::ROUTE_GAS, &[])?)?)?;
    k.need(gas == U256::from_u64(k7::ROUTE_GAS), fault::ROUTE_GAS_OTHER, format!("实例给路由器的气是 {}", gas.to_dec()))?;
    Ok(true)
}

fn sweeps(k: &Desk<'_>, l: &Live, who: &str, token: &str, overdue: bool) -> R<bool> {
    if !token.eq_ignore_ascii_case(&k.d.offer().token) {
        return Ok(!k.asked.balance(token, &k.d.instance)?.is_zero());
    }
    let ended = l.status.phase == 3 && !l.spare().is_zero();
    let standby = !l.escrow.standby_held.is_zero() && (l.stopped() || u128::from(l.now.timestamp) >= ladder::starts(k.d, l, l.status.held_period) + u128::from(k.d.offer().period));
    let (payout, claimable) = k.asked.account_of(k.d, who, token)?;
    Ok(overdue || ended || standby || !k.asked.owed(k.d, who)?.is_zero() || !claimable.is_zero() && !is_zero(&payout))
}

fn in_term(k: &mut Desk<'_>, l: &Live, act: &Act) -> R<bool> {
    let d = k.d;
    let s = &l.status;
    match act {
        Act::Pay { period } => {
            k.need(k.is_from(&l.paying), "NotCurrent", format!("付款方的现行钥是 {}", l.paying))?;
            let (dues, standby) = k.period(l, *period)?;
            k.pull(Party::Paying, fund_now(d, l, Party::Paying), ladder::plus(&dues, &standby))?;
        }
        Act::Credit { period } => {
            let (dues, standby) = k.period(l, *period)?;
            let (want, spare) = (ladder::plus(&dues, &standby), l.spare());
            k.need(spare.cmp_u(&want) != Less, "Underfunded", k.sums("账外余额 {0} 要 {1}", &[spare, want]))?;
        }
        Act::Register { amendment, serving, paying } => {
            k.need(!l.stopped(), "WrongPhase", "期已止,不能再登记")?;
            if amendment.chain_id != d.chain || !amendment.instance.eq_ignore_ascii_case(&d.instance) {
                return Err(Fault::Form("这份修正案写的是另一份合同".into()));
            }
            let nets = amended(d, l, amendment).map_err(|n| Fault::refused("BadAmendment", Some(n), Some(k.act), format!("链头是第 {} 环", l.head.seq)))?;
            k.both_sides(l, amendment.digest(), serving, paying)?;
            if let Some(nets) = nets {
                k.pull(Party::Paying, fund_now(d, l, Party::Paying), nets.paying_in)?;
                k.pull(Party::Serving, fund_now(d, l, Party::Serving), nets.serving_in)?;
            }
        }
        Act::FileClaim { filings } => filing(k, l, filings)?,
        Act::RespondPay { claim, sig } | Act::Contest { claim, sig } => {
            k.party(l)?;
            let c = k.claim_at(l, *claim, 1)?;
            let side = 1 - claimant(l, c);
            let (p, paper) = (if side == 0 { Party::Serving } else { Party::Paying }, if matches!(act, Act::Contest { .. }) { Action::Contest { claim: *claim } } else { Action::RespondPay { claim: *claim } });
            k.one_side(l, p, &paper, sig)?;
            if matches!(act, Act::Contest { .. }) {
                locking(k, l, c, side)?;
            } else {
                k.pull(p, fund_now(d, l, p), ladder::pay_now(d, l, c).unwrap_or(c.demand))?;
            }
        }
        Act::FollowUp { claim, sig } => {
            k.party(l)?;
            let c = k.claim_at(l, *claim, 2)?;
            let side = claimant(l, c);
            k.one_side(l, if side == 0 { Party::Serving } else { Party::Paying }, &Action::FollowUp { claim: *claim }, sig)?;
            locking(k, l, c, side)?;
        }
        Act::Settle { claim, amount, expiry, serving, paying } => {
            k.party(l)?;
            let c = k.claim(l, *claim)?;
            k.need(matches!(c.step, 1..=3), "NotOpen", "这起索赔已了结")?;
            k.need(l.now.timestamp <= *expiry, "SettleExpired", format!("和解要约止于 {expiry}"))?;
            k.need(amount.cmp_u(&c.demand) != Greater, "BadClaim", k.sums("和解数额超过请求额 {0}", &[c.demand]))?;
            k.both_sides(l, act_digest(d, &Action::Settle { claim: *claim, amount: *amount, expiry: *expiry }), serving, paying)?;
        }
        Act::AdvanceClaim { claim } => {
            let c = k.claim(l, *claim)?;
            k.need(claim_due(l, c), "NotYet", "这起索赔没有到期的事")?;
        }
        Act::Terminate { by, sig } => {
            k.party(l)?;
            k.need(!s.last_set, "WrongPhase", format!("末期已定,是第 {} 期", s.last_period))?;
            k.one_side(l, *by, &Action::Terminate, sig)?;
        }
        Act::Release { serving, paying } if !releasable(l) => {
            k.party(l)?;
            k.both_sides(l, act_digest(d, &Action::Release), serving, paying)?;
            let side = u64::from(!k.is_from(&l.serving));
            k.need(named::others_open(l, side).is_none(), "NotOpen", "对方有在审的索赔")?;
        }
        _ => {}
    }
    Ok(false)
}

fn on_instance(k: &mut Desk<'_>, l: &Live, act: &Act) -> R<(bool, bool, Option<Overdue>)> {
    let s = &l.status;
    match act {
        Act::Redraw { members, amanah_hashes } => return Ok((false, drawing(k, l, members, amanah_hashes)?, None)),
        Act::Commit { .. } => {
            k.need(matches!(s.phase, 1 | 2), "NotOpen", "合同没有生效,或已经结束")?;
            return Ok((false, false, None));
        }
        Act::ClaimOnce { index } => {
            let Some(o) = usize::try_from(*index).ok().and_then(|i| l.items.once.get(i)) else { return Err(Fault::refused(fault::PANIC, Some(0x32), Some(k.act), format!("没有第 {index} 笔一次性款"))) };
            k.need(!o.amount.is_zero() && l.now.timestamp >= o.at, "NotYet", k.sums(format!("数额 {{0}} 到账时刻 {}", o.at), &[o.amount]))?;
            return Ok((false, false, None));
        }
        Act::Advance { seat } => return Ok((seat_due(l, *seat).is_none() && !draw_lapsed(l), false, None)),
        Act::Sweep { who, token } => {
            k.need(s.phase != 0, "WrongPhase", "合同没有激活")?;
            let after = landing(k.d, l, false);
            return Ok((!sweeps(k, l, who, token, after.overdue.is_some())?, false, after.overdue));
        }
        _ => {}
    }
    k.need(s.phase == 2, "WrongPhase", if s.phase == 3 { "合同已经结束" } else { "合同还没有生效" })?;
    let after = landing(k.d, l, false);
    let idle = in_term(k, &after.live, act)?;
    Ok((idle, false, after.overdue))
}

pub fn check(net: &Net, d: &Deal, act: &Act, from: &str, at: u64) -> R<Checked> {
    checking(net, d, act, from, at, false)
}

pub fn moves(net: &Net, d: &Deal, act: &Act, from: &str, at: u64) -> R<Vec<Move>> {
    checking(net, d, act, from, at, true).map(|c| c.moves)
}

fn checking(net: &Net, d: &Deal, act: &Act, from: &str, at: u64, only_named: bool) -> R<Checked> {
    crate::mark::mark(crate::mark::FEATURE);
    if d.chain != net.chain() {
        return Err(Fault::Form(format!("这份合同在第 {} 条链上,给的节点表是第 {} 条", d.chain, net.chain())));
    }
    let mut k = Desk { asked: Asked { net, at }, d, act: act.name(), from, moves: Vec::new(), only_named };
    let mut seen: Option<Live> = None;
    let (idle, route, overdue) = match act {
        Act::Consent { party, digest } => {
            let current = k.asked.current(party)?;
            k.need(k.is_from(&current), "NotCurrent", format!("{party} 的现行钥是 {current}"))?;
            (k.asked.consented(party, digest)?, false, None)
        }
        Act::AcceptFunding { key } => {
            k.need(!k.is_from(key), fault::FUND_IS_KEY, "金库就是这把钥,不用绑定")?;
            k.need(!k.asked.bound(key, from)?, fault::FUND_STANDS, "这只金库已经绑定")?;
            (false, false, None)
        }
        Act::Deploy => {
            k.need(k.asked.standing(&d.instance)? == Standing::Absent, fault::INSTANCE_STANDS, "这份合同的地址上已有代码")?;
            k.need(present::logic_stands(net, at)?, fault::STANDARD_ABSENT, "这条链上没有本代标准合约")?;
            (false, false, None)
        }
        Act::Init(i) => {
            opening(&mut k, net, i)?;
            (false, false, None)
        }
        _ => {
            let l = live(net, d, at)?;
            let got = on_instance(&mut k, &l, act)?;
            seen = Some(l);
            got
        }
    };
    Ok(Checked { act: act.name(), pushes: gas::pushes(d, act, seen.as_ref(), from), moves: k.moves, route, overdue, idle })
}
