use std::collections::BTreeMap;
use std::sync::Arc;

use miknah_claims::outbox::At as Post;
use miknah_contracts::table::{At, Row};
use miknah_home::facts::{Case, Draft, Facts, Got, Leg, More, Move, Package, Reg, Renew, Sent, Taken};
use miknah_home::notes::{self, Mark, Note};
use miknah_literals::json::Out;
use miknah_standard::offered::Word as Offered;
use miknah_store::record::Kind;
use miknah_terms::derive::Party;

use crate::answer::{ok, s};
use crate::book;
use crate::consents::{self, Seen};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::offers;
use crate::post::evidence::Placed;
use crate::renew::Cause;
use crate::send::{self, field};
use crate::shared::Flags;
use crate::standing::Table;

pub const E_NOTE_KEEPS: &str = "E_NOTE_KEEPS";

const KEY: &str = "key";
const DONE: &str = "handled";
const RUNG: &str = "rung";

#[derive(Clone)]
pub struct Sources<'a> {
    pub party: Party,
    pub address: &'a str,
    pub wall: u64,
    pub table: &'a Table,
    pub last: &'a BTreeMap<u64, Arc<Table>>,
    pub regs: Vec<&'a Seen>,
    pub regs_unread: Vec<(u64, String)>,
    pub offers: &'a [offers::Seen],
    pub drafts: &'a [Draft],
    pub placed: &'a [Placed],
    pub moves: Vec<Move>,
    pub sent: Vec<Sent>,
    pub backed_up: bool,
}

fn case<'a>(t: &'a Table, r: &'a Row, placed: &[Placed], wall: u64) -> Option<Case<'a>> {
    let key = (r.chain, r.instance.to_ascii_lowercase());
    let packed = |more: &More| {
        let mine = placed.iter().filter(|p| p.chain == r.chain && p.instance.eq_ignore_ascii_case(&r.instance) && matches!(p.at, Post::Stuck(_) | Post::NoKey(_)));
        mine.map(|p| Package { manifest: p.manifest.clone(), dossier: more.dossiers.iter().any(|m| m.eq_ignore_ascii_case(&p.manifest)), at: p.at }).collect()
    };
    let now = t.now_on(r.chain).unwrap_or(wall);
    let (stands, more) = match &r.at {
        At::Stands(x) => (Some((&x.deal, x.read.live(&x.live))), t.more.get(&key).cloned().unwrap_or_default()),
        At::Ended(e) => (None, Arc::new(More { past: e.past.clone(), ..More::default() })),
        At::Pending | At::Reading | At::Unread(_) => return None,
    };
    let packages = packed(&more);
    Some(Case { chain: r.chain, contract: &r.instance, title: r.title.as_deref().unwrap_or_default(), token: &r.token, now, stands, more, packages })
}

fn renews(all: &[offers::Seen]) -> (Vec<Renew>, Vec<Renew>) {
    let mut out = (Vec::new(), Vec::new());
    let mut add = |auto: bool, w: &Cause, expiry: u64| {
        let to: &mut Vec<(Cause, Renew)> = if auto { &mut out.1 } else { &mut out.0 };
        match to.iter_mut().find(|(c, _)| c.is(w)) {
            Some((_, r)) => (r.count, r.first_expiry) = (r.count + 1, r.first_expiry.min(expiry)),
            None => to.push((w.clone(), Renew { why: w.why.word().to_string(), address: w.address.clone(), guild: w.guild, count: 1, first_expiry: expiry })),
        }
    };
    for x in all {
        let mut once: Vec<&Cause> = Vec::new();
        for w in &x.causes {
            if !once.iter().any(|c| w.is(c)) {
                once.push(w);
                add(false, w, x.expiry);
            }
        }
        if let Some(w) = &x.auto_unsaved {
            add(true, w, x.expiry);
        }
    }
    let plain = |v: Vec<(Cause, Renew)>| v.into_iter().map(|(_, r)| r).collect();
    (plain(out.0), plain(out.1))
}

fn taken(t: &Table, all: &[offers::Seen]) -> Vec<Taken> {
    let one = |x: &offers::Seen| {
        let r = t.rows.iter().find(|r| r.chain == x.chain && matches!(&r.at, At::Stands(s) if s.deal.offer().terms_hash == x.terms_hash))?;
        Some(Taken { chain: x.chain, id: x.id.clone(), title: x.title.clone(), contract: r.instance.clone(), by: r.other.clone() })
    };
    all.iter().filter(|x| x.word == Some(Offered::Taken)).filter_map(one).collect()
}

pub fn facts<'a>(x: &Sources<'a>) -> Facts<'a> {
    let t = x.table;
    let mut f = Facts::none(x.party, x.address, t.latest().unwrap_or(x.wall));
    f.away = t.read.unread.iter().map(|(c, _)| *c).collect();
    for (chain, why) in t.read.unread.iter().chain(&t.told.unread).chain(&x.regs_unread) {
        if !f.unread.iter().any(|(c, _)| c == chain) {
            f.unread.push((*chain, why.clone()));
        }
    }
    let old = |chain: u64| x.last.get(&chain).filter(|_| f.is_away(chain));
    let mut cases: Vec<Case<'a>> = Vec::new();
    for r in t.rows.iter().filter(|r| old(r.chain).is_none()) {
        cases.extend(case(t, r, x.placed, x.wall));
    }
    for (chain, was) in x.last.iter().filter(|(c, _)| f.is_away(**c)) {
        cases.extend(was.rows.iter().filter(|r| r.chain == *chain).filter_map(|r| case(was, r, x.placed, x.wall)));
    }
    f.cases = cases;
    for seen in &x.regs {
        for r in seen.rows.iter().filter(|r| r.strange()) {
            f.regs.push(Reg { chain: r.chain, digest: r.digest.clone(), at: r.at, title: r.document.as_ref().map(|d| d.title.clone()) });
        }
    }
    let now_on = |chain: u64| t.now_on(chain).or_else(|| x.last.get(&chain).and_then(|t| t.now_on(chain)));
    if x.party == Party::Serving {
        f.drafts = x.drafts.to_vec();
        (f.renews, f.autos) = renews(x.offers);
        f.taken = taken(t, x.offers);
    } else {
        let live = |s: &&offers::Seen| matches!(s.word, Some(Offered::Open | Offered::CandidatesMoved));
        f.got = x.offers.iter().filter(live).filter_map(|s| Some(Got { chain: s.chain, id: s.id.clone(), title: s.title.clone(), expiry: s.expiry, now: now_on(s.chain)?, moved: s.none_left })).collect();
    }
    f.moves = x.moves.clone();
    f.sent = x.sent.clone();
    f.backed_up = x.backed_up;
    f
}

pub fn marks(c: &Ctx) -> R<Vec<Mark>> {
    let on = |r: &miknah_store::record::Record, k: &str| field(r, k) == Some("1");
    Ok(book::list(c, Kind::NoticeRead)?.iter().filter_map(|r| Some(Mark { key: field(r, KEY)?.to_string(), handled: on(r, DONE), rung: on(r, RUNG) })).collect())
}

fn record_of(key: &str) -> String {
    let h = miknah_galeed::hash::sha256(key.as_bytes());
    format!("note-{}", miknah_standard::order::hex_of(&h[..16]).trim_start_matches("0x"))
}

fn put(c: &Ctx, m: &Mark) -> R<()> {
    let one = |on: bool| if on { "1" } else { "" };
    book::put(c, Kind::NoticeRead, &record_of(&m.key), &book::fields(&[(KEY, &m.key), (DONE, one(m.handled)), (RUNG, one(m.rung))]), &[]).map(|_| ())
}

pub fn rung(c: &Ctx, keys: &[String]) -> R<()> {
    let had = marks(c)?;
    for k in keys {
        let was = had.iter().find(|m| m.key == *k).cloned().unwrap_or_else(|| Mark { key: k.clone(), ..Mark::default() });
        if !was.rung {
            put(c, &Mark { rung: true, ..was })?;
        }
    }
    Ok(())
}

pub fn backed_up(c: &Ctx) -> bool {
    c.who().ok().and_then(|me| miknah_vault::records::seat_of(&me).ok()).is_none_or(|(row, _)| row.backed())
}

fn sent(c: &Ctx, unread: &[(u64, String)]) -> R<Vec<Sent>> {
    let who = c.who()?;
    let mut out = Vec::new();
    for r in send::receipts(c, &who)?.iter().filter(|r| field(r, send::HANDLED).is_none() && field(r, send::REPLACED).is_none()) {
        let Some(chain) = field(r, "chain").and_then(|n| n.parse::<u64>().ok()) else { continue };
        let kept = field(r, "state").unwrap_or(send::SUBMITTED);
        let word = if kept != send::SUBMITTED {
            kept
        } else if unread.iter().any(|(c, _)| *c == chain) {
            continue;
        } else {
            match c.net(chain).and_then(|net| crate::direct::fared(c, &net, &who, r)) {
                Ok(f) => f.word,
                Err(_) => continue,
            }
        };
        if [send::LOST, send::REVERTED].contains(&word) {
            out.push(Sent { chain, tx: format!("0x{}", r.id.trim_start_matches("0x")), what: field(r, "what").unwrap_or_default().to_string(), period: field(r, "period").and_then(|n| n.parse().ok()), lost: word == send::LOST });
        }
    }
    Ok(out)
}

pub fn moves(c: &Ctx, f: &Flags) -> R<Vec<Move>> {
    let Some(Out::O(m)) = crate::walletport::run("wallet-flows", c, f).transpose()? else { return Ok(Vec::new()) };
    let flows = m.into_iter().find_map(|(k, v)| if let ("flows", Out::A(a)) = (k, v) { Some(a) } else { None }).unwrap_or_default();
    Ok(flows.iter().filter_map(move_of).collect())
}

fn move_of(row: &Out) -> Option<Move> {
    let Out::O(m) = row else { return None };
    let get = |k: &str| m.iter().find(|(n, _)| *n == k).map(|(_, v)| v);
    let text = |k: &str| if let Some(Out::S(x)) = get(k) { x.as_str() } else { "" };
    if !matches!(get("claim"), Some(Out::B(true))) {
        return None;
    }
    let leg = if matches!(text("state"), "provable" | "reprove") { Leg::Prove } else { Leg::Claim };
    let to = if let Some(Out::N(n)) = get("to") { *n } else { return None };
    Some(Move { flow: text("id").to_string(), leg, to, on_network_page: on_network_page(text("kind")) })
}

pub fn on_network_page(kind: &str) -> bool {
    use miknah_literals::constants::FlowKind;
    matches!(FlowKind::of(kind), Some(FlowKind::EthDeposit | FlowKind::EthWithdraw))
}

pub fn open_now(c: &Ctx, flags: &Flags) -> R<(Vec<Note>, Vec<(u64, String)>)> {
    let table = crate::standing::whole(c)?;
    let reads = |chain: &u64| !table.read.unread.iter().any(|(c, _)| c == chain);
    let (mut regs, mut regs_unread) = (Vec::new(), Vec::new());
    for chain in consents::chains(c)?.into_iter().filter(reads) {
        match consents::on_chain(c, chain) {
            Ok(x) => regs.push(x),
            Err(e) => regs_unread.push((chain, e.token().to_string())),
        }
    }
    let (_, offered) = offers::listed(c, &Flags::none())?;
    let drafts = crate::drafts::to_review(c)?;
    let placed = crate::post::evidence::placed(c)?;
    let me = c.who()?;
    let last = BTreeMap::new();
    let got = Sources { party: c.party, address: &me, wall: c.now, table: &table, last: &last, regs: regs.iter().collect(), regs_unread, offers: &offered, drafts: &drafts, placed: &placed, moves: moves(c, flags)?, sent: sent(c, &table.read.unread)?, backed_up: backed_up(c) };
    let f = facts(&got);
    Ok((notes::open(notes::gather(&f), &marks(c)?), f.unread))
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let (all, unread) = open_now(c, f)?;
    Ok(ok(vec![("notes", Out::A(all.iter().map(Note::row).collect())), ("unread", crate::contracts::unscanned_row(&unread))]))
}

fn handle(c: &Ctx, f: &Flags) -> R<Out> {
    let key = f.need("--reminder")?.trim().to_ascii_lowercase();
    if notes::head_of(&key).is_none() {
        return Err(Fault::Arg(format!("--reminder 要 note-list 答的 id:{key}")));
    }
    if notes::keeps(&key) {
        return Err(Fault::named(E_NOTE_KEEPS, key));
    }
    match notes::consent_of(&key) {
        Some((chain, digest)) => drop(consents::acknowledge(c, chain, digest)?),
        None => {
            let was = marks(c)?.into_iter().find(|m| m.key == key).unwrap_or_else(|| Mark { key: key.clone(), ..Mark::default() });
            put(c, &Mark { handled: true, ..was })?;
        }
    }
    Ok(ok(vec![("address", s(c.who()?)), ("reminder", s(key))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "note-list" => list(c, f),
        "note-handle" => handle(c, f),
        _ => return None,
    })
}
