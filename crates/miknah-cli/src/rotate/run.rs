use std::sync::Mutex;

use miknah_chain::send::Again;
use miknah_chain::view;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_standard::chain::Asked;
use miknah_standard::{call, ladder};
use miknah_store::record::Kind;
use miknah_store::settings::{hand_on, HandOn, Identity, Passed};
use miknah_store::vault::Seat;
use miknah_terms::u256::U256;
use miknah_vault::accounts::{self, PASS_LOCAL};
use miknah_vault::paper::Paper;

use super::list::{native, stands, Checklist, Leg, Need, Stand};
use super::cost;
use super::moving::{wei, Moved, Mover};
use super::{Side, E_DUE_FIRST, E_ENTERED, E_FEE, E_MOVED, E_NOT_LANDED};
use crate::book;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::{no_fee, Sending};

pub const READ: &str = "read";
pub const FEE: &str = "fee";
pub const DUE: &str = "due";
pub const DECLARE: &str = "declare";
pub const ACCEDE: &str = "accede";
pub const COINS: &str = "coins";
pub const OFFERS: &str = "offers";
pub const REST: &str = "rest";

pub enum Words<'a> {
    Written(&'a Paper),
    Shown(&'a dyn Fn(&miknah_vault::session::Session, &str) -> R<()>),
    Kept,
}

pub struct How<'a> {
    pub words: Words<'a>,
    pub resign: Vec<String>,
    pub expire: Vec<String>,
    pub leave_coins: bool,
}

#[derive(Clone, Debug)]
pub struct Left {
    pub seat: Seat,
    pub chain: Option<u64>,
    pub step: String,
    pub what: String,
    pub why: Fault,
}

#[derive(Clone, Debug, Default)]
pub struct Done {
    pub old: String,
    pub new: String,
    pub keys: Vec<(Seat, String, String)>,
    pub file: Option<String>,
    pub legs: Vec<Leg>,
    pub left: Vec<Left>,
    pub moved: Vec<Moved>,
    pub needs: Vec<Need>,
    pub registered: Vec<String>,
    pub resigned: Vec<(String, String)>,
    pub let_expire: Vec<String>,
    pub published: Option<bool>,
}

fn unrecorded(e: miknah_store::fault::Fault) -> Fault {
    Fault::from(e)
}

fn note(x: &Side, f: impl FnOnce(&mut Identity)) -> R<()> {
    miknah_vault::store::change_identity(&x.c.data, &x.c.who()?, f).map_err(unrecorded)
}

fn begin(x: &Side, l: &Checklist, how: &How<'_>, only: Option<u64>) -> R<()> {
    let on = |chain: u64| only.is_none_or(|c| c == chain);
    let held = super::passed(&x.c.data, &x.c.who()?, &x.old);
    let had = |chain: u64| held.iter().find(|p| p.chain == chain);
    let passes: Vec<Passed> = l
        .legs
        .iter()
        .filter(|g| g.seat == x.seat && on(g.chain) && had(g.chain).is_none_or(|p| g.stand == Stand::Local && !p.done))
        .map(|g| Passed { from: x.old.clone(), chain: g.chain, done: g.stand == Stand::Local, step: if g.stand == Stand::Local { PASS_LOCAL.into() } else { String::new() }, why: String::new() })
        .collect();
    let item = |o: &super::list::Stale| {
        let way = match () {
            () if how.resign.contains(&o.id) => hand_on::RESIGN,
            () if how.expire.contains(&o.id) => hand_on::EXPIRE,
            () => hand_on::REGISTER,
        };
        HandOn { chain: o.chain, from: x.old.clone(), kind: hand_on::OFFER.into(), id: o.id.clone(), digest: String::new(), logic: String::new(), how: way.into(), landed: way == hand_on::EXPIRE }
    };
    let items: Vec<HandOn> = l.handed().filter(|o| x.seat == Seat::Serving && on(o.chain)).map(item).collect();
    note(x, |t| {
        let ours = |from: &str| from.eq_ignore_ascii_case(&x.old);
        t.rotation.retain(|p| !ours(&p.from) || !on(p.chain) || !held.is_empty() && !passes.iter().any(|n| n.chain == p.chain));
        t.rotation.extend(passes);
        t.hand_on.retain(|h| !ours(&h.from) || !on(h.chain) || !held.is_empty() && !l.untouched(x.seat, h.chain));
        t.hand_on.extend(items);
    })
}

fn stood(x: &Side, chain: u64, done: bool, step: &str, why: &str) -> R<()> {
    note(x, |t| match t.rotation.iter_mut().find(|p| p.chain == chain && p.from.eq_ignore_ascii_case(&x.old)) {
        Some(p) => (p.done, p.step, p.why) = (done, step.to_string(), why.to_string()),
        None => t.rotation.push(Passed { from: x.old.clone(), chain, done, step: step.to_string(), why: why.to_string() }),
    })
}

struct Walk<'a> {
    x: &'a Side,
    new: &'a str,
    run: Mover<'a>,
    chain: u64,
}

impl Walk<'_> {
    fn at(&self) -> R<Asked<'_>> {
        self.run.at()
    }

    fn stands(&self) -> R<Stand> {
        stands(&self.at()?, &self.x.old, Some(self.new))
    }

    fn sends(&self, who: &str, to: &str, value: u128, data: Vec<u8>, again: Again, what: &str) -> R<()> {
        self.run.sends(who, to, value, data, again, what)
    }

    fn owed(&self) -> R<Vec<HandOn>> {
        let t = miknah_vault::store::read_identity(&self.x.c.data, &self.x.c.who()?).map_err(unrecorded)?;
        Ok(t.hand_on.into_iter().filter(|h| h.chain == self.chain && !h.landed && h.from.eq_ignore_ascii_case(&self.x.old)).collect())
    }

    fn enough(&self) -> R<()> {
        let at = self.at()?;
        let has = |key: &str| native(at.net, key, at.at).map(|x| wei(&x));
        let first = cost::declare(&at, &self.x.old, self.new)?;
        let lacks = cost::accede_by(&first).saturating_sub(has(self.new)?);
        let (old, own) = (has(&self.x.old)?, first.fees.cap_wei());
        let give = if lacks == 0 || old <= own { 0 } else { cost::gives(&at, &self.x.old, self.new)? };
        let need = own.saturating_add(lacks).saturating_add(give);
        if old < need { Err(self.pay_in(&self.x.old, old, need)) } else { Ok(()) }
    }

    fn pay_in(&self, key: &str, has: u128, need: u128) -> Fault {
        let short = (need - need.min(has)).saturating_mul(3) / 2;
        let next = format!("send {} on chain {} to {key}, then {}", k7::ether(&short.to_string()), self.chain, self.on_again());
        Fault::named(E_FEE, format!("{key} 有 {},要 {}", k7::ether(&has.to_string()), k7::ether(&need.to_string()))).with(vec![("next", Out::S(next))])
    }

    fn on_again(&self) -> String {
        on_again(self.x.c.seat)
    }

    fn funds(&self) -> R<()> {
        let at = self.at()?;
        let need = cost::accede(&at, &self.x.old, self.new)?;
        let has = wei(&native(at.net, self.new, at.at)?);
        let (record, allow) = cost::offer(&at, &self.x.old)?;
        let soon = need.saturating_add(record.saturating_add(allow).saturating_mul(self.owed()?.len() as u128));
        if has >= soon.saturating_add(need / 4) {
            return Ok(());
        }
        let mut later = cost::gives(&at, &self.x.old, self.new).unwrap_or(0);
        for t in super::list::coins_of(&self.x.c, self.chain) {
            let one = self.run.costs(&[t]).or_else(|_| cost::coin_fixed(&at, &self.x.old))?;
            later = later.saturating_add(one.wei);
        }
        let mut ways = vec![(Again::Another, later.saturating_mul(2), soon), (Again::Another, later, need)];
        ways.extend((has < need).then_some((Again::Rest, 0, need)));
        for (again, keep, wants) in ways {
            let given = self.run.run.rest(&self.run.to_new(again)?, keep)?;
            if let Some(all) = given.filter(|r| has.saturating_add(r.deed.value) >= wants) {
                return self.run.sends_rest(all, "handGas").map(drop);
            }
        }
        if has >= need { Ok(()) } else { Err(self.pay_in(self.new, has, need)) }
    }

    fn turns(&self, step: &mut &'static str, to: &'static str) {
        *step = to;
        doing(self.chain, self.x.seat, to);
    }

    fn accedes(&self, step: &mut &'static str) -> R<()> {
        let mut tries = 0;
        loop {
            self.turns(step, FEE);
            let went = self.funds().and_then(|()| {
                self.turns(step, ACCEDE);
                self.sends(self.new, k7::SUCCESSION_BOOK, 0, call::succession_accede(&self.x.old)?, Again::Same, "accede")
            });
            match went {
                Err(e) if tries < 2 && no_fee(&e) => tries += 1,
                got => return got,
            }
        }
    }

    fn way_on(&self, at: &str, e: Fault) -> Fault {
        if !no_fee(&e) || e.token() == E_FEE {
            return e;
        }
        let next = match at {
            COINS | REST => format!("{}-wallet-former-move --former {} --chain {} --send true", self.x.c.seat.word(), self.x.old, self.chain),
            OFFERS => format!("send ETH on chain {} to {}, then {}", self.chain, self.new, self.on_again()),
            _ => self.on_again(),
        };
        Fault::named(E_FEE, e.detail()).with(vec![("next", Out::S(next))])
    }

    fn takes_over(&self, step: &mut &'static str) -> R<()> {
        self.turns(step, READ);
        match self.stands()? {
            Stand::Done => return Ok(()),
            Stand::Moved(k) => return Err(Fault::named(E_MOVED, format!("{} 的记录已交给 {k}", self.x.old))),
            Stand::Declared => {}
            _ => {
                if self.at()?.entered(self.new)? {
                    return Err(Fault::named(E_ENTERED, format!("新钥 {} 在这条链的簿上已有记录", self.new)));
                }
                self.turns(step, FEE);
                self.enough()?;
                self.turns(step, DECLARE);
                self.sends(&self.x.old, k7::SUCCESSION_BOOK, 0, call::succession_declare(self.new)?, Again::Another, "declare")?;
            }
        }
        self.turns(step, ACCEDE);
        if self.stands()? != Stand::Done {
            self.accedes(step)?;
        }
        if self.stands()? != Stand::Done {
            return Err(Fault::named(E_NOT_LANDED, format!("接任之后,{} 的现行钥仍不是新钥", self.x.old)));
        }
        Ok(())
    }

    fn offers(&self, done: &mut Done) -> R<()> {
        let todo = self.owed()?;
        if todo.is_empty() {
            return Ok(());
        }
        let c = &self.x.c;
        let run = Sending::on(c, self.chain)?;
        let now = view::now(&run.net, run.at()?)?.0.timestamp;
        let mut live = Vec::new();
        for h in todo {
            let r = book::get(c, Kind::Offer, &h.id)?;
            let t = crate::drafts::payload_of(c, &r)?.payload.terms;
            let asked = Asked { net: &run.net, at: run.at()? };
            if miknah_standard::offered::expired(now, t.expiry) || asked.taken(&miknah_terms::derive::offer(&t)?.struct_hash())? {
                self.landed(&h)?;
                continue;
            }
            let stake = if t.serving_fund.eq_ignore_ascii_case(&t.serving_key) { crate::offers::staked(&asked, &t)? } else { U256::ZERO };
            live.push((h, t, stake));
        }
        live.sort_by_key(|(h, ..)| h.how == hand_on::RESIGN);
        let mut coins: Vec<(String, U256)> = Vec::new();
        for (_, t, stake) in live.iter().filter(|(h, _, x)| h.how == hand_on::REGISTER && !x.is_zero()) {
            match coins.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&t.token)) {
                Some((_, sum)) => *sum = ladder::plus(sum, stake),
                None => coins.push((t.token.clone(), *stake)),
            }
        }
        for (token, sum) in coins.into_iter().filter(|_| !run.guarded()) {
            let had = Asked { net: &run.net, at: run.at()? }.allowance(&token, self.new)?;
            if had.cmp_u(&sum) == core::cmp::Ordering::Less {
                for d in miknah_standard::fund::steps(&run.net, &token, self.new, &sum, run.at()?)? {
                    run.step(&d, &[])?;
                }
            }
        }
        for (h, t, _) in live {
            if h.how == hand_on::RESIGN {
                c.promised.borrow_mut().clear();
                match crate::renew::one(c, &h.id) {
                    Ok(now) => done.resigned.push((h.id.clone(), now)),
                    Err(why) if matches!(why.token(), "E_OFFER_FEES_MOVED" | "E_OFFER_NONE_CHOOSABLE") => done.left.push(Left { seat: self.x.seat, chain: Some(self.chain), step: OFFERS.into(), what: h.id.clone(), why }),
                    Err(e) => return Err(e),
                }
            } else {
                crate::offers::registered(c, &run, &t, &h.id)?;
                done.registered.push(h.id.clone());
            }
            self.landed(&h)?;
        }
        Ok(())
    }

    fn landed(&self, h: &HandOn) -> R<()> {
        note(self.x, |t| t.hand_on.iter_mut().filter(|x| x.id == h.id && x.chain == h.chain && x.from == h.from).for_each(|x| x.landed = true))
    }

    fn after(&self, how: &How<'_>, done: &mut Done) -> Option<(&'static str, Fault)> {
        doing(self.chain, self.x.seat, COINS);
        let (stays, stopped) = self.run.coins(how.leave_coins, &mut done.moved);
        let mut stop = stopped.map(|e| (COINS, e));
        doing(self.chain, self.x.seat, OFFERS);
        if let Err(e) = self.offers(done) {
            stop.get_or_insert((OFFERS, e));
        }
        doing(self.chain, self.x.seat, REST);
        if let Err(e) = self.run.rest(&stays, &mut done.moved) {
            stop.get_or_insert((REST, e));
        }
        stop
    }
}

fn walk(x: &Side, new: &str, leg: &mut Leg, owes: bool, how: &How<'_>, done: &mut Done) {
    let mut step = READ;
    let went = (|| -> R<Option<(&'static str, Fault)>> {
        if let Stand::Unread(why) = &leg.stand {
            return Err(Fault::down("A2", why.clone(), format!("第 {} 条链没有读到", leg.chain)));
        }
        if owes && leg.stand == Stand::Open {
            step = DUE;
            return Err(Fault::named(E_DUE_FIRST, format!("第 {} 条链上请先结清到期款", leg.chain)));
        }
        let run = Mover::on(&x.c, x.seat, &x.old, new, leg.chain)?;
        let w = Walk { x, new, run, chain: leg.chain };
        w.takes_over(&mut step).map_err(|e| w.way_on(step, e))?;
        leg.stand = Stand::Done;
        stood(x, leg.chain, true, COINS, "")?;
        x.c.promised.borrow_mut().clear();
        Ok(w.after(how, done).map(|(at, e)| (at, w.way_on(at, e))))
    })();
    let (at, why) = match went {
        Ok(None) => {
            leg.stop = None;
            if let Err(e) = stood(x, leg.chain, true, "", "") {
                done.left.push(Left { seat: x.seat, chain: Some(leg.chain), step: REST.into(), what: x.old.clone(), why: e });
            }
            return;
        }
        Ok(Some(stop)) => stop,
        Err(e) => (step, e),
    };
    if let Ok(now) = x.c.net(leg.chain).and_then(|net| stands(&Asked { net: &net, at: view::height(&net)?.0 }, &x.old, Some(new))) {
        leg.stand = now;
    }
    leg.stop = Some((at.to_string(), why.token().to_string()));
    if let Err(e) = stood(x, leg.chain, leg.stand == Stand::Done, at, why.token()) {
        done.left.push(Left { seat: x.seat, chain: Some(leg.chain), step: at.into(), what: x.old.clone(), why: e });
    }
    done.left.push(Left { seat: x.seat, chain: Some(leg.chain), step: at.into(), what: x.old.clone(), why });
}

fn words(c: &Ctx, how: &How<'_>) -> R<Option<String>> {
    let who = c.who()?;
    match how.words {
        Words::Written(p) => Ok(accounts::next_words(c.session()?, &who, p)?.1),
        Words::Shown(lay) => lay(c.session()?, &who).map(|()| None),
        Words::Kept => Ok(None),
    }
}

pub fn on_again(seat: Seat) -> String {
    format!("{}-vault-rotate --send true", seat.word())
}

static NOW: Mutex<Option<(Vec<String>, Vec<Leg>)>> = Mutex::new(None);

pub fn legs_now(key: &str) -> Option<Vec<Leg>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(all, _)| all.iter().any(|k| k.eq_ignore_ascii_case(key))).map(|(_, l)| l.clone())
}

fn tell(now: Option<&Done>) {
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = now.map(|d| (d.keys.iter().flat_map(|(_, old, new)| [old.clone(), new.clone()]).collect(), d.legs.clone()));
}

fn doing(chain: u64, seat: Seat, step: &'static str) {
    if let Some((_, legs)) = NOW.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        legs.iter_mut().filter(|l| l.chain == chain && l.seat == seat).for_each(|l| l.doing = Some(step));
    }
}

struct Over;

impl Drop for Over {
    fn drop(&mut self) {
        tell(None);
    }
}

pub fn go(c: &Ctx, all: Vec<Side>, mut l: Checklist, how: &How<'_>) -> R<Done> {
    c.writer_here()?;
    c.left_to_the_desktop()?;
    let begun = super::started(&all);
    if !begun {
        if !l.due.is_empty() {
            return Err(Fault::named(E_DUE_FIRST, format!("请先结清 {} 件到期款", l.due.len())));
        }
        if let Some(Leg { stand: Stand::Unread(why), .. }) = l.legs.iter().find(|x| x.seat == c.seat).filter(|_| l.legs.iter().all(|x| matches!(x.stand, Stand::Unread(_)))) {
            return Err(Fault::down("A2", why.clone(), "没有一条链读得到,没有换钥"));
        }
        if let Some(x) = l.legs.iter().find(|x| x.short).filter(|_| !l.legs.iter().any(|x| matches!(x.stand, Stand::Open | Stand::Declared) && !x.short)) {
            let side = all.iter().find(|s| s.seat == x.seat).ok_or_else(|| Fault::State("本机没有这一席".into()))?;
            let (has, need) = l.gap(x.seat, x.chain);
            let next = format!("send {} on chain {} to {}, then {}-vault-rotate --send true", k7::ether(&((need - need.min(has)).saturating_mul(3) / 2).to_string()), x.chain, side.old, c.seat.word());
            return Err(Fault::named(E_FEE, format!("{} 上的手续费不够发声明与接任:{} 有 {},要 {}", x.name, side.old, k7::ether(&has.to_string()), k7::ether(&need.to_string()))).with(vec![("next", Out::S(next))]));
        }
        crate::stop::signs()?;
    }
    let waits = accounts::handing(&c.data, &c.who()?)?.iter().any(|h| h.waits);
    let file = if matches!(how.words, Words::Written(_)) && (waits || !begun) || !waits && !begun { words(c, how)? } else { None };
    let all = super::sides(c)?.0;
    for x in &all {
        begin(x, &l, how, None)?;
    }
    let key = |x: &Side| x.new.clone().unwrap_or_default();
    let mut done = Done { old: all[0].old.clone(), new: key(&all[0]), keys: all.iter().map(|x| (x.seat, x.old.clone(), key(x))).collect(), file, legs: l.legs.clone(), let_expire: how.expire.clone(), ..Done::default() };
    done.legs.iter_mut().for_each(|g| g.stop = None);
    let _over = Over;
    tell(Some(&done));
    for i in 0..done.legs.len() {
        let mut leg = done.legs[i].clone();
        let Some(x) = all.iter().find(|x| x.seat == leg.seat) else { continue };
        if matches!(leg.stand, Stand::Unread(_)) {
            x.c.net(leg.chain).iter().for_each(miknah_chain::act::asks_again);
            if let Ok(new) = super::list::listed(&all, Some(leg.chain), &mut |_| {}) {
                l.take_in(leg.chain, new);
                for g in done.legs.iter_mut().filter(|g| g.chain == leg.chain && matches!(g.stand, Stand::Unread(_))) {
                    if let Some(now) = l.legs.iter().find(|n| n.chain == g.chain && n.seat == g.seat) {
                        (g.stand, g.short) = (now.stand.clone(), now.short);
                    }
                }
                all.iter().try_for_each(|x| begin(x, &l, how, Some(leg.chain)))?;
                leg = done.legs[i].clone();
            }
        }
        let held = super::passed(&x.c.data, &x.c.who()?, &x.old);
        if leg.stand == Stand::Local || held.iter().any(|p| p.chain == leg.chain && accounts::pass_ends(p)) {
            continue;
        }
        let owes = l.due_on(leg.chain);
        walk(x, &key(x), &mut leg, owes, how, &mut done);
        done.legs[i] = leg;
        tell(Some(&done));
    }
    let landed = |s: Seat| {
        let mine: Vec<&Leg> = done.legs.iter().filter(|g| g.seat == s).collect();
        mine.iter().any(|g| g.stand == Stand::Done) || mine.iter().all(|g| g.stand == Stand::Local)
    };
    let wait: Vec<Seat> = all.iter().map(|x| x.seat).filter(|s| !landed(*s)).collect();
    if accounts::handing(&c.data, &c.who()?)?.iter().any(|h| h.waits && !wait.contains(&h.seat)) {
        if let Err(e) = accounts::hand_over_but(&c.data, &done.new, &wait) {
            done.left.push(Left { seat: c.seat, chain: None, step: "words".into(), what: done.new.clone(), why: e.into() });
        }
        crate::post::facts::forget();
    }
    finish(c, &l, &all, &wait, &mut done);
    for x in &all {
        c.sent.borrow_mut().append(&mut x.c.sent.borrow_mut());
        x.c.notes.take().into_iter().for_each(|n| c.note(n));
    }
    Ok(done)
}

fn finish(c: &Ctx, l: &Checklist, all: &[Side], wait: &[Seat], done: &mut Done) {
    for x in all.iter().filter(|x| !wait.contains(&x.seat)) {
        let Some(own) = x.new.as_deref().and_then(|k| c.beside(x.seat, k).ok()) else { continue };
        for n in l.needs.iter().filter(|n| n.seat == x.seat && l.strange().is_none_or(|n| n == 0)) {
            let has = own.net(n.chain).and_then(|net| Ok(Asked { net: &net, at: view::height(&net)?.0 }.allowance(&n.token, &own.fund(n.chain)?)?));
            let handed = done.legs.iter().any(|g| g.seat == n.seat && g.chain == n.chain && g.stand == Stand::Done);
            if handed && !has.is_ok_and(|h| h.cmp_u(&n.amount) != core::cmp::Ordering::Less) {
                done.needs.push(n.clone());
            }
        }
        if done.published.is_none() {
            done.published = crate::post::settings::again(&own).ok().flatten();
        }
    }
}
