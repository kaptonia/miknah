use miknah_chain::cow::{self as api, Said};
use miknah_chain::logs::LogAsk;
use miknah_chain::seam::Upto;
use miknah_chain::{txs, Net};
use miknah_cli::answer::s;
use miknah_cli::book::sum_said;
use miknah_cli::fault::{Rows, R};
use miknah_cli::home::Ctx;
use miknah_cli::shared::Flags;
use miknah_literals::constants as k7;
use miknah_literals::json::{In, Out};
use miknah_standard::money::{self, Permit};
use miknah_standard::order::{bytes_of, hex_of};
use miknah_standard::cow;
use miknah_store::settings::{Flow, FlowStep};
use miknah_terms::derive::keccak;
use miknah_terms::u256::U256;

use crate::cross::{waits, E_FLOW_NOTHING_NEXT, E_FLOW_NO_FLOW};
use crate::flows::{self as fl, Row, State};
use crate::purse::{asked, chain_now, down, has_code, height, over, said, told, Purse};

pub const STEP_ORDER: &str = "order";
pub const KEEP_UID: &str = "uid";
pub const KEEP_VALID_TO: &str = "validTo";
pub const KEEP_LEAST: &str = "least";
pub const KEEP_BOUGHT: &str = "bought";
pub const KEEP_SERVICE_FEE: &str = "serviceFee";
pub const KEEP_APP_DATA: &str = "appData";
pub const KEEP_SIG: &str = "signature";
pub const KEEP_BLOCK: &str = "block";
pub const KEEP_ENDED: &str = "ended";
pub const KEEP_FILL_TX: &str = "fillTx";
pub const KEEP_CANCEL_ASKED: &str = "cancelAsked";
pub const VIA: &str = "cow";

pub const E_GL_CHAIN: &str = "E_GL_CHAIN";
pub const E_GL_LOW: &str = "E_GL_LOW";
pub const E_GL_FEE: &str = "E_GL_FEE";
pub const E_GL_CHECK: &str = "E_GL_CHECK";
pub const E_GL_PERMIT: &str = "E_GL_PERMIT";
pub const E_GL_CODE: &str = "E_GL_CODE";
pub const E_GL_UID: &str = "E_GL_UID";
pub const E_GL_REFUSED: &str = "E_GL_REFUSED";
pub const E_GL_SMALL: &str = "E_GL_SMALL";
pub const E_GL_DOWN: &str = "E_GL_DOWN";
pub const E_GL_NOT_CANCELLED: &str = "E_GL_NOT_CANCELLED";
pub const E_GL_FILLED: &str = "E_GL_FILLED";

const ENDED_FILLED: &str = "filled";
const ENDED_EXPIRED: &str = "expired";
const DUPLICATED: &str = "DuplicatedOrder";
const TOO_SMALL: &str = "SellAmountDoesNotCoverFee";

fn answered<T>(x: Said<T>) -> R<T> {
    match x {
        Said::Got(v) => Ok(v),
        Said::Refused(kind, detail) if kind == TOO_SMALL => Err(down(E_GL_SMALL, detail)),
        Said::Refused(kind, detail) => Err(down(E_GL_REFUSED, if detail.is_empty() { kind } else { format!("{kind}: {detail}") })),
        Said::Busy => Err(down(E_GL_DOWN, "订单服务请求过多,请一分钟后再试")),
        Said::Down(d) => Err(down(E_GL_DOWN, d)),
    }
}

pub fn usdc_on(chain: u64) -> Option<&'static str> {
    k7::cow_at(chain).and_then(|_| k7::cctp_at(chain)).map(|c| c.usdc)
}

pub fn offered(chain: u64, pay: Option<&str>, get: Option<&str>) -> bool {
    get.is_none() && usdc_on(chain).is_some_and(|u| pay.is_some_and(|p| p.eq_ignore_ascii_case(u)))
}

struct Place {
    host: String,
    net: &'static str,
    settlement: &'static str,
    relayer: &'static str,
    usdc: &'static str,
}

fn place(chain: u64) -> R<Place> {
    let no = || down(E_GL_CHAIN, format!("第 {chain} 条链没有免 Gas 兑换"));
    let at = k7::cow_at(chain).ok_or_else(no)?;
    let of = |k: k7::Protocol| k7::protocol(chain, k).ok_or_else(no);
    Ok(Place { host: k7::cow_host(&at), net: at.net, settlement: of(k7::Protocol::CowSettlement)?, relayer: of(k7::Protocol::CowRelayer)?, usdc: usdc_on(chain).ok_or_else(no)? })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub chain: u64,
    pub sell: U256,
    pub buy: U256,
    pub least: U256,
    pub fee: U256,
    pub cap: U256,
    pub valid_to: u64,
}

impl Offer {
    pub fn row(&self) -> Out {
        let n = |x: &U256| s(x.to_dec());
        Out::O(vec![("amount", n(&self.sell)), ("feeCap", n(&self.cap)), ("from", s(usdc_on(self.chain).unwrap_or_default().to_ascii_lowercase())), ("minOut", n(&self.least)), ("out", n(&self.buy)), ("route", s("gasless")), ("serviceFee", n(&self.fee)), ("to", s(k7::FLOW_COIN_NATIVE)), ("validTo", Out::N(self.valid_to)), ("via", s(VIA))])
    }
}

fn checked(net: &Net, me: &str, p: &Place) -> R<()> {
    if !has_code(net, p.settlement)? || !has_code(net, p.relayer)? {
        return Err(down(E_GL_CHECK, "这条链上没有结算合约"));
    }
    let ask = asked(net)?;
    let word = |sig: &str| -> R<[u8; 32]> { ask.one(p.settlement, cow::selector(sig))?.try_into().map_err(|_| down(E_GL_CHECK, "结算合约的答不成一格")) };
    if word(cow::DOMAIN_SEPARATOR_CALL)? != cow::settlement_domain(net.chain(), p.settlement)? {
        return Err(down(E_GL_CHECK, "结算合约的签名域与本应用所认的不同"));
    }
    if !hex_of(&word(cow::VAULT_RELAYER_CALL)?[12..]).eq_ignore_ascii_case(p.relayer) {
        return Err(down(E_GL_CHECK, "结算合约所认的划款合约与本应用所认的不同"));
    }
    if has_code(net, me)? {
        return Err(down(E_GL_CODE, format!("{me} 上有代码,付给它的 ETH 可能到不了")));
    }
    Ok(())
}

fn hook(p: &Place, me: &str, amount: &U256, deadline: u64, more: u64, sig: Vec<u8>) -> R<String> {
    let c = money::permit(p.usdc, &Permit { owner: me.to_string(), spender: p.relayer.to_string(), value: *amount, deadline, sig })?;
    Ok(cow::app_data(k7::COW_APP_CODE, &c.to, &c.hex(), k7::COW_HOOK_GAS.saturating_add(more.saturating_mul(2))))
}

fn app_hash(app: &str) -> String {
    hex_of(&keccak(app.as_bytes()))
}

fn times(x: &U256, n: u64) -> U256 {
    x.mul_wide(&U256::from_u64(n)).narrow().unwrap_or(U256::MAX)
}

pub fn offer(c: &Ctx, net: &Net, me: &str, amount: &U256, slippage: u32) -> R<Offer> {
    crate::mark::mark(crate::mark::MOVES);
    let p = place(net.chain())?;
    if amount.is_zero() {
        return Err(down("E_P7_AMOUNT", "金额要大于零"));
    }
    let valid_to = chain_now(net)?.saturating_add(k7::COW_VALID_SECS);
    let more = crate::swap::more_on(net, me);
    let dummy = hook(&p, me, amount, valid_to, more, vec![0u8; 65])?;
    let ask = api::QuoteAsk { sell_token: p.usdc.to_ascii_lowercase(), buy_token: k7::COW_BUY_ETH.to_string(), from: me.to_ascii_lowercase(), sell_amount: amount.to_dec(), app_data_hash: app_hash(&dummy), app_data: dummy, valid_to };
    let q = answered(api::quote(&p.host, p.net, &ask))?;
    let n = |x: &str| U256::from_dec(x).unwrap_or(U256::ZERO);
    let (sell, buy, fee) = (n(&q.sell), n(&q.buy), n(&q.fee));
    if sell.is_zero() || buy.is_zero() {
        return Err(down(E_GL_SMALL, "扣除服务费后没有可兑换的"));
    }
    let own = crate::swap::quote(net, me, Some(p.usdc), None, &sell)?;
    let least = crate::swap::min_out(&own.out, slippage);
    if over(&least, &buy) {
        return Err(down(E_GL_LOW, format!("第三方只给 {},低于本机节点报价所算的 {}", k7::ether(&buy.to_dec()), k7::ether(&least.to_dec()))));
    }
    let price = n(&miknah_chain::send::gas_price(net)?.0);
    let gas = times(&price, k7::COW_SETTLE_GAS.saturating_add(more.saturating_mul(2)));
    let one = if gas.is_zero() { U256::ZERO } else { crate::swap::quote(net, me, None, Some(p.usdc), &gas)?.out };
    let cap = times(&one, k7::COW_FEE_TIMES);
    let said_in = |x: &U256| sum_said(c, net.chain(), p.usdc, x);
    if over(&fee, &cap) {
        return Err(down(E_GL_FEE, format!("服务费 {} 高过本机节点所算成本的三倍 {}", said_in(&fee), said_in(&cap))));
    }
    Ok(Offer { chain: net.chain(), sell: *amount, buy, least, fee, cap, valid_to })
}

fn placed(f: &Flow) -> api::Placed {
    let k = |n: &str| f.kept(n).unwrap_or_default().to_string();
    let app = k(KEEP_APP_DATA);
    api::Placed { sell_token: f.coin.clone(), buy_token: k7::COW_BUY_ETH.to_string(), receiver: f.key.clone(), sell_amount: f.amount.clone(), buy_amount: k(KEEP_LEAST), valid_to: k(KEEP_VALID_TO).parse().unwrap_or(0), app_data_hash: app_hash(&app), app_data: app, from: f.key.clone(), signature: k(KEEP_SIG) }
}

fn order_flow(id: &str, chain: u64, me: &str, usdc: &str, o: &Offer, now: u64) -> Flow {
    let mut f = Flow { id: id.to_string(), kind: k7::FLOW_GASLESS.to_string(), from: chain, to: chain, coin: usdc.to_ascii_lowercase(), amount: o.sell.to_dec(), key: me.to_ascii_lowercase(), steps: vec![FlowStep { step: STEP_ORDER.into(), chain, state: fl::SIGNING.into(), tx: String::new() }], next_at: Some(o.valid_to), began: now, ..Flow::default() };
    f.put(fl::KEEP_GET, k7::FLOW_COIN_NATIVE);
    f.put(KEEP_LEAST, &o.least.to_dec());
    f.put(KEEP_SERVICE_FEE, &o.fee.to_dec());
    f.put(KEEP_VALID_TO, &o.valid_to.to_string());
    f
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Filled,
    Expired,
    Unconfirmed,
    CancelAsked,
    Waiting,
}

fn verdict(filled: bool, chain_now: u64, valid_to: u64, service: &str, asked: bool) -> Verdict {
    match service {
        _ if filled => Verdict::Filled,
        _ if chain_now > valid_to => Verdict::Expired,
        "fulfilled" => Verdict::Unconfirmed,
        _ if (asked || service == "cancelled") => Verdict::CancelAsked,
        _ => Verdict::Waiting,
    }
}

struct Trade {
    tx: String,
    bought: U256,
    solver: String,
}

fn traded(net: &Net, f: &Flow) -> R<Option<Trade>> {
    let p = place(f.from)?;
    let uid = bytes_of("订单号", f.kept(KEEP_UID).unwrap_or_default())?;
    let start: u64 = f.kept(KEEP_BLOCK).and_then(|x| x.parse().ok()).unwrap_or(0);
    let end = height(net)?.min(start.saturating_add(k7::COW_TRADE_SPAN));
    let topics = vec![vec![hex_of(&cow::trade_topic())], vec![miknah_ethbridge::find::key_topic(&f.key)]];
    let (logs, _) = miknah_chain::logs::logs_asked_whole(net, &LogAsk::named(Some(p.settlement), topics, 1, start, Upto::Block(end)))?;
    for l in logs {
        let text = |k: &str| l.get(k).and_then(In::as_str).unwrap_or_default().to_ascii_lowercase();
        let Some(t) = bytes_of("data", &text("data")).ok().and_then(|d| cow::trade_of(&d).ok()).filter(|t| t.uid == uid) else { continue };
        let tx = text("transactionHash");
        let solver = txs::transaction(net, &tx).ok().and_then(|(t, _)| t.get("from").and_then(In::as_str).map(str::to_ascii_lowercase)).unwrap_or_default();
        return Ok(Some(Trade { tx, bought: U256::from_be(&t.buy_amount), solver }));
    }
    Ok(None)
}

impl Purse<'_> {
    fn submit(&self, f: &Flow) -> R<String> {
        let p = place(f.from)?;
        miknah_cli::stop::leave()?;
        let mine = f.kept(KEEP_UID).unwrap_or_default();
        let uid = match api::place(&p.host, p.net, &placed(f)) {
            Said::Refused(kind, _) if kind == DUPLICATED => mine.to_string(),
            x => answered(x)?,
        };
        if !uid.eq_ignore_ascii_case(mine) {
            return Err(down(E_GL_UID, format!("订单服务答的订单号 {uid} 不是这里签的 {mine}")));
        }
        self.change(&f.id, |x| fl::step_landed(x, STEP_ORDER, true)).map_err(|why| miknah_cli::fault::Fault::Io(format!("订单已提交,在途簿没有记下:{why}")))?;
        Ok(uid)
    }

    pub(crate) fn order(&self, chain: u64, f: &Flags, bps: u32) -> R<Rows> {
        let p = place(chain)?;
        let run = self.run(chain)?;
        let (net, me) = (&run.net, run.who.as_str());
        if f.sends() {
            if let Some(m) = self.placed_before(chain, &run.who, self.wanted(chain, Some(p.usdc), f)?.as_ref())? {
                return Ok(m);
            }
        }
        let open = self.rows_on(chain)?;
        if let Some(r) = open {
            return Err(waits(crate::swap::E_SWAP_IN_FLIGHT, format!("第 {chain} 条链上还有一笔兑换没有完成"), &r));
        }
        let x = crate::send::coin_out(self.c, &run, p.usdc, f)?;
        checked(net, me, &p)?;
        let (domain, nonce) = money::permit_facts(net, height(net)?, p.usdc, me)?.ok_or_else(|| down(E_GL_PERMIT, "这枚币不能以签名授权,没有签任何东西"))?;
        let mut o = offer(self.c, net, me, &x.want, bps)?;
        if let Some(seen) = f.one("--min-out").and_then(U256::from_dec) {
            if over(&seen, &o.buy) {
                return Err(down(crate::swap::E_SWAP_MOVED, format!("报价已变:至少得 {},现在只能得 {}", k7::ether(&seen.to_dec()), k7::ether(&o.buy.to_dec()))).with(vec![("quote", o.row())]));
            }
            if over(&seen, &o.least) {
                o.least = seen;
            }
        }
        let mut m: Rows = vec![("action", s("gasless")), ("chainId", Out::N(chain)), ("minimum", s(o.least.to_dec())), ("quote", o.row())];
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("why", s("没有给 --send true,只列出将要签的订单"))]);
            return Ok(m);
        }
        let permit = money::permit_digest(&domain, me, p.relayer, &x.want, &nonce, o.valid_to)?;
        let app = hook(&p, me, &x.want, o.valid_to, crate::swap::more_on(&run.net, me), bytes_of("permit 签名", &self.c.agrees(chain, &permit)?)?)?;
        let valid_to = u32::try_from(o.valid_to).map_err(|_| down(E_GL_CHECK, "有效期写不进订单"))?;
        let order = cow::Order { sell_token: p.usdc.to_string(), buy_token: k7::COW_BUY_ETH.to_string(), receiver: me.to_string(), sell_amount: x.want.to_be(), buy_amount: o.least.to_be(), valid_to, app_data: keccak(app.as_bytes()) };
        let digest = cow::order_digest(&cow::settlement_domain(chain, p.settlement)?, &order)?;
        let sig = self.c.agrees(chain, &digest)?;
        let uid = hex_of(&cow::uid(&digest, me, valid_to)?);
        let id = fl::id_of(me, self.c.now, &uid);
        let mut flow = order_flow(&id, chain, me, p.usdc, &o, self.c.now);
        flow.put(KEEP_APP_DATA, &app);
        flow.put(fl::KEEP_ALL, if self.wanted(chain, Some(p.usdc), f)?.is_none() { "true" } else { "" });
        flow.put(KEEP_SIG, &sig);
        flow.put(KEEP_UID, &uid);
        flow.put(KEEP_BLOCK, &height(net)?.to_string());
        self.begin(flow.clone()).map_err(told)?;
        m.extend([("flow", s(&id)), ("uid", s(&uid))]);
        match self.submit(&flow) {
            Ok(_) => {
                m.push(("sent", Out::B(true)));
                Ok(m)
            }
            Err(e) if [E_GL_REFUSED, E_GL_SMALL].contains(&e.token()) => {
                let _ = self.done(&id);
                Err(e)
            }
            Err(e) => Err(e.with(vec![("flow", s(&id)), ("state", s(State::Unsubmitted.word())), ("nextAt", Out::N(o.valid_to))])),
        }
    }

    fn placed_before(&self, chain: u64, me: &str, want: Option<&U256>) -> R<Option<Rows>> {
        let mine = |f: &Flow| f.from == chain && f.kind == k7::FLOW_GASLESS && f.key.eq_ignore_ascii_case(me) && f.kept(KEEP_ENDED).is_none() && want.map_or_else(|| f.kept(fl::KEEP_ALL) == Some("true"), |w| f.amount == w.to_dec());
        for f in self.flows().map_err(told)?.into_iter().filter(|f| mine(f)) {
            let Some(r) = self.row(&f.id).map_err(told)? else { continue };
            let mut m: Rows = vec![("action", s("gasless")), ("already", Out::B(true)), ("chainId", Out::N(chain)), ("flow", s(&f.id)), ("sent", Out::B(true)), ("uid", s(f.kept(KEEP_UID).unwrap_or_default()))];
            match r.state {
                State::Filled => m.extend([("bought", s(r.flow.kept(KEEP_BOUGHT).unwrap_or_default())), ("state", s(State::Filled.word())), ("txHash", s(r.flow.kept(KEEP_FILL_TX).unwrap_or_default()))]),
                State::Unsubmitted => {
                    if let Err(e) = self.submit(&r.flow) {
                        if e.token() == E_GL_REFUSED {
                            let _ = self.done(&f.id);
                        }
                        return Err(e.with(crate::cross::row_rows(&r)));
                    }
                    m.push(("state", s(State::Open.word())));
                }
                State::Open | State::Unconfirmed => m.push(("state", s(r.state.word()))),
                _ => continue,
            }
            return Ok(Some(m));
        }
        Ok(None)
    }

    fn rows_on(&self, chain: u64) -> R<Option<Row>> {
        for f in self.flows().map_err(told)?.into_iter().filter(|f| f.from == chain && matches!(k7::FlowKind::of(&f.kind), Some(k7::FlowKind::Gasless | k7::FlowKind::Swap))) {
            if let Some(r) = self.row(&f.id).map_err(told)?.filter(|r| !matches!(r.state, State::Filled | State::Expired)) {
                if fl::fell_through(&r) {
                    let _ = self.done(&f.id);
                    continue;
                }
                return Ok(Some(r));
            }
        }
        Ok(None)
    }

    pub(crate) fn judge_order(&self, mut f: Flow) -> Option<Row> {
        let row = |f: Flow, state: State, unread: Option<(String, String)>| {
            let explorer = f.kept(KEEP_FILL_TX).and_then(|tx| k7::explorer_tx(f.from, tx));
            Some(Row { flow: f, state, explorer, unread, resume: false, lost: None })
        };
        if f.kept(KEEP_ENDED).is_some() {
            let _ = self.done(&f.id);
            return None;
        }
        let placed = fl::step(&f, STEP_ORDER).is_some_and(|x| x.state == fl::LANDED);
        let waiting = if placed { State::Open } else { State::Unsubmitted };
        let read = || -> Result<(u64, Option<Trade>), (String, String)> {
            let net = self.net(f.from)?;
            Ok((chain_now(&net).map_err(|e| said(&e))?, traded(&net, &f).map_err(|e| said(&e))?))
        };
        let (now, found) = match read() {
            Ok(x) => x,
            Err(e) => return row(f, waiting, Some(e)),
        };
        let service = match place(f.from) {
            Ok(p) if found.is_none() && placed => match api::status(&p.host, p.net, f.kept(KEEP_UID).unwrap_or_default()) {
                Said::Got(x) => x.status,
                _ => String::new(),
            },
            _ => String::new(),
        };
        let valid_to: u64 = f.kept(KEEP_VALID_TO).and_then(|x| x.parse().ok()).unwrap_or(0);
        let says = found.is_some() && service == "fulfilled";
        match verdict(says, now, valid_to, &service, f.kept(KEEP_CANCEL_ASKED).is_some()) {
            Verdict::Filled => {
                let t = found.unwrap_or(Trade { tx: String::new(), bought: U256::ZERO, solver: String::new() });
                f.put(KEEP_BOUGHT, &t.bought.to_dec());
                f.put(KEEP_FILL_TX, &t.tx);
                if self.writes && !t.tx.is_empty() {
                    let _ = crate::tx::keep_order(self, &f, &t.tx, &t.solver, now);
                }
                self.ended(&f, ENDED_FILLED);
                row(f, State::Filled, None)
            }
            Verdict::Expired => {
                self.ended(&f, ENDED_EXPIRED);
                row(f, State::Expired, None)
            }
            Verdict::Unconfirmed => row(f, State::Unconfirmed, None),
            Verdict::CancelAsked => row(f, State::CancelAsked, None),
            Verdict::Waiting => row(f, waiting, None),
        }
    }

    fn ended(&self, f: &Flow, how: &str) {
        let keep = f.keep.clone();
        let _ = self.change(&f.id, |x| {
            x.keep = keep;
            x.put(KEEP_ENDED, how);
        });
    }

    pub(crate) fn order_again(&self, r: &Row, f: &Flags) -> R<Rows> {
        if r.state != State::Unsubmitted {
            return Err(waits(E_FLOW_NOTHING_NEXT, format!("这张订单现在是 {},没有要人做的一步", r.state.word()), r));
        }
        let mut m: Rows = vec![("action", s("gasless"))];
        m.extend(crate::cross::whole_rows(r));
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let uid = match self.submit(&r.flow) {
            Err(e) if e.token() == E_GL_REFUSED => {
                let _ = self.done(&r.flow.id);
                return Err(e);
            }
            got => got?,
        };
        m.retain(|(k, _)| *k != "state");
        m.extend([("sent", Out::B(true)), ("state", s(State::Open.word())), ("uid", s(uid))]);
        Ok(m)
    }

    pub fn cancel(&self, id: &str, f: &Flags) -> R<Rows> {
        crate::mark::mark(crate::mark::MOVES);
        let none = || down(E_FLOW_NO_FLOW, format!("没有免 Gas 兑换单 {id}"));
        let r = self.row(id).map_err(told)?.filter(|r| r.flow.kind == k7::FLOW_GASLESS).ok_or_else(none)?;
        let bought = r.flow.kept(KEEP_BOUGHT).unwrap_or_default().to_string();
        match r.state {
            State::Filled => return Err(down(E_GL_FILLED, format!("已成交,得 {bought} wei"))),
            State::Open | State::Unconfirmed | State::Unsubmitted | State::CancelAsked => {}
            _ => return Err(waits(E_FLOW_NOTHING_NEXT, format!("这张订单现在是 {},没有可撤的", r.state.word()), &r)),
        }
        let p = place(r.flow.from)?;
        let uid = r.flow.kept(KEEP_UID).unwrap_or_default().to_string();
        let valid_to = r.flow.kept(KEEP_VALID_TO).and_then(|x| x.parse().ok()).unwrap_or(0);
        let mut m: Rows = vec![("action", s("gaslessCancel")), ("amount", s(&r.flow.amount)), ("chainId", Out::N(r.flow.from)), ("flow", s(id)), ("token", s(&r.flow.coin)), ("uid", s(&uid)), ("validTo", Out::N(valid_to))];
        if !f.sends() {
            m.extend([("sent", Out::B(false)), ("why", s(miknah_cli::send::NOT_ASKED))]);
            return Ok(m);
        }
        let digest = cow::cancel_digest(&cow::settlement_domain(r.flow.from, p.settlement)?, &[bytes_of("订单号", &uid)?]);
        let sig = self.c.agrees(r.flow.from, &digest)?;
        match api::cancel(&p.host, p.net, &uid, &sig) {
            Said::Got(()) => {
                let now = self.c.now.to_string();
                self.change(id, |x| x.put(KEEP_CANCEL_ASKED, &now)).map_err(|why| miknah_cli::fault::Fault::Io(format!("撤单已提交,在途簿没有记下:{why}")))?;
                m.extend([("cancelAsked", Out::B(true)), ("sent", Out::B(true))]);
                Ok(m)
            }
            _ => match self.row(id) {
                Ok(Some(r)) if r.state == State::Filled => Err(down(E_GL_FILLED, "撤单之前已成交")),
                _ => Err(down(E_GL_NOT_CANCELLED, "撤单没有得到确认,到期之前仍可能成交").with(vec![("validTo", Out::N(valid_to))])),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_ends_only_by_what_the_chain_shows() {
        assert_eq!(verdict(true, 100, 200, "cancelled", true), Verdict::Filled, "victim: one told cancelled while the trade went through after the cancel was answered");
        assert_eq!(verdict(false, 100, 200, "expired", false), Verdict::Waiting, "the service saying expired before the chain's time passes the expiry ends nothing");
        assert_eq!(verdict(true, 100, 200, "", false), Verdict::Filled, "an order never answered as placed is still filled when the chain shows its trade");
        assert_eq!(verdict(false, 201, 200, "open", true), Verdict::Expired, "only the chain's time past the expiry with no trade ends it unfilled");
        assert_eq!(verdict(false, 100, 200, "fulfilled", false), Verdict::Unconfirmed);
        assert_eq!(verdict(false, 100, 200, "open", true), Verdict::CancelAsked);
    }

    #[test]
    fn the_order_sent_again_is_the_one_signed() {
        let o = Offer { chain: 1, sell: U256::from_u64(5_000_000), buy: U256::from_u64(9), least: U256::from_u64(8), fee: U256::from_u64(1), cap: U256::from_u64(3), valid_to: 77 };
        let mut f = order_flow("g1", 1, "0x98E503f35d0a019cb0a251ad243a4ccfcf371f46", usdc_on(1).unwrap(), &o, 7);
        f.put(KEEP_APP_DATA, "{}");
        f.put(KEEP_SIG, "0xab");
        let p = placed(&f);
        assert_eq!((p.receiver.as_str(), p.sell_amount.as_str(), p.buy_amount.as_str(), p.valid_to, p.signature.as_str()), ("0x98e503f35d0a019cb0a251ad243a4ccfcf371f46", "5000000", "8", 77, "0xab"), "victim: one whose order is asked for twice, once by another signature");
        assert_eq!(p, placed(&f));
        assert!(offered(1, Some(usdc_on(1).unwrap()), None) && !offered(1, None, None) && !offered(10, Some(usdc_on(1).unwrap()), None));
    }
}
