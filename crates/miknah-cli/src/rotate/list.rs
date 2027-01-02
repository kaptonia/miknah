use miknah_chain::endpoints::Got;
use miknah_chain::{view, ChainSettings, Net};
use miknah_literals::constants as k7;
use miknah_standard::chain::{Asked, KeyAt, Live};
use miknah_standard::consent::fund_now;
use miknah_standard::order::{hex_of, Deal};
use miknah_standard::{call, ladder, state};
use miknah_store::record::Kind;
use miknah_store::vault::Seat;
use miknah_terms::derive::{offer, Party};
use miknah_terms::u256::U256;
use miknah_vault::accounts::PASS_LOCAL;

use super::{cost, Side};
use crate::book::{self, Opening};
use crate::contracts::Owned;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::field;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stand {
    Done,
    Declared,
    Open,
    Local,
    Moved(String),
    Unread(String),
}

impl Stand {
    pub const fn word(&self) -> &'static str {
        match self {
            Stand::Done => "confirmed",
            Stand::Declared => "awaitingAccession",
            Stand::Open => "attempt",
            Stand::Local => "local",
            Stand::Moved(_) => "moved",
            Stand::Unread(_) => "unread",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leg {
    pub chain: u64,
    pub name: String,
    pub seat: Seat,
    pub stand: Stand,
    pub stop: Option<(String, String)>,
    pub short: bool,
    pub doing: Option<&'static str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    Release,
    Claim(u64),
    Overdue,
    Once(u64),
    Owed { who: String, amount: U256 },
}

impl Does {
    pub const fn word(&self) -> &'static str {
        match self {
            Does::Release => "release",
            Does::Claim(_) => "claim-advance",
            Does::Once(_) => "contract-claim-once",
            Does::Overdue | Does::Owed { .. } => "sweep",
        }
    }

    pub const fn nth(&self) -> Option<(&'static str, u64)> {
        match self {
            Does::Claim(n) => Some(("claim", *n)),
            Does::Once(n) => Some(("index", *n)),
            _ => None,
        }
    }

    pub fn owed(&self) -> Option<(&String, &U256)> {
        match self {
            Does::Owed { who, amount } => Some((who, amount)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub seat: Seat,
    pub chain: u64,
    pub instance: String,
    pub title: String,
    pub token: String,
    pub does: Does,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub seat: Seat,
    pub chain: u64,
    pub instance: String,
    pub title: String,
    pub follows: Vec<&'static str>,
    pub fixed: Vec<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Period(u64),
    Response,
    Offer,
}

impl Use {
    pub const fn word(&self) -> &'static str {
        match self {
            Use::Period(_) => "period",
            Use::Response => "response",
            Use::Offer => "offer",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub seat: Seat,
    pub chain: u64,
    pub token: String,
    pub amount: U256,
    pub why: Vec<(Use, U256)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    pub chain: u64,
    pub id: String,
    pub title: String,
    pub expiry: u64,
    pub registered: bool,
    pub stake: U256,
    pub token: String,
    pub follows: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Void {
    pub kind: &'static str,
    pub chain: u64,
    pub id: String,
    pub title: String,
    pub n: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coin {
    pub seat: Seat,
    pub chain: u64,
    pub token: Option<String>,
    pub amount: U256,
}

#[derive(Clone, Debug, Default)]
pub struct Checklist {
    pub legs: Vec<Leg>,
    pub due: Vec<Due>,
    pub stuck: Vec<Due>,
    pub held: Vec<Held>,
    pub needs: Vec<Need>,
    pub offers: Vec<Stale>,
    pub void: Vec<Void>,
    pub consents: Vec<crate::consents::Seen>,
    pub coins: Vec<Coin>,
    pub former_on: Vec<(u64, String)>,
    pub unread: Vec<(u64, String)>,
    pub fees: Vec<(u64, u128)>,
    pub later: Vec<(u64, cost::Later)>,
    pub funded: Vec<(Seat, u64, u128)>,
    pub fixed: bool,
    pub strange_unread: bool,
}

const PER_LEG: u64 = 2;

impl Checklist {
    pub fn strange(&self) -> Option<usize> {
        let n = self.consents.iter().map(crate::consents::Seen::strange).sum();
        (n > 0 || !self.strange_unread && self.consents.iter().all(crate::consents::Seen::whole)).then_some(n)
    }

    pub fn untouched(&self, seat: Seat, chain: u64) -> bool {
        self.legs.iter().any(|l| l.seat == seat && l.chain == chain && l.stand == Stand::Open)
    }

    pub fn handed(&self) -> impl Iterator<Item = &Stale> {
        self.offers.iter().filter(|o| !o.registered && self.untouched(Seat::Serving, o.chain))
    }

    pub fn due_on(&self, chain: u64) -> bool {
        self.due.iter().any(|d| d.chain == chain)
    }

    pub fn unread_on(&self) -> Vec<u64> {
        let mut out: Vec<u64> = self.unread.iter().map(|(c, _)| *c).chain(self.legs.iter().filter(|l| matches!(l.stand, Stand::Unread(_))).map(|l| l.chain)).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn partly_on(&self) -> Vec<u64> {
        let mut out = self.unread_on();
        out.extend(self.consents.iter().filter(|s| !s.whole()).map(|s| s.chain));
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn take_in(&mut self, chain: u64, new: Checklist) {
        for l in new.legs {
            if let Some(was) = self.legs.iter_mut().find(|x| x.chain == chain && x.seat == l.seat) {
                *was = l;
            }
        }
        self.due.retain(|x| x.chain != chain);
        self.due.extend(new.due);
        self.stuck.retain(|x| x.chain != chain);
        self.stuck.extend(new.stuck);
        self.held.retain(|x| x.chain != chain);
        self.held.extend(new.held);
        self.needs.retain(|x| x.chain != chain);
        self.needs.extend(new.needs);
        self.offers.retain(|x| x.chain != chain);
        self.offers.extend(new.offers);
        self.void.retain(|x| x.chain != chain);
        self.void.extend(new.void);
        self.consents.retain(|x| x.chain != chain);
        self.consents.extend(new.consents);
        self.coins.retain(|x| x.chain != chain);
        self.coins.extend(new.coins);
        self.unread.retain(|(c, _)| *c != chain);
        self.unread.extend(new.unread);
        self.fees.retain(|(c, _)| *c != chain);
        self.fees.extend(new.fees);
        self.later.retain(|(c, _)| *c != chain);
        self.later.extend(new.later);
        self.funded.retain(|(_, c, _)| *c != chain);
        self.funded.extend(new.funded);
        self.fixed |= new.fixed;
        self.strange_unread = self.legs.iter().any(|l| matches!(l.stand, Stand::Unread(_)));
    }

    fn follows(&mut self, next: Checklist) {
        self.legs.extend(next.legs);
        self.due.extend(next.due);
        self.stuck.extend(next.stuck);
        self.held.extend(next.held);
        self.needs.extend(next.needs);
        self.offers.extend(next.offers);
        self.void.extend(next.void);
        self.consents.extend(next.consents);
        self.coins.extend(next.coins);
        self.unread.extend(next.unread);
        self.fees.extend(next.fees);
        self.later.extend(next.later);
        self.funded.extend(next.funded);
        self.fixed |= next.fixed;
        self.strange_unread |= next.strange_unread;
    }

    fn moving(&self) -> impl Iterator<Item = &Leg> {
        self.legs.iter().filter(|l| matches!(l.stand, Stand::Open | Stand::Declared))
    }

    pub fn txs(&self) -> u64 {
        let legs: u64 = self.moving().map(|l| if l.stand == Stand::Declared { 1 } else { PER_LEG }).sum();
        legs + self.handed().count() as u64
    }

    fn grants(&self) -> impl Iterator<Item = &Need> {
        self.needs.iter().filter(|n| n.why.iter().any(|(w, _)| *w == Use::Offer))
    }

    fn approvals(&self, resign: &[String], expire: &[String]) -> impl Iterator<Item = (u64, u64)> {
        self.grants().map(|n| {
            let (again, once): (Vec<&Stale>, Vec<&Stale>) = self.handed().filter(|o| o.chain == n.chain && o.token.eq_ignore_ascii_case(&n.token) && o.follows && !expire.contains(&o.id)).partition(|o| resign.contains(&o.id));
            let sums = again.len() as u64 + u64::from(!once.is_empty());
            (n.chain, (2 * sums).saturating_sub(1).max(1))
        })
    }

    pub fn most(&self, resign: &[String], expire: &[String]) -> u128 {
        let on = |chain: u64| self.later.iter().filter(move |(c, _)| *c == chain).map(|(_, x)| *x);
        let legs: u128 = self.moving().filter_map(|l| self.fees.iter().find(|(c, _)| *c == l.chain).map(|(_, w)| *w)).sum();
        let moves: u128 = self.later.iter().map(|(_, x)| x.moves).sum();
        let records: u128 = self.handed().filter(|o| !expire.contains(&o.id)).filter_map(|o| on(o.chain).map(|x| x.record).max()).sum();
        let allows: u128 = self.approvals(resign, expire).filter_map(|(chain, n)| on(chain).map(|x| x.allow.saturating_mul(u128::from(n))).max()).sum();
        legs + moves + records + allows
    }

    pub fn gap(&self, seat: Seat, chain: u64) -> (u128, u128) {
        let old = self.coins.iter().find(|c| c.seat == seat && c.chain == chain && c.token.is_none()).map_or(0, |c| super::moving::wei(&c.amount));
        let new = self.funded.iter().find(|(s, c, _)| *s == seat && *c == chain).map_or(0, |(_, _, w)| *w);
        (old.saturating_add(new), self.fees.iter().find(|(c, _)| *c == chain).map_or(0, |(_, w)| *w))
    }

    pub fn txs_most(&self, resign: &[String]) -> u64 {
        let grants: u64 = self.approvals(resign, &[]).map(|(_, n)| n).sum();
        self.txs() + 2 * self.moving().count() as u64 + self.coins.iter().filter(|c| c.token.is_some()).count() as u64 + grants
    }

    fn need(&mut self, seat: Seat, chain: u64, token: &str, amount: U256, why: Use) {
        if amount.is_zero() {
            return;
        }
        let at = self.needs.iter().position(|n| n.seat == seat && n.chain == chain && n.token.eq_ignore_ascii_case(token));
        match at {
            Some(i) => {
                let n = &mut self.needs[i];
                n.amount = ladder::plus(&n.amount, &amount);
                n.why.push((why, amount));
            }
            None => self.needs.push(Need { seat, chain, token: token.to_ascii_lowercase(), amount, why: vec![(why, amount)] }),
        }
    }
}

pub fn name_on(c: &Ctx, chain: u64) -> String {
    if let Some(n) = k7::network_of(chain) {
        return n.name.to_string();
    }
    let held = c.who().ok().and_then(|me| miknah_vault::store::home_settings(&c.data, &me).ok().flatten());
    held.and_then(|h| h.chain(chain).and_then(|x| x.name.clone())).unwrap_or_default()
}

fn standing(k: &KeyAt, old: &str, new: Option<&str>) -> Stand {
    let is_new = |k: &str| new.is_some_and(|n| n.eq_ignore_ascii_case(k));
    match &k.pending {
        _ if is_new(&k.current) => Stand::Done,
        _ if !k.current.eq_ignore_ascii_case(old) => Stand::Moved(k.current.clone()),
        Some(to) if is_new(to) => Stand::Declared,
        _ => Stand::Open,
    }
}

pub fn stands(asked: &Asked<'_>, old: &str, new: Option<&str>) -> R<Stand> {
    Ok(standing(&asked.keys_at(&[old.to_string()], &[])?[0], old, new))
}

pub fn coins_of(c: &Ctx, chain: u64) -> Vec<String> {
    let mut out: Vec<String> = miknah_vault::tokens::on_chain(&miknah_vault::tokens::list(&c.data), chain).into_iter().map(|t| t.address.to_ascii_lowercase()).collect();
    let kept = book::all_kept(c).unwrap_or_default().into_iter().filter(|k| k.chain == chain).map(|k| k.deal.offer().token.clone());
    let papers = book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived }).unwrap_or_default();
    let offered = papers.iter().filter_map(|r| crate::drafts::payload_of(c, r).ok()).map(|p| p.payload.terms).filter(|t| t.chain_id == chain).map(|t| t.token);
    for token in kept.chain(offered).map(|t| t.to_ascii_lowercase()) {
        if !out.contains(&token) {
            out.push(token);
        }
    }
    out
}

pub fn native(net: &Net, who: &str, at: u64) -> R<U256> {
    let raw = view::balance(net, who, at)?.0;
    U256::from_dec(&raw).ok_or_else(|| Fault::State(format!("{who} 的余额读不成整数")))
}

pub fn held_by(c: &Ctx, asked: &Asked<'_>, key: &str) -> R<Vec<(Option<String>, U256)>> {
    let (own, to, mut out) = (miknah_standard::order::addr_of("旧钥", key)?, miknah_standard::order::addr_of("现行钥", &c.who()?)?, Vec::new());
    let has = native(asked.net, key, asked.at)?;
    if !has.is_zero() {
        let bare = miknah_chain::send::Deed { to, value: 0, data: Vec::new(), again: miknah_chain::send::Again::Rest, pushes: 0, route: false };
        if miknah_chain::send::rest_of(asked.net, &own, &bare, 0, asked.at)?.0 > 0 {
            out.push((None, has));
        }
    }
    let coins = coins_of(c, asked.net.chain());
    for (amount, t) in asked.held(&coins, key)?.into_iter().zip(coins) {
        out.extend(amount?.filter(|x| !x.is_zero()).map(|x| (Some(t), x)));
    }
    Ok(out)
}

pub fn formers(c: &Ctx) -> R<Vec<String>> {
    let now = c.who()?;
    Ok(c.keys()?.into_iter().filter(|k| !k.eq_ignore_ascii_case(&now)).collect())
}

pub fn left_behind(c: &Ctx, asked: &Asked<'_>) -> R<bool> {
    for key in formers(c)? {
        if !held_by(c, asked, &key)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn coins_on(x: &Side, asked: &Asked<'_>, held: &[(String, U256)]) -> R<Vec<Coin>> {
    let chain = asked.net.chain();
    let mut out = Vec::new();
    let eth = native(asked.net, &x.old, asked.at)?;
    out.extend((!eth.is_zero()).then_some(Coin { seat: x.seat, chain, token: None, amount: eth }));
    for t in coins_of(&x.c, chain) {
        let amount = held.iter().find(|(k, _)| *k == t).map_or(U256::ZERO, |(_, x)| *x);
        out.extend((!amount.is_zero()).then_some(Coin { seat: x.seat, chain, token: Some(t), amount }));
    }
    Ok(out)
}

pub fn pushes(asked: &Asked<'_>, from: &str, token: &str, to: &str, amount: &U256) -> R<bool> {
    Ok(match view::preview(asked.net, from, token, &hex_of(&call::transfer(to, amount)?), asked.at)? {
        Ok(b) => b.is_empty() || b.iter().any(|x| *x != 0),
        Err(_) => false,
    })
}

fn due_in(x: &Side, asked: &Asked<'_>, o: &Opening, l: &mut Checklist) -> R<()> {
    let (d, live) = (&o.contract.deal, &o.live);
    let base = |does: Does, why: Option<String>| Due { seat: x.seat, chain: o.contract.chain, instance: d.instance.clone(), title: crate::contracts::title_of(&o.contract), token: d.offer().token.clone(), does, why };
    let mut due = Vec::new();
    if state::releasable(live) {
        due.push(base(Does::Release, None));
    }
    if live.status.phase == 2 {
        due.extend(live.claims.iter().enumerate().filter(|(_, c)| state::claim_due(live, c)).map(|(i, _)| base(Does::Claim(i as u64), None)));
        if ladder::landing(d, live, false).overdue.is_some() {
            due.push(base(Does::Overdue, None));
        }
    }
    if live.status.phase != 0 {
        let mine = x.c.party == Party::Serving;
        due.extend(live.items.once.iter().enumerate().filter(|(_, i)| !i.amount.is_zero() && i.at <= live.now.timestamp && i.to_serving == mine).map(|(i, _)| base(Does::Once(i as u64), None)));
    }
    if !live.escrow.unpaid.is_zero() {
        let mut keys = x.c.keys()?;
        keys.push(x.old.clone());
        for who in miknah_term::end::addresses(d, live, x.c.party, &keys) {
            let amount = asked.owed(d, &who)?;
            if amount.is_zero() {
                continue;
            }
            let free = pushes(asked, &d.instance, &d.offer().token, &who, &amount)?;
            let row = base(Does::Owed { who, amount }, (!free).then(|| "TransferFailed".to_string()));
            if free { due.push(row) } else { l.stuck.push(row) }
        }
    }
    l.due.append(&mut due);
    Ok(())
}

fn ends(d: &Deal, p: Party) -> (Vec<&'static str>, Vec<&'static str>) {
    let o = d.offer();
    let all: Vec<(&'static str, bool)> = match p {
        Party::Serving => vec![("payout", o.serving_payout.eq_ignore_ascii_case(&o.serving_key)), ("fund", o.serving_fund.eq_ignore_ascii_case(&o.serving_key))],
        Party::Paying => vec![("fund", d.terms.paying_fund.eq_ignore_ascii_case(&d.terms.paying_key))],
    };
    let (a, b): (Vec<_>, Vec<_>) = all.into_iter().partition(|(_, follows)| *follows);
    (a.into_iter().map(|(w, _)| w).collect(), b.into_iter().map(|(w, _)| w).collect())
}

fn pulled(d: &Deal, live: &Live, p: Party) -> Vec<(Use, U256)> {
    let s = &live.status;
    let mut out = Vec::new();
    if p == Party::Paying && s.phase == 2 && !(s.last_set && s.settled > s.last_period) {
        out.push((Use::Period(s.settled), miknah_term::pay::row(d, live, s.settled).total));
    }
    let mine = |c: &miknah_standard::chain::Claim| state::claimant(live, c) != p.number();
    out.extend(live.claims.iter().filter(|c| c.step == 1 && mine(c)).map(|c| (Use::Response, ladder::pay_now(d, live, c).unwrap_or(c.demand))));
    out
}

fn contract_in(x: &Side, asked: &Asked<'_>, own: &Owned, l: &mut Checklist) -> R<()> {
    let mut o = match book::open_at(&x.c, asked.net.clone(), asked.at, &own.instance) {
        Ok(o) => o,
        Err(e) if matches!(e.token(), book::E_CONTRACT_NONE | "E_CONTRACT_PENDING") => return Ok(()),
        Err(e) => return Err(e),
    };
    due_in(x, asked, &o, l)?;
    if !matches!(o.live.status.phase, 1 | 2) {
        return Ok(());
    }
    let title = crate::contracts::title_of(&o.contract);
    let (d, live, p) = (o.contract.deal.clone(), o.live.clone(), x.c.party);
    let (follows, fixed) = ends(&d, p);
    if follows.contains(&"fund") && fund_now(&d, &live, p).eq_ignore_ascii_case(live.current(p)) {
        for (why, amount) in pulled(&d, &live, p) {
            l.need(x.seat, own.chain, &d.offer().token, amount, why);
        }
    }
    let void = |kind: &'static str, n: Option<u64>| Void { kind, chain: own.chain, id: d.instance.clone(), title: title.clone(), n };
    if let Some(link) = crate::amends::links(&x.c, &mut o)?.into_iter().find(|k| k.landed.is_none() && k.consents[usize::from(p == Party::Paying)] && k.envelope.as_ref().is_some_and(|e| if p == Party::Serving { e.serving_sig.is_some() } else { e.paying_sig.is_some() })) {
        l.void.push(void("amendment", Some(link.seq)));
    }
    for s in crate::settles::offers(&x.c, &o)?.into_iter().filter(|s| s.mine && s.terms.expiry >= live.now.timestamp && live.claims.get(s.terms.claim as usize).is_some_and(|c| c.step <= 3)) {
        l.void.push(void("settle", Some(s.terms.claim + 1)));
    }
    if let Some(text) = crate::standing::offered(&x.c, &o)? {
        if let Ok(miknah_file::texts::Text::Release(r)) = miknah_file::texts::read(&text) {
            l.void.extend((r.by == p && !r.sig.is_empty()).then(|| void("release", None)));
        }
    }
    l.held.push(Held { seat: x.seat, chain: own.chain, instance: d.instance.clone(), title: title.clone(), follows, fixed });
    Ok(())
}

fn offers_in(x: &Side, asked: &Asked<'_>, l: &mut Checklist) -> R<bool> {
    let chain = asked.net.chain();
    let now = view::now(asked.net, asked.at)?.0.timestamp;
    let mut any = false;
    for r in book::list(&x.c, if x.c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })? {
        let p = crate::drafts::payload_of(&x.c, &r)?.payload;
        let t = &p.terms;
        if t.chain_id != chain || miknah_standard::offered::expired(now, t.expiry) || asked.taken(&offer(t)?.struct_hash())? {
            continue;
        }
        let title = book::title(&p.document);
        if x.c.party == Party::Paying {
            if let Some(rec) = crate::offers::stored_receipt(&x.c, &r)?.filter(|rec| rec.paying_key.eq_ignore_ascii_case(&x.old) && !rec.sig.is_empty()) {
                any = true;
                l.void.push(Void { kind: "receipt", chain, id: r.id.clone(), title, n: Some(rec.pick + 1) });
            }
            continue;
        }
        if !t.serving_key.eq_ignore_ascii_case(&x.old) || field(&r, "resigned").is_some() {
            continue;
        }
        any = true;
        let registered = asked.consented(&t.serving_key, &miknah_terms::derive::offer_digest(t)?)?;
        let stake = crate::offers::staked(asked, t)?;
        let follows = t.serving_fund.eq_ignore_ascii_case(&t.serving_key);
        if follows {
            l.need(x.seat, chain, &t.token, stake, Use::Offer);
        }
        l.offers.push(Stale { chain, id: r.id.clone(), title, expiry: t.expiry, registered, stake, token: t.token.clone(), follows });
    }
    Ok(any)
}

fn on_chain(x: &Side, net: &Net, at: u64, key: &KeyAt, l: &mut Checklist) -> R<Stand> {
    let chain = net.chain();
    let asked = Asked { net, at };
    let stand = standing(key, &x.old, x.new.as_deref());
    let held = super::passed(&x.c.data, &x.c.who()?, &x.old);
    let pass = held.iter().find(|p| p.chain == chain);
    if x.new.is_some() && pass.is_some_and(|p| p.done && p.step == PASS_LOCAL) {
        return Ok(Stand::Local);
    }
    let coins = coins_on(x, &asked, &key.coins)?;
    let ways = x.c.ways()?;
    if let Some(fund) = ways.fund.set().filter(|_| !ways.fund.own && matches!(stand, Stand::Open | Stand::Declared)) {
        if asked.bound(&x.old, fund)? {
            l.void.push(Void { kind: "binding", chain, id: fund.to_string(), title: String::new(), n: None });
        }
    }
    let mine = crate::contracts::owned_on(&x.c, net)?;
    for (c, why) in &mine.unscanned {
        l.unread.push((*c, why.clone()));
    }
    for own in &mine.rows {
        contract_in(x, &asked, own, l)?;
    }
    let papers = offers_in(x, &asked, l)?;
    let seen = crate::consents::on_chain(&x.c, chain)?;
    let quiet = !seen.rows.is_empty() || papers || !mine.rows.is_empty() || !mine.unscanned.is_empty();
    l.consents.push(seen);
    if matches!(stand, Stand::Open | Stand::Declared) {
        let priced = super::cost::leg(&asked, &x.old, x.new.as_deref(), stand == Stand::Declared);
        l.fixed |= priced.is_err();
        if let Ok((need, has)) = priced.or_else(|_| super::cost::leg_fixed(&asked, &x.old)) {
            l.funded.push((x.seat, chain, has));
            match l.fees.iter_mut().find(|(c, _)| *c == chain) {
                Some((_, most)) => *most = need.max(*most),
                None => l.fees.push((chain, need)),
            }
        }
        let held: Vec<(&str, U256)> = coins.iter().filter_map(|c| Some((c.token.as_deref()?, c.amount))).collect();
        if let Ok((later, fixed)) = cost::later(&asked, &x.old, x.new.as_deref(), &held, (stand == Stand::Declared, papers && x.seat == Seat::Serving)) {
            l.fixed |= fixed;
            l.later.push((chain, later));
        }
    }
    let lived = quiet || !coins.is_empty() || key.entered;
    l.coins.extend(coins);
    Ok(if stand == Stand::Open && !lived && pass.is_none_or(|p| !p.done) { Stand::Local } else { stand })
}

fn short(l: &Checklist, seat: Seat, chain: u64) -> bool {
    let (has, need) = l.gap(seat, chain);
    has < need
}

pub fn checklist(all: &[Side]) -> R<Checklist> {
    listed(all, None, &mut |_| {})
}

fn unread(chain: u64, why: &str, l: &mut Checklist) -> Stand {
    l.unread.push((chain, why.to_string()));
    l.strange_unread = true;
    Stand::Unread(why.to_string())
}

fn keys_on(all: &[Side], net: &Net) -> R<(u64, Vec<KeyAt>)> {
    let at = view::height(net)?.0;
    let mut tokens: Vec<String> = all.iter().flat_map(|x| coins_of(&x.c, net.chain())).collect();
    tokens.sort_unstable();
    tokens.dedup();
    let keys: Vec<String> = all.iter().map(|x| x.old.clone()).collect();
    Ok((at, Asked { net, at }.keys_at(&keys, &tokens)?))
}

type Alike = Vec<Vec<Side>>;

fn alike<'a>(all: impl Iterator<Item = &'a Side>, chain: u64) -> R<Alike> {
    let mut out: Vec<(Option<ChainSettings>, Vec<Side>)> = Vec::new();
    for x in all {
        let set = x.c.set_on(chain)?;
        let side = Side { c: x.c.fork()?, seat: x.seat, old: x.old.clone(), new: x.new.clone() };
        match out.last_mut().filter(|(s, _)| *s == set) {
            Some((_, sides)) => sides.push(side),
            None => out.push((set, vec![side])),
        }
    }
    Ok(out.into_iter().map(|(_, sides)| sides).collect())
}

fn legs_on(all: &Alike, chain: u64, lost: Option<&str>) -> Checklist {
    let mut l = Checklist::default();
    for sides in all {
        let net = lost.map_or_else(|| sides[0].c.net(chain).map_err(|e| e.token().to_string()), |why| Err(why.to_string()));
        let keys = net.as_ref().map_err(String::clone).and_then(|net| keys_on(sides, net).map_err(|e| e.token().to_string()));
        for (i, x) in sides.iter().enumerate() {
            let held = x.c.who().map(|k| super::passed(&x.c.data, &k, &x.old)).unwrap_or_default();
            let stop = held.iter().find(|p| x.new.is_some() && p.chain == chain && !p.step.is_empty() && p.step != PASS_LOCAL).map(|p| (p.step.clone(), p.why.clone()));
            let stand = match (&net, &keys) {
                (Ok(net), Ok((at, keys))) => {
                    x.c.stay_on(net);
                    on_chain(x, net, *at, &keys[i], &mut l).unwrap_or_else(|e| unread(chain, e.token(), &mut l))
                }
                (_, Err(why)) | (Err(why), _) => unread(chain, why, &mut l),
            };
            let short = matches!(stand, Stand::Open | Stand::Declared) && short(&l, x.seat, chain);
            l.legs.push(Leg { chain, name: name_on(&x.c, chain), seat: x.seat, stand, stop, short, doing: None });
        }
    }
    l
}

pub fn listed(all: &[Side], only: Option<u64>, so_far: &mut dyn FnMut(&Checklist)) -> R<Checklist> {
    let first = &all.first().ok_or_else(|| Fault::State("本机没有这一席".into()))?.c;
    let own = all.iter().map(|x| crate::consents::home_chains(&x.c)).collect::<R<Vec<_>>>()?;
    let mut chains: Vec<u64> = Vec::new();
    for c in own.iter().flatten() {
        if !chains.contains(c) {
            chains.push(*c);
        }
    }
    if own.first().is_none_or(Vec::is_empty) {
        return Err(Fault::named(crate::home::E_CHAIN_NOT_ADDED, "本机没有添过交易链"));
    }
    chains.retain(|c| only.is_none_or(|o| o == *c));
    let on = |chain: u64| alike(all.iter().zip(&own).filter(|(_, has)| has.contains(&chain)).map(|(x, _)| x), chain);
    let parts = chains.iter().map(|c| Ok((*c, on(*c)?))).collect::<R<Vec<_>>>()?;
    let mut read: Vec<(u64, Option<Checklist>)> = chains.iter().map(|c| (*c, None)).collect();
    let whole = |read: &[(u64, Option<Checklist>)]| {
        let mut l = Checklist::default();
        read.iter().filter_map(|(_, x)| x.clone()).for_each(|x| l.follows(x));
        l
    };
    let lost = |chain: u64, why: &str| on(chain).ok().map(|sides| legs_on(&sides, chain, Some(why)));
    miknah_chain::act::each_number(parts, None, |chain, sides: Alike| Ok(legs_on(&sides, chain, None)), |chain, got| {
        let l = match got {
            Got::Read(l) => Some(l.clone()),
            Got::Failed(e) => lost(chain, e.name()),
            Got::Late | Got::Lost => lost(chain, "E_CHAIN_UNREAD"),
        };
        read.iter_mut().filter(|(c, _)| *c == chain).for_each(|(_, x)| *x = l.clone());
        so_far(&whole(&read));
    });
    let mut l = whole(&read);
    l.unread.sort();
    l.unread.dedup();
    if super::started(all) {
        let open: Vec<u64> = l.legs.iter().filter(|x| x.stand == Stand::Open).map(|x| x.chain).collect();
        l.due.retain(|d| open.contains(&d.chain));
    }
    if let Ok(t) = miknah_vault::store::read_identity(&first.data, &first.who()?) {
        l.former_on = t.former_on;
    }
    Ok(l)
}
