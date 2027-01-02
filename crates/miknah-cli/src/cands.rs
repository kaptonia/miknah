use miknah_cands::bound::{self, Bound};
use miknah_cands::fit::{fit, Fit, Terms as Asks};
use miknah_cands::judge::{Attempt, JudgeView, Undecided};
use miknah_cands::lapse::Case;
use miknah_cands::quote::Row as QuoteRow;
use miknah_cands::state::Got;
use miknah_cands::table::{self, Row, Side};
use miknah_cands::view::{self, Detail, Reach, Seen, Signed};
use miknah_literals::json::Out;
use miknah_standard::chain::Asked;
use miknah_standard::order::hex_of;
use miknah_store::record::{Candidate, Kind};
use miknah_terms::derive::{offer, Party};
use miknah_terms::doc::{Terms, Who};
use miknah_terms::u256::U256;

use crate::answer::{count, maybe, ok, s, strs};
use crate::book;
use crate::drafts::payload_of;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::field;
use crate::shared::Flags;

impl From<miknah_cands::fault::Fault> for Fault {
    fn from(f: miknah_cands::fault::Fault) -> Fault {
        match &f {
            miknah_cands::fault::Fault::Store { name, detail } => crate::fault::store_down(name, detail.clone()),
            _ => Fault::down("C8", f.name(), f.detail()),
        }
    }
}

pub const E_CANDS_NOT_CHOOSABLE: &str = "E_CANDS_NOT_CHOOSABLE";

fn added(c: &Ctx, first: Option<u64>) -> R<Vec<u64>> {
    let held = miknah_vault::store::home_settings(&c.data, &c.who()?)?.unwrap_or_default();
    let more = miknah_vault::chains::trade_chains(&held).into_iter().filter(|x| Some(*x) != first);
    Ok(first.into_iter().chain(more).collect())
}

fn opened(c: &Ctx, first: Option<u64>) -> R<Vec<Reach>> {
    let typed = ["--endpoint", "--table"].iter().any(|k| c.flags.one(k).is_some());
    Ok(match first.filter(|_| typed) {
        Some(one) => reach(c, &[one]),
        None => reach(c, &added(c, first)?),
    })
}

fn reach(c: &Ctx, chains: &[u64]) -> Vec<Reach> {
    chains.iter().map(|x| (*x, c.net(*x).map_err(|e| format!("{}:{}", e.token(), e.detail())))).collect()
}

fn at_once<X>(c: &Ctx, nets: &[Reach], run: impl FnOnce() -> X) -> R<X> {
    let open: Vec<miknah_chain::Net> = nets.iter().filter_map(|(_, n)| n.as_ref().ok().cloned()).collect();
    Ok(miknah_chain::act::entry(c.chain_home()?, &open, run))
}

pub struct Book {
    pub seen: Vec<Seen>,
    pub signed: Vec<Signed>,
    pub titles: Vec<(String, String)>,
}

impl Book {
    pub fn owing(&self, x: &Seen) -> Vec<String> {
        x.owing(&self.signed)
    }

    pub fn title(&self, offer: &str) -> &str {
        self.titles.iter().find(|(id, _)| id == offer).map_or("", |(_, t)| t.as_str())
    }
}

fn signed(c: &Ctx, nets: &[Reach], seen: &[Seen]) -> R<(Vec<Signed>, Vec<(String, String)>)> {
    let (mut out, mut titles) = (Vec::new(), Vec::new());
    if c.party == Party::Paying {
        return Ok((out, titles));
    }
    for r in book::list(c, Kind::Offer)?.into_iter().filter(|r| field(r, "resigned").is_none() && field(r, crate::offers::ACTIVATED).is_none()) {
        let p = payload_of(c, &r)?.payload;
        let t = &p.terms;
        let own: Vec<Signed> = t.candidates.iter().map(|x| Signed { offer: r.id.clone(), address: x.who.address().to_string(), chain: t.chain_id, token: t.token.clone(), amanah: x.amanah_hash.clone(), quote: hex_of(&x.quote.bytes) }).collect();
        if miknah_standard::offered::expired(c.now, t.expiry) || seen.iter().all(|x| x.owing(&own).is_empty()) {
            continue;
        }
        let net = nets.iter().find(|(ch, _)| *ch == t.chain_id).and_then(|(_, n)| n.as_ref().ok());
        let taken = |net: &miknah_chain::Net| -> R<bool> { Ok(Asked { net, at: miknah_chain::view::height(net)?.0 }.taken(&offer(t)?.struct_hash())?) };
        if net.is_some_and(|n| taken(n).unwrap_or(false)) {
            continue;
        }
        titles.push((r.id.clone(), book::title(&p.document)));
        out.extend(own);
    }
    Ok((out, titles))
}

fn carried(c: &Ctx, held: &[Row]) -> R<Vec<(Candidate, String)>> {
    let mut out: Vec<(Candidate, String)> = Vec::new();
    if c.party == Party::Serving {
        return Ok(out);
    }
    for r in book::list(c, Kind::OfferReceived)? {
        let t = payload_of(c, &r)?.payload.terms;
        for x in &t.candidates {
            let address = x.who.address().to_ascii_lowercase();
            if held.iter().any(|h| h.row.address == address) || out.iter().any(|(o, _)| o.address == address) {
                continue;
            }
            let side = if matches!(x.who, Who::Judge(_)) { Side::Judge } else { Side::Guild };
            out.push((Candidate { kind: side.word().to_string(), label: miknah_literals::units::short(&address), address, added_at: r.created, seen: String::new(), from: None, chain: Some(t.chain_id) }, r.id.clone()));
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seated {
    pub side: Side,
    pub address: String,
    pub chain: u64,
    pub word: String,
}

impl Seated {
    pub fn row(&self) -> Row {
        let address = self.address.to_ascii_lowercase();
        Row { row: Candidate { kind: self.side.word().to_string(), label: miknah_literals::units::short(&address), address, added_at: 0, seen: String::new(), from: None, chain: Some(self.chain) }, flaw: None }
    }

    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.chain, self.address, self.word).to_ascii_lowercase()
    }
}

fn law_of(nets: &[Reach], x: &Seated) -> Bound {
    match nets.iter().find(|(c, _)| *c == x.chain) {
        Some((_, Ok(net))) => {
            let kin: Vec<miknah_chain::Net> = nets.iter().filter(|(c, _)| *c != x.chain).filter_map(|(_, n)| n.as_ref().ok().cloned()).collect();
            bound::on(net, &kin, x.side, &x.address, &x.word)
        }
        Some((_, Err(why))) => Bound::Unread(why.clone()),
        None => Bound::Unread(x.chain.to_string()),
    }
}

pub fn listed(c: &Ctx) -> R<Vec<Row>> {
    Ok(table::read(&c.data, &c.who()?)?)
}

pub fn read(c: &Ctx, rows: Vec<Row>) -> R<Book> {
    read_bound(c, rows, None).map(|(book, _)| book)
}

pub fn read_bound(c: &Ctx, rows: Vec<Row>, seat: Option<&Seated>) -> R<(Book, Option<Bound>)> {
    let mut nets = opened(c, c.asked_chain)?;
    let own: Vec<u64> = c.asked_chain.map_or_else(|| nets.iter().map(|(x, _)| *x).collect(), |x| vec![x]);
    if let Some(x) = seat.map(|x| x.chain).filter(|x| nets.iter().all(|(n, _)| n != x)) {
        nets.extend(reach(c, &[x]));
    }
    at_once(c, &nets, || {
        let seen = view::read(&nets, &own, rows);
        let (signed, titles) = signed(c, &nets, &seen)?;
        Ok((Book { seen, signed, titles }, seat.map(|x| law_of(&nets, x))))
    })?
}

pub fn find(c: &Ctx, address: &str) -> R<(Row, Option<String>)> {
    match table::find(&c.data, &c.who()?, address) {
        Ok(r) => Ok((r, None)),
        Err(e @ miknah_cands::fault::Fault::Missing(_)) => {
            let own = carried(c, &[])?.into_iter().find(|(x, _)| x.address.eq_ignore_ascii_case(address));
            own.map(|(row, from)| (Row { row, flaw: None }, Some(from))).ok_or_else(|| e.into())
        }
        Err(e) => Err(e.into()),
    }
}

pub fn peek(c: &Ctx, side: Side, address: &str) -> R<Seen> {
    let row = Candidate { kind: side.word().to_string(), address: address.to_ascii_lowercase(), label: String::new(), added_at: 0, seen: String::new(), from: None, chain: None };
    let mut b = read(c, vec![Row { row, flaw: None }])?;
    b.seen.pop().ok_or_else(|| Fault::State("一位也没有".into()))
}

pub fn why(x: &Seen) -> Out {
    match x.best() {
        Some((_, Err(a))) => Out::O(vec![("detail", s(a.detail())), ("name", s(a.name()))]),
        Some((_, Ok(d))) if d.unread().is_some() => Out::O(vec![("detail", s(d.unread().unwrap_or_default())), ("name", s(miknah_cands::fault::Absent::NAMES[0]))]),
        _ => x.flaw.as_ref().map_or(Out::Null, |f| Out::O(vec![("detail", s(f)), ("name", s("E_CANDS_KIND"))])),
    }
}

pub fn directory(c: &Ctx) -> R<(Vec<Row>, Vec<(String, String)>)> {
    let held = listed(c)?;
    let more = carried(c, &held)?;
    let from = more.iter().map(|(row, id)| (row.address.clone(), id.clone())).collect();
    Ok((held.into_iter().chain(more.into_iter().map(|(row, _)| Row { row, flaw: None })).collect(), from))
}

fn list(c: &Ctx) -> R<Out> {
    let (all, brought) = directory(c)?;
    let from = |address: &str| brought.iter().find(|(a, _)| a == address).map(|(_, id)| id.clone());
    let candidates = all.iter().map(|r| Out::O(vec![("address", s(&r.row.address)), ("from", maybe(from(&r.row.address))), ("kind", s(&r.row.kind)), ("label", s(&r.row.label))])).collect();
    let b = read(c, all)?;
    let row = |x: &Seen| {
        let quotes = x.quotes().map(|q| Out::O(vec![("chainId", Out::N(q.chain)), ("token", s(&q.token)), ("usable", Out::B(q.usable()))])).collect();
        Out::O(vec![("address", s(&x.row.address)), ("choosable", choosable(x)), ("quotes", Out::A(quotes)), ("resign", strs(b.owing(x))), ("state", s(x.state(&b.signed).word())), ("why", why(x))])
    };
    Ok(ok(vec![("candidates", Out::A(candidates)), ("count", count(b.seen.len())), ("rows", Out::A(b.seen.iter().map(row).collect()))]))
}

fn choosable(x: &Seen) -> Out {
    match x.choosable() {
        got => got.map_or(Out::Null, Out::B),
    }
}

fn attempts(a: &[Attempt]) -> Out {
    Out::A(a.iter().map(|x| Out::O(vec![("block", Out::N(x.block)), ("to", s(&x.to))])).collect())
}

fn quote_row(q: &QuoteRow, guild: bool) -> Out {
    let mut m = vec![("chainId", Out::N(q.chain)), ("token", s(&q.token))];
    match &q.quote {
        Ok(x) => {
            let lapse = Case::ALL.iter().map(|k| Out::O(vec![("case", s(k.word())), ("outcome", s(k.outcome(guild).word()))])).collect();
            m.extend([("lapse", Out::A(lapse)), ("paced", Out::B(q.paced)), ("quote", book::out_of(&x.to_value())), ("quoteHash", s(hex_of(&x.hash())))]);
        }
        Err(e) => m.push(("fault", s(e))),
    }
    Out::O(m)
}

fn ledger(j: &JudgeView) -> Out {
    let mut m = vec![("law", j.law().map_or_else(|u| s(u.name()), |()| Out::Null))];
    match &j.ledger {
        Err(e) => m.push(("unread", s(e))),
        Ok(l) => {
            m.push(("unadded", Out::A(l.unadded.iter().map(|c| Out::N(*c)).collect())));
            if let Some(u) = &l.undecided {
                let more = match u {
                    Undecided::Unadded(v) | Undecided::Unread(v) => Out::A(v.iter().map(|c| Out::N(*c)).collect()),
                    Undecided::Unproved(n) | Undecided::Stopped(n) => count(*n),
                    Undecided::Absent => Out::Null,
                };
                m.push(("undecided", Out::O(vec![("of", more), ("why", s(u.word()))])));
            }
        }
    }
    Out::O(m)
}

fn beyond(rows: &[(String, String)]) -> Out {
    Out::A(rows.iter().map(|(k, v)| Out::O(vec![("key", s(k)), ("value", s(v))])).collect())
}

fn theirs(by: Side, words: Rows) -> (&'static str, Out) {
    (crate::theirs::KEY, Out::O(vec![("by", s(by.word())), ("text", Out::O(words))]))
}

fn detail(d: &Detail) -> (Rows, (&'static str, Out)) {
    match d {
        Detail::Judge(j) => {
            let records = match &j.records {
                Ok(r) => Out::A(r.iter().map(|x| Out::O(vec![("at", x.at.map_or(Out::Null, Out::N)), ("instance", s(&x.instance)), ("kind", s(x.kind)), ("tx", s(&x.tx))])).collect()),
                Err(_) => Out::Null,
            };
            let m = vec![
                ("accepting", Out::B(j.accepting)),
                ("amanahHash", s(&j.amanah)),
                ("attempts", attempts(&j.attempts)),
                ("current", s(&j.address)),
                ("ledger", ledger(j)),
                ("published", j.published.map_or(Out::Null, Out::N)),
                ("records", records),
                ("trail", strs(&j.trail)),
                ("version", j.version.map_or(Out::Null, Out::N)),
            ];
            let words = vec![("beyond", beyond(&j.beyond)), ("covenant", maybe(j.text.clone())), ("home", maybe(j.home.clone())), ("name", maybe(j.name.clone())), ("note", maybe(j.note_md.clone()))];
            (m, theirs(Side::Judge, words))
        }
        Detail::Guild(g) => {
            let panel = g.panel.as_ref().map_or(Out::Null, |p| Out::O(vec![("expires", Out::N(p.expires)), ("index", Out::N(p.index)), ("members", strs(&p.members))]));
            let members = g.members.iter().map(|m| Out::O(vec![("attempts", attempts(&m.attempts)), ("current", s(&m.current)), ("listed", s(&m.listed))])).collect();
            let m = vec![
                ("amanahHash", if g.amanah().is_empty() { Out::Null } else { s(g.amanah()) }),
                ("current", s(&g.address)),
                ("members", Out::A(members)),
                ("panel", panel),
                ("pointer", s(&g.pointer)),
                ("published", g.published.map_or(Out::Null, Out::N)),
                ("version", g.covenant.as_ref().and_then(|c| c.version).map_or(Out::Null, Out::N)),
            ];
            let text = g.covenant.as_ref().and_then(|c| c.text.clone().ok());
            let words = vec![("beyond", beyond(&g.beyond)), ("covenant", maybe(text)), ("home", maybe(g.home.clone())), ("members", Out::A(g.members.iter().map(|m| Out::O(vec![("home", maybe(m.home.clone())), ("name", maybe(m.name.clone())), ("note", maybe(m.note_md.clone()))])).collect())), ("name", maybe(g.name.clone())), ("note", maybe(g.note_md.clone()))];
            (m, theirs(Side::Guild, words))
        }
    }
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let (row, from) = find(c, &address(f)?)?;
    let b = read(c, vec![row])?;
    let x = b.seen.first().ok_or_else(|| Fault::State("一位也没有".into()))?;
    let Some((chain, got)) = x.best() else { return Err(Fault::named(crate::home::E_CHAIN_NOT_ADDED, "本机没有添过交易链")) };
    let d = match got {
        Ok(d) => d,
        Err(a) => return Err(Fault::down("C8", a.name(), a.detail())),
    };
    let only = f.one("--token");
    let guild = matches!(d, Detail::Guild(_));
    let audited = if f.on("--audit") { Some(audit(c, x, *chain, d)?) } else { None };
    let quotes = x.quotes().filter(|q| only.is_none_or(|t| q.token.eq_ignore_ascii_case(t))).map(|q| quote_row(q, guild)).collect();
    let (mut inner, words) = detail(d);
    inner.extend([("chainId", Out::N(*chain)), ("quotes", Out::A(quotes)), ("resign", strs(b.owing(x))), ("state", s(x.state(&b.signed).word()))]);
    let mut m = vec![("addedAt", if from.is_some() { Out::Null } else { Out::N(x.row.added_at) }), ("address", s(&x.row.address)), ("choosable", choosable(x)), ("detail", Out::O(inner)), ("from", maybe(from)), ("kind", s(&x.row.kind)), ("label", s(&x.row.label)), words];
    m.extend(audited.into_iter().flatten());
    Ok(ok(m))
}

pub fn audited(c: &Ctx, chain: u64, address: &str) -> R<miknah_claims::audit::Audit> {
    let got = with_kin(c, chain, |net, kin| Ok::<_, Fault>(miknah_claims::audit::read(net, kin, miknah_chain::view::height(net)?.0, address)))??;
    got.map_err(|(_, why)| Fault::down("C8", miknah_cands::fault::Absent::NAMES[0], why))
}

pub fn audit(c: &Ctx, x: &Seen, chain: u64, d: &Detail) -> R<Rows> {
    if matches!(d, Detail::Guild(_)) {
        return Err(Fault::Arg("--audit 只用在判官:行会自己没有账本".into()));
    }
    let a = audited(c, chain, &x.row.address)?;
    let reached = a.reached.iter().map(|(c, b)| Out::O(vec![("block", Out::N(*b)), ("chainId", Out::N(*c))])).collect();
    let rows = Out::O(vec![
        ("discarded", Out::N(a.discarded)),
        ("entries", Out::N(a.entries)),
        ("label", s(&a.label)),
        ("reached", Out::A(reached)),
        ("unchecked", Out::N(a.unchecked)),
        ("unread", Out::A(a.unread.iter().map(|c| Out::N(*c)).collect())),
    ]);
    Ok(vec![("audit", rows), ("recipient", recipient_row(&a.key))])
}

pub fn recipient_row(k: &miknah_claims::recipient::Key) -> Out {
    match k {
        Ok(b) => Out::O(vec![("key", s(b.recipient())), ("why", Out::Null)]),
        Err((no, _)) => Out::O(vec![("key", Out::Null), ("why", s(no.word()))]),
    }
}

fn address(f: &Flags) -> R<String> {
    let said = f.need("--candidate")?.trim();
    Ok(miknah_roster::adapter::pointer(said).map_or(said, |(_, a)| a).to_ascii_lowercase())
}

fn add(c: &Ctx, f: &Flags) -> R<Out> {
    let side = Side::of(f.need("--kind")?).ok_or_else(|| Fault::Arg("--kind 只收 judge 或 guild".into()))?;
    let row = table::add(&c.data, &c.writer, c.now, &c.who()?, &added(c, c.asked_chain)?, side, f.need("--candidate")?, f.need("--label")?)?;
    Ok(ok(vec![("candidate", s(row.address)), ("count", count(listed(c)?.len())), ("kind", s(row.kind))]))
}

fn remove(c: &Ctx, f: &Flags) -> R<Out> {
    let at = address(f)?;
    table::remove(&c.data, &c.writer, c.now, &c.who()?, &at)?;
    Ok(ok(vec![("count", count(listed(c)?.len())), ("removed", s(at))]))
}

fn rename(c: &Ctx, f: &Flags) -> R<Out> {
    let (at, label) = (address(f)?, table::need_label(f.need("--label")?)?);
    table::rename(&c.data, &c.writer, c.now, &c.who()?, &at, &label)?;
    Ok(ok(vec![("candidate", s(at)), ("label", s(label))]))
}

pub fn used(c: &Ctx, address: &str) -> R<usize> {
    let names = |t: &Terms| t.candidates.iter().any(|x| x.who.address().eq_ignore_ascii_case(address));
    let mut n = book::all_kept(c)?.iter().filter(|k| k.pack.as_ref().is_some_and(|p| names(&p.payload.terms))).count();
    for r in book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })? {
        n += usize::from(names(&payload_of(c, &r)?.payload.terms));
    }
    for r in book::list(c, Kind::Template)? {
        let cells = crate::templates::cells(c, &r.id)?;
        n += usize::from(miknah_draft::picks::addresses(&cells).iter().any(|a| a.eq_ignore_ascii_case(address)));
    }
    Ok(n)
}

fn beside(c: &Ctx, chain: u64) -> Vec<Reach> {
    opened(c, Some(chain)).unwrap_or_else(|_| reach(c, &[chain]))
}

pub fn with_kin<X>(c: &Ctx, chain: u64, run: impl FnOnce(&miknah_chain::Net, &[miknah_chain::Net]) -> X) -> R<X> {
    let nets = beside(c, chain);
    let net = nets[0].1.as_ref().map_err(|why| Fault::down("C8", miknah_cands::fault::Absent::NAMES[0], why.clone()))?;
    let kin: Vec<miknah_chain::Net> = nets[1..].iter().filter_map(|(_, n)| n.as_ref().ok().cloned()).collect();
    at_once(c, &nets, || run(net, &kin))
}

pub(crate) fn on_one(c: &Ctx, chain: u64, who: &[(Side, String)]) -> Vec<Got> {
    let away = |why: String| who.iter().map(|_| Err(miknah_cands::fault::Absent::Unreachable(why.clone()))).collect();
    let nets = beside(c, chain);
    let net = match &nets[0].1 {
        Ok(net) => net,
        Err(why) => return away(why.clone()),
    };
    let kin: Vec<miknah_chain::Net> = nets[1..].iter().filter_map(|(_, n)| n.as_ref().ok().cloned()).collect();
    at_once(c, &nets, || view::on_chain(net, &kin, who)).unwrap_or_else(|e| away(e.detail()))
}

pub fn fits(c: &Ctx, t: &Terms, parties: &[&str]) -> Vec<Fit> {
    fits_beside(c, t, parties).into_iter().map(|(f, _)| f).collect()
}

pub fn fits_beside(c: &Ctx, t: &Terms, parties: &[&str]) -> Vec<(Fit, usize)> {
    let side = |x: &miknah_terms::doc::Candidate| if matches!(x.who, Who::Judge(_)) { Side::Judge } else { Side::Guild };
    let who: Vec<(Side, String)> = t.candidates.iter().map(|x| (side(x), x.who.address().to_ascii_lowercase())).collect();
    let got = on_one(c, t.chain_id, &who);
    let one = |(x, g): (&miknah_terms::doc::Candidate, &Got)| (fit(g, &Asks { token: &t.token, fee: Some(t.fee), parties, signed: Some((&x.amanah_hash, &x.quote.bytes)) }), g.as_ref().map_or(0, |d| members_of(d).len()));
    t.candidates.iter().zip(&got).map(one).collect()
}

pub fn fit_rows(f: &Fit) -> Rows {
    let mut m = vec![("choosable", f.choosable().map_or(Out::Null, Out::B)), ("why", f.why().map_or(Out::Null, s))];
    if let Fit::Unread(at) = f {
        m.push(("unread", s(at)));
    }
    m
}

pub struct Pick<'a> {
    pub chain: u64,
    pub token: &'a str,
    pub fee: Option<U256>,
    pub parties: &'a [&'a str],
}

pub fn taken_up(c: &Ctx, said: &str, p: &Pick<'_>) -> R<miknah_galeed::Value> {
    use miknah_galeed::Value as V;
    let said = said.trim();
    let side = if miknah_roster::adapter::pointer(said).is_some() { Side::Guild } else { Side::Judge };
    let kept = table::read(&c.data, &c.who()?)?.into_iter().find(|r| r.row.address.eq_ignore_ascii_case(said)).and_then(|r| Side::of(&r.row.kind));
    let side = kept.unwrap_or(side);
    let at = match side {
        Side::Guild if kept.is_some() => said.to_ascii_lowercase(),
        _ => table::target(side, &added(c, Some(p.chain))?, said)?,
    };
    let got = on_one(c, p.chain, &[(side, at.clone())]).pop().ok_or_else(|| Fault::State("一位也没有".into()))?;
    match fit(&got, &Asks { token: p.token, fee: p.fee, parties: p.parties, signed: None }) {
        Fit::Unread(why) => return Err(Fault::down("C8", miknah_cands::fault::Absent::NAMES[0], why)),
        Fit::Not(w) => return Err(Fault::down("C8", E_CANDS_NOT_CHOOSABLE, format!("{at} {}", w.word()))),
        Fit::Choosable => {}
    }
    let d = got.map_err(|a| Fault::down("C8", a.name(), a.detail()))?;
    let q = d.quote_in(p.token).ok_or_else(|| Fault::down("C8", E_CANDS_NOT_CHOOSABLE, at.clone()))?;
    Ok(V::Obj(vec![("amanahHash".into(), V::Str(d.amanah().to_ascii_lowercase())), (side.word().into(), V::Str(at)), ("quote".into(), V::Str(q.spelling.clone()))]))
}

pub struct Fresh {
    pub address: String,
    pub value: miknah_galeed::Value,
    pub members: Vec<String>,
}

fn members_of(d: &Detail) -> Vec<String> {
    if let Detail::Guild(g) = d { g.panel.as_ref().map(|x| x.members.iter().map(|m| m.to_ascii_lowercase()).collect()).unwrap_or_default() } else { Vec::new() }
}

pub fn panel_kept(rows: &[(String, Vec<String>)]) -> String {
    rows.iter().filter(|(_, m)| !m.is_empty()).map(|(g, m)| format!("{}={}", g.to_ascii_lowercase(), m.join(","))).collect::<Vec<_>>().join(";")
}

pub fn panel_moved(kept: &str, guild: &str, now: &[String]) -> Option<(Vec<String>, Vec<String>)> {
    let was: Vec<String> = kept.split(';').filter_map(|x| x.split_once('=')).find(|(g, _)| g.eq_ignore_ascii_case(guild)).map(|(_, m)| m.split(',').map(str::to_string).collect())?;
    let not_in = |a: &[String], b: &[String]| a.iter().filter(|x| !b.iter().any(|y| y.eq_ignore_ascii_case(x))).map(|x| x.to_ascii_lowercase()).collect::<Vec<_>>();
    let (added, gone) = (not_in(now, &was), not_in(&was, now));
    (!added.is_empty() || !gone.is_empty()).then_some((added, gone))
}

fn side_of(guild: bool) -> Side {
    if guild { Side::Guild } else { Side::Judge }
}

pub enum Again {
    Now(Fresh),
    No(&'static str),
    Unread(String),
}

pub fn each_again(c: &Ctx, held: &[miknah_draft::picks::Pick], p: &Pick<'_>, anew: bool) -> Vec<Again> {
    use miknah_galeed::Value as V;
    let who: Vec<(Side, String)> = held.iter().map(|x| (side_of(x.guild), x.address.to_ascii_lowercase())).collect();
    let got = on_one(c, p.chain, &who);
    let mut out = Vec::new();
    for (x, g) in held.iter().zip(&got) {
        let quote = miknah_galeed::hexform::decode_digits(x.quote.trim_start_matches("0x").as_bytes()).unwrap_or_default();
        let signed = Asks { token: p.token, fee: p.fee, parties: p.parties, signed: Some((&x.amanah, &quote)) };
        let fit = match fit(g, &signed) {
            Fit::Not(miknah_cands::fit::Why::QuoteMoved) => fit(g, &Asks { signed: None, ..signed }),
            Fit::Not(miknah_cands::fit::Why::CovenantMoved) if anew => fit(g, &Asks { signed: None, ..signed }),
            f => f,
        };
        match (&fit, g.as_ref().ok().and_then(|d| Some((d, d.quote_in(p.token)?)))) {
            (Fit::Choosable, Some((d, q))) => {
                let now = q.spelling.clone();
                let value = V::Obj(vec![("amanahHash".into(), V::Str(d.amanah().to_ascii_lowercase())), (side_of(x.guild).word().into(), V::Str(x.address.clone())), ("quote".into(), V::Str(now))]);
                out.push(Again::Now(Fresh { address: x.address.to_ascii_lowercase(), value, members: members_of(d) }));
            }
            (Fit::Unread(why), _) => out.push(Again::Unread(why.clone())),
            (f, _) => out.push(Again::No(f.why().unwrap_or("quoteNone"))),
        }
    }
    out
}

pub fn fresh(c: &Ctx, held: &[miknah_draft::picks::Pick], p: &Pick<'_>) -> R<Vec<Fresh>> {
    let (mut out, mut no, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for (x, got) in held.iter().zip(each_again(c, held, p, false)) {
        match got {
            Again::Now(f) => out.push(f),
            Again::Unread(why) => unread.push((x.address.clone(), why)),
            Again::No(why) => no.push((x.address.clone(), why.to_string())),
        }
    }
    let told = |rows: &[(String, String)]| rows.iter().map(|(a, w)| format!("{a}:{w}")).collect::<Vec<_>>().join(", ");
    let listed = |rows: &[(String, String)]| vec![("candidates", Out::A(rows.iter().map(|(a, w)| Out::O(vec![("address", s(a)), ("why", s(w))])).collect()))];
    if !unread.is_empty() {
        return Err(Fault::down("C8", E_OFFER_CAND_UNREAD, told(&unread)).with(listed(&unread)));
    }
    if !no.is_empty() {
        let name = if out.is_empty() && held.len() > 1 { "E_OFFER_NONE_CHOOSABLE" } else { E_OFFER_CAND_OUT };
        return Err(Fault::down("C8", name, told(&no)).with(listed(&no)));
    }
    Ok(out)
}

pub const E_OFFER_CAND_OUT: &str = "E_OFFER_CAND_OUT";
pub const E_OFFER_CAND_UNREAD: &str = "E_OFFER_CAND_UNREAD";

pub fn standing_still(c: &Ctx, t: &Terms, pick: u64, parties: &[&str]) -> R<Vec<String>> {
    let x = &t.candidates[pick as usize];
    let side = side_of(matches!(x.who, Who::Guild(_)));
    let at = x.who.address().to_ascii_lowercase();
    let got = on_one(c, t.chain_id, &[(side, at.clone())]);
    let g = got.first().ok_or_else(|| Fault::State("一位也没有".into()))?;
    match fit(g, &Asks { token: &t.token, fee: Some(t.fee), parties, signed: Some((&x.amanah_hash, &x.quote.bytes)) }) {
        Fit::Choosable => Ok(g.as_ref().map(members_of).unwrap_or_default()),
        Fit::Unread(why) => Err(Fault::down("C8", E_OFFER_CAND_UNREAD, format!("{at}:{why}"))),
        Fit::Not(w) => Err(Fault::down("C8", E_OFFER_CAND_OUT, format!("{at}:{}", w.word()))),
    }
}

pub fn seated(chain: u64, d: &miknah_standard::order::Deal) -> Seated {
    let (guild, picked) = (d.by_guild(), d.picked());
    let (side, who) = if guild { (Side::Guild, &picked.guild) } else { (Side::Judge, &picked.judge) };
    Seated { side, address: who.to_ascii_lowercase(), chain, word: hex_of(&picked.amanah_hash) }
}

fn covenant(c: &Ctx) -> R<Out> {
    let o = book::asked(c)?;
    let x = seated(o.contract.chain, &o.contract.deal);
    let got = with_kin(c, x.chain, |net, kin| bound::on(net, kin, x.side, &x.address, &x.word))?;
    let mut m = o.triple();
    m.extend([("address", s(&x.address)), ("amanahHash", s(&x.word)), ("kind", s(x.side.word()))]);
    let v = match got {
        Bound::Held(v) => v,
        Bound::Missing => return Err(Fault::down("C8", "E_CANDS_NO_DOCUMENT", "公开的约法里没有合同绑定的那一份").with(m)),
        Bound::Discarded => return Err(Fault::down("C8", "E_CANDS_UNVERIFIED", "合同绑定的那一份约法没有通过校验").with(m)),
        Bound::Unread(why) => return Err(Fault::down("C8", "E_CANDS_UNREACHABLE", why).with(m)),
    };
    m.extend([("published", v.published.map_or(Out::Null, Out::N)), ("version", v.version.map_or(Out::Null, Out::N)), theirs(x.side, vec![("covenant", s(v.text))])]);
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "contract-covenant" => covenant(c),
        "candidate-add" => add(c, f),
        "candidate-list" => list(c),
        "candidate-show" => show(c, f),
        "candidate-remove" => remove(c, f),
        "candidate-rename" => rename(c, f),
        _ => return None,
    })
}
