use zikaron_anchor::action;
use zikaron_anchor::patience::answered_width;
use zikaron_anchor::scan::{logs_agreed, AgreedLogs, Asked, LogFilter, Refusal, Topic};
use zikaron_anchor::settled::margin_of;

use miknah_literals::constants::{LOG_ASKS_MAX, LOG_FIRST_WALK_BLOCKS, SCAN_BACKOFF_MS};
use miknah_literals::json::{self, In};
use miknah_literals::literals as lit;

use crate::act::{self, Home};
use crate::form::{address, hash32, in_of_wire, topic};
use crate::nodes::Net;
use crate::said::{of_refusal, Fault, R};
use crate::seam::{self, NodeAt, Upto};
use crate::view::{self, ahead_codes, off_the_book, Agreement, Reading};

const M_GET_LOGS: &str = "eth_getLogs";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Topic(usize),
    Instance(Deployed),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deployed {
    Known,
    Look,
}

impl Deployed {
    pub fn by(opened: u64) -> Deployed {
        if opened > 0 { Deployed::Known } else { Deployed::Look }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogAsk {
    pub addrs: Vec<String>,
    pub topics: Vec<Vec<String>>,
    pub subject: Subject,
    pub from: u64,
    pub to: Upto,
}

impl LogAsk {
    pub fn instance(addr: &str, deployed: Deployed, from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: vec![addr.to_string()], topics: Vec::new(), subject: Subject::Instance(deployed), from, to }
    }

    pub fn instances(addrs: &[String], deployed: Deployed, from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: addrs.to_vec(), topics: Vec::new(), subject: Subject::Instance(deployed), from, to }
    }

    pub fn named(addr: Option<&str>, topics: Vec<Vec<String>>, at: usize, from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: addr.map(str::to_string).into_iter().collect(), topics, subject: Subject::Topic(at), from, to }
    }

    fn named_well(&self) -> R<()> {
        match self.subject {
            Subject::Topic(i) if i == 0 || !matches!(self.topics.get(i), Some(x) if !x.is_empty() && x.iter().all(|v| !v.is_empty())) => Err(Fault::Usage(format!("取日志要点名主体:主题位 {i} 空着"))),
            Subject::Instance(_) if self.addrs.is_empty() => Err(Fault::Usage("取日志要点名主体:查询地址空着".into())),
            _ if self.addrs.len() > seam::FILTER_FAN => Err(Fault::Usage(format!("一问的地址至多 {} 个,给的是 {} 个", seam::FILTER_FAN, self.addrs.len()))),
            _ => Ok(()),
        }
    }

    fn filter(&self, addrs: &[String]) -> R<LogFilter> {
        let topics = self
            .topics
            .iter()
            .map(|each| {
                let mut words = each.iter().map(|t| hash32(t)).collect::<R<Vec<_>>>()?;
                Ok(match words.len() {
                    0 => Topic::Any,
                    1 => Topic::One(words.remove(0)),
                    _ => Topic::AnyOf(words),
                })
            })
            .collect::<R<Vec<_>>>()?;
        Ok(LogFilter { addresses: addrs.iter().map(|a| address(a)).collect::<R<_>>()?, topics })
    }
}

struct Asking {
    filter: LogFilter,
    to: u64,
    bare: Vec<(NodeAt, String)>,
}

fn readied(net: &Net, ask: &LogAsk) -> R<Result<Asking, Reading>> {
    ask.named_well()?;
    off_the_book(M_GET_LOGS)?;
    let to = match ask.to {
        Upto::Block(n) => n,
        Upto::Latest => view::height(net)?.0,
    };
    let (mut there, mut bare) = (Vec::new(), Vec::new());
    let mut said: Option<Reading> = None;
    if ask.subject != Subject::Instance(Deployed::Known) {
        ahead_codes(net, &ask.addrs, to);
        for a in &ask.addrs {
            let (code, r) = view::code(net, a, to)?;
            if code.is_empty() {
                bare.push((NodeAt::new(a.as_str()), "没有代码".to_string()));
                said = Some(r);
            } else {
                there.push(a.clone());
            }
        }
    } else {
        there = ask.addrs.clone();
    }
    match said {
        Some(r) if there.is_empty() && !ask.addrs.is_empty() => Ok(Err(Reading { value: In::Arr(Vec::new()), left: bare, ..r })),
        _ => Ok(Ok(Asking { filter: ask.filter(&there)?, to, bare })),
    }
}

fn asked(net: &Net, filter: &LogFilter, from: u64, to: u64) -> R<AgreedLogs> {
    let nodes = net.opened()?.into_iter().map(|(_, ep)| ep).collect();
    Ok(logs_agreed(nodes, net.chain(), filter, from, to))
}

fn missed(net: &Net) -> Option<Fault> {
    let said: Vec<String> = action::index_misses(net.chain()).iter().map(|m| m.evidence()).collect();
    (!said.is_empty()).then(|| Fault::LogIndex(said.join(";")))
}

fn over(refused: &[(String, Refusal)]) -> Option<Fault> {
    refused.iter().find(|(_, r)| matches!(r, Refusal::Unanswered { asked: Asked::OverAsks { .. }, .. })).map(|(_, r)| of_refusal(r))
}

fn not_read(net: &Net, got: &AgreedLogs, subject: bool) -> Fault {
    if let Some(f) = over(&got.refused) {
        return f;
    }
    if got.answered >= view::ENOUGH {
        return Fault::Disagree("各台给的日志不一致".into());
    }
    if let Some(f) = missed(net).filter(|_| !subject) {
        return f;
    }
    let said: Vec<String> = got.refused.iter().map(|(n, r)| format!("{} {}", zikaron_net::sayable(n), of_refusal(r).detail())).collect();
    Fault::Unread(format!("日志没读成:{}", said.join(";")))
}

fn came(net: &Net, got: AgreedLogs, bare: Vec<(NodeAt, String)>, subject: bool) -> R<(Vec<In>, Reading)> {
    if got.answered == 0 && !got.agreed || got.answered >= view::ENOUGH && !got.agreed {
        return Err(not_read(net, &got, subject));
    }
    let rows: Vec<In> = got.logs.iter().map(in_of_wire).collect();
    let agreement = Agreement::told(!(got.agreed && (got.by_index || got.answered >= view::ENOUGH)));
    let left = got.refused.iter().map(|(n, r)| (NodeAt::new(n.as_str()), of_refusal(r).detail())).chain(bare).collect();
    Ok((rows.clone(), Reading { value: In::Arr(rows), agreement, endpoints: got.answered, left }))
}

pub fn logs_asked(net: &Net, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    crate::seam();
    match readied(net, ask)? {
        Ok(a) => came(net, asked(net, &a.filter, ask.from.min(a.to), a.to)?, a.bare, !ask.addrs.is_empty()),
        Err(none) => Ok((Vec::new(), none)),
    }
}

pub fn logs_asked_whole(net: &Net, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    logs_asked(net, ask)
}

pub fn logs_asked_ahead(net: &Net, asks: &[LogAsk]) {
    let look: Vec<String> = asks.iter().filter(|a| a.subject != Subject::Instance(Deployed::Known)).flat_map(|a| a.addrs.clone()).collect();
    if let (false, Ok((at, _))) = (look.is_empty() || !view::holds_ahead(net), view::height(net)) {
        ahead_codes(net, &look, at);
    }
}

pub fn records_from(floor: u64, head: u64) -> u64 {
    if head >= floor { floor } else { 0 }
}

pub fn instance_from(net: &Net, opened: u64) -> u64 {
    opened.saturating_sub(net.blocks_in(SCAN_BACKOFF_MS))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Serving,
    Paying,
}

fn event(sig: &str) -> String {
    topic(&miknah::cryptox::keccak256(sig.as_bytes()))
}

fn padded(keys: &[String]) -> R<Vec<String>> {
    keys.iter().map(|k| address(k).map(|a| topic(&[&[0u8; 12][..], &a].concat()))).collect()
}

fn opened_ask(net: &Net, seat: Seat, keys: &[String], to: Upto) -> R<LogAsk> {
    let keys = padded(keys)?;
    let (topics, at) = match seat {
        Seat::Serving => (vec![vec![event(lit::EVENT_OPENED)], vec![], keys], 2),
        Seat::Paying => (vec![vec![event(lit::EVENT_OPENED)], vec![], vec![], keys], 3),
    };
    Ok(LogAsk::named(None, topics, at, net.standard_from(), to))
}

pub fn opened_by(net: &Net, seat: Seat, keys: &[String], to: Upto) -> R<(Vec<In>, Reading)> {
    logs_asked(net, &opened_ask(net, seat, keys, to)?)
}

pub fn opened_by_nodes(home: &Home, net: &Net, seat: Seat, keys: &[String], to: Upto) -> R<(Vec<In>, Reading)> {
    let ask = opened_ask(net, seat, keys, to)?;
    let _act = act::open_without_index(home, net);
    logs_asked(net, &ask)
}

pub fn of_instance(net: &Net, instance: &str, opened: u64, to: Upto) -> R<(Vec<In>, Reading)> {
    logs_asked(net, &LogAsk::instance(instance, Deployed::by(opened), instance_from(net, opened), to))
}

pub fn engaged_under(net: &Net, root: &str, to: Upto) -> R<(Vec<In>, Reading)> {
    let topics = vec![vec![event(lit::EVENT_ENGAGED)], padded(&[root.to_string()])?];
    logs_asked(net, &LogAsk::named(Some(net.standard().panel.address), topics, 1, net.panel_from(), to))
}

pub fn records_of(net: &Net, keys: &[String], to: Upto) -> R<(Vec<In>, Reading)> {
    let events = [lit::EVENT_CONSENTED, lit::EVENT_PULLED, lit::EVENT_FUND_BOUND].map(event).to_vec();
    logs_asked(net, &LogAsk::named(Some(net.standard().logic), vec![events, padded(keys)?], 1, net.standard_from(), to))
}

#[derive(Clone, Debug)]
pub struct TwoWays {
    pub index: R<Vec<In>>,
    pub nodes: R<Vec<In>>,
    pub nodes_through: u64,
}

impl TwoWays {
    pub fn both_whole(&self, to: u64) -> bool {
        self.index.is_ok() && self.nodes.is_ok() && self.nodes_through >= to
    }
}

pub fn consented_both(home: &Home, net: &Net, keys: &[String], to: u64) -> TwoWays {
    consented_from(home, net, keys, net.standard_from(), to)
}

pub fn consented_from(home: &Home, net: &Net, keys: &[String], from: u64, to: u64) -> TwoWays {
    let ask = match padded(keys) {
        Ok(k) => LogAsk::named(Some(net.standard().logic), vec![vec![event(lit::EVENT_CONSENTED)], k], 1, from, Upto::Block(to)),
        Err(f) => return TwoWays { index: Err(f.clone()), nodes: Err(f), nodes_through: 0 },
    };
    let (nodes, nodes_through) = walked(home, net, &ask, to);
    TwoWays { index: by_index(net, &ask), nodes, nodes_through }
}

fn by_index(net: &Net, ask: &LogAsk) -> R<Vec<In>> {
    if !net.has_index() {
        return Err(Fault::LogIndex(format!("这条链没有日志索引节点:{}", net.chain())));
    }
    match readied(net, ask)? {
        Err(_) => Ok(Vec::new()),
        Ok(a) => {
            let got = asked(net, &a.filter, ask.from.min(a.to), a.to)?;
            if !got.by_index || !got.agreed {
                return Err(missed(net).unwrap_or_else(|| Fault::LogIndex("日志索引没有答成这一问".into())));
            }
            Ok(got.logs.iter().map(in_of_wire).collect())
        }
    }
}

struct Walk {
    through: Option<u64>,
    rows: Vec<In>,
}

fn walk_part(net: &Net, ask: &LogAsk) -> String {
    let said = format!("{} {} {:?} {:?}", net.chain(), ask.from, ask.addrs, ask.topics).to_ascii_lowercase();
    format!("walk{}", &topic(&miknah::cryptox::sha256(said.as_bytes()))[2..34])
}

fn walk_held(home: &Home, part: &str) -> Walk {
    let read = || {
        let v = json::read(&home.keeper.as_ref()?.load(part)?).ok()?;
        let In::Int(n) = v.get("through")? else { return None };
        Some(Walk { through: Some(u64::try_from(*n).ok()?), rows: v.get("rows")?.as_arr()?.to_vec() })
    };
    read().unwrap_or(Walk { through: None, rows: Vec::new() })
}

fn block_of(row: &In) -> u64 {
    row.get("blockNumber").and_then(In::as_str).and_then(|b| seam::read_quantity(b).ok()).unwrap_or(u64::MAX)
}

fn keep_walk(home: &Home, part: &str, through: u64, rows: &[In]) {
    let settled = rows.iter().filter(|r| block_of(r) <= through).cloned().collect();
    let doc = In::Obj(vec![("rows".into(), In::Arr(settled)), ("through".into(), In::Int(i64::try_from(through).unwrap_or(i64::MAX)))]);
    if let Some(k) = &home.keeper {
        let _held = k.hold();
        let _ = k.save(part, &json::write_in(&doc));
    }
}

fn walked(home: &Home, net: &Net, ask: &LogAsk, to: u64) -> (R<Vec<In>>, u64) {
    let _act = act::open_without_index(home, net);
    let filter = match readied(net, ask) {
        Ok(Ok(a)) => a.filter,
        Ok(Err(_)) => return (Ok(Vec::new()), to),
        Err(f) => return (Err(f), 0),
    };
    let part = walk_part(net, ask);
    let held = walk_held(home, &part);
    let before = held.through.map_or(0, |t| t.min(to));
    let lo = held.through.map_or(ask.from, |t| t + 1).min(to);
    let mut rows: Vec<In> = held.rows.into_iter().filter(|r| block_of(r) <= to).collect();
    if held.through.is_some_and(|t| t >= to) {
        return (Ok(rows), to);
    }
    let width = net.eps().iter().filter_map(|e| answered_width(&zikaron_anchor::endpoints::place_of(e.url.for_transport()))).max();
    let mut span = width.map_or(LOG_FIRST_WALK_BLOCKS, |w| w.saturating_mul(LOG_ASKS_MAX));
    loop {
        let hi = lo.saturating_add(span - 1).min(to);
        let got = match asked(net, &filter, lo, hi) {
            Ok(g) => g,
            Err(f) => return (Err(f), before),
        };
        if got.agreed || got.answered == 1 {
            rows.extend(got.logs.iter().map(in_of_wire));
            let settled = hi.min(to.saturating_sub(margin_of(net.chain())));
            if settled >= lo {
                keep_walk(home, &part, settled, &rows);
            }
            return (Ok(rows), hi);
        }
        if over(&got.refused).is_none() || span < 2 {
            return (Err(not_read(net, &got, true)), before);
        }
        span /= 2;
    }
}
