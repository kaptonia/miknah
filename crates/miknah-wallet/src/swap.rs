use miknah_chain::send::Again;
use miknah_chain::{multi, Net};
use miknah_cli::answer::s;
use miknah_cli::book::sum_said;
use miknah_cli::fault::{Rows, R};
use miknah_cli::fees::source;
use miknah_cli::send::Sending;
use miknah_cli::shared::Flags;
use miknah_literals::constants::{self as k7, Protocol};
use miknah_literals::json::Out;
use miknah_standard::money::{self, wei, Call, Permit, Single};
use miknah_standard::order::{addr_of, bytes_of};
use miknah_store::settings::Flow;
use miknah_terms::u256::U256;

use crate::cross::{approvals, calls, Step, E_FLOW_NOT_HELD, E_FLOW_NO_FLOW};
use crate::flows::{self as fl, State};
use crate::purse::{chain_now, down, height, native, over, told, Purse};
use crate::send::{of_wei, EthOut};

pub const SWAP: &str = "walletSwap";
pub const WRAP: &str = "walletWrap";
pub const UNWRAP: &str = "walletUnwrap";
pub const REVOKE: &str = "walletRevoke";

pub const E_SWAP_NO_CONTRACT: &str = "E_SWAP_NO_CONTRACT";
pub const E_SWAP_NO_WETH: &str = "E_SWAP_NO_WETH";
pub const E_SWAP_NO_POOL: &str = "E_SWAP_NO_POOL";
pub const E_SWAP_UNREAD: &str = "E_SWAP_UNREAD";
pub const E_SWAP_SAME: &str = "E_SWAP_SAME";
pub const E_SWAP_IN_FLIGHT: &str = "E_SWAP_IN_FLIGHT";
pub const E_SWAP_TIER: &str = "E_SWAP_TIER";
pub const E_SWAP_MOVED: &str = "E_SWAP_MOVED";
pub const E_SWAP_NO_PRIVATE: &str = "E_SWAP_NO_PRIVATE";
pub const E_SWAP_WRAPS: &str = "E_SWAP_WRAPS";

pub const VIA_TABLE: &str = "table";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Wrap,
    Unwrap,
    Pool,
    Same,
    NoContract,
    NoWeth,
}

impl Route {
    pub const fn word(self) -> &'static str {
        match self {
            Route::Wrap => "wrap",
            Route::Unwrap => "unwrap",
            Route::Pool => "pool",
            Route::Same => "same",
            Route::NoContract => "no-contract",
            Route::NoWeth => "no-weth",
        }
    }

    pub const fn refusal(self) -> Option<&'static str> {
        match self {
            Route::Same => Some(E_SWAP_SAME),
            Route::NoContract => Some(E_SWAP_NO_CONTRACT),
            Route::NoWeth => Some(E_SWAP_NO_WETH),
            Route::Wrap | Route::Unwrap | Route::Pool => None,
        }
    }
}

pub fn route(chain: u64, pay: Option<&str>, get: Option<&str>) -> Route {
    let weth = k7::weth(chain);
    let is_weth = |c: Option<&str>| c.zip(weth).is_some_and(|(a, b)| a.eq_ignore_ascii_case(b));
    match (pay, get) {
        (None, None) => Route::Same,
        (Some(a), Some(b)) if a.eq_ignore_ascii_case(b) => Route::Same,
        (None, g) if is_weth(g) => Route::Wrap,
        (p, None) if is_weth(p) => Route::Unwrap,
        _ if k7::swap_at(chain).is_some() => Route::Pool,
        (None, _) | (_, None) if weth.is_none() && k7::network_of(chain).is_some() => Route::NoWeth,
        _ => Route::NoContract,
    }
}

pub fn coin(f: &Flags, k: &str) -> R<Option<String>> {
    match f.one(k).map(str::trim).filter(|x| !x.is_empty() && *x != k7::FLOW_COIN_NATIVE) {
        None => Ok(None),
        Some(x) => Ok(Some(money::at("币", x)?)),
    }
}

pub fn coin_key(c: Option<&str>) -> String {
    c.map_or_else(|| k7::FLOW_COIN_NATIVE.to_string(), str::to_ascii_lowercase)
}

fn tier<T: Copy + Into<u64> + core::fmt::Debug>(name: &str, given: Option<u64>, all: &[T], default: T) -> R<T> {
    let v = given.unwrap_or(default.into());
    all.iter().copied().find(|x| (*x).into() == v).ok_or_else(|| down(E_SWAP_TIER, format!("{name} 只收 {all:?},给的是 {v}")))
}

pub fn slippage(f: &Flags) -> R<u32> {
    tier("--slippage-bps", f.int("--slippage-bps")?, &k7::SLIPPAGE_BPS, k7::SLIPPAGE_DEFAULT_BPS)
}

pub fn minutes(f: &Flags) -> R<u32> {
    tier("--deadline-mins", f.int("--deadline-mins")?, &k7::DEADLINE_MINS, k7::DEADLINE_DEFAULT_MINS)
}

pub fn min_out(out: &U256, bps: u32) -> U256 {
    out.mul_div_small(u64::from(10_000u32.saturating_sub(bps)), 10_000).unwrap_or(U256::ZERO)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    None,
    Permit,
    Approve { reset: bool },
}

impl Way {
    pub const fn word(self) -> &'static str {
        match self {
            Way::None => "none",
            Way::Permit => "permit",
            Way::Approve { .. } => "approve",
        }
    }

    pub const fn legs(self) -> u64 {
        match self {
            Way::None | Way::Permit => 1,
            Way::Approve { reset: false } => 2,
            Way::Approve { reset: true } => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Private {
    Row(String),
    Gone(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub chain: u64,
    pub route: Route,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub amount: U256,
    pub fee: u32,
    pub out: U256,
    pub gas: u64,
    pub impact_bps: Option<u32>,
    pub way: Way,
    pub spender: String,
    pub allowance: U256,
    pub private: Option<Private>,
}

impl Quote {
    pub fn legs(&self) -> u64 {
        if self.route == Route::Pool { self.way.legs() } else { 1 }
    }

    pub fn min_out(&self, bps: u32) -> U256 {
        if self.route == Route::Pool { min_out(&self.out, bps) } else { self.out }
    }

    pub fn row(&self, bps: u32) -> Out {
        let mut m: Rows = vec![
            ("amount", s(self.amount.to_dec())),
            ("feeTier", Out::N(u64::from(self.fee))),
            ("from", s(coin_key(self.pay.as_deref()))),
            ("legs", Out::N(self.legs())),
            ("minOut", s(self.min_out(bps).to_dec())),
            ("out", s(self.out.to_dec())),
            ("route", s(self.route.word())),
            ("slippageBps", Out::N(u64::from(bps))),
            ("to", s(coin_key(self.get.as_deref()))),
        ];
        m.extend(self.impact_bps.map(|b| ("impactBps", Out::N(u64::from(b)))));
        m.extend(self.private.as_ref().map(|p| match p {
            Private::Row(r) => ("via", s(r)),
            Private::Gone(h) => ("viaGone", s(*h)),
        }));
        Out::O(m)
    }

    pub fn approval(&self) -> Out {
        let amount = if self.way == Way::None { U256::ZERO } else { self.amount };
        Out::O(vec![("amount", s(amount.to_dec())), ("current", s(self.allowance.to_dec())), ("method", s(self.way.word())), ("reset", Out::B(self.way == Way::Approve { reset: true })), ("spender", s(&self.spender)), ("token", s(coin_key(self.pay.as_deref())))])
    }
}

fn pool_token(chain: u64, c: Option<&str>) -> R<String> {
    c.or_else(|| k7::weth(chain)).map(str::to_ascii_lowercase).ok_or_else(|| down(E_SWAP_NO_WETH, format!("第 {chain} 条链没有 WETH")))
}

fn contract(chain: u64, kind: Protocol) -> R<&'static str> {
    k7::protocol(chain, kind).ok_or_else(|| down(E_SWAP_NO_CONTRACT, format!("第 {chain} 条链没有预置的兑换合约")))
}

pub fn impact_bps(amount: &U256, out: &U256, probe: &U256, probe_out: &U256) -> Option<u32> {
    let [a, o, p, po] = [amount, out, probe, probe_out].map(|x| x.to_dec().parse::<f64>().unwrap_or(0.0));
    (a > 0.0 && p > 0.0 && po > 0.0).then(|| ((1.0 - (o / a) / (po / p)).max(0.0) * 10_000.0).round().min(10_000.0) as u32)
}

struct Pool {
    fee: u32,
    out: U256,
    gas: u64,
    probe: Option<U256>,
}

fn pools(net: &Net, at: &k7::SwapAt, tin: &str, tout: &str, amount: &U256, probe: &U256) -> R<Vec<Pool>> {
    let quoter = contract(at.chain_id, Protocol::UniQuoter)?;
    let mut asks = Vec::new();
    for fee in at.fees {
        for amount_in in [*amount, *probe] {
            let c = money::uni_quote(quoter, &Single { token_in: tin.into(), token_out: tout.into(), fee: *fee, amount_in })?;
            asks.push(multi::Ask { to: c.to, data: c.data });
        }
    }
    let got = multi::read(net, &asks, height(net)?).map_err(|e| down(E_SWAP_UNREAD, format!("没有读到报价:{} {}", e.name(), e.detail())))?;
    let of = |i: usize| got.value.get(i).and_then(|r| r.as_ref().ok()).and_then(|b| money::uni_quoted(b).ok()).filter(|(v, _)| !v.is_zero());
    Ok(at.fees.iter().enumerate().filter_map(|(i, fee)| of(i * 2).map(|(out, gas)| Pool { fee: *fee, out, gas, probe: of(i * 2 + 1).map(|(v, _)| v) })).collect())
}

pub fn more_on(net: &Net, who: &str) -> u64 {
    miknah_standard::order::addr_of("发送者", who).map_or(0, |from| miknah_chain::send::new_state(net, &from))
}

pub fn swap_cap(gas: u64, unwrap: bool) -> u64 {
    let inner = gas.saturating_add(k7::SWAP_OUTER_GAS).saturating_add(if unwrap { k7::SWAP_UNWRAP_GAS } else { 0 });
    miknah_chain::send::limit_of(inner.min(miknah_chain::send::GAS_LIMIT), 0, false).unwrap_or(miknah_chain::send::GAS_LIMIT).max(k7::SWAP_GAS_FLOOR)
}

fn way_of(net: &Net, me: &str, token: &str, spender: &str, amount: &U256) -> R<(Way, U256)> {
    let at = height(net)?;
    let current = money::allowance(net, at, token, me, spender)?;
    if current == *amount {
        return Ok((Way::None, current));
    }
    if money::permit_facts(net, at, token, me)?.is_some() {
        return Ok((Way::Permit, current));
    }
    Ok((Way::Approve { reset: !current.is_zero() }, current))
}

pub fn quote(net: &Net, me: &str, pay: Option<&str>, get: Option<&str>, amount: &U256) -> R<Quote> {
    crate::mark::mark(crate::mark::MOVES);
    if amount.is_zero() {
        return Err(down("E_P7_AMOUNT", "金额要大于零"));
    }
    let chain = net.chain();
    let r = route(chain, pay, get);
    if let Some(no) = r.refusal() {
        return Err(down(no, format!("第 {chain} 条链:{}", r.word())));
    }
    let base = Quote { chain, route: r, pay: pay.map(str::to_string), get: get.map(str::to_string), amount: *amount, fee: 0, out: *amount, gas: 0, impact_bps: None, way: Way::None, spender: String::new(), allowance: U256::ZERO, private: None };
    if r != Route::Pool {
        return Ok(base);
    }
    let at = k7::swap_at(chain).ok_or_else(|| down(E_SWAP_NO_CONTRACT, format!("第 {chain} 条链没有预置的兑换合约")))?;
    let router = contract(chain, Protocol::UniRouter)?.to_ascii_lowercase();
    let (tin, tout) = (pool_token(chain, pay)?, pool_token(chain, get)?);
    let probe = Some(amount.div_rem_small(k7::IMPACT_PROBE_DIV).0).filter(|x| !x.is_zero()).unwrap_or(*amount);
    let found = pools(net, at, &tin, &tout, amount, &probe)?;
    let Some(best) = found.into_iter().reduce(|a, b| if a.out.cmp_u(&b.out).is_gt() { a } else { b }) else {
        return Err(down(E_SWAP_NO_POOL, "各费档都没有这一对的流动性"));
    };
    let impact = best.probe.as_ref().filter(|_| over(amount, &probe)).and_then(|po| impact_bps(amount, &best.out, &probe, po));
    let (way, allowance) = match pay {
        None => (Way::None, U256::ZERO),
        Some(t) => way_of(net, me, t, &router, amount)?,
    };
    let private = at.private.map(|host| net.at_host(host).and_then(|n| n.nodes().first().map(|x| x.said())).map_or(Private::Gone(host), Private::Row));
    Ok(Quote { fee: best.fee, out: best.out, gas: best.gas, impact_bps: impact, way, spender: router, allowance, private, ..base })
}

fn swap_call(me: &str, q: &Quote, least: &U256, deadline: u64, permit: Option<&Permit>) -> R<(Call, U256)> {
    let router = contract(q.chain, Protocol::UniRouter)?;
    let (tin, tout) = (pool_token(q.chain, q.pay.as_deref())?, pool_token(q.chain, q.get.as_deref())?);
    let single = Single { token_in: tin.clone(), token_out: tout, fee: q.fee, amount_in: q.amount };
    let mut steps = Vec::new();
    if let Some(p) = permit {
        steps.push(money::uni_self_permit_step(&tin, p)?);
    }
    match q.get {
        Some(_) => steps.push(money::uni_swap_step(&single, me, least)?),
        None => {
            steps.push(money::uni_swap_step(&single, money::ROUTER_ITSELF, least)?);
            steps.push(money::uni_unwrap_step(least, me)?);
        }
    }
    Ok((money::uni_multicall(router, deadline, steps)?, if q.pay.is_none() { q.amount } else { U256::ZERO }))
}

pub fn wrap_call(chain: u64, unwrap: bool, amount: &U256) -> R<Call> {
    let weth = k7::weth(chain).ok_or_else(|| down(E_SWAP_NO_WETH, format!("第 {chain} 条链没有 WETH")))?;
    Ok(if unwrap { money::weth_withdraw(weth, amount)? } else { money::weth_deposit(weth)? })
}

impl Purse<'_> {
    pub(crate) fn wanted(&self, chain: u64, coin: Option<&str>, f: &Flags) -> R<Option<U256>> {
        crate::send::typed(f, || coin.map_or(Ok(k7::NATIVE_DECIMALS), |t| self.c.decimals(chain, t)))
    }

    fn paid(&self, run: &Sending<'_>, f: &Flags, pay: Option<&str>, get: Option<&str>) -> R<U256> {
        let chain = run.net.chain();
        if let Some(t) = pay {
            return Ok(crate::send::coin_out(self.c, run, t, f)?.want);
        }
        let have = native(&run.net, &run.who)?;
        if let Some(x) = f.amount(|| Ok(k7::NATIVE_DECIMALS))? {
            crate::withdraw::enough(&x, &have, &|x| k7::ether(&x.to_dec()))?;
            return Ok(x);
        }
        let fees = miknah_chain::send::suggested_fees(&run.net)?;
        let half = have.div_rem_small(2).0;
        let gas = match route(chain, None, get) {
            Route::Pool if !half.is_zero() => swap_cap(quote(&run.net, &run.who, None, get, &half)?.gas, false),
            _ => k7::SWAP_APPROVE_GAS,
        };
        let most = fees.at_gas(gas.saturating_add(more_on(&run.net, &run.who)));
        let kept = most.saturating_add(most / 4);
        let rest = of_wei(wei(&have)?.saturating_sub(kept));
        if rest.is_zero() { Err(down(crate::send::E_NO_ETH, "留足手续费之后没有可兑换的 ETH")) } else { Ok(rest) }
    }

    pub fn quoted(&self, chain: u64, f: &Flags) -> R<Rows> {
        let net = self.need(chain)?;
        let me = self.c.who_on(chain)?;
        let (pay, get) = (coin(f, "--from-token")?, coin(f, "--to-token")?);
        let bps = slippage(f)?;
        let decimals = || match pay.as_deref() {
            None => Ok(k7::NATIVE_DECIMALS),
            Some(t) => self.c.decimals(chain, t),
        };
        let amount = f.amount(decimals)?.ok_or_else(|| miknah_cli::fault::Fault::Arg("要 --amount 或 --amount-text".into()))?;
        if f.on("--gasless") {
            let o = crate::gasless::offer(self.c, &net, &me, &amount, bps)?;
            return Ok(vec![("chainId", Out::N(chain)), ("quote", o.row())]);
        }
        let q = quote(&net, &me, pay.as_deref(), get.as_deref(), &amount)?;
        let mut m = vec![("chainId", Out::N(chain)), ("quote", q.row(bps))];
        if q.route == Route::Pool {
            m.push(("approval", q.approval()));
        }
        if let Ok(x) = self.fee_of(&net, &q) {
            m.extend([("fee", s(x.to_string())), ("feeSource", s(source(true)))]);
        }
        Ok(m)
    }

    fn fee_of(&self, net: &Net, q: &Quote) -> R<u128> {
        let fees = miknah_chain::send::suggested_fees(net)?;
        let gas = if q.route == Route::Pool { swap_cap(q.gas, q.get.is_none()).saturating_add((q.legs() - 1).saturating_mul(k7::SWAP_APPROVE_GAS)) } else { k7::SWAP_APPROVE_GAS };
        let more = q.legs().saturating_mul(more_on(net, &self.me));
        Ok(fees.at_gas(gas.saturating_add(more)))
    }

    fn open_swap(&self, chain: u64, pay: Option<&str>) -> R<Option<Flow>> {
        let held = self.flows().map_err(told)?;
        let Some(f) = held.into_iter().find(|f| f.from == chain && matches!(k7::FlowKind::of(&f.kind), Some(k7::FlowKind::Swap | k7::FlowKind::Gasless)) && f.kept(crate::gasless::KEEP_ENDED).is_none()) else { return Ok(None) };
        let Some(row) = self.row(&f.id).map_err(told)? else { return Ok(None) };
        if matches!(row.state, State::Filled | State::Expired) {
            return Ok(None);
        }
        let mine = row.flow.kind == k7::FLOW_SWAP && row.flow.coin == coin_key(pay) && row.flow.key.eq_ignore_ascii_case(&self.c.who_on(chain)?) && matches!(row.state, State::Approved | State::Failed);
        if !mine && fl::fell_through(&row) {
            let _ = self.done(&row.flow.id);
            return Ok(None);
        }
        if mine { Ok(Some(row.flow)) } else { Err(crate::cross::waits(E_SWAP_IN_FLIGHT, format!("第 {chain} 条链上还有一笔兑换没有完成"), &row)) }
    }

    fn permitted(&self, run: &Sending<'_>, token: &str, spender: &str, amount: &U256, deadline: u64) -> R<Option<Permit>> {
        let at = height(&run.net)?;
        let Some((domain, nonce)) = money::permit_facts(&run.net, at, token, &run.who)? else { return Ok(None) };
        let digest = money::permit_digest(&domain, &run.who, spender, amount, &nonce, deadline)?;
        let sig = bytes_of("permit 签名", &self.c.agrees(run.net.chain(), &digest)?)?;
        let p = Permit { owner: run.who.clone(), spender: spender.to_string(), value: *amount, deadline, sig };
        let c = money::permit(token, &p)?;
        match miknah_standard::chain::call_raw(&run.net, &c.to, &c.data, at) {
            Ok(_) => Ok(Some(p)),
            Err(e) if miknah_standard::chain::reverted(&e) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn swap(&self, chain: u64, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let (pay, get) = (coin(f, "--from-token")?, coin(f, "--to-token")?);
        let (bps, mins) = (slippage(f)?, minutes(f)?);
        if f.on("--gasless") {
            return self.order(chain, f, bps);
        }
        match route(chain, pay.as_deref(), get.as_deref()) {
            Route::Wrap | Route::Unwrap => return Err(down(E_SWAP_WRAPS, "ETH 与 WETH 之间请用 wallet-wrap 或 wallet-unwrap")),
            r => {
                if let Some(no) = r.refusal() {
                    return Err(down(no, format!("第 {chain} 条链:{}", r.word())));
                }
            }
        }
        let run = self.run(chain)?;
        let want = self.wanted(chain, pay.as_deref(), f)?;
        if f.sends() {
            let (token, get) = (pay.clone().unwrap_or_default(), coin_key(get.as_deref()));
            if let Some(m) = self.sent_before(&run, &fl::Asks { what: SWAP, token: &token, get: Some(&get), to: chain, want: want.as_ref() })? {
                return Ok([vec![("action", s("swap")), ("chainId", Out::N(chain))], m].concat());
            }
        }
        let resume = self.open_swap(chain, pay.as_deref())?;
        let amount = self.paid(&run, f, pay.as_deref(), get.as_deref())?;
        let mut q = quote(&run.net, &run.who, pay.as_deref(), get.as_deref(), &amount)?;
        let least = match f.one("--min-out") {
            Some(x) => {
                let shown = U256::from_dec(x).ok_or_else(|| miknah_cli::fault::Fault::Arg("--min-out 要是最小单位的十进制整数".into()))?;
                let say = |x: &U256| sum_said(self.c, chain, get.as_deref().unwrap_or_default(), x);
                if over(&shown, &q.out) {
                    return Err(down(E_SWAP_MOVED, format!("报价已变:至少得 {},现在只能得 {}", say(&shown), say(&q.out))).with(vec![("quote", q.row(bps))]));
                }
                let now = q.min_out(bps);
                if over(&shown, &now) { shown } else { now }
            }
            None => q.min_out(bps),
        };
        let through = match (&q.private, f.one("--via")) {
            (None, _) | (_, Some(VIA_TABLE)) => None,
            (Some(Private::Row(_)), _) => k7::swap_at(chain).and_then(|x| x.private).and_then(|h| run.net.at_host(h)),
            (Some(Private::Gone(h)), _) => return Err(down(E_SWAP_NO_PRIVATE, format!("节点列表里没有 {h};添上它,或给 --via table 用现有节点发送"))),
        };
        let deadline = chain_now(&run.net)?.saturating_add(u64::from(mins) * 60);
        let token = pay.clone().unwrap_or_default();
        let permit = if q.way == Way::Permit && f.sends() { self.permitted(&run, &token, &q.spender, &amount, deadline)? } else { None };
        if q.way == Way::Permit && f.sends() && permit.is_none() {
            q.way = Way::Approve { reset: !q.allowance.is_zero() };
        }
        let (call, value) = swap_call(&run.who, &q, &least, deadline, permit.as_ref())?;
        let mut steps = if matches!(q.way, Way::Approve { .. }) { approvals(chain, &token, &q.spender, &q.allowance, &amount)? } else { Vec::new() };
        steps.push(Step { name: fl::STEP_SWAP, what: SWAP, call, value, cap: swap_cap(q.gas, q.get.is_none()) });
        let unsigned = q.way == Way::Permit && permit.is_none();
        let mut m: Rows = vec![("action", s("swap")), ("approval", q.approval()), ("chainId", Out::N(chain)), ("deadline", Out::N(deadline)), ("minimum", s(least.to_dec())), ("quote", q.row(bps))];
        if unsigned {
            m.extend([("fee", s(self.fee_of(&run.net, &q)?.to_string())), ("feeSource", s(source(true))), ("sent", Out::B(false)), ("why", s("该币以签名授权,签名在发送时才生成,这里不列兑换那一笔的字节"))]);
            return Ok(m);
        }
        let caps: Vec<u64> = steps.iter().skip(1).map(|x| x.cap).collect();
        let first = steps[0].call.deed(wei(&steps[0].value)?, Again::Another)?;
        let need = run.afford(&first, &caps)?;
        m.extend([("fee", s(need.to_string())), ("feeSource", s(source(!caps.is_empty())))]);
        if !f.sends() {
            m.extend([("calls", calls(&steps)), ("sent", Out::B(false)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let names: Vec<&str> = steps.iter().map(|x| x.name).collect();
        let all = if want.is_none() { "true" } else { "" };
        let id = match &resume {
            Some(f) => {
                self.change(&f.id, |x| {
                    fl::swap_again(x, &coin_key(get.as_deref()), &amount.to_dec(), q.fee, &names);
                    x.put(fl::KEEP_ALL, all);
                })
                .map_err(miknah_cli::fault::Fault::Io)?;
                f.id.clone()
            }
            None => {
                let id = fl::id_of(&run.who, self.c.now, &amount.to_dec());
                let mut flow = fl::swap_flow(&id, chain, &run.who, &coin_key(pay.as_deref()), &coin_key(get.as_deref()), &amount.to_dec(), &q.spender, q.fee, &names, self.c.now);
                flow.put(fl::KEEP_ALL, all);
                self.begin(flow).map_err(told)?;
                id
            }
        };
        let _signing = fl::signing_until_return(&id);
        self.series(chain, &id, &token, &amount.to_dec(), &steps, through.as_ref())?;
        let _ = self.row(&id);
        m.extend([("flow", s(&id)), ("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    pub fn wrap(&self, chain: u64, unwrap: bool, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let run = self.run(chain)?;
        let weth = pool_token(chain, None)?;
        let mut m: Rows = vec![("action", s(if unwrap { "unwrap" } else { "wrap" })), ("chainId", Out::N(chain)), ("weth", s(&weth))];
        let (call, value, amount, again) = if unwrap {
            let x = crate::send::coin_out(self.c, &run, &weth, f)?;
            m.extend(x.rows(f));
            (wrap_call(chain, true, &x.want)?, U256::ZERO, x.want, Again::Another)
        } else {
            let call = wrap_call(chain, false, &U256::ZERO)?;
            let x: EthOut = crate::send::eth_out(&run, f, &call)?;
            m.extend(x.rows(f));
            (call, x.want, x.want, x.again())
        };
        let deed = call.deed(wei(&value)?, again)?;
        let what = if unwrap { UNWRAP } else { WRAP };
        if let Some(one) = if f.sends() { run.left_before(&deed, what)? } else { None } {
            m.extend(one.rows());
            m.extend([("already", Out::B(true)), ("sent", Out::B(true)), ("txs", self.c.txs())]);
            return Ok(m);
        }
        if f.sends() {
            crate::send::beside(&run, &deed)?;
        }
        let fee = run.afford(&deed, &[]).map_err(|e| if unwrap && crate::send::short(&e) { down("E_UNWRAP_FEE", e.detail()) } else { e })?;
        m.push(("fee", s(fee.to_string())));
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("tx", crate::send::called(&call, &value)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let more = [("amount", amount.to_dec()), ("token", weth)].map(|(k, v)| (k.to_string(), v));
        let quiet = |_: &str| {};
        let one = run.errand(&deed, &miknah_cli::send::Errand { back: Some(&quiet), ..miknah_cli::send::Errand::plain(what, &more, self.c.flags.wait()?) })?;
        if let Some(left) = run.left_with(&one.tx).filter(|_| again == Again::Rest) {
            m.iter_mut().filter(|(k, _)| *k == "amount").for_each(|(_, v)| *v = s(left.to_string()));
        }
        m.extend(one.rows());
        m.extend([("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }

    pub fn revoke(&self, chain: u64, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let held = self.flows().map_err(told)?;
        let named = match f.one("--flow") {
            Some(id) => Some(held.iter().find(|x| x.id == id).cloned().ok_or_else(|| down(E_FLOW_NO_FLOW, format!("没有在途记录 {id},可能已到账或已清除")))?),
            None => None,
        };
        let chain = named.as_ref().map_or(chain, |x| x.from);
        let token = match (&named, coin(f, "--token")?) {
            (Some(x), _) => x.coin.clone(),
            (None, Some(t)) => t,
            (None, None) => return Err(miknah_cli::fault::Fault::Arg("要 --token 或 --flow".into())),
        };
        let spender = match named.as_ref().and_then(|x| x.kept(fl::KEEP_SPENDER)) {
            Some(x) => x.to_string(),
            None => contract(chain, Protocol::UniRouter)?.to_ascii_lowercase(),
        };
        let key = named.as_ref().map_or_else(|| self.c.who_on(chain), |x| Ok(x.key.clone()))?;
        let (run, signer) = self.as_key(chain, &key).map_err(|e| if e.token() == E_FLOW_NOT_HELD { down(E_FLOW_NOT_HELD, format!("这笔授权要由钥 {key} 撤销,本机没有这把钥")) } else { e })?;
        let current = money::allowance(&run.net, height(&run.net)?, &token, &key, &spender)?;
        let mut m: Rows = vec![("action", s("revoke")), ("allowance", s(current.to_dec())), ("chainId", Out::N(chain)), ("spender", s(&spender)), ("token", s(&token))];
        let clear = || {
            let open = |x: &&Flow| x.from == chain && x.coin.eq_ignore_ascii_case(&token) && x.kept(fl::KEEP_SPENDER).is_some_and(|y| y.eq_ignore_ascii_case(&spender)) && fl::segment_open(x, chain, &token, &spender);
            held.iter().filter(open).for_each(|x| drop(self.done(&x.id)));
        };
        if current.is_zero() {
            if f.sends() {
                clear();
            }
            m.extend([("already", Out::B(true)), ("sent", Out::B(false))]);
            return Ok(m);
        }
        let call = money::approve(chain, &token, &spender, &U256::ZERO)?;
        let deed = call.deed(0, Again::Another)?;
        let lack = self.covers(&run, &deed, &mut m)?;
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("tx", crate::send::called(&call, &U256::ZERO)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        self.tops_up(chain, &key, lack)?;
        let more = [("amount", "0".to_string()), ("token", token.clone())].map(|(k, v)| (k.to_string(), v));
        let quiet = |_: &str| {};
        let one = run.errand_by(&signer, &deed, &miknah_cli::send::Errand { back: Some(&quiet), ..miknah_cli::send::Errand::plain(REVOKE, &more, self.c.flags.wait()?) })?;
        if one.block.is_some() {
            clear();
        }
        m.extend(one.rows());
        m.extend([("sent", Out::B(true)), ("txs", self.c.txs())]);
        Ok(m)
    }
}

pub fn from_of(who: &str) -> R<[u8; 20]> {
    Ok(addr_of("发送者", who)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WETH1: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";
    const USDC1: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";

    #[test]
    fn one_place_decides_wrap_unwrap_pool_or_nothing() {
        assert_eq!(route(1, None, Some(WETH1)), Route::Wrap, "victim: one whose ETH to WETH is sent through a pool and pays a fee for a wrap");
        assert_eq!(route(1, Some(WETH1), None), Route::Unwrap);
        assert_eq!(route(1, Some(USDC1), None), Route::Pool);
        assert_eq!(route(1, None, Some(USDC1)), Route::Pool);
        assert_eq!(route(1, Some(USDC1), Some(&USDC1.to_ascii_uppercase().replace("0X", "0x"))), Route::Same);
        assert_eq!(route(1, None, None), Route::Same);
        assert_eq!(route(11_155_111, None, Some("0xfff9976782d46cc05630d1f6ebab18b2324d6b14")), Route::Wrap);
        assert_eq!(route(11_155_111, Some("0x1c7d4b196cb0c7b01d743fbc6116a902379c7238"), None), Route::NoContract, "victim: a test home offered a swap through contracts nobody preset");
        assert_eq!(route(31_337, None, Some(USDC1)), Route::NoContract);
    }

    #[test]
    fn the_least_received_is_the_quote_less_the_slippage_rounded_down() {
        let u = U256::from_u64;
        assert_eq!(min_out(&u(1_000_000), 50), u(995_000));
        assert_eq!(min_out(&u(999), 50), u(994), "victim: one promised a floor one unit above what the pool may pay");
        assert_eq!(min_out(&u(0), 100), u(0));
        assert!(over(&U256::MAX, &min_out(&U256::MAX, 10)));
    }

    #[test]
    fn only_the_table_values_are_taken_for_slippage_and_deadline() {
        let f = |k: &str, v: u64| Flags::read(&[k.to_string(), v.to_string()]).expect("flags");
        assert_eq!((slippage(&f("--now", 1)).ok(), minutes(&f("--now", 1)).ok()), (Some(50), Some(20)));
        for bad in [0, 5, 101, 4_294_967_346] {
            assert!(slippage(&f("--slippage-bps", bad)).is_err(), "victim: one whose swap runs at a slippage {bad} the sheet never offers");
        }
        for bad in [0, 15, 31, 60] {
            assert!(minutes(&f("--deadline-mins", bad)).is_err());
        }
    }

    #[test]
    fn the_impact_is_the_average_price_lost_against_a_small_trade() {
        let u = U256::from_u64;
        assert_eq!(impact_bps(&u(1_000), &u(990), &u(1), &u(1)), Some(100));
        assert_eq!(impact_bps(&u(1_000), &u(1_100), &u(1), &u(1)), Some(0), "a better average than the probe is no impact");
        assert_eq!(impact_bps(&u(1_000), &u(900), &u(10), &u(0)), None);
    }

    #[test]
    fn a_way_counts_its_transactions_and_the_capped_leg_never_falls_under_the_floor() {
        assert_eq!([Way::None, Way::Permit, Way::Approve { reset: false }, Way::Approve { reset: true }].map(Way::legs), [1, 1, 2, 3], "victim: a USDT holder told one approval where a reset to zero comes first");
        assert_eq!(swap_cap(0, false), k7::SWAP_GAS_FLOOR);
        assert!(swap_cap(200_000, true) > swap_cap(200_000, false));
        assert_eq!(swap_cap(u64::MAX, false), miknah_chain::send::GAS_LIMIT);
    }
}
