use std::collections::BTreeMap;
use std::sync::Mutex;

use miknah_addrbook::Entry;
use miknah_amend::compose::Sheet;
use miknah_chain::endpoints::Got;
use miknah_chain::{view, Net};
use miknah_contracts::record::{Handed, Records};
use miknah_contracts::table::{At, Place, Row, Stands};
use miknah_contracts::{detail, ended, record};
use miknah_link::payload::Payload;
use miknah_standard::chain::{Asked, Live};
use miknah_standard::order::{hex_of, Deal};
use miknah_standard::periods::Period;
use miknah_standard::state::{state, Then, Turn, Word};
use miknah_store::seam::Box_;
use miknah_term::{end, pay};
use miknah_terms::derive::Party;
use miknah_watch::clock::{self, Read};

use crate::amends::{self, Link};
use crate::book::{self, Opening};
use crate::book::Contract;
use crate::contracts::{Begun, Owned};
use crate::fault::R;
use crate::home::Ctx;
use crate::send::{field, open_sends};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub tx: String,
    pub block: u64,
    pub at: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Standing {
    pub chain: u64,
    pub instance: String,
    pub title: String,
    pub deal: Deal,
    pub live: Live,
    pub word: Word,
    pub turn: Turn,
    pub periods: Vec<(Period, Option<Landed>)>,
    pub links: Vec<Link>,
    pub sheet: Sheet,
    pub offered: Option<String>,
    pub paying: Option<u64>,
    pub gas: Option<String>,
    pub read: Read,
    pub then: Option<Then>,
    pub records: Records,
    pub handed: Vec<Handed>,
    pub owed: Vec<detail::Owed>,
    pub payload: Option<Payload>,
    pub shelf: Vec<crate::evidence::Shelved>,
    pub in_flight: Option<(String, String)>,
}

impl Standing {
    pub fn at_now(&self) -> Live {
        self.read.live(&self.live)
    }

    pub fn word_now(&self, me: Party) -> (Word, Turn, Option<Then>) {
        let live = self.at_now();
        let (word, turn) = state(&self.deal, &live, me);
        let then = miknah_standard::state::then(&self.deal, &live, word);
        (word, turn, then)
    }
}

static STAMPS: Mutex<BTreeMap<(u64, u64), u64>> = Mutex::new(BTreeMap::new());

pub fn stamped(net: &Net, block: u64) -> Option<u64> {
    let at = (net.chain(), block);
    if let Some(t) = STAMPS.lock().unwrap_or_else(|e| e.into_inner()).get(&at) {
        return Some(*t);
    }
    let t = view::now(net, block).ok()?.0.timestamp;
    STAMPS.lock().unwrap_or_else(|e| e.into_inner()).insert(at, t);
    Some(t)
}

fn periods(o: &mut Opening) -> R<Vec<(Period, Option<Landed>)>> {
    let events = o.events()?.to_vec();
    let logs: Vec<_> = events.iter().map(|m| &m.log).collect();
    let all = miknah_standard::periods::of(&o.contract.deal, &o.live, &logs);
    let landed = |i: usize| events.get(i).map(|m| Landed { tx: m.tx.clone(), block: m.block, at: stamped(&o.net, m.block) });
    Ok(all.into_iter().map(|p| (p.by.and_then(landed), p)).map(|(l, p)| (p, l)).collect())
}

pub fn offered(c: &Ctx, o: &Opening) -> R<Option<String>> {
    let id = format!("{}-release", book::contract_record(o.contract.chain, &o.contract.instance));
    if crate::fault::present(book::get(c, miknah_store::record::Kind::Claim, &id))?.is_none() {
        return Ok(None);
    }
    Ok(String::from_utf8(book::part(c, Box_::Contracts, &id, book::RELEASE_OFFER)?).ok())
}

pub fn paying(c: &Ctx, chain: u64, instance: &str) -> R<Option<u64>> {
    let tag = book::contract_record(chain, instance);
    let sent = open_sends(c, &c.who()?, chain)?;
    Ok(sent.iter().filter(|r| field(r, "what") == Some("pay") && field(r, "contract") == Some(tag.as_str())).find_map(|r| field(r, "period")?.parse().ok()))
}

fn going(c: &Ctx, chain: u64, instance: &str) -> R<Option<(String, String)>> {
    let tag = book::contract_record(chain, instance);
    let sent = open_sends(c, &c.who()?, chain)?;
    Ok(sent.iter().find(|r| field(r, "contract") == Some(tag.as_str()) && field(r, "what") != Some("approve")).map(|r| (format!("0x{}", r.id), field(r, "what").unwrap_or_default().to_string())))
}

fn mine_owed(c: &Ctx, o: &Opening) -> R<Vec<detail::Owed>> {
    if o.live.escrow.unpaid.is_zero() {
        return Ok(Vec::new());
    }
    let asked = Asked { net: &o.net, at: o.at };
    let d = &o.contract.deal;
    let mut out = Vec::new();
    for who in end::addresses(d, &o.live, c.party, &c.who()?) {
        let amount = asked.owed(d, &who)?;
        if !amount.is_zero() {
            out.push(detail::Owed { who, amount });
        }
    }
    Ok(out)
}

pub fn read(c: &Ctx, chain: u64, instance: &str) -> R<Standing> {
    let beat = clock::beat();
    let mut o = book::open(c, chain, instance)?;
    let read = Read { beat, ..Read::here(c.now, o.net.block_ms(), o.live.agreement.word() == "single") };
    let periods = periods(&mut o)?;
    let links = amends::links(c, &mut o)?;
    let sheet = amends::from_head(c, &mut o)?;
    let records = crate::contracts::records_of(&mut o)?;
    let handed = record::handed(&crate::contracts::keys_of(&o, Party::Serving)?, &crate::contracts::keys_of(&o, Party::Paying)?, &o.events);
    let shelf = crate::evidence::shelved(c, &o)?;
    let (word, turn) = state(&o.contract.deal, &o.live, c.party);
    Ok(Standing {
        chain,
        instance: o.contract.instance.clone(),
        title: crate::contracts::title_of(&o.contract),
        offered: offered(c, &o)?,
        paying: paying(c, chain, instance)?,
        in_flight: going(c, chain, instance)?,
        gas: view::balance(&o.net, &c.who()?, o.at).ok().map(|(x, _)| x),
        then: miknah_standard::state::then(&o.contract.deal, &o.live, word),
        owed: mine_owed(c, &o)?,
        payload: o.contract.pack.map(|p| p.payload),
        deal: o.contract.deal,
        live: o.live,
        word,
        turn,
        periods,
        links,
        sheet,
        read,
        records,
        handed,
        shelf,
    })
}

#[derive(Clone, Debug, Default)]
pub struct Reads {
    pub reading: Vec<u64>,
    pub unread: Vec<(u64, String)>,
    chains: Vec<u64>,
}

impl Reads {
    fn of(b: &Begun) -> Reads {
        let reading: Vec<u64> = b.nets.iter().map(Net::chain).collect();
        let chains = b.unscanned.iter().map(|(chain, _)| *chain).chain(reading.iter().copied()).collect();
        Reads { reading, unread: b.unscanned.clone(), chains }
    }

    pub fn whole(&self) -> bool {
        self.reading.is_empty() && self.unread.is_empty()
    }

    fn nth(&self, chain: u64) -> Option<usize> {
        self.chains.iter().position(|c| *c == chain)
    }

    fn orders(&mut self) {
        let chains = &self.chains;
        self.unread.sort_by_key(|(c, _)| chains.iter().position(|x| x == c));
    }

    fn lands(&mut self, chain: u64, why: Option<String>) {
        self.reading.retain(|c| *c != chain);
        if let Some(why) = why.filter(|_| !self.unread.iter().any(|(c, _)| *c == chain)) {
            self.unread.push((chain, why));
        }
        self.orders();
    }

    fn over(&mut self, was: &Reads) -> Vec<u64> {
        let known: Vec<u64> = self.reading.iter().copied().filter(|c| !was.reading.contains(c)).collect();
        self.unread.extend(was.unread.iter().filter(|(c, _)| known.contains(c)).cloned());
        self.reading.retain(|c| !known.contains(c));
        self.orders();
        known
    }
}

pub trait ByChain: Clone {
    fn reads(&self) -> &Reads;
    fn over(self, was: &Self) -> Self;
}

struct Leg {
    c: Ctx,
    nth: usize,
    held: Vec<(usize, Contract)>,
    over: ended::Record,
}

enum Met {
    Over(ended::End),
    Stands(Box<Opening>),
    Pending,
    Unread(String),
}

struct OfChain {
    beat: u64,
    met: Vec<(Owned, Place, Met)>,
    why: Option<String>,
}

fn read_chain(net: &Net, leg: Leg) -> R<(Ctx, OfChain)> {
    let Leg { c, nth, held, over } = leg;
    let beat = clock::beat();
    let at = view::height(net).map(|(at, _)| at).map_err(|e| crate::fault::Fault::from(e).token().to_string());
    let places: Vec<(String, usize)> = held.iter().map(|(i, k)| (k.instance.to_ascii_lowercase(), *i)).collect();
    let got = crate::contracts::owned(&c, std::slice::from_ref(net), c.party, held.into_iter().map(|(_, k)| k).collect(), &over)?;
    let mut out = OfChain { beat, met: Vec::new(), why: got.unscanned.first().map(|(_, why)| why.clone()) };
    for (i, own) in got.rows.into_iter().enumerate() {
        let key = (own.chain, own.instance.to_ascii_lowercase());
        let place = match places.iter().find(|(k, _)| *k == key.1) {
            Some((_, n)) => (0, *n, 0),
            None => (if own.terms_hash.is_some() { 1 } else { 2 }, nth, i),
        };
        let opened = match (over.get(&key), &at) {
            (Some(e), _) => {
                out.met.push((own, place, Met::Over(e.clone())));
                continue;
            }
            (None, Ok(b)) => book::open_at(&c, net.clone(), *b, &own.instance).map_err(|e| (e.name() == "E_CONTRACT_PENDING" && own.kept.is_some(), e.token().to_string())),
            (None, Err(why)) => Err((false, why.clone())),
        };
        let met = match opened {
            Ok(o) => Met::Stands(Box::new(o)),
            Err((true, _)) => Met::Pending,
            Err((_, token)) if token == book::E_CONTRACT_NONE => continue,
            Err((_, why)) => {
                out.why.get_or_insert_with(|| why.clone());
                Met::Unread(why)
            }
        };
        out.met.push((own, place, met));
    }
    Ok((c, out))
}

type Landed1<X> = Result<(X, Option<String>), String>;

fn each_chain<X: Clone + Send + 'static>(c: &Ctx, b: &Begun, work: impl Fn(&Ctx, OfChain) -> R<(X, Option<String>)> + Send + Sync + 'static, mut land: impl FnMut(u64, Landed1<X>)) -> R<()> {
    let mut legs = Vec::new();
    for (nth, net) in b.nets.iter().enumerate() {
        let held = b.held.iter().enumerate().filter(|(_, k)| k.chain == net.chain()).map(|(i, k)| (i, k.clone())).collect();
        legs.push((net.clone(), Leg { c: c.fork()?, nth, held, over: b.over.clone() }));
    }
    let read = move |net: Net, leg: Leg| Ok(read_chain(&net, leg).and_then(|(c, x)| work(&c, x)));
    miknah_chain::act::each_chain(legs, None, read, |chain, got| {
        land(chain, match got {
            Got::Read(Ok(x)) => Ok(x.clone()),
            Got::Read(Err(e)) => Err(e.token().to_string()),
            Got::Failed(e) => Err(e.name().to_string()),
            Got::Late | Got::Lost => Err("E_CHAIN_UNREAD".to_string()),
        });
    });
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub rows: Vec<Row>,
    pub names: Vec<Entry>,
    pub gas: BTreeMap<u64, String>,
    pub read: Reads,
}

impl ByChain for Table {
    fn reads(&self) -> &Reads {
        &self.read
    }

    fn over(mut self, was: &Table) -> Table {
        let known = self.read.over(&was.read);
        for r in was.rows.iter().filter(|r| known.contains(&r.chain)) {
            match self.rows.iter_mut().find(|x| x.chain == r.chain && x.instance.eq_ignore_ascii_case(&r.instance)) {
                Some(x) if matches!(x.at, At::Reading) => *x = Row { place: x.place, ..r.clone() },
                Some(_) => {}
                None => self.rows.push(r.clone()),
            }
        }
        self.gas.extend(was.gas.iter().filter(|(c, _)| known.contains(c)).map(|(c, g)| (*c, g.clone())));
        self.rows.sort_by_key(|r| r.place);
        self
    }
}

#[derive(Clone, Default)]
struct RowsOf {
    rows: Vec<Row>,
    gas: Option<String>,
    ends: ended::Record,
}

impl Table {
    pub fn whole(&self) -> bool {
        self.read.whole() && !self.rows.iter().any(|r| matches!(r.at, At::Reading | At::Unread(_)))
    }

    fn lands(&mut self, chain: u64, got: Landed1<RowsOf>) {
        let why = match got {
            Ok((x, why)) => {
                self.rows.retain(|r| r.chain != chain);
                self.rows.extend(x.rows);
                self.gas.extend(x.gas.map(|g| (chain, g)));
                why
            }
            Err(why) => {
                for r in self.rows.iter_mut().filter(|r| r.chain == chain && matches!(r.at, At::Reading)) {
                    r.at = At::Unread(why.clone());
                }
                Some(why)
            }
        };
        self.read.lands(chain, why);
        self.rows.sort_by_key(|r| r.place);
    }
}

fn row_of(own: &Owned, me: Party, at: At, place: Place) -> Row {
    let offer = own.kept.as_ref().map(|k| k.deal.offer());
    let title = own.kept.as_ref().filter(|k| k.pack.is_some()).map(crate::contracts::title_of);
    let (other, contract_id, dues) = match &at {
        At::Ended(e) => (miknah_contracts::table::other_of(&e.serving, &e.paying, me).to_string(), e.contract_id.clone(), miknah_terms::u256::U256::from_dec(&e.dues)),
        _ => (own.other(me).to_string(), own.kept.as_ref().map(|k| hex_of(&k.deal.id)).unwrap_or_default(), offer.map(|o| o.fee)),
    };
    Row { chain: own.chain, instance: own.instance.clone(), contract_id, title, other, token: offer.map(|o| o.token.clone()).unwrap_or_default(), dues, period: offer.map_or(0, |o| o.period), at, place }
}

fn rows_on(c: &Ctx, x: OfChain) -> R<(RowsOf, Option<String>)> {
    let mut out = RowsOf::default();
    for (own, place, met) in x.met {
        out.rows.push(match met {
            Met::Over(e) => row_of(&own, c.party, At::Ended(e), place),
            Met::Pending => row_of(&own, c.party, At::Pending, place),
            Met::Unread(why) => row_of(&own, c.party, At::Unread(why), place),
            Met::Stands(mut o) => {
                if let Ok(Some(e)) = crate::contracts::ended_now(&mut o) {
                    out.ends.insert((own.chain, own.instance.to_ascii_lowercase()), e);
                }
                if let (None, Ok((gas, _))) = (&out.gas, view::balance(&o.net, &c.who()?, o.at)) {
                    out.gas = Some(gas);
                }
                let other = miknah_contracts::table::other_of(&o.live.serving, &o.live.paying, c.party).to_string();
                let read = Read { beat: x.beat, ..Read::here(c.now, o.net.block_ms(), o.live.agreement.word() == "single") };
                let (deal, title) = (o.contract.deal, o.contract.pack.as_ref().map(|p| book::title(&p.payload.document)));
                Row { token: deal.offer().token.clone(), period: deal.offer().period, title, other, contract_id: hex_of(&deal.id), dues: Some(o.live.head.dues), ..row_of(&own, c.party, At::Stands(Box::new(Stands { live: o.live.clone(), read, deal: deal.clone() })), place) }
            }
        });
    }
    Ok((out, x.why))
}

pub fn table(c: &Ctx) -> R<Table> {
    table_by(c, |_| ())
}

pub fn table_by(c: &Ctx, mut part: impl FnMut(Table)) -> R<Table> {
    let b = crate::contracts::begun(c)?;
    let mut out = Table { names: crate::labels::entries(c)?, read: Reads::of(&b), ..Table::default() };
    for (i, k) in b.held.iter().enumerate() {
        let own = Owned::held(k.clone());
        let at = match (b.over.get(&(k.chain, k.instance.to_ascii_lowercase())), out.read.unread.iter().find(|(x, _)| *x == k.chain)) {
            (Some(e), _) => At::Ended(e.clone()),
            (None, Some((_, why))) => At::Unread(why.clone()),
            (None, None) => At::Reading,
        };
        out.rows.push(row_of(&own, c.party, at, (0, i, 0)));
    }
    let keys = c.keys()?;
    for (i, ((chain, instance), e)) in b.over.iter().enumerate().filter(|(_, (_, e))| crate::contracts::ended_of(e, c.party, &keys)) {
        let Some(n) = b.nets.iter().position(|n| n.chain() == *chain) else { continue };
        if !b.held.iter().any(|k| k.chain == *chain && k.instance.eq_ignore_ascii_case(instance)) {
            out.rows.push(row_of(&Owned::ended(*chain, instance, e), c.party, At::Ended(e.clone()), (2, n, i)));
        }
    }
    out.rows.sort_by_key(|r| r.place);
    part(out.clone());
    let mut ends = ended::Record::new();
    each_chain(c, &b, rows_on, |chain, got| {
        ends.extend(got.iter().filter(|(_, why)| why.is_none()).flat_map(|(x, _)| x.ends.clone()));
        out.lands(chain, got);
        if !out.read.reading.is_empty() {
            part(out.clone());
        }
    })?;
    crate::contracts::kept_ended(c, &b.nets, || ended::add(ends))?;
    Ok(out)
}

#[derive(Clone, Debug)]
pub struct Due {
    pub chain: u64,
    pub instance: String,
    pub title: String,
    pub token: String,
    pub serving: String,
    pub row: pay::Row,
    pub overdue: bool,
    pub waits: bool,
    pub beat: u64,
}

#[derive(Clone, Debug)]
pub struct Paid {
    pub chain: u64,
    pub instance: String,
    pub title: String,
    pub token: String,
    pub serving: String,
    pub n: u64,
    pub total: miknah_terms::u256::U256,
    pub at: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Dues {
    pub open: Vec<Due>,
    pub paid: Vec<Paid>,
    pub read: Reads,
}

#[derive(Clone, Default)]
struct DuesOf {
    open: Vec<Due>,
    paid: Vec<Paid>,
}

impl ByChain for Dues {
    fn reads(&self) -> &Reads {
        &self.read
    }

    fn over(mut self, was: &Dues) -> Dues {
        let known = self.read.over(&was.read);
        self.open.extend(was.open.iter().filter(|d| known.contains(&d.chain)).cloned());
        self.paid.extend(was.paid.iter().filter(|p| known.contains(&p.chain)).cloned());
        self.orders();
        self
    }
}

impl Dues {
    fn orders(&mut self) {
        let read = &self.read;
        self.open.sort_by_key(|d| (d.row.due, read.nth(d.chain), d.instance.clone()));
        self.paid.sort_by_key(|p| (std::cmp::Reverse(p.at.unwrap_or(u64::MAX)), read.nth(p.chain), p.instance.clone(), p.n));
    }

    fn lands(&mut self, chain: u64, got: Landed1<DuesOf>) {
        let why = match got {
            Ok((x, why)) => {
                self.open.extend(x.open);
                self.paid.extend(x.paid);
                why
            }
            Err(why) => Some(why),
        };
        self.read.lands(chain, why);
        self.orders();
    }
}

fn dues_on(c: &Ctx, x: OfChain) -> R<(DuesOf, Option<String>)> {
    let OfChain { beat, met, mut why } = x;
    let mut out = DuesOf::default();
    for (own, _, met) in met {
        let Met::Stands(mut o) = met else { continue };
        if o.live.status.phase != 2 || c.party != Party::Paying {
            continue;
        }
        let (chain, instance) = (own.chain, own.instance);
        let waits = paying(c, chain, &instance)?;
        let (title, token) = (crate::contracts::title_of(&o.contract), o.contract.deal.offer().token.clone());
        let serving = o.contract.deal.offer().serving_key.clone();
        if let Some(row) = pay::next(&o.contract.deal, &o.live) {
            let overdue = miknah_standard::ladder::past_due(&o.contract.deal, &o.live, row.n);
            out.open.push(Due { chain, instance: instance.clone(), title: title.clone(), token: token.clone(), serving: serving.clone(), overdue, waits: waits == Some(row.n), beat, row });
        }
        let fell = match periods(&mut o) {
            Ok(x) => x,
            Err(e) => {
                why.get_or_insert_with(|| e.token().to_string());
                continue;
            }
        };
        for (p, l) in fell.into_iter().filter(|(p, _)| p.word == miknah_standard::periods::Word::Paid) {
            let total = miknah_standard::ladder::plus(&p.dues, &p.standby.unwrap_or(miknah_terms::u256::U256::ZERO));
            out.paid.push(Paid { chain, instance: instance.clone(), title: title.clone(), token: token.clone(), serving: serving.clone(), n: p.n, total, at: l.and_then(|l| l.at) });
        }
    }
    Ok((out, why))
}

pub fn dues_by(c: &Ctx, mut part: impl FnMut(Dues)) -> R<Dues> {
    let b = crate::contracts::begun(c)?;
    let mut out = Dues { read: Reads::of(&b), ..Dues::default() };
    each_chain(c, &b, dues_on, |chain, got| {
        out.lands(chain, got);
        if !out.read.reading.is_empty() {
            part(out.clone());
        }
    })?;
    Ok(out)
}

pub fn back(o_net: &Net, at: u64, d: &Deal, l: &Live) -> R<end::Back> {
    let asked = miknah_standard::chain::Asked { net: o_net, at };
    Ok(end::back(d, l, &crate::settles::owed(&asked, d, l)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(chain: u64, instance: &str, at: At, place: Place) -> Row {
        Row { chain, instance: instance.into(), contract_id: String::new(), title: None, other: String::new(), token: String::new(), dues: None, period: 0, at, place }
    }

    fn over() -> At {
        At::Ended(ended::End { voided: false, contract_id: String::new(), serving: String::new(), paying: String::new(), dues: "0".into() })
    }

    fn reads(reading: &[u64], unread: &[u64]) -> Reads {
        Reads { reading: reading.to_vec(), unread: unread.iter().map(|c| (*c, "E_CHAIN_UNREAD".into())).collect(), chains: vec![1, 5] }
    }

    fn table(rows: Vec<Row>, reading: &[u64], unread: &[u64]) -> Table {
        Table { rows, read: reads(reading, unread), ..Table::default() }
    }

    #[test]
    fn a_chain_read_before_keeps_its_rows_while_it_is_read_again_and_one_never_read_stays_so() {
        let was = table(vec![row(1, "0xaa", over(), (0, 0, 0)), row(1, "0xcc", over(), (1, 0, 0)), row(5, "0xbb", At::Reading, (0, 1, 0))], &[5], &[]);
        let now = table(vec![row(1, "0xAA", At::Reading, (0, 0, 0)), row(5, "0xbb", At::Reading, (0, 1, 0)), row(1, "0xdd", At::Reading, (0, 2, 0))], &[1, 5], &[]).over(&was);
        let seen: Vec<(&str, bool)> = now.rows.iter().map(|r| (r.instance.as_str(), matches!(r.at, At::Reading))).collect();
        assert_eq!(seen, [("0xaa", false), ("0xbb", true), ("0xdd", true), ("0xcc", false)], "victim: one whose table falls back to grey each time it is read again");
        assert_eq!(now.read.reading, [5]);
        let lost = table(vec![row(1, "0xaa", At::Reading, (0, 0, 0))], &[1], &[]).over(&table(vec![row(1, "0xaa", At::Unread("x".into()), (0, 0, 0))], &[], &[1]));
        assert_eq!((lost.read.unread.len(), lost.read.reading.len(), lost.whole()), (1, 0, false), "what was not read is still said not to be while it is asked again");
    }

    #[test]
    fn a_table_is_whole_only_when_every_chain_and_every_contract_was_read() {
        assert!(table(vec![row(1, "0xaa", over(), (0, 0, 0))], &[], &[]).whole());
        assert!(!table(vec![], &[1], &[]).whole() && !table(vec![], &[], &[1]).whole() && !table(vec![row(1, "0xaa", At::Reading, (0, 0, 0))], &[], &[]).whole());
    }

    #[test]
    fn a_chain_that_breaks_off_touches_only_its_own_rows_and_keeps_the_ends_it_knew() {
        let mut t = table(vec![row(1, "0xaa", At::Reading, (0, 0, 0)), row(5, "0xbb", At::Reading, (0, 1, 0)), row(5, "0xcc", over(), (0, 2, 0))], &[1, 5], &[]);
        t.lands(5, Err("E_CHAIN_UNREAD".into()));
        assert!(matches!((&t.rows[0].at, &t.rows[1].at, &t.rows[2].at), (At::Reading, At::Unread(_), At::Ended(_))));
        assert_eq!((t.read.reading.clone(), t.read.unread.len()), (vec![1], 1));
        t.lands(1, Ok((RowsOf { rows: vec![row(1, "0xaa", over(), (0, 0, 0)), row(1, "0xee", over(), (1, 0, 0))], ..RowsOf::default() }, None)));
        assert_eq!((t.rows.len(), t.read.reading.len(), t.whole()), (4, 0, false));
        let mut two = table(vec![], &[1, 5], &[]);
        two.lands(5, Err("x".into()));
        two.lands(1, Err("x".into()));
        assert_eq!(two.read.unread.iter().map(|(c, _)| *c).collect::<Vec<_>>(), [1, 5], "whichever gave up first, they are named in one order");
    }

    fn due(chain: u64, instance: &str, by: u64) -> Due {
        let none = miknah_terms::u256::U256::ZERO;
        Due { chain, instance: instance.into(), title: String::new(), token: String::new(), serving: String::new(), row: pay::Row { n: 0, due: by, dues: none, standby: none, total: none }, overdue: false, waits: false, beat: 0 }
    }

    #[test]
    fn what_is_due_stays_in_the_order_of_its_dates_whichever_chain_answers_first_and_stays_while_it_is_read_again() {
        let of = |d: Vec<Due>| Ok((DuesOf { open: d, paid: Vec::new() }, None));
        let seen = |d: &Dues| d.open.iter().map(|x| x.instance.clone()).collect::<Vec<_>>();
        let mut d = Dues { read: reads(&[1, 5], &[]), ..Dues::default() };
        d.lands(5, of(vec![due(5, "0xbb", 20), due(5, "0xdd", 10)]));
        assert_eq!((seen(&d), d.read.whole()), (vec!["0xdd".into(), "0xbb".into()], false));
        d.lands(1, of(vec![due(1, "0xaa", 10)]));
        assert_eq!((seen(&d), d.read.whole()), (vec!["0xaa".into(), "0xdd".into(), "0xbb".into()], true), "of one day, the chain set first comes first");
        let mut again = Dues { read: reads(&[1, 5], &[]), ..Dues::default() };
        again.lands(1, of(Vec::new()));
        let shown = again.over(&d);
        assert_eq!((seen(&shown), shown.read.reading.len()), (vec!["0xdd".into(), "0xbb".into()], 0), "victim: one who paid on a fast chain and still sees it due, or whose other dues vanish meanwhile");
        let mut lost = Dues { read: reads(&[1, 5], &[]), ..Dues::default() };
        lost.lands(5, Err("x".into()));
        assert_eq!((lost.read.reading.clone(), lost.read.unread.len()), (vec![1], 1));
    }
}
