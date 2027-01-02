use miknah_activate::steps::{self, Size, Step};
use miknah_draft::fees::{digest, of, Fee};
use miknah_draft::limits;
use miknah_chain::send::Deed;
use miknah_literals::json::Out;
use miknah_standard::chain::Live;
use miknah_standard::gate::{Act, Name};
use miknah_standard::order::{hex_of, Deal};
use miknah_standard::precheck::Checked;
use miknah_terms::derive::Party;
use miknah_standard::chain::Asked;
use miknah_terms::doc::Terms;
use miknah_terms::fee::Escrow;
use miknah_terms::u256::U256;

use crate::answer::s;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::Sending;

pub struct Shown {
    fees: Vec<Fee>,
    pub digest: String,
    today: Option<Vec<Option<Escrow>>>,
}

pub fn shown(t: &Terms, only: Option<u64>) -> Shown {
    let fees = of(t, only);
    let digest = digest(t.chain_id, &t.token, &fees);
    Shown { fees, digest, today: None }
}

fn rows_of(x: &Shown) -> Out {
    let money = |x: Option<U256>| x.map_or(Out::Null, |x| s(x.to_dec()));
    let today = |i: usize, f: &Fee| {
        let all = x.today.as_ref().filter(|_| f.lf.is_none())?;
        let e = all.get(i).copied().flatten();
        Some(("now", e.map_or(Out::Null, |e| Out::O(vec![("lf", money(e.lf)), ("paying", money(e.paying_total)), ("serving", money(e.serving_total))]))))
    };
    let row = |(i, f): (usize, &Fee)| {
        let mut m = vec![("address", s(&f.address)), ("dueOf", money(f.due_of)), ("lf", money(f.lf)), ("paying", money(f.paying)), ("quoteHash", s(hex_of(&f.quote_hash))), ("serving", money(f.serving))];
        m.extend(today(i, f));
        Out::O(m)
    };
    Out::A(x.fees.iter().enumerate().map(row).collect())
}

impl Shown {
    pub fn today(mut self, asked: &Asked<'_>, t: &Terms) -> Shown {
        let one = |i: usize| crate::offers::deal_of(t, i as u64).ok().and_then(|d| miknah_standard::precheck::opening_escrow(asked.net, &d, asked.at).ok().flatten());
        self.today = Some(self.fees.iter().enumerate().map(|(i, f)| if f.lf.is_none() { one(i) } else { None }).collect());
        self
    }

    pub fn rows(&self) -> Rows {
        vec![("fees", rows_of(self)), ("feesDigest", s(&self.digest))]
    }

    pub fn agreed(&self, c: &Ctx, was: Option<&Shown>) -> R<()> {
        if !c.flags.sends() && !crate::company::exporting(c) {
            return Ok(());
        }
        let Some(seen) = c.flags.one("--fees-seen") else {
            return Err(Fault::named("E_OFFER_FEES_UNSEEN", "先不带 --send 跑一次,核对费用,再带上答出的 feesDigest").with(self.rows()));
        };
        if seen.eq_ignore_ascii_case(&self.digest) {
            return Ok(());
        }
        let mut m = self.rows();
        m.extend(was.filter(|w| w.digest.eq_ignore_ascii_case(seen)).map(|w| ("was", rows_of(w))));
        Err(Fault::named("E_OFFER_FEES_MOVED", "现在的费用与看过的不同").with(m))
    }
}

const REGISTER_GAS: u64 = 120_000;

pub const fn source(fixed: bool) -> &'static str {
    if fixed { "fallback" } else { "chain" }
}

pub fn new_state(run: &Sending<'_>) -> u64 {
    miknah_standard::order::addr_of("发送者", &run.who).map_or(0, |from| miknah_chain::send::new_state(&run.net, &from))
}

pub fn opening(run: &Sending<'_>, types: u64, rungs: u64) -> Option<String> {
    at_most(run, steps::room(Step::Init, &Size { types, rungs, members: 0, routed: false, state: new_state(run) }))
}

pub enum Work<'a> {
    Offers { approvals: usize, registered: usize },
    Activation { steps: &'a [(Step, bool)], size: Size },
}

pub fn size_of(t: &Terms, members: usize, routed: bool) -> Size {
    Size { types: t.claim_types.len() as u64, rungs: t.claim_types.iter().map(|x| x.ladder.len() as u64).sum(), members: members as u64, routed, state: 0 }
}

pub fn sends(run: &Sending<'_>, work: &Work<'_>, at: u64) -> (&'static str, Out) {
    network(run, at_most(run, work.gas(new_state(run))), work.count(), true, at)
}

pub(crate) fn offer_gas(state: u64) -> (u64, u64) {
    (Work::Offers { approvals: 0, registered: 1 }.gas(state), Work::Offers { approvals: 1, registered: 0 }.gas(state))
}

impl Work<'_> {
    fn count(&self) -> usize {
        match self {
            Work::Offers { approvals, registered } => approvals + registered,
            Work::Activation { steps, .. } => steps.iter().filter(|(_, done)| !done).count(),
        }
    }

    fn gas(&self, state: u64) -> u64 {
        match self {
            Work::Offers { approvals, registered } => {
                let once = REGISTER_GAS.saturating_add(state.saturating_mul(2));
                let register = miknah_chain::send::limit_of(once, 0, false).unwrap_or(once);
                approve_room(state) * *approvals as u64 + register * *registered as u64
            }
            Work::Activation { steps, size } => steps::most(steps, &Size { state, ..*size }),
        }
    }
}

pub fn purse(run: &Sending<'_>, token: &str, fund: &str, work: &Work<'_>, at: u64) -> R<Rows> {
    let mut m = vec![vault(run, token, fund, at)?];
    let gas = work.gas(0);
    if gas > 0 {
        m.push(sends(run, work, at));
    }
    Ok(m)
}

fn vault(run: &Sending<'_>, token: &str, fund: &str, at: u64) -> R<(&'static str, Out)> {
    let asked = miknah_standard::chain::Asked { net: &run.net, at };
    Ok(("vault", Out::O(vec![("address", s(fund)), ("allowed", s(asked.allowance(token, fund)?.to_dec())), ("held", s(asked.balance(token, fund)?.to_dec()))])))
}

pub fn purse_row(run: &Sending<'_>, d: &Deal, l: &Live, p: Party) -> R<(&'static str, Out)> {
    vault(run, &d.offer().token, miknah_standard::consent::fund_now(d, l, p), l.now.block)
}

fn at_most(run: &Sending<'_>, gas: u64) -> Option<String> {
    miknah_chain::send::suggested_fees(&run.net).ok().map(|f| f.at_gas(gas).to_string())
}

pub fn network(run: &Sending<'_>, most: Option<String>, count: usize, fixed: bool, at: u64) -> (&'static str, Out) {
    let held = miknah_chain::view::balance(&run.net, &run.who, at).ok().map(|(x, _)| x);
    let told = |x: Option<String>| x.map_or(Out::Null, s);
    ("networkFee", Out::O(vec![("count", Out::N(count as u64)), ("held", told(held)), ("most", told(most)), ("source", s(source(fixed)))]))
}

pub fn priced(run: &Sending<'_>, d: &Deal, act: &Act, checked: &Checked, at: u64) -> Option<String> {
    let from = miknah_standard::order::addr_of("发送者", &run.who).ok()?;
    let deed = Deed { to: miknah_standard::order::addr_of("收件", &act.to(d)).ok()?, value: 0, data: act.data(d).ok()?, again: act.name().again(), pushes: checked.pushes, route: checked.route };
    miknah_chain::send::price(&run.net, &from, &deed, at).ok().map(|p| p.need_wei.to_string())
}

pub fn with_approvals(run: &Sending<'_>, act: Name, approvals: usize) -> Option<String> {
    several(run, &[(act, 1)], approvals)
}

pub fn several(run: &Sending<'_>, acts: &[(Name, usize)], approvals: usize) -> Option<String> {
    let state = new_state(run);
    let mut gas = approve_room(state) * approvals as u64;
    for (act, n) in acts {
        gas += miknah_chain::send::limit_of(miknah_standard::gas::usual(*act).saturating_add(state.saturating_mul(2)), 4, false)? * *n as u64;
    }
    at_most(run, gas)
}

pub fn also(run: &Sending<'_>, m: &mut Rows, act: Name, n: usize) {
    if n == 0 {
        return;
    }
    let more = several(run, &[(act, n)], 0).and_then(|x| x.parse::<u128>().ok());
    let Some((_, Out::O(fee))) = m.iter_mut().find(|(k, _)| *k == "networkFee") else { return };
    fee.iter_mut().filter(|(k, _)| *k == "source").for_each(|(_, v)| *v = s(source(true)));
    fee.iter_mut().filter(|(k, _)| *k == "count").for_each(|(_, v)| *v = if let Out::N(x) = &*v { Out::N(x + n as u64) } else { Out::Null });
    for (_, v) in fee.iter_mut().filter(|(k, _)| *k == "most") {
        let had = if let Out::S(x) = &*v { x.parse::<u128>().ok() } else { None };
        *v = had.zip(more).map_or(Out::Null, |(a, b)| s(a.saturating_add(b).to_string()));
    }
}

fn approve_room(state: u64) -> u64 {
    steps::room(Step::Approve, &Size { types: 0, rungs: 0, members: 0, routed: false, state })
}

pub fn room(t: &Terms, members: usize) -> R<()> {
    let s = size_of(t, members, false);
    match limits::too_heavy(s.types, s.rungs, s.members) {
        None => Ok(()),
        Some(part) => Err(Fault::named("E_OFFER_GAS_OVER", part)),
    }
}
