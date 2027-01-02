#![forbid(unsafe_code)]

use miknah_chain::logs::{logs_asked_whole, LogAsk};
use miknah_chain::seam::Upto;
use miknah_chain::Net;
use miknah_literals::json::Out;
use miknah_literals::literals as lit;
use miknah_recheck::rows;
use miknah_scan::log::{address_topic, Log};
use miknah_scan::scan::{self, Moment};
use miknah_standard::chain::{Asked, Live};
use miknah_standard::ladder::{less, plus};
use miknah_standard::order::{amount, hex_of, who, Deal};
use miknah_standard::precheck::head_escrow;
use miknah_terms::derive::{keccak, Party};
use miknah_terms::u256::U256;
use miknah_watch::{why, Why};

pub mod paper;

pub const V_STATEMENT: &str = "miknah.statement/1";

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::D3;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    In,
    Out,
    Within,
}

impl Dir {
    pub const fn word(self) -> &'static str {
        match self {
            Dir::In => "in",
            Dir::Out => "out",
            Dir::Within => "within",
        }
    }
}

macro_rules! whats {
    ($n:literal; $($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum What { $($at,)* }

        impl What {
            pub const ALL: [What; $n] = [$(What::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(What::$at => $word,)* }
            }
        }
    };
}

whats! { 16;
    Deposit => "deposit";
    Reserve => "reserve";
    Bond => "bond";
    Fees => "litigationFees";
    Dues => "dues";
    Standby => "standby";
    ByDeposit => "byDeposit";
    TopUp => "amendmentTopUp";
    Once => "oneTime";
    Lock => "litigationLock";
    Paid => "claimPaid";
    Settled => "claimSettled";
    Awarded => "claimAwarded";
    Returned => "returned";
    Withdrawn => "withdrawn";
    Moved => "transfer";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Serving,
    Paying,
    Judge,
    Other,
}

impl Role {
    pub const fn word(self) -> &'static str {
        match self {
            Role::Serving => "serving",
            Role::Paying => "paying",
            Role::Judge => "judge",
            Role::Other => "other",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub period: Option<(u64, u64)>,
    pub nth: Option<u64>,
    pub what: What,
    pub dir: Dir,
    pub amount: U256,
    pub role: Role,
    pub address: String,
    pub tx: String,
    pub block: u64,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rate {
    pub unit: String,
    pub num: U256,
    pub den: U256,
    pub at: u64,
    pub tx: String,
}

impl Rate {
    pub fn text(&self) -> String {
        format!("{}/{}", self.num.to_dec(), self.den.to_dec())
    }
}

#[derive(Clone, Debug)]
pub struct Statement {
    pub chain: u64,
    pub instance: String,
    pub contract_id: String,
    pub token: String,
    pub state: String,
    pub lines: Vec<Line>,
    pub came: U256,
    pub went: U256,
    pub balance: U256,
    pub credited: [U256; 3],
    pub unpaid: U256,
    pub settled: u64,
    pub rate: Option<Rate>,
    pub priced: bool,
}

#[derive(Clone, Debug)]
struct Move {
    from: String,
    to: String,
    amount: U256,
    tx: String,
    block: u64,
    log: u64,
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

fn moves(net: &Net, token: &str, instance: &str, at: u64) -> Result<Vec<Move>, Why> {
    let bad = |f: miknah_scan::fault::Fault| why(&f.name(), f.detail());
    let (name, own) = (hex_of(&keccak(b"Transfer(address,address,uint256)")), address_topic(instance).map_err(bad)?);
    let from = rows::deploy_floor(net);
    let mut out: Vec<Move> = Vec::new();
    for (topics, i) in [(vec![vec![name.clone()], vec![own.clone()]], 1), (vec![vec![name.clone()], Vec::new(), vec![own.clone()]], 2)] {
        let ask = LogAsk::named(Some(token), topics, i, from, Upto::Block(at));
        let (rows, _) = logs_asked_whole(net, &ask).map_err(|f| why(f.name(), f.detail()))?;
        for r in &rows {
            let l = Log::read(r).map_err(bad)?;
            let word: Option<[u8; 32]> = l.data.get(..32).and_then(|w| w.try_into().ok());
            let (Some(word), true) = (word, same(&l.address, token) && l.topics.len() == 3) else { continue };
            if !out.iter().any(|m| (m.block, m.log) == (l.block, l.log_index)) {
                out.push(Move { from: l.topic_address(1).map_err(bad)?, to: l.topic_address(2).map_err(bad)?, amount: U256::from_be(&word), tx: l.tx.clone(), block: l.block, log: l.log_index });
            }
        }
    }
    out.retain(|m| !m.amount.is_zero() && !same(&m.from, &m.to));
    out.sort_by_key(|m| (m.block, m.log));
    Ok(out)
}

struct Reason {
    role: Role,
    what: What,
    period: Option<(u64, u64)>,
    nth: Option<u64>,
    left: U256,
}

fn small(m: &Moment, i: usize) -> u64 {
    m.log.at(i).ok().and_then(|v| v.small().ok()).unwrap_or(0)
}

fn sum(m: &Moment, i: usize) -> U256 {
    m.log.at(i).ok().and_then(|v| amount(v).ok()).unwrap_or(U256::ZERO)
}

fn yes(m: &Moment, i: usize) -> bool {
    m.log.at(i).ok().and_then(|v| v.boolean().ok()).unwrap_or(false)
}

fn claimant(l: &Live, n: u64) -> Role {
    let side = usize::try_from(n).ok().and_then(|i| l.claims.get(i)).map_or(0, |c| miknah_standard::state::claimant(l, c));
    if side == 0 { Role::Serving } else { Role::Paying }
}

fn other(r: Role) -> Role {
    if r == Role::Serving { Role::Paying } else { Role::Serving }
}

fn came_for(d: &Deal, l: &Live, evs: &[&Moment]) -> Vec<Reason> {
    let mut out = Vec::new();
    let mut add = |role, what, period, nth, left: U256| {
        if !left.is_zero() {
            out.push(Reason { role, what, period, nth, left });
        }
    };
    for m in evs {
        match m.log.name {
            "Opened" => {
                let Some(Ok(e)) = head_escrow(d) else { continue };
                let rows = |total: Option<U256>, base: U256| total.map_or(U256::ZERO, |t| less(&t, &base));
                add(Role::Paying, What::Deposit, None, None, e.deposit);
                add(Role::Paying, What::Reserve, None, None, e.reserve);
                add(Role::Paying, What::Fees, None, None, rows(e.paying_total, plus(&e.deposit, &e.reserve)));
                add(Role::Serving, What::Bond, None, None, d.offer().bond);
                add(Role::Serving, What::Fees, None, None, rows(e.serving_total, d.offer().bond));
            }
            "PeriodPaid" => {
                let n = small(m, 0);
                add(Role::Paying, What::Dues, Some((n, n)), None, sum(m, 1));
                add(Role::Paying, What::Standby, Some((n, n)), None, sum(m, 2));
            }
            "Registered" => {
                add(Role::Paying, What::TopUp, None, Some(small(m, 0)), U256::MAX);
                add(Role::Serving, What::TopUp, None, Some(small(m, 0)), U256::MAX);
            }
            "ClaimContested" => add(other(claimant(l, small(m, 0))), What::Lock, None, Some(small(m, 0) + 1), sum(m, 1)),
            "ClaimFollowedUp" => add(claimant(l, small(m, 0)), What::Lock, None, Some(small(m, 0) + 1), sum(m, 1)),
            "ClaimEnded" if small(m, 1) == 1 => add(other(claimant(l, small(m, 0))), What::Paid, None, Some(small(m, 0) + 1), U256::MAX),
            _ => {}
        }
    }
    out
}

fn went_for(l: &Live, evs: &[&Moment], before: u64) -> Vec<Reason> {
    let mut out = Vec::new();
    let mut add = |role, what, period, nth, left: U256| {
        if !left.is_zero() {
            out.push(Reason { role, what, period, nth, left });
        }
    };
    for m in evs {
        match m.log.name {
            "PeriodPaid" => add(Role::Serving, What::Dues, Some((small(m, 0), small(m, 0))), None, sum(m, 1)),
            "OverduePaid" => add(Role::Serving, What::ByDeposit, Some((before.min(small(m, 0)), small(m, 0))), None, sum(m, 1)),
            "StandbySettled" => add(if yes(m, 2) { Role::Judge } else { Role::Paying }, What::Standby, Some((small(m, 0), small(m, 0))), None, sum(m, 1)),
            "OnceCredited" => add(if yes(m, 2) { Role::Serving } else { Role::Paying }, What::Once, None, Some(small(m, 0) + 1), sum(m, 1)),
            "ClaimEnded" => {
                let (what, most) = match small(m, 1) {
                    1 => (What::Paid, U256::MAX),
                    4 => (What::Settled, sum(m, 3)),
                    _ => (What::Awarded, sum(m, 3)),
                };
                add(claimant(l, small(m, 0)), what, None, Some(small(m, 0) + 1), most);
            }
            _ => {}
        }
    }
    if evs.iter().any(|m| m.log.name == "Closed") {
        out.extend([Role::Serving, Role::Paying, Role::Judge].map(|role| Reason { role, what: What::Returned, period: None, nth: None, left: U256::MAX }));
    }
    out
}

struct Sides {
    serving: Vec<String>,
    paying: Vec<String>,
    judges: Vec<String>,
}

impl Sides {
    fn role(&self, a: &str) -> Role {
        let of = |v: &[String]| v.iter().any(|x| same(x, a));
        match () {
            () if of(&self.serving) => Role::Serving,
            () if of(&self.paying) => Role::Paying,
            () if of(&self.judges) => Role::Judge,
            () => Role::Other,
        }
    }
}

fn split(m: &Move, dir: Dir, role: Role, reasons: &mut [Reason], rest: What, at: u64) -> Vec<Line> {
    let address = if dir == Dir::In { m.from.clone() } else { m.to.clone() };
    let line = |what, period, nth, amount| Line { period, nth, what, dir, amount, role, address: address.clone(), tx: m.tx.clone(), block: m.block, at };
    let (mut left, mut out) = (m.amount, Vec::new());
    for r in reasons.iter_mut().filter(|r| r.role == role || role == Role::Other) {
        let take = if r.left.cmp_u(&left) == core::cmp::Ordering::Less { r.left } else { left };
        if take.is_zero() {
            continue;
        }
        (left, r.left) = (less(&left, &take), if r.left == U256::MAX { U256::MAX } else { less(&r.left, &take) });
        out.push(line(r.what, r.period, r.nth, take));
    }
    if !left.is_zero() {
        out.push(line(rest, None, None, left));
    }
    out
}

fn swept(evs: &[&Moment], m: &Move) -> Option<String> {
    let told = |e: &&&Moment| e.log.name == "Swept" && e.log_index > m.log && sum(e, 2).cmp_u(&m.amount).is_eq();
    evs.iter().filter(told).min_by_key(|e| e.log_index).and_then(|e| who(e.log.at(0).ok()?).ok())
}

fn parties(net: &Net, d: &Deal, l: &Live, at: u64) -> Result<Sides, miknah_scan::fault::Fault> {
    let o = d.offer();
    let of = |p: Party, funds: &[&str]| -> Result<Vec<String>, miknah_scan::fault::Fault> {
        let mut all = scan::record_keys(net, &miknah_contracts::detail::parties(d, l, p), at)?;
        all.extend(funds.iter().filter(|a| !miknah_standard::order::is_zero(a)).map(|a| a.to_ascii_lowercase()));
        Ok(all)
    };
    Ok(Sides { serving: of(Party::Serving, &[&o.serving_payout, &o.serving_fund])?, paying: of(Party::Paying, &[&d.terms.paying_fund])?, judges: l.seats.iter().map(|s| s.judge.to_ascii_lowercase()).collect() })
}

pub fn statement(net: &Net, d: &Deal, l: &Live, at: u64, say: &dyn Fn(&U256) -> String) -> Result<Statement, Why> {
    mark::mark(mark::FEATURE);
    let bad = |f: miknah_scan::fault::Fault| why(&f.name(), f.detail());
    let token = d.offer().token.to_ascii_lowercase();
    let events = scan::own_events(net, &d.instance, rows::deploy_floor(net), at).map_err(bad)?;
    let sides = parties(net, d, l, at).map_err(bad)?;
    let all = moves(net, &token, &d.instance, at)?;
    scan::ahead_stamps(net, &all.iter().map(|m| m.block).collect::<Vec<_>>());
    let mut lines: Vec<Line> = Vec::new();
    let mut done: Vec<&str> = Vec::new();
    let of_tx = |tx: &str| events.iter().filter(|m| same(&m.tx, tx)).collect::<Vec<_>>();
    let settled_before = |block: u64, log: u64| {
        let through = events.iter().filter(|m| (m.block, m.log_index) < (block, log)).filter_map(|m| match m.log.name {
            "PeriodPaid" | "OverduePaid" => Some(small(m, 0) + 1),
            _ => None,
        });
        through.max().unwrap_or(0)
    };
    for m in &all {
        if done.contains(&m.tx.as_str()) {
            continue;
        }
        done.push(&m.tx);
        let evs = of_tx(&m.tx);
        let stamp = scan::block_stamp(net, m.block).map_err(bad)?;
        let first = evs.iter().map(|e| e.log_index).min().unwrap_or(u64::MAX);
        let (mut ins, mut outs) = (came_for(d, l, &evs), went_for(l, &evs, settled_before(m.block, first)));
        for x in all.iter().filter(|x| x.tx == m.tx) {
            if same(&x.to, &d.instance) {
                let role = match sides.role(&x.from) {
                    Role::Judge | Role::Other if ins.iter().any(|r| r.role == Role::Paying && r.what == What::Dues) => Role::Paying,
                    r => r,
                };
                lines.extend(split(x, Dir::In, role, &mut ins, What::Moved, stamp));
            } else {
                let role = sides.role(&swept(&evs, x).unwrap_or_else(|| x.to.clone()));
                lines.extend(split(x, Dir::Out, role, &mut outs, What::Withdrawn, stamp));
            }
        }
    }
    for m in events.iter().filter(|m| m.log.name == "PeriodPaid" && yes(m, 3)) {
        let n = small(m, 0);
        for (what, i) in [(What::Dues, 1), (What::Standby, 2)] {
            let there = lines.iter().any(|x| x.dir == Dir::In && x.what == what && x.period == Some((n, n)));
            if !there && !sum(m, i).is_zero() {
                let stamp = scan::block_stamp(net, m.block).map_err(bad)?;
                lines.push(Line { period: Some((n, n)), nth: None, what, dir: Dir::Within, amount: sum(m, i), role: Role::Paying, address: String::new(), tx: m.tx.clone(), block: m.block, at: stamp });
            }
        }
    }
    let total = |dir: Dir| lines.iter().filter(|x| x.dir == dir).fold(U256::ZERO, |s, x| plus(&s, &x.amount));
    let (came, went) = (total(Dir::In), total(Dir::Out));
    let balance = Asked { net, at }.balance(&token, &d.instance).map_err(|f| why(&f.name(), f.detail()))?;
    let credited = l.paid_out.iter().fold(U256::ZERO, |s, x| plus(&s, x));
    if came != plus(&went, &balance) || credited != plus(&went, &l.escrow.unpaid) {
        return Err(why(
            miknah_export::E_NOT_WHOLE,
            format!("对账单的合计与链上不同:划入 {},推出 {},合同余额 {};合同账记下的三方所得 {},其中还没推出 {}", say(&came), say(&went), say(&balance), say(&credited), say(&l.escrow.unpaid)),
        ));
    }
    lines.sort_by_key(|x| (x.period.map_or(u64::MAX, |(a, _)| a), x.block, x.dir != Dir::In));
    let closed = events.iter().find(|m| m.log.name == "Closed");
    let state = closed.and_then(|m| lit::TERMINAL_NAMES.get(small(m, 0) as usize).copied()).unwrap_or("").to_string();
    Ok(Statement {
        chain: d.chain,
        instance: d.instance.clone(),
        contract_id: hex_of(&d.id),
        token,
        state,
        lines,
        came,
        went,
        balance,
        credited: l.paid_out,
        unpaid: l.escrow.unpaid,
        settled: l.status.settled,
        rate: rate(net, d, &events, at)?,
        priced: !d.quote.direct(),
    })
}

fn rate(net: &Net, d: &Deal, events: &[Moment], at: u64) -> Result<Option<Rate>, Why> {
    let Some(m) = events.iter().find(|m| m.log.name == "Priced") else { return Ok(None) };
    let unit = m.log.at(0).ok().and_then(|v| who(v).ok()).unwrap_or_default();
    let ratio = miknah_standard::precheck::ratio_of(net, d, &sum(m, 5), &sum(m, 6), at).map_err(|f| why(&f.name(), f.detail()))?;
    Ok(ratio.map(|(n, den)| Rate { unit, num: den, den: n, at: small(m, 7), tx: m.tx.clone() }))
}

impl Statement {
    pub fn received(&self, role: Role) -> U256 {
        self.lines.iter().filter(|x| x.dir == Dir::Out && x.role == role).fold(U256::ZERO, |s, x| plus(&s, &x.amount))
    }

    pub fn summed(&self, dir: Dir, what: What) -> U256 {
        self.lines.iter().filter(|x| x.dir == dir && x.what == what).fold(U256::ZERO, |s, x| plus(&s, &x.amount))
    }

    pub fn periods(&self, what: What) -> U256 {
        self.lines.iter().filter(|x| x.dir != Dir::Out && x.what == what).fold(U256::ZERO, |s, x| plus(&s, &x.amount))
    }

    pub fn conversions(&self) -> Vec<miknah_galeed::Value> {
        let Some(r) = &self.rate else { return Vec::new() };
        let text = |x: &str| miknah_galeed::Value::Str(x.to_string());
        let mut txs: Vec<&Line> = Vec::new();
        for x in &self.lines {
            if !txs.iter().any(|t| t.tx == x.tx) {
                txs.push(x);
            }
        }
        let row = |x: &&Line| miknah_galeed::Value::Obj(vec![("tx".into(), text(&x.tx)), ("at".into(), miknah_galeed::Value::Int(r.at)), ("unit".into(), text(&r.unit)), ("rate".into(), text(&r.text())), ("source".into(), text(&format!("Priced {}", r.tx)))]);
        txs.iter().map(row).collect()
    }

    pub fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let n = |x: &U256| Out::S(x.to_dec());
        let line = |x: &Line| {
            let mut m = vec![("address", s(&x.address)), ("amount", n(&x.amount)), ("at", Out::N(x.at)), ("block", Out::N(x.block)), ("dir", s(x.dir.word())), ("role", s(x.role.word())), ("tx", s(&x.tx)), ("what", s(x.what.word()))];
            m.extend(x.period.map(|(a, _)| ("from", Out::N(a + 1))));
            m.extend(x.period.map(|(_, b)| ("through", Out::N(b + 1))));
            m.extend(x.nth.map(|k| ("n", Out::N(k))));
            Out::O(m)
        };
        let mut m = vec![
            ("balance", n(&self.balance)),
            ("chainId", Out::N(self.chain)),
            ("contractId", s(&self.contract_id)),
            ("credited", Out::O(vec![("judge", n(&self.credited[2])), ("paying", n(&self.credited[1])), ("serving", n(&self.credited[0]))])),
            ("in", n(&self.came)),
            ("instance", s(&self.instance)),
            ("lines", Out::A(self.lines.iter().map(line).collect())),
            ("out", n(&self.went)),
            ("settledThrough", Out::N(self.settled)),
            ("state", if self.state.is_empty() { Out::Null } else { s(&self.state) }),
            ("token", s(&self.token)),
            ("unpaid", n(&self.unpaid)),
            ("v", s(V_STATEMENT)),
        ];
        m.push(("rate", self.rate.as_ref().map_or(Out::Null, |r| Out::O(vec![("at", Out::N(r.at)), ("rate", s(&r.text())), ("source", s(&format!("Priced {}", r.tx))), ("unit", s(&r.unit))]))));
        Out::O(m)
    }
}

pub fn side_of(p: Party) -> Role {
    if p == Party::Serving { Role::Serving } else { Role::Paying }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(x: u64) -> U256 {
        U256::from_u64(x)
    }

    fn moved(amount: u64) -> Move {
        Move { from: "0xa".into(), to: "0xb".into(), amount: n(amount), tx: "0x1".into(), block: 1, log: 0 }
    }

    #[test]
    fn a_transfer_is_told_by_what_it_was_for_and_nothing_of_it_is_left_out() {
        let mut why = vec![Reason { role: Role::Paying, what: What::Dues, period: Some((2, 2)), nth: None, left: n(100) }, Reason { role: Role::Paying, what: What::Standby, period: Some((2, 2)), nth: None, left: n(3) }, Reason { role: Role::Serving, what: What::Bond, period: None, nth: None, left: n(9) }];
        let got = split(&moved(110), Dir::In, Role::Paying, &mut why, What::Moved, 7);
        assert_eq!(got.iter().map(|x| (x.what, x.amount.to_dec())).collect::<Vec<_>>(), [(What::Dues, "100".to_string()), (What::Standby, "3".into()), (What::Moved, "7".into())], "victim: one whose accountant finds money the statement does not explain");
        assert!(why[2].left == n(9) && split(&moved(5), Dir::In, Role::Paying, &mut why, What::Moved, 7)[0].what == What::Moved);
        let mut all = vec![Reason { role: Role::Serving, what: What::Returned, period: None, nth: None, left: U256::MAX }];
        assert_eq!((split(&moved(5), Dir::Out, Role::Serving, &mut all, What::Withdrawn, 1)[0].what, all[0].left == U256::MAX), (What::Returned, true));
    }

    #[test]
    fn every_kind_of_line_has_a_word_of_its_own() {
        let mut w: Vec<&str> = What::ALL.map(What::word).to_vec();
        w.sort_unstable();
        w.dedup();
        assert_eq!(w.len(), 16);
    }
}
