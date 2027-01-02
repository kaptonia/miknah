use std::time::Duration;

use miknah_activate::steps;
use miknah_contracts::record::{self, Records};
use miknah_contracts::{detail, ended, table};
use miknah_watch::clock::{self, Clock};
use miknah_chain::{action, view, Net};
use miknah_file::read::{Document, Kind as Sort};
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_literals::misuse::lang;
use miknah_scan::panel::OnBook;
use miknah_scan::scan::{self, Moment};
use miknah_standard::abi::Val;
use miknah_standard::chain::{Asked, Live, Standing};
use miknah_standard::consent::slot_that_stands;
use miknah_standard::gate::{Act, Name};
use miknah_standard::order::{b32_of, bytes_of, hex_of, Deal, Init};
use miknah_standard::run::Rehearsal;
use miknah_standard::state::{self, state, Then, Turn, Word};
use miknah_standard::{ladder, named, periods, run};
use miknah_store::record::Kind;
use miknah_terms::derive::Party;
use miknah_terms::doc::Who;

use crate::answer::{count, ok, s};
use crate::book::{self, Contract, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{One, Sending, Sent, Then as After, Told};
use crate::shared::Flags;

pub fn verb_of(n: Name) -> &'static [&'static str] {
    match n {
        Name::Pay => &["pay"],
        Name::Credit => &["contract-credit"],
        Name::ClaimOnce => &["contract-claim-once"],
        Name::RespondPay => &["claim-pay"],
        Name::Contest => &["claim-contest"],
        Name::FollowUp => &["claim-follow"],
        Name::Settle => &["settle-offer", "settle"],
        Name::AdvanceClaim => &["claim-advance"],
        Name::Advance => &["advance"],
        Name::Redraw => &["redraw"],
        Name::FileClaim => &["claim-file"],
        Name::Terminate => &["terminate"],
        Name::Release => &["release"],
        Name::Sweep => &["sweep"],
        Name::Commit => &["commit"],
        Name::Register => &["amend-register"],
        Name::Deploy | Name::Init => &["contract-activate"],
        Name::Consent | Name::AcceptFunding => &[],
    }
}

pub fn then_row(t: Then) -> Out {
    let mut m = vec![("does", s(t.word()))];
    let of = |claim: u64| ("claim", Out::N(claim + 1));
    match t {
        Then::Executes { claim, rung } | Then::Defaults { claim, rung } => m.extend([of(claim), ("rung", Out::N(rung))]),
        Then::Lapses { claim } => m.push(of(claim)),
        _ => {}
    }
    Out::O(m)
}

fn turn_row(t: &Turn, then: Option<Then>) -> Out {
    let acts = t.acts.iter().flat_map(|a| verb_of(*a)).copied();
    let mut m = vec![("acts", crate::answer::strs(acts)), ("until", t.until.map_or(Out::Null, Out::N)), ("who", s(t.who.word()))];
    m.extend(then.map(|x| ("then", then_row(x))));
    Out::O(m)
}

fn clock_rows(d: &Deal, l: &Live, block_ms: u64) -> Out {
    let row = |c: Clock| {
        let mut m = vec![("at", Out::N(c.at)), ("kind", s(c.kind.word()))];
        m.extend(c.kind.nth().map(|n| ("n", Out::N(n + 1))));
        m.extend(c.block.map(|b| ("block", Out::N(b))));
        Out::O(m)
    };
    Out::A(clock::of(d, l, block_ms).into_iter().map(row).collect())
}

pub fn keys_of(o: &Opening, p: Party) -> R<Vec<String>> {
    Ok(scan::record_keys(&o.net, &detail::parties(&o.contract.deal, &o.live, p), o.at)?)
}

pub fn records_of(o: &mut Opening) -> R<Records> {
    let events = o.events()?.to_vec();
    let known: Vec<String> = Party::ALL.into_iter().map(|p| keys_of(o, p)).collect::<R<Vec<_>>>()?.concat();
    Ok(record::of(&o.live, &known, &events, |b| crate::standing::stamped(&o.net, b)))
}

fn record_rows(r: &Records) -> Out {
    let row = |x: &record::Line| {
        let mut m = vec![("also", crate::answer::strs(x.also.iter().map(record::Name::word))), ("at", x.at.map_or(Out::Null, Out::N)), ("block", x.block.map_or(Out::Null, Out::N)), ("kind", s(x.name.word())), ("tx", x.tx.as_ref().map_or(Out::Null, s))];
        let nth = |v: &[u64], first: u64| Out::A(v.iter().map(|n| Out::N(n + first)).collect());
        m.extend(match &x.name {
            record::Name::Paid { periods, .. } => Some(("n", nth(periods, 1))),
            record::Name::Registered(v) => Some(("n", nth(v, 0))),
            record::Name::Filed(v) | record::Name::Contested(v) | record::Name::FollowedUp(v) => Some(("n", nth(v, 1))),
            _ => None,
        });
        Out::O(m)
    };
    Out::A(r.lines.iter().map(row).collect())
}

fn status_row(l: &Live) -> Out {
    let x = &l.status;
    Out::O(vec![
        ("claims", Out::N(x.claims)),
        ("drawBlock", Out::N(x.draw_block)),
        ("drawDeadline", Out::N(x.draw_deadline)),
        ("lastPeriod", if x.last_set { Out::N(x.last_period + 1) } else { Out::Null }),
        ("noJudge", Out::B(x.no_judge)),
        ("openClaims", Out::N(x.open_claims)),
        ("paidThrough", Out::N(x.paid_through)),
        ("pendingDraw", Out::B(x.pending_draw)),
        ("phase", Out::N(x.phase)),
        ("seats", Out::N(x.seats)),
        ("settledThrough", Out::N(x.settled)),
        ("standing", Out::N(x.standing)),
        ("startedAt", Out::N(x.t0)),
        ("stopsAt", if x.last_set { Out::N(x.t_stop) } else { Out::Null }),
        ("terminal", Out::N(x.terminal)),
    ])
}

pub fn period_rows(d: &Deal, l: &Live, events: &[Moment]) -> Out {
    let logs: Vec<_> = events.iter().map(|m| &m.log).collect();
    let row = |p: periods::Period| {
        let mut m = vec![("dueAt", Out::N(p.due_at)), ("dues", s(p.dues.to_dec())), ("n", Out::N(p.n)), ("period", Out::N(p.n + 1)), ("standby", p.standby.map_or(Out::Null, |x| s(x.to_dec()))), ("starts", Out::N(p.starts)), ("state", s(p.word.word()))];
        m.extend(p.short.map(|x| ("short", s(x.to_dec()))));
        if let Some(by) = p.by.and_then(|i| events.get(i)) {
            m.extend([("block", Out::N(by.block)), ("tx", s(&by.tx))]);
        }
        Out::O(m)
    };
    Out::A(periods::of(d, l, &logs).into_iter().map(row).collect())
}

fn escrow_row(l: &Live) -> Out {
    let e = &l.escrow;
    Out::O(vec![
        ("bond", s(e.bond.to_dec())),
        ("deposit", s(e.deposit.to_dec())),
        ("locked", s(e.locked.to_dec())),
        ("onceHeld", s(e.once_held.to_dec())),
        ("payingRow", s(e.row_paying.to_dec())),
        ("reserve", s(e.reserve.to_dec())),
        ("servingRow", s(e.row_serving.to_dec())),
        ("spare", s(l.spare().to_dec())),
        ("standbyHeld", s(e.standby_held.to_dec())),
        ("unpaid", s(e.unpaid.to_dec())),
    ])
}

fn judge_row(d: &Deal, l: &Live) -> Out {
    let standing = l.standing_seat();
    let mut m = vec![("state", s(miknah_watch::seat::at(l).word())), ("address", standing.map_or(Out::Null, |x| s(&x.judge))), ("seat", if l.status.standing == 0 { Out::Null } else { Out::N(l.status.standing) })];
    if let Some(x) = standing.filter(|x| x.accepted == 0) {
        m.push(("until", Out::N(x.window_end)));
    }
    if d.by_guild() {
        m.push(("guild", s(&d.picked().guild)));
    }
    let absent = l.types.iter().enumerate().map(|(i, t)| Out::O(vec![("rung", Out::N(t.no_judge_rung)), ("type", Out::N(i as u64 + 1))]));
    m.push(("withoutJudge", Out::A(absent.collect())));
    Out::O(m)
}

fn release_row(l: &Live, offered: bool) -> Out {
    let from = if l.status.last_set { Out::N(state::release_from(l, l.status.t_stop)) } else { Out::Null };
    Out::O(vec![("due", Out::B(state::releasable(l))), ("from", from), ("offered", Out::B(offered))])
}

fn val_out(v: &Val) -> Out {
    match v {
        Val::Addr(a) => s(hex_of(a)),
        Val::Bool(b) => Out::B(*b),
        Val::B32(w) => s(hex_of(w)),
        Val::Bytes(b) => s(hex_of(b)),
        Val::Str(x) => s(x),
        Val::U256(w) => match v.small() {
            Ok(n) if n <= miknah_store::doc::INT_MAX => Out::N(n),
            _ => s(miknah_terms::u256::U256::from_be(w).to_dec()),
        },
        Val::Arr(a) | Val::Tuple(a) => Out::A(a.iter().map(val_out).collect()),
    }
}

fn history_rows(events: &[Moment]) -> Out {
    Out::A(events.iter().map(|m| Out::O(vec![("args", Out::A(m.log.args.iter().map(val_out).collect())), ("block", Out::N(m.block)), ("kind", s(m.log.name)), ("tx", s(&m.tx))])).collect())
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = match book::asked(c) {
        Ok(o) => o,
        Err(e) if e.name() == "E_CONTRACT_PENDING" && e.extra().iter().any(|(k, _)| *k == book::PENDING) => return pending(c, f, e),
        Err(e) => return Err(e),
    };
    let events = o.events()?.to_vec();
    let (d, l) = (o.contract.deal.clone(), o.live.clone());
    let (word, turn) = state(&d, &l, c.party);
    let mut m = o.triple();
    let records = records_of(&mut o)?;
    let proposals = crate::company::on_contract(c, &mut o)?;
    m.extend((!proposals.is_empty()).then(|| ("proposals", Out::A(proposals.iter().map(crate::company::kept_row).collect()))));
    m.extend([
        ("clocks", clock_rows(&d, &l, o.net.block_ms())),
        ("elsewhere", count(records.elsewhere)),
        ("records", record_rows(&records)),
        ("agreement", s(l.agreement.word())),
        ("amendments", crate::amends::rows(c, &mut o)?),
        ("claims", crate::claims::rows(&d, &l, None)),
        ("escrow", escrow_row(&l)),
        ("history", history_rows(&events)),
        ("judge", judge_row(&d, &l)),
        ("number", s(book::number_of(o.contract.chain, &d.instance))),
        ("paying", s(&l.paying)),
        ("periods", period_rows(&d, &l, &events)),
        ("release", release_row(&l, crate::standing::offered(c, &o)?.is_some())),
        ("serving", s(&l.serving)),
        ("state", s(word.word())),
        ("status", status_row(&l)),
        ("turn", turn_row(&turn, state::then(&d, &l, word))),
    ]);
    match &o.contract.pack {
        Some(p) => {
            m.extend(book::facts(&p.payload));
            m.extend(book::with_words(c, book::author(c, &p.payload.terms.terms_hash)?, &p.payload));
        }
        None => m.extend(book::facts_without_words(&d)),
    }
    m.extend(k7::explorer_of(o.contract.chain, &d.instance).map(|x| ("explorer", s(x))));
    m.extend(c.nodes_said(&o.net)?);
    if f.on("--units-text") {
        let dec = c.decimals(o.contract.chain, &d.offer().token)?;
        m.extend([("amountDecimals", Out::N(u64::from(dec))), ("amountText", s(miknah_literals::units::units_text(&l.head.dues.to_dec(), dec, false)))]);
    }
    Ok(ok(m))
}

fn pending(c: &Ctx, f: &Flags, e: Fault) -> R<Out> {
    let (chain, at) = (c.asked_chain.unwrap_or(0), f.need("--contract")?.to_ascii_lowercase());
    let k = book::all_kept(c)?.into_iter().find(|k| k.chain == chain && k.instance == at).ok_or_else(|| e.clone())?;
    let mut m = book::triple(k.chain, &k.deal);
    m.extend(e.extra().into_iter().filter(|(k, _)| *k == book::PENDING));
    m.extend([("state", s(book::PENDING)), ("status", Out::Null), ("turn", Out::Null)]);
    if let Some(p) = &k.pack {
        m.extend(book::facts(&p.payload));
        m.extend(book::with_words(c, book::author(c, &p.payload.terms.terms_hash)?, &p.payload));
    }
    Ok(ok(m))
}

fn list_row(c: &Ctx, k: &Contract, o: Option<&Opening>, word: Option<Word>, turn: Option<&Turn>, names: &[miknah_addrbook::Entry]) -> R<Rows> {
    let (serving, paying) = match o {
        Some(o) => (&o.live.serving, &o.live.paying),
        None => (&k.deal.offer().serving_key, &k.deal.terms.paying_key),
    };
    let other = table::other_of(serving, paying, c.party);
    let mut m = book::triple(k.chain, &k.deal);
    let then = o.zip(word).and_then(|(o, w)| state::then(&o.contract.deal, &o.live, w));
    m.extend([
        ("deadline", o.and_then(|o| table::deadline(&o.contract.deal, &o.live, o.net.block_ms())).map_or(Out::Null, Out::N)),
        ("next", turn.and_then(|t| t.until).map_or(Out::Null, Out::N)),
        ("number", s(book::number_of(k.chain, &k.instance))),
        ("other", s(other)),
        ("state", word.map_or(Out::Null, |w| s(w.word()))),
        ("turn", turn.map_or(Out::Null, |t| turn_row(t, then))),
    ]);
    m.extend(label_row(names, other));
    m.extend(k7::explorer_of(k.chain, &k.instance).map(|x| ("explorer", s(x))));
    m.extend(title_row(c, Some(k), &k.deal.offer().terms_hash)?);
    Ok(m)
}

fn label_row(names: &[miknah_addrbook::Entry], other: &str) -> Option<(&'static str, Out)> {
    miknah_addrbook::named(names, other).map(|e| ("label", s(&e.label)))
}

fn title_row(c: &Ctx, k: Option<&Contract>, terms_hash: &[u8; 32]) -> R<Rows> {
    Ok(match book::title_held(c, k, terms_hash)? {
        Some(title) => crate::theirs::said(c.party, book::author(c, terms_hash)?, vec![("title", s(title))]),
        None => vec![("title", Out::Null)],
    })
}

fn ended_row(c: &Ctx, chain: u64, instance: &str, e: &ended::End, k: Option<&Contract>, names: &[miknah_addrbook::Entry]) -> R<Rows> {
    let other = table::other_of(&e.serving, &e.paying, c.party);
    let over = Turn { who: miknah_standard::state::Who::None, acts: Vec::new(), until: None };
    let mut m = vec![
        ("chainId", Out::N(chain)),
        ("contractId", s(&e.contract_id)),
        ("deadline", Out::Null),
        ("instance", s(instance)),
        ("next", Out::Null),
        ("number", s(book::number_of(chain, instance))),
        ("other", s(other)),
        ("state", s(e.word().word())),
        ("turn", turn_row(&over, None)),
    ];
    m.extend(label_row(names, other));
    m.extend(k7::explorer_of(chain, instance).map(|x| ("explorer", s(x))));
    m.extend(title_row(c, k, &miknah_standard::order::b32_of("条款", &e.terms_hash)?)?);
    Ok(m)
}

pub struct Found {
    pub contracts: Vec<(u64, scan::Opened)>,
    pub foreign: u64,
    pub unscanned: Vec<(u64, String)>,
    pub not_found: Vec<u64>,
}

pub fn found(nets: &[Net], party: Party, keys: &[String], known: &[(u64, String)]) -> R<Found> {
    let got = scan::discover(nets, party, keys, known);
    let mut unscanned: Vec<(u64, String)> = got.unscanned.iter().map(|(ch, f)| (*ch, f.name())).collect();
    unscanned.extend(got.not_found.iter().map(|ch| (*ch, "E_CHAIN_UNREAD".to_string())));
    Ok(Found { contracts: got.contracts, foreign: got.foreign, unscanned, not_found: got.not_found })
}

#[derive(Clone)]
pub struct Owned {
    pub chain: u64,
    pub instance: String,
    pub serving: String,
    pub paying: String,
    pub terms_hash: Option<[u8; 32]>,
    pub kept: Option<Contract>,
}

pub(crate) fn ended_of(e: &ended::End, party: Party, keys: &[String]) -> bool {
    keys.iter().any(|k| k.eq_ignore_ascii_case(if party == Party::Serving { &e.serving } else { &e.paying }))
}

impl Owned {
    pub(crate) fn held(k: Contract) -> Owned {
        let o = k.deal.offer();
        Owned { chain: k.chain, instance: k.instance.clone(), serving: o.serving_key.clone(), paying: k.deal.terms.paying_key.clone(), terms_hash: Some(o.terms_hash), kept: Some(k) }
    }

    pub(crate) fn ended(chain: u64, instance: &str, e: &ended::End) -> Owned {
        Owned { chain, instance: instance.to_string(), serving: e.serving.clone(), paying: e.paying.clone(), terms_hash: None, kept: None }
    }

    pub fn other(&self, me: Party) -> &str {
        table::other_of(&self.serving, &self.paying, me)
    }
}

pub struct Mine {
    pub rows: Vec<Owned>,
    pub foreign: u64,
    pub unscanned: Vec<(u64, String)>,
    pub not_found: Vec<u64>,
}

pub(crate) fn owned(c: &Ctx, nets: &[Net], party: Party, held: Vec<Contract>, over: &ended::Record) -> R<Mine> {
    let known: Vec<(u64, String)> = held.iter().map(|k| (k.chain, k.instance.clone())).collect();
    let mut got = Found { contracts: Vec::new(), foreign: 0, unscanned: Vec::new(), not_found: Vec::new() };
    for net in nets {
        let one = found(std::slice::from_ref(net), party, &c.keys_on(net.chain())?, &known)?;
        got.foreign += one.foreign;
        got.contracts.extend(one.contracts);
        got.unscanned.extend(one.unscanned);
        got.not_found.extend(one.not_found);
    }
    let mut rows: Vec<Owned> = Vec::new();
    let mut add = |x: Owned| {
        if !rows.iter().any(|r| r.chain == x.chain && r.instance.eq_ignore_ascii_case(&x.instance)) {
            rows.push(x);
        }
    };
    for k in held {
        add(Owned::held(k));
    }
    for (chain, o) in got.contracts.into_iter() {
        add(Owned { chain, instance: o.instance, serving: o.serving, paying: o.paying, terms_hash: Some(o.terms_hash), kept: None });
    }
    for ((chain, instance), e) in over.iter().filter(|((ch, _), _)| nets.iter().any(|n| n.chain() == *ch)) {
        if ended_of(e, party, &c.keys_on(*chain)?) {
            add(Owned::ended(*chain, instance, e));
        }
    }
    Ok(Mine { rows, foreign: got.foreign, unscanned: got.unscanned, not_found: got.not_found })
}

pub fn owned_on(c: &Ctx, net: &Net) -> R<Mine> {
    let nets = std::slice::from_ref(net);
    let held = book::all_kept(c)?.into_iter().filter(|k| k.chain == net.chain()).collect();
    owned(c, nets, c.party, held, &kept_ended(c, nets, ended::known)?)
}

pub fn unscanned_row(rows: &[(u64, String)]) -> Out {
    let mut once: Vec<&(u64, String)> = Vec::new();
    rows.iter().for_each(|r| if !once.contains(&r) { once.push(r) });
    Out::A(once.into_iter().map(|(ch, why)| Out::O(vec![("chainId", Out::N(*ch)), ("why", s(why))])).collect())
}

pub struct Openings {
    pub rows: Vec<(Owned, Option<R<Opening>>)>,
    pub foreign: u64,
    pub unscanned: Vec<(u64, String)>,
    pub ended: ended::Record,
    pub nets: Vec<Net>,
}

impl Openings {
    pub fn end_of(&self, chain: u64, instance: &str) -> Option<&ended::End> {
        self.ended.get(&(chain, instance.to_ascii_lowercase()))
    }
}

pub fn kept_ended<X>(c: &Ctx, nets: &[Net], run: impl FnOnce() -> X) -> R<X> {
    Ok(miknah_chain::act::entry(c.chain_home()?, nets, run))
}

pub fn ended_with(o: &mut Opening, past: &std::sync::Arc<ended::Past>) -> Option<ended::End> {
    if o.live.status.phase != 3 {
        return None;
    }
    let closed = o.events().ok()?.iter().rev().find(|m| m.log.name == "Closed").map(|m| m.block);
    let at = closed.and_then(|b| crate::standing::stamped(&o.net, b));
    ended::of(&o.live, &hex_of(&o.contract.deal.id), &hex_of(&o.contract.deal.offer().terms_hash), at, past)
}

pub fn ended_now(o: &mut Opening) -> R<Option<ended::End>> {
    if o.live.status.phase != 3 {
        return Ok(None);
    }
    let (records, events) = (records_of(o)?, o.events()?.to_vec());
    let past = ended::Past::of(&records, &events, |b| crate::standing::stamped(&o.net, b));
    Ok(ended_with(o, &std::sync::Arc::new(past)))
}

pub struct Begun {
    pub held: Vec<Contract>,
    pub nets: Vec<Net>,
    pub unscanned: Vec<(u64, String)>,
    pub over: ended::Record,
}

pub fn begun(c: &Ctx) -> R<Begun> {
    let mut held = book::all_kept(c)?;
    let chains = match c.asked_chain {
        Some(x) => vec![x],
        None => {
            let mut all = c.home_chains()?;
            all.extend(held.iter().map(|k| k.chain));
            let mut once = std::collections::BTreeSet::new();
            all.retain(|x| once.insert(*x));
            all
        }
    };
    held.retain(|k| chains.contains(&k.chain));
    let (mut nets, mut unscanned): (Vec<Net>, Vec<(u64, String)>) = (Vec::new(), Vec::new());
    for ch in &chains {
        match c.net(*ch) {
            Ok(n) => nets.push(n),
            Err(e) if chains.len() == 1 && held.is_empty() => return Err(e),
            Err(e) => unscanned.push((*ch, e.token().to_string())),
        }
    }
    let over = kept_ended(c, &nets, ended::known)?;
    Ok(Begun { held, nets, unscanned, over })
}

pub fn opened_all(c: &Ctx, party: Party) -> R<Openings> {
    let Begun { held, nets, mut unscanned, over } = begun(c)?;
    let mut got = owned(c, &nets, party, held, &over)?;
    unscanned.append(&mut got.unscanned);
    let open = |ch: u64, at: &str| nets.iter().find(|n| n.chain() == ch).map(|n| view::height(n).map_err(Fault::from).and_then(|(b, _)| book::open_at(c, n.clone(), b, at)));
    let rows = got.rows.into_iter().map(|x| {
        let o = if over.contains_key(&(x.chain, x.instance.to_ascii_lowercase())) { None } else { open(x.chain, &x.instance) };
        (x, o)
    });
    Ok(Openings { rows: rows.collect(), foreign: got.foreign, unscanned, ended: over, nets })
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let Openings { rows: wanted, foreign, mut unscanned, ended: over, nets } = opened_all(c, c.party)?;
    let names = crate::labels::entries(c)?;
    let (mut rows, mut single, mut ends) = (Vec::new(), false, ended::Record::new());
    for (own, opened) in wanted {
        let (ch, at, k) = (own.chain, own.instance.clone(), own.kept.clone());
        let kept = over.get(&(ch, at.to_ascii_lowercase()));
        let (m, done) = match (opened, k) {
            (None, k) if kept.is_some() => (ended_row(c, ch, &at, kept.expect("kept"), k.as_ref(), &names)?, true),
            (Some(Ok(mut o)), _) => {
                ends.extend(ended_now(&mut o)?.map(|e| ((ch, at.to_ascii_lowercase()), e)));
                single |= o.live.agreement.word() == "single";
                let (word, turn) = state(&o.contract.deal, &o.live, c.party);
                (list_row(c, &o.contract, Some(&o), Some(word), Some(&turn), &names)?, table::is_done(word))
            }
            (Some(Err(e)), Some(k)) if e.name() == "E_CONTRACT_PENDING" => {
                let mut m = list_row(c, &k, None, None, None, &names)?;
                m.retain(|(k, _)| *k != "state");
                m.push(("state", s(book::PENDING)));
                (m, false)
            }
            (Some(Err(e)), None) if e.token() == book::E_CONTRACT_NONE => continue,
            (stop, k) => {
                if let Some(Err(e)) = stop {
                    if !unscanned.iter().any(|(x, _)| *x == ch) {
                        unscanned.push((ch, e.token().to_string()));
                    }
                }
                match k {
                    Some(k) => (list_row(c, &k, None, None, None, &names)?, false),
                    None => (vec![("chainId", Out::N(ch)), ("instance", s(at)), ("other", s(own.other(c.party))), ("state", Out::Null)], false),
                }
            }
        };
        if !table::on_tab(done, f.one("--tab")) {
            continue;
        }
        if let Some(q) = f.one("--q") {
            let said = String::from_utf8(miknah_literals::json::write(&Out::O(m.clone()))).unwrap_or_default();
            if !table::hit(q, &[&said]) {
                continue;
            }
        }
        rows.push(Out::O(m));
    }
    kept_ended(c, &nets, || ended::add(ends))?;
    let mut m = vec![("agreement", s(if single { "single" } else { "agreed" })), ("count", count(rows.len())), ("foreign", Out::N(foreign)), ("rows", Out::A(rows))];
    if !unscanned.is_empty() {
        m.push(("unscanned", unscanned_row(&unscanned)));
    }
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let k = match f.one("--file") {
        Some(path) => {
            let o = crate::drafts::opened(c, path, Sort::Pack)?;
            let Document::Pack(p) = &o.document else { return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word())) };
            let key = if c.party == Party::Serving { &p.payload.terms.serving_key } else { &p.receipt.paying_key };
            if !c.keys_on(p.payload.chain_id)?.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                return Err(Fault::named("E_FILE_PARTY", format!("{} {key}", c.party.name())));
            }
            let k = book::keep_pack(c, &o.bytes, &[])?;
            let mut m = book::triple(k.chain, &k.deal);
            m.extend([("amendments", Out::Null), ("rebuilt", Out::B(false))]);
            return Ok(ok(m));
        }
        None => {
            let chain = c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
            let net = c.net(chain)?;
            let at = view::height(&net)?.0;
            let instance = f.need("--contract")?.to_ascii_lowercase();
            let (k, o, _) = book::locate(c, &net, &instance, at)?;
            (net, at, k, o)
        }
    };
    let (net, at, k, o) = k;
    let built = scan::rebuild(&net, &o, at)?;
    let tx = o.tx.clone();
    let block = o.block.to_string();
    match book::pack_as_signed(&k, &built.init)? {
        Some(bytes) => {
            book::keep_pack(c, &bytes, &[("tx", &tx), ("block", &block)])?;
        }
        None => {
            let init = miknah_standard::order::encode_init(&built.init)?;
            let body = miknah_literals::json::write(&Out::O(vec![("init", s(hex_of(&init)))]));
            let (chain, cid) = (k.chain.to_string(), hex_of(&k.deal.id));
            let rows = book::fields(&[("chainId", &chain), ("contractId", &cid), ("instance", &k.instance), ("tx", &tx), ("block", &block)]);
            book::put(c, Kind::Contract, &book::contract_record(k.chain, &k.instance), &rows, &[(book::REBUILT.to_string(), body)])?;
        }
    }
    let mut m = book::triple(k.chain, &k.deal);
    m.extend([("amendments", count(built.links.len())), ("rebuilt", Out::B(true))]);
    if let Some((n, why)) = &built.broken {
        m.push(("broken", Out::O(vec![("detail", s(why.detail())), ("seq", Out::N(*n)), ("token", s(why.name()))])));
    }
    Ok(ok(m))
}

pub fn pack_bytes(o: &Opening) -> R<Vec<u8>> {
    let k = o.need_pack()?;
    Ok(match &o.opened {
        Some(opened) if k.receipt.sig.is_empty() => match scan::rebuild(&o.net, opened, o.at) {
            Ok(built) => book::pack_as_signed(&o.contract, &built.init)?,
            Err(e) => return Err(e.into()),
        },
        _ => o.contract.pack_bytes.clone(),
    }
    .unwrap_or_default())
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let k = o.need_pack()?;
    let bytes = pack_bytes(&o)?;
    let at = book::landing(c, book::author(c, &o.contract.deal.offer().terms_hash)?, f.need("--out")?, &miknah_file::names::pack(lang(), &book::title(&k.payload.document)), true)?;
    Ok(ok(at.save(&bytes)?))
}

pub fn simple(c: &Ctx, act: impl FnOnce(&Opening) -> R<Act>, nothing: &'static str, more: impl FnOnce(&Opening, &Sent) -> Rows) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let act = act(&o)?;
    let (mut m, sent) = run.single(&o.contract.deal, &act, &o.tag(), nothing, After::Done)?;
    m.extend(o.triple());
    m.extend(more(&o, &sent));
    Ok(ok(m))
}

fn credit(c: &Ctx, f: &Flags) -> R<Out> {
    let n = f.place("--period")?.ok_or_else(|| Fault::Arg("要 --period".into()))?;
    let act = |o: &Opening| Ok(miknah_term::pay::credit(&o.contract.deal, &o.live, n).0);
    simple(c, act, "E_PAY_SETTLED", |o, _| {
        let x = miknah_term::pay::credit(&o.contract.deal, &o.live, n).1;
        vec![("dues", s(x.row.dues.to_dec())), ("n", Out::N(n)), ("period", Out::N(n + 1)), ("spare", s(x.spare.to_dec())), ("standby", s(x.row.standby.to_dec())), ("total", s(x.row.total.to_dec()))]
    })
}

fn claim_once(c: &Ctx, f: &Flags) -> R<Out> {
    let i = f.place("--index")?.ok_or_else(|| Fault::Arg("要 --index".into()))?;
    simple(c, |o| Ok(miknah_term::pay::claim_once(&o.live, i).0), "E_ONCE_DONE", |o, sent| {
        let row = miknah_term::pay::claim_once(&o.live, i).1;
        let mut m = vec![("amount", row.map_or(Out::Null, |r| s(r.amount.to_dec()))), ("index", Out::N(i + 1)), ("to", row.map_or(Out::Null, |r| s(r.to.name())))];
        let kept = matches!(sent, Sent::Landed(one) if !one.seen.iter().any(|x| x.log.name == "Swept"));
        m.extend(row.filter(|_| kept).map(|r| ("owed", s(r.amount.to_dec()))));
        m
    })
}

struct Plan {
    deal: Deal,
    init: Init,
    pack: Vec<u8>,
    members: usize,
    routed: bool,
    moved: Option<(Vec<String>, Vec<String>)>,
}

fn plan(c: &Ctx, f: &Flags, run: &Sending<'_>) -> R<Plan> {
    let (r, p) = crate::offers::one(c, f.need("--id")?)?;
    let t = &p.payload.terms;
    let slot = |x: &str| bytes_of("签名", if x.is_empty() { "0x" } else { x }).map_err(Fault::from);
    let serving = p.payload.sig.as_deref().map(slot).transpose()?.unwrap_or_default();
    let (deal, paying, sig) = match c.party {
        Party::Paying => {
            if f.one("--receipt").is_some() {
                return Err(Fault::Arg("付款方自行激活,不收 --receipt".into()));
            }
            let pick = crate::offers::picked(t, f.one("--candidate"), &r)?;
            (crate::offers::deal_with(c, t, &c.party_on(t.chain_id)?, &c.fund(t.chain_id)?, pick)?, Vec::new(), String::new())
        }
        Party::Serving => {
            let given = f.one("--receipt").map(crate::loose::text_of).transpose()?.map(|t| miknah_file::texts::read(&t)).transpose()?;
            let rec = match given {
                Some(miknah_file::texts::Text::Receipt(x)) => x,
                Some(_) => return Err(Fault::named("E_TEXT_KIND", "这不是回执")),
                None => crate::offers::stored_receipt(c, &r)?.ok_or_else(|| Fault::Arg("服务方代发激活要 --receipt,或先用 receipt-paste 收下回执".into()))?,
            };
            miknah_link::receipt::bind_receipt(&p.payload, &rec)?;
            (crate::offers::deal_with(c, t, &rec.paying_key, &rec.paying_fund, rec.pick)?, slot(&rec.sig)?, rec.sig)
        }
    };
    let pack = book::paired(&p.payload, &deal.terms.paying_key, &deal.terms.paying_fund, deal.terms.pick, &sig)?;
    let (mut members, mut amanah_hashes, mut routed) = (Vec::new(), Vec::new(), false);
    if let Who::Guild(g) = &t.candidates[deal.terms.pick as usize].who {
        let at = run.at()?;
        let now = view::now(&run.net, at)?.0.timestamp;
        let e = (OnBook { net: &run.net, at }).standing(g, now)?.ok_or_else(|| Fault::down("K5", "E_POOL_NO_PANEL", "行会没有在期的名册"))?;
        amanah_hashes = e.amanah_hashes.iter().map(|h| b32_of("约法", h).map_err(Fault::from)).collect::<R<Vec<_>>>()?;
        (members, routed) = (e.members, !miknah_standard::order::is_zero(&e.router));
    }
    let count = members.len();
    let guild = &t.candidates[deal.terms.pick as usize].who;
    let moved = crate::send::field(&r, crate::offers::PANELS).filter(|_| count > 0).and_then(|kept| crate::cands::panel_moved(kept, guild.address(), &members));
    let asked = Asked { net: &run.net, at: run.at()? };
    let serving = slot_that_stands(&asked, &deal.offer().serving_key, &deal.offer_digest(), serving)?;
    let paying = slot_that_stands(&asked, &deal.terms.paying_key, &deal.contract_digest(), paying)?;
    let init = Init { terms: deal.terms.clone(), quote: deal.quote.bytes.clone(), serving, paying, members, amanah_hashes };
    Ok(Plan { deal, init, pack, members: count, routed, moved })
}

fn rehearsed(c: &Ctx, run: &Sending<'_>, deal: &Deal, act: &Act, at: u64) -> R<bool> {
    let Act::Init(init) = act else { return Ok(true) };
    let mut init = Init::clone(init);
    let digest = deal.contract_digest();
    if c.flags.sends() && c.party == Party::Paying && init.paying.is_empty() && deal.terms.paying_key.eq_ignore_ascii_case(&run.who) && !(Asked { net: &run.net, at }).consented(&deal.terms.paying_key, &digest)? {
        init.paying = bytes_of("签名", &c.rehearses(deal.chain, &digest)?)?;
    }
    let said = if c.flags.sends() { run::rehearse_by(&run.net, deal, &init, &run.who, at)? } else { run::rehearse(&run.net, deal, &init, at)? };
    match said {
        Rehearsal::Refused(r) => {
            let refused = miknah_standard::fault::Fault::Precheck { gate: miknah_standard::gate::Gate::of(r.name), refusal: r, why: "合批预演".into() };
            Err(run.told(deal, act, at, refused))
        }
        Rehearsal::Passes => Ok(true),
        Rehearsal::Skipped(_) => Ok(!c.flags.sends()),
    }
}

fn activate(c: &Ctx, f: &Flags) -> R<Out> {
    let (_, p) = crate::offers::one(c, f.need("--id")?)?;
    let run = Sending::on(c, p.payload.chain_id)?;
    let Plan { deal, init, pack, members, routed, moved } = plan(c, f, &run)?;
    let tag = vec![("contract".to_string(), book::contract_record(deal.chain, &deal.instance))];
    let act = Act::Init(Box::new(init));
    let mut m = book::triple(deal.chain, &deal);
    let (t, pick) = (&p.payload.terms, deal.terms.pick);
    m.push(("escrow", crate::templates::escrow_row(t, pick as usize)));
    let fees = crate::fees::shown(t, Some(pick));
    m.extend(fees.rows());
    let at = run.at()?;
    let asked = Asked { net: &run.net, at };
    let (by_guild, by_hand) = (deal.by_guild(), !t.candidates[pick as usize].quote.auto_accept);
    let stands = built(&asked, &deal)?;
    if stands {
        let live = miknah_standard::chain::live(&run.net, &deal, at)?;
        if live.status.phase != 0 {
            let owes = steps::Owes { draw: live.status.pending_draw, dossier: miknah_claims::outbox::seated(&live).is_some_and(|x| !x.accepted) };
            m.push(("steps", steps_row(&steps::of(&steps::At { approvals: 0, stands: true, begun: true, by_guild, by_hand, owes }))));
            if !c.flags.sends() {
                m.extend([("sent", Out::B(false)), ("state", s(state(&deal, &live, c.party).0.word())), ("why", s("合同已经激活"))]);
                return Ok(ok(m));
            }
            book::keep_pack(c, &pack, &[])?;
            return after(c, &run, &deal, f.need("--id")?, m);
        }
    }
    crate::fees::room(t, members)?;
    crate::cands::standing_still(c, t, pick, &[&deal.offer().serving_key, &deal.terms.paying_key])?;
    fees.agreed(c, None)?;
    let own = &deal.terms.paying_key;
    let votes = c.party == Party::Paying && c.company_at(t.chain_id)?.is_some_and(|co| co.eq_ignore_ascii_case(own)) && !asked.consented(own, &deal.contract_digest())?;
    if votes {
        if c.flags.sends() {
            return Err(crate::company::proposes(Some("这份合同还没有由公司登记,请先用 receipt-sign --export-proposal 导出提案")));
        }
        m.extend([("sent", Out::B(false)), ("steps", Out::A(Vec::new())), ("why", s(crate::company::E_PROPOSES))]);
        return Ok(ok(m));
    }
    let moves = run.moves(&deal, &act, at)?;
    let drawn = |p: Party| s(moves.iter().filter(|x| x.from == p).fold(miknah_terms::u256::U256::ZERO, |sum, x| ladder::plus(&sum, &x.amount)).to_dec());
    let judge = if deal.by_guild() { &deal.picked().guild } else { &deal.picked().judge };
    m.retain(|(k, _)| *k != "escrow");
    m.push(("escrow", Out::O(vec![("address", s(judge)), ("paying", drawn(Party::Paying)), ("serving", drawn(Party::Serving))])));
    m.extend(moved.map(|(added, gone)| ("panelMoved", Out::O(vec![("added", crate::answer::strs(added)), ("removed", crate::answer::strs(gone))]))));
    let mut needs = run.needs_for(&deal, &act, &moves, at)?;
    if !t.candidates[pick as usize].quote.direct() {
        let room = crate::offers::room_at(&asked, t, pick, c.party)?;
        let own = moves.iter().filter(|x| x.from == c.party).fold(miknah_terms::u256::U256::ZERO, |sum, x| ladder::plus(&sum, &x.amount));
        for n in needs.iter_mut().filter(|n| moves.iter().any(|x| x.from == c.party && x.fund.eq_ignore_ascii_case(&n.fund))) {
            n.room = room;
        }
        m.push(("priced", Out::O(vec![("atMost", s(ladder::plus(&own, &room).to_dec())), ("now", s(own.to_dec()))])));
    }
    let approvals = run.allowed(&deal.offer().token, &needs)?;
    let mut tried = true;
    if approvals.is_empty() {
        tried = rehearsed(c, &run, &deal, &act, at)?;
    }
    let todo = steps::of(&steps::At { approvals: approvals.len(), stands, begun: false, by_guild, by_hand, owes: steps::Owes::default() });
    m.push(("steps", steps_row(&todo)));
    if !c.flags.sends() {
        let work = crate::fees::Work::Activation { steps: &todo, size: crate::fees::size_of(t, members, routed) };
        let fund = if c.party == Party::Serving { &deal.offer().serving_fund } else { &deal.terms.paying_fund };
        m.extend(crate::fees::purse(&run, &deal.offer().token, fund, &work, at)?);
        let mut calls: Vec<Out> = approvals.iter().map(|(a, _)| crate::send::called(&hex_of(&a.to), &a.data)).collect();
        if !stands {
            calls.push(crate::send::called(&Act::Deploy.to(&deal), &Act::Deploy.data(&deal)?));
        }
        calls.push(crate::send::called(&act.to(&deal), &act.data(&deal)?));
        m.extend([("calls", Out::A(calls)), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    let left = run.leaves(&needs);
    if !approvals.is_empty() {
        run.approve(&approvals, &tag, After::More)?;
        match run.at().and_then(|at| rehearsed(c, &run, &deal, &act, at)) {
            Ok(was) => tried = was,
            Err(e) => {
                run.tidy(&deal.offer().token, &left, &tag);
                return Err(e);
            }
        }
    }
    book::keep_pack(c, &pack, &[])?;
    if !stands {
        match run.act(&deal, &Act::Deploy, &tag, After::More).and_then(landed) {
            Err(e) if !run.at().and_then(|at| built(&Asked { net: &run.net, at }, &deal)).unwrap_or(false) => {
                run.tidy(&deal.offer().token, &left, &tag);
                return Err(e);
            }
            _ => {}
        }
    }
    let one = run.act(&deal, &act, &tag, if left.is_empty() { After::Done } else { After::More }).and_then(landed);
    run.tidy(&deal.offer().token, &left, &tag);
    let untried: Rows = if tried || stands { Vec::new() } else { vec![("rehearsed", Out::B(false))] };
    let one = one.map_err(|e| if untried.is_empty() { e } else { e.with(untried.clone()) })?;
    m.extend(untried);
    let block = one.block.map(|b| b.to_string());
    book::change(c, Kind::Contract, &book::contract_record(deal.chain, &deal.instance), &[("tx", Some(&one.tx)), ("block", block.as_deref())])?;
    if c.party == Party::Serving && one.block.is_some() {
        book::change(c, Kind::Offer, f.need("--id")?, &[(crate::offers::ACTIVATED, Some("true"))])?;
    }
    after(c, &run, &deal, f.need("--id")?, m)
}

fn built(asked: &Asked<'_>, deal: &Deal) -> R<bool> {
    Ok(asked.standing(&deal.instance)? == Standing::Ours)
}

fn steps_row(all: &[(steps::Step, bool)]) -> Out {
    Out::A(all.iter().map(|(x, done)| Out::O(vec![("done", Out::B(*done)), ("step", s(x.word()))])).collect())
}

fn landed(t: Told) -> R<One> {
    match t {
        Told::Landed(one) | Told::Out(one) => Ok(one),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::State(says.to_string())),
    }
}

const BEATS: u32 = 40;
const BEAT: Duration = Duration::from_millis(500);

pub fn past_block(net: &Net, block: u64) -> R<u64> {
    let mut at = view::height(net)?.0;
    for _ in 0..BEATS {
        if at > block {
            return Ok(at);
        }
        at = action::after_a_beat(BEAT, || view::height(net))?.0;
    }
    Err(Fault::down("A1", "E_DRAW_BLOCK", format!("第 {} 块还没有出,抽签要等它", block + 1)))
}

fn after(c: &Ctx, run: &Sending<'_>, deal: &Deal, id: &str, mut m: Rows) -> R<Out> {
    let now = || run.at().and_then(|at| Ok(miknah_standard::chain::live(&run.net, deal, at)?));
    let halted = |mut m: Rows, e: Fault| {
        if c.sent.borrow().is_empty() {
            return Err(e);
        }
        let next = format!("{}-contract-activate --id {id} --send true", c.party.name());
        m.extend([("next", s(next)), ("sent", Out::B(true)), ("txs", run.txs()), ("undone", s("after"))]);
        Ok(crate::answer::undone(&[("after".to_string(), e)], m))
    };
    let mut live = match now() {
        Ok(l) => l,
        Err(e) => return halted(m, e),
    };
    let mut redrawn = Vec::new();
    if live.status.pending_draw {
        redrawn = match crate::bench::draw(run, deal, &live) {
            Ok(rows) => rows.into_iter().filter(|(k, _)| matches!(*k, "sent" | "state")).collect(),
            Err(e) => vec![("sent", Out::B(false)), ("why", s(e.token()))],
        };
        live = match now() {
            Ok(l) => l,
            Err(e) => return halted(m, e),
        };
    }
    if live.status.phase != 0 && !live.status.pending_draw {
        m.extend(delivered(run, &deal.instance).map(|x| ("outbox", x)));
    }
    let word = if live.status.phase == 0 { book::PENDING } else { state(deal, &live, c.party).0.word() };
    let sent = !c.sent.borrow().is_empty();
    m.extend([("sent", Out::B(sent)), ("state", s(word)), ("txs", run.txs())]);
    if !sent {
        m.push(("already", Out::B(true)));
    }
    if redrawn.iter().any(|(k, _)| matches!(*k, "state" | "why")) {
        m.push(("redraw", Out::O(redrawn)));
    }
    Ok(ok(m))
}

pub fn delivered(run: &Sending<'_>, instance: &str) -> Option<Out> {
    let got = run.at().and_then(|at| book::open_at(run.c, run.net.clone(), at, instance)).and_then(|mut o| crate::evidence::after_activation(run, &mut o));
    got.unwrap_or_else(|e| Some(crate::evidence::unsent_row(&e)))
}

pub fn need_begun(l: &Live) -> R<()> {
    named::standing(l).map_or(Ok(()), |t| Err(Fault::down("A1", t.name, t.why)))
}

pub fn need_books(l: &Live) -> R<()> {
    if l.status.phase == 3 { Ok(()) } else { need_begun(l) }
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "contract-activate" => activate(c, f),
        "contract-list" => list(c, f),
        "contract-show" => show(c, f),
        "contract-import" => import(c, f),
        "contract-export" => export(c, f),
        "contract-credit" => credit(c, f),
        "contract-claim-once" => claim_once(c, f),
        "pay" => crate::bench::pay(c, f),
        _ => return None,
    })
}

pub fn title_of(c: &Contract) -> String {
    c.pack.as_ref().map(|p| book::title(&p.payload.document)).unwrap_or_default()
}

