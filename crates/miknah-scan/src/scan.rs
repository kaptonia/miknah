use std::collections::BTreeMap;

use miknah_amend::chain::{register, Figures, Ground, Head};
use miknah_amend::doc::Amendment;
use miknah_chain as a2;
use miknah_chain::logs::{self, Seat};
use miknah_chain::seam::Upto;
use miknah_chain::{Agreement, Home, Net};
use miknah_literals::constants as k7;
use miknah_literals::json::In;
use miknah_standard as a1;
use miknah_standard::chain::{live, standing_of, Live, Standing};
use miknah_standard::consent::Paper;
use miknah_standard::order::{decode_init, decode_register, hex_of, Deal, Frozen, Init};
use miknah_standard::sol;
use miknah_terms::derive::{instance_of, Offer, Party};
use miknah_terms::u256::U256;

use crate::fault::{Fault, R};
use crate::log::Log;

pub fn anchored_topic0() -> String {
    hex_of(&sol::ANCHORED.topic0())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub contract_id: [u8; 32],
    pub instance: String,
    pub serving: String,
    pub paying: String,
    pub pick: u64,
    pub terms_hash: [u8; 32],
    pub block: u64,
    pub log_index: u64,
    pub tx: String,
}

impl Opened {
    pub fn read(l: &Log) -> R<Opened> {
        let e = a1::event::decode(&l.topics, &l.data)?;
        if e.name != sol::OPENED.name {
            return Err(Fault::Form(format!("这一条日志是 {},不是 {}", e.name, sol::OPENED.name)));
        }
        Ok(Opened {
            contract_id: e.at(0)?.word()?,
            instance: l.address.clone(),
            serving: a1::order::who(e.at(1)?)?,
            paying: a1::order::who(e.at(2)?)?,
            pick: e.at(3)?.small()?,
            terms_hash: e.at(4)?.word()?,
            block: l.block,
            log_index: l.log_index,
            tx: l.tx.clone(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    Found,
    Nothing,
    NotFound,
}

#[derive(Clone, Debug)]
pub struct Sweep {
    pub contracts: Vec<Opened>,
    pub foreign: u64,
    pub agreement: Agreement,
    pub said: Said,
}

pub fn record_keys(net: &Net, keys: &[String], at: u64) -> R<Vec<String>> {
    let mut all: Vec<String> = Vec::new();
    let book = crate::succession::lines(net, keys, at)?;
    let of_record = keys.iter().flat_map(|k| miknah_galeed::book::record_keys(&book, k));
    let own = of_record.collect::<Vec<_>>();
    for k in keys.iter().cloned().chain(own) {
        let k = k.to_ascii_lowercase();
        if !all.contains(&k) {
            all.push(k);
        }
    }
    Ok(all)
}

#[derive(Default)]
struct Checked {
    seen: BTreeMap<String, bool>,
    single: bool,
}

impl Checked {
    fn ours(&mut self, net: &Net, addr: &str, at: u64) -> R<bool> {
        if let Some(v) = self.seen.get(addr) {
            return Ok(*v);
        }
        let (code, r) = a2::view::code(net, addr, at)?;
        let ours = standing_of(&code) == Standing::Ours;
        self.single |= r.single();
        self.seen.insert(addr.to_string(), ours);
        Ok(ours)
    }
}

fn kept_of(net: &Net, rows: &[In], known: &[String], at: u64) -> R<(Vec<Opened>, u64, bool)> {
    let chain = net.chain();
    let kept = crate::codes::known();
    let trusted = |a: &str| known.iter().any(|k| k.eq_ignore_ascii_case(a)) || kept.contains(&(chain, a.to_string()));
    let all: Vec<Log> = rows.iter().map(Log::read).collect::<R<_>>()?;
    let mut fresh: Vec<String> = all.iter().map(|l| l.address.clone()).filter(|a| !trusted(a)).collect();
    fresh.sort();
    fresh.dedup();
    a2::read::ahead_codes(net, &fresh, at);
    let mut checked = Checked::default();
    let (mut contracts, mut passed, mut foreign) = (Vec::new(), Vec::new(), 0u64);
    for l in &all {
        let ours = trusted(&l.address) || checked.ours(net, &l.address, at)?;
        let opened = if ours && l.topics.len() == sol::OPENED.topics() + 1 { Some(Opened::read(l)?) } else { None };
        match opened.filter(|o| instance_of(&k7::LOGIC.to_ascii_lowercase(), &o.contract_id) == o.instance) {
            Some(o) => {
                if !trusted(&o.instance) && o.block.saturating_add(a2::settled::margin_of(chain)) <= at {
                    passed.push(o.instance.clone());
                }
                contracts.push(o);
            }
            None => foreign += 1,
        }
    }
    crate::codes::keep(chain, &passed);
    contracts.sort_by_key(|o| (o.block, o.log_index));
    contracts.dedup();
    Ok((contracts, foreign, checked.single))
}

fn seat_of(p: Party) -> Seat {
    match p {
        Party::Serving => Seat::Serving,
        Party::Paying => Seat::Paying,
    }
}

pub fn by_keys(home: &Home, net: &Net, party: Party, keys: &[String], known: &[String], at: u64) -> R<Sweep> {
    crate::mark::mark(crate::mark::FEATURE);
    let keys = record_keys(net, keys, at)?;
    if keys.is_empty() {
        return Err(Fault::Form("没有给出本席的钥".into()));
    }
    let (rows, r) = logs::opened_by(net, seat_of(party), &keys, Upto::Block(at))?;
    let (contracts, foreign, single) = kept_of(net, &rows, known, at)?;
    let agreement = if single || r.single() { Agreement::Single } else { Agreement::Agreed };
    if !contracts.is_empty() {
        return Ok(Sweep { contracts, foreign, agreement, said: Said::Found });
    }
    if !net.has_index() {
        let said = if r.single() { Said::NotFound } else { Said::Nothing };
        return Ok(Sweep { contracts, foreign, agreement, said });
    }
    let Ok((rows, r)) = logs::opened_by_nodes(home, net, seat_of(party), &keys, Upto::Block(at)) else {
        return Ok(Sweep { contracts, foreign, agreement, said: Said::NotFound });
    };
    let (contracts, more, single) = kept_of(net, &rows, known, at)?;
    let said = match (contracts.is_empty(), r.single()) {
        (false, _) => Said::Found,
        (true, false) => Said::Nothing,
        (true, true) => Said::NotFound,
    };
    Ok(Sweep { contracts, foreign: foreign.max(more), agreement: if single || r.single() { Agreement::Single } else { agreement }, said })
}

#[derive(Debug, Default)]
pub struct Discovery {
    pub contracts: Vec<(u64, Opened)>,
    pub foreign: u64,
    pub unscanned: Vec<(u64, Fault)>,
    pub not_found: Vec<u64>,
}

impl Discovery {
    pub fn nothing(&self) -> bool {
        self.contracts.is_empty() && self.unscanned.is_empty() && self.not_found.is_empty()
    }
}

pub fn discover(home: &Home, nets: &[Net], party: Party, keys: &[String], known: &[(u64, String)]) -> Discovery {
    let mut out = Discovery::default();
    for net in nets {
        let own: Vec<String> = known.iter().filter(|(c, _)| *c == net.chain()).map(|(_, a)| a.clone()).collect();
        let swept = a2::view::height(net).map_err(Fault::from).and_then(|(at, _)| by_keys(home, net, party, keys, &own, at));
        match swept {
            Ok(s) => {
                out.foreign += s.foreign;
                out.contracts.extend(s.contracts.into_iter().map(|o| (net.chain(), o)));
                if s.said == Said::NotFound {
                    out.not_found.push(net.chain());
                }
            }
            Err(f) => out.unscanned.push((net.chain(), f)),
        }
    }
    out
}

pub fn opened_under(net: &Net, offer: &Offer, at: u64) -> R<Option<(u64, String)>> {
    if a1::order::is_zero(&offer.paying_key) {
        return Ok(None);
    }
    let hash = offer.struct_hash();
    let instances: Vec<String> =
        (0..offer.candidates.len() as u64).map(|pick| instance_of(&k7::LOGIC.to_ascii_lowercase(), &miknah_terms::derive::contract_id(&hash, &offer.paying_key, &offer.paying_fund, pick))).collect();
    a2::read::ahead_codes(net, &instances, at);
    for (pick, i) in instances.into_iter().enumerate() {
        if standing_of(&a2::view::code(net, &i, at)?.0) == Standing::Ours {
            return Ok(Some((pick as u64, i)));
        }
    }
    Ok(None)
}

pub const SAY_UNTRACED: &str = "未能读取调用追踪";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Outer,
    Inner,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Called {
    pub by: String,
    pub input: Vec<u8>,
    pub path: Path,
}

fn calls_to(net: &Net, tx: &str, instance: &str, f: &sol::Fun) -> R<Vec<Called>> {
    let sel = f.selector();
    let whole = a2::txs::proved(net, tx)?.ok_or_else(|| Fault::Form(format!("没有节点给得出交易 {tx}")))?;
    let to = whole.to.map(|a| hex_of(&a)).unwrap_or_default();
    if to.eq_ignore_ascii_case(instance) && whole.input.starts_with(&sel) {
        let by = whole.sender.map(|a| hex_of(&a)).unwrap_or_default();
        return Ok(vec![Called { by, input: whole.input, path: Path::Outer }]);
    }
    let (told, support) = a2::trace::every_call(net, tx, instance, &hex_of(&sel))?;
    let Some(told) = told else {
        let nodes: Vec<String> = support.into_iter().map(|s| s.endpoint).collect();
        return Err(Fault::Untraced(format!("{SAY_UNTRACED}:{}", nodes.join("、"))));
    };
    if told.calls.is_empty() {
        return Err(Fault::Form(format!("交易 {tx} 里没有对 {instance} 的未回滚的 {} 调用", f.name)));
    }
    told.calls.into_iter().map(|c| Ok(Called { by: c.from, input: a1::order::bytes_of("内层调用的数据", &c.input)?, path: Path::Inner })).collect()
}

pub fn accepted(chain: u64, o: &Opened, input: &[u8]) -> R<(Deal, Init)> {
    let init = decode_init(input)?;
    let got = init.terms.contract_id();
    if got != o.contract_id {
        return Err(Fault::Rebuild { want: hex_of(&o.contract_id), got: hex_of(&got) });
    }
    let deal = Deal::of(chain, init.terms.clone(), &init.quote)?;
    let differs = |what: &str| Err(Fault::Form(format!("重建出来的{what}与激活事件不同")));
    if deal.instance != o.instance {
        return differs("合同地址");
    }
    if deal.offer().terms_hash != o.terms_hash {
        return differs("条款摘要");
    }
    if deal.terms.pick != o.pick {
        return differs("候选序号");
    }
    Ok((deal, init))
}

#[derive(Clone, Debug)]
pub struct Moment {
    pub block: u64,
    pub tx_index: Option<u64>,
    pub log_index: u64,
    pub tx: String,
    pub emitter: String,
    pub log: a1::event::Log,
    pub paper: Option<Paper>,
}

fn moment(l: &Log, paper: Option<Paper>) -> R<Moment> {
    Ok(Moment { block: l.block, tx_index: l.tx_index, log_index: l.log_index, tx: l.tx.clone(), emitter: l.address.clone(), log: a1::event::decode(&l.topics, &l.data)?, paper })
}

fn in_order(rows: &mut [Moment]) {
    rows.sort_by_key(|m| (m.block, m.log_index));
}

pub fn own_events(net: &Net, instance: &str, opened: u64, at: u64) -> R<Vec<Moment>> {
    let (rows, _) = logs::of_instance(net, instance, opened, Upto::Block(at))?;
    let mut out = rows.iter().map(|row| moment(&Log::read(row)?, None)).collect::<R<Vec<_>>>()?;
    in_order(&mut out);
    Ok(out)
}

pub fn activated(net: &Net, instance: &str, at: u64) -> R<(Opened, Vec<Moment>)> {
    match (a1::chain::Asked { net, at }).standing(instance)? {
        Standing::Ours => {}
        Standing::Absent => return Err(not_ours("没有代码")),
        Standing::Other(got) => return Err(not_ours(&got)),
    }
    let events = own_events(net, instance, net.standard_from(), at)?;
    let o = opened_at(&events, instance)?;
    let place = instance_of(&k7::LOGIC.to_ascii_lowercase(), &o.contract_id);
    if !place.eq_ignore_ascii_case(instance) {
        return Err(not_ours(&format!("这个编号的合同在 {place}")));
    }
    Ok((o, events))
}

fn not_ours(got: &str) -> Fault {
    a1::fault::Fault::CodeHash { want: k7::PROXY_CODE_HASH.to_string(), got: got.to_string() }.into()
}

pub fn opened_at(events: &[Moment], instance: &str) -> R<Opened> {
    let m = events.iter().find(|m| m.log.name == sol::OPENED.name).ok_or_else(|| Fault::Form(format!("{instance} 上没有激活事件")))?;
    let at = |i: usize| m.log.at(i);
    Ok(Opened {
        contract_id: at(0)?.word()?,
        instance: m.emitter.clone(),
        serving: a1::order::who(at(1)?)?,
        paying: a1::order::who(at(2)?)?,
        pick: at(3)?.small()?,
        terms_hash: at(4)?.word()?,
        block: m.block,
        log_index: m.log_index,
        tx: m.tx.clone(),
    })
}

pub fn history(net: &Net, d: &Deal, amendments: &[Amendment], opened: u64, at: u64) -> R<Vec<Moment>> {
    let mut out = own_events(net, &d.instance, opened, at)?;
    let claims = out.iter().filter(|m| m.log.name == sol::CLAIM_FILED.name).count() as u64;
    let papers = a1::consent::papers(d, amendments, claims, &[]);
    let keys = [d.offer().serving_key.clone(), d.terms.paying_key.clone()];
    let (rows, _) = logs::records_of(net, &keys, Upto::Block(at))?;
    for row in &rows {
        let l = Log::read(row)?;
        if !a1::consent::from_logic(&l.address) {
            continue;
        }
        let m = moment(&l, None)?;
        if m.log.name == sol::PULLED_EV.name && a1::order::who(m.log.at(3)?)? == d.instance {
            out.push(m);
        } else if m.log.name == sol::CONSENTED_EV.name {
            let digest = m.log.at(1)?.word()?;
            if let Some((p, _)) = papers.iter().find(|(_, x)| *x == digest) {
                out.push(Moment { paper: Some(p.clone()), ..m });
            }
        }
    }
    in_order(&mut out);
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct Linked {
    pub amendment: Amendment,
    pub serving: Vec<u8>,
    pub paying: Vec<u8>,
    pub figures: Figures,
    pub by: String,
    pub tx: String,
    pub block: u64,
}

#[derive(Clone, Debug)]
pub struct Rebuilt {
    pub opened: Opened,
    pub deal: Deal,
    pub init: Init,
    pub by: String,
    pub path: Path,
    pub links: Vec<Linked>,
    pub broken: Option<(u64, Fault)>,
}

pub fn frozen_in(events: &[Moment], tx: &str) -> R<Option<Frozen>> {
    let Some(m) = events.iter().find(|m| m.log.name == sol::PRICED.name && m.tx == tx) else { return Ok(None) };
    let n = |i: usize| Ok::<_, Fault>(a1::order::amount(m.log.at(i)?)?);
    Ok(Some(Frozen { fixed: n(1)?, min: n(2)?, max: n(3)?, cap: n(4)? }))
}

struct Chained<'a> {
    net: &'a Net,
    deal: &'a Deal,
    head: Head,
    left: BTreeMap<String, Vec<Called>>,
}

impl Chained<'_> {
    fn link(&mut self, m: &Moment) -> R<Linked> {
        let (seq, hash) = (m.log.at(0)?.small()?, m.log.at(1)?.word()?);
        if !self.left.contains_key(&m.tx) {
            self.left.insert(m.tx.clone(), calls_to(self.net, &m.tx, &self.deal.instance, &sol::REGISTER)?);
        }
        let calls = self.left.entry(m.tx.clone()).or_default();
        let mut found = None;
        while found.is_none() && !calls.is_empty() {
            let c = calls.remove(0);
            let r = decode_register(self.deal.chain, &self.deal.instance, &c.input)?;
            if r.amendment.hash == hash && r.amendment.seq == seq {
                found = Some((c, r));
            }
        }
        let (call, r) = found.ok_or_else(|| Fault::Form(format!("交易 {} 里找不到第 {seq} 环的登记", m.tx)))?;
        let quote = self.deal.settled_quote().unwrap_or_else(|| self.deal.quote.clone());
        let o = self.deal.offer();
        let ground = Ground { quote: &quote, period: o.period, in_advance: o.in_advance, serving_row_by: o.serving_row_by };
        let (head, figures) = register(&ground, &self.head, &r.amendment).map_err(|t| Fault::Upstream { token: t.name().to_string(), detail: format!("第 {seq} 环接不上链头") })?;
        if (figures.dues, figures.counted) != (a1::order::amount(m.log.at(2)?)?, a1::order::amount(m.log.at(3)?)?) {
            return Err(Fault::Form(format!("第 {seq} 环算出的期费与登记事件不同")));
        }
        self.head = head;
        Ok(Linked { amendment: r.amendment, serving: r.serving, paying: r.paying, figures, by: call.by, tx: m.tx.clone(), block: m.block })
    }
}

fn ends_at(l: &Live, head: &Head, notice: u64, counted: &U256) -> bool {
    (l.head.hash, l.head.seq, l.head.dues, l.head.counted, l.head.notice) == (head.hash, head.seq, head.dues, *counted, notice)
}

pub fn rebuild(net: &Net, o: &Opened, at: u64) -> R<Rebuilt> {
    crate::mark::mark(crate::mark::FEATURE);
    let call = calls_to(net, &o.tx, &o.instance, &sol::INIT)?.remove(0);
    let (mut deal, init) = accepted(net.chain(), o, &call.input)?;
    let events = own_events(net, &o.instance, o.block, at)?;
    deal.frozen = frozen_in(&events, &o.tx)?;
    let held = a1::precheck::head_escrow(&deal).and_then(Result::ok);
    let of = deal.offer().clone();
    let head = Head { seq: 0, hash: of.terms_hash, dues: of.fee, own: Vec::new(), refs: u64::MAX, paying_total: held.and_then(|h| h.paying_total), serving_total: held.and_then(|h| h.serving_total) };
    let mut chained = Chained { net, deal: &deal, head, left: BTreeMap::new() };
    let mut registered: Vec<&Moment> = events.iter().filter(|m| m.log.name == sol::REGISTERED.name).collect();
    registered.sort_by_key(|m| m.log.args.first().and_then(|s| s.small().ok()));
    let (mut links, mut broken) = (Vec::<Linked>::new(), None);
    for m in registered {
        match chained.link(m) {
            Ok(l) => links.push(l),
            Err(f) => {
                broken = Some((links.len() as u64 + 1, f));
                break;
            }
        }
    }
    let (notice, counted) = links.last().map_or((of.notice, of.fee), |l| (l.amendment.notice, l.figures.counted));
    if broken.is_none() && !ends_at(&live(net, &deal, at)?, &chained.head, notice, &counted) {
        broken = Some((links.len() as u64 + 1, Fault::Form("链上的末环不是找到的这一环".into())));
    }
    Ok(Rebuilt { opened: o.clone(), init, by: call.by, path: call.path, links, broken, deal })
}

pub fn block_stamp(net: &Net, block: u64) -> R<u64> {
    block_stamp_at(net, block, None)
}

pub fn block_stamp_at(net: &Net, block: u64, hash: Option<&str>) -> R<u64> {
    if let Some(at) = crate::times::time_of(net.chain(), block, hash) {
        return Ok(at);
    }
    let (head, _) = a2::read::height(net)?;
    if block > head {
        return Err(Fault::Form(format!("第 {block} 块还没出")));
    }
    let (b, r) = a2::read::block_by_number(net, block)?;
    let text = |k: &str| b.get(k).and_then(In::as_str).ok_or_else(|| Fault::Form(format!("第 {block} 块上没有 {k}")));
    let at = a2::seam::read_quantity(text("timestamp")?)?;
    let own = text("hash")?;
    if !r.single() && block.saturating_add(a2::settled::margin_of(net.chain())) <= head && hash.is_none_or(|x| x.eq_ignore_ascii_case(own)) {
        crate::times::keep(net.chain(), block, own, at);
    }
    Ok(at)
}

pub fn ahead_stamps(net: &Net, blocks: &[u64]) {
    let kept = crate::times::known();
    let left: Vec<u64> = blocks.iter().copied().filter(|b| crate::times::time_in(&kept, net.chain(), *b, None).is_none()).collect();
    a2::read::ahead_blocks(net, &left);
}
