use zikaron_anchor::action;
use zikaron_anchor::scan::{logs_agreed, AgreedLogs, Asked, LogFilter, Refusal, Topic};

use miknah_literals::constants::SCAN_BACKOFF_MS;
use miknah_literals::json::In;
use miknah_literals::literals as lit;

use crate::form::{address, hash32, in_of_wire, topic};
use crate::nodes::Net;
use crate::said::{of_refusal, Fault, R};
use crate::seam::{self, NodeAt, Upto};
use crate::view::{self, off_the_book, Agreement, Reading};

const M_GET_LOGS: &str = "eth_getLogs";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Topic(usize),
    Instance,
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
    pub fn instance(addr: &str, from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: vec![addr.to_string()], topics: Vec::new(), subject: Subject::Instance, from, to }
    }

    pub fn instances(addrs: &[String], from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: addrs.to_vec(), topics: Vec::new(), subject: Subject::Instance, from, to }
    }

    pub fn named(addr: Option<&str>, topics: Vec<Vec<String>>, at: usize, from: u64, to: Upto) -> LogAsk {
        LogAsk { addrs: addr.map(str::to_string).into_iter().collect(), topics, subject: Subject::Topic(at), from, to }
    }

    fn named_well(&self) -> R<()> {
        match self.subject {
            Subject::Topic(i) if i == 0 || !matches!(self.topics.get(i), Some(x) if !x.is_empty() && x.iter().all(|v| !v.is_empty())) => Err(Fault::Usage(format!("取日志要点名主体:主题位 {i} 空着"))),
            Subject::Instance if self.addrs.is_empty() => Err(Fault::Usage("取日志要点名主体:查询地址空着".into())),
            _ if self.addrs.len() > seam::FILTER_FAN => Err(Fault::Usage(format!("一问的地址至多 {} 个,给的是 {} 个", seam::FILTER_FAN, self.addrs.len()))),
            _ => Ok(()),
        }
    }

    fn filter(&self) -> R<LogFilter> {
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
        Ok(LogFilter { addresses: self.addrs.iter().map(|a| address(a)).collect::<R<_>>()?, topics })
    }
}

struct Asking {
    filter: LogFilter,
    to: u64,
}

fn readied(net: &Net, ask: &LogAsk) -> R<Asking> {
    ask.named_well()?;
    off_the_book(M_GET_LOGS)?;
    let to = match ask.to {
        Upto::Block(n) => n,
        Upto::Latest => view::height(net)?.0,
    };
    Ok(Asking { filter: ask.filter()?, to })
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
    let said: Vec<String> = got.refused.iter().map(|(n, r)| format!("{} {}", crate::deploy::said(n), of_refusal(r).detail())).collect();
    Fault::Unread(format!("日志没读成:{}", said.join(";")))
}

fn came(net: &Net, got: AgreedLogs, subject: bool) -> R<(Vec<In>, Reading)> {
    if got.answered == 0 && !got.agreed || got.answered >= view::ENOUGH && !got.agreed {
        return Err(not_read(net, &got, subject));
    }
    let rows: Vec<In> = got.logs.iter().map(in_of_wire).collect();
    let agreement = Agreement::told(!(got.agreed && (got.by_index || got.answered >= view::ENOUGH)));
    let left = got.refused.iter().map(|(n, r)| (NodeAt::new(n.as_str()), of_refusal(r).detail())).collect();
    Ok((rows.clone(), Reading { value: In::Arr(rows), agreement, endpoints: got.answered, left }))
}

pub fn logs_asked(net: &Net, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    crate::seam();
    let a = readied(net, ask)?;
    came(net, asked(net, &a.filter, ask.from.min(a.to), a.to)?, !ask.addrs.is_empty())
}

pub fn logs_asked_whole(net: &Net, ask: &LogAsk) -> R<(Vec<In>, Reading)> {
    logs_asked(net, ask)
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

pub fn of_instance(net: &Net, instance: &str, opened: u64, to: Upto) -> R<(Vec<In>, Reading)> {
    logs_asked(net, &LogAsk::instance(instance, instance_from(net, opened), to))
}

pub fn of_instances(net: &Net, all: &[String], opened: u64, to: Upto) -> R<Vec<In>> {
    let mut out = Vec::new();
    for some in all.chunks(seam::FILTER_FAN) {
        out.extend(logs_asked(net, &LogAsk::instances(some, instance_from(net, opened), to))?.0);
    }
    Ok(out)
}

pub fn of_transaction(net: &Net, addrs: &[String], tx: &str, block: u64) -> R<Vec<In>> {
    let (rows, _) = logs_asked(net, &LogAsk::instances(addrs, block, Upto::Block(block)))?;
    Ok(rows.into_iter().filter(|l| l.get("transactionHash").and_then(In::as_str).is_some_and(|h| h.eq_ignore_ascii_case(tx))).collect())
}

pub fn engaged_under(net: &Net, root: &str, to: Upto) -> R<(Vec<In>, Reading)> {
    let topics = vec![vec![event(lit::EVENT_ENGAGED)], padded(&[root.to_string()])?];
    logs_asked(net, &LogAsk::named(Some(net.standard().panel.address), topics, 1, net.panel_from(), to))
}

pub fn records_of(net: &Net, keys: &[String], to: Upto) -> R<(Vec<In>, Reading)> {
    let events = [lit::EVENT_CONSENTED, lit::EVENT_PULLED, lit::EVENT_FUND_BOUND].map(event).to_vec();
    logs_asked(net, &LogAsk::named(Some(net.standard().logic), vec![events, padded(keys)?], 1, net.standard_from(), to))
}

pub fn bound_to(net: &Net, fund: &str, to: Upto) -> R<(Vec<In>, Reading)> {
    let topics = vec![vec![event(lit::EVENT_FUND_BOUND)], Vec::new(), padded(&[fund.to_string()])?];
    logs_asked(net, &LogAsk::named(Some(net.standard().logic), topics, 2, net.standard_from(), to))
}

pub fn consented(net: &Net, keys: &[String], from: u64, to: u64) -> R<Vec<In>> {
    let ask = LogAsk::named(Some(net.standard().logic), vec![vec![event(lit::EVENT_CONSENTED)], padded(keys)?], 1, from, Upto::Block(to));
    if net.has_index() { by_index(net, &ask) } else { logs_asked(net, &ask).map(|(rows, _)| rows) }
}

fn by_index(net: &Net, ask: &LogAsk) -> R<Vec<In>> {
    let a = readied(net, ask)?;
    let got = asked(net, &a.filter, ask.from.min(a.to), a.to)?;
    if !got.by_index || !got.agreed {
        return Err(missed(net).unwrap_or_else(|| Fault::LogIndex("日志索引没有答成这一问".into())));
    }
    Ok(got.logs.iter().map(in_of_wire).collect())
}
