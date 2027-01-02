use miknah_cands::fit::{Fit, Why as Unfit};
use miknah_chain::view as chain_view;
use miknah_literals::json::Out;
use miknah_standard::chain::Asked;
use miknah_standard::offered;
use miknah_standard::order::hex_of;
use miknah_store::record::{Kind, Record};
use miknah_terms::compose::{self, Cells, Parties};
use miknah_terms::derive::Party;
use miknah_terms::doc::{ClaimType, Terms, Who};
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book::{self, Paper, Written};
use crate::cands::Again;
use crate::fault::{Fault, Rows, R};
use crate::fees::Shown;
use crate::home::Ctx;
use crate::offers::{self, DAY};
use crate::send::{field, Sending, Then};
use crate::shared::Flags;

pub const E_OFFER_NOTHING: &str = "E_OFFER_NOTHING";
pub const RESIGNED: &str = "resigned";
pub const WAS: &str = "prev";
pub const FOR: &str = "why";
pub const AUTO: &str = "auto";

const SOON_MOST: u64 = 7 * DAY;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Covenant,
    Quote,
    Payout,
    Fund,
    Key,
    Expiry,
}

impl Why {
    pub const ALL: [Why; 6] = [Why::Covenant, Why::Quote, Why::Payout, Why::Fund, Why::Key, Why::Expiry];

    pub const fn word(self) -> &'static str {
        match self {
            Why::Covenant => "covenant",
            Why::Quote => "quote",
            Why::Payout => "payout",
            Why::Fund => "fund",
            Why::Key => "key",
            Why::Expiry => "expiry",
        }
    }

    pub fn of(word: &str) -> Option<Why> {
        Why::ALL.into_iter().find(|w| w.word() == word)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    pub why: Why,
    pub address: String,
    pub guild: bool,
}

impl Cause {
    pub fn plain(why: Why) -> Cause {
        Cause { why, address: String::new(), guild: false }
    }

    pub fn kept(&self) -> String {
        format!("{} {}", self.why.word(), self.address).trim().to_string()
    }

    pub fn is(&self, other: &Cause) -> bool {
        let by_bench = |w: Why| matches!(w, Why::Covenant | Why::Quote);
        if by_bench(self.why) && by_bench(other.why) {
            return other.address.is_empty() || self.address.eq_ignore_ascii_case(&other.address);
        }
        self.why == other.why
    }

    pub fn read(text: &str) -> Option<Cause> {
        let (w, a) = text.split_once(' ').unwrap_or((text, ""));
        Some(Cause { why: Why::of(w)?, address: a.to_string(), guild: false })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    ToResign,
    FeesMoved,
    NoCandidate,
}

impl Stage {
    pub const fn word(self) -> &'static str {
        match self {
            Stage::ToResign => "toResign",
            Stage::FeesMoved => "feesMoved",
            Stage::NoCandidate => "noCandidate",
        }
    }
}

pub struct Item {
    pub id: String,
    pub title: String,
    pub terms: Terms,
    pub causes: Vec<Cause>,
    pub by_consent: bool,
    pub void: bool,
    pub days: u64,
    pub was: Shown,
    pub now: Shown,
    pub stage: Stage,
    pub gone: Vec<(String, &'static str)>,
    pub stake: U256,
    pub alive: bool,
    record: Record,
    cells: Cells,
    classes: Vec<(ClaimType, Vec<u8>)>,
    fresh: Option<Terms>,
    members: usize,
    panels: String,
    room: U256,
}

impl Item {
    pub fn chain(&self) -> u64 {
        self.terms.chain_id
    }

    pub fn for_the(&self, w: &Cause) -> bool {
        self.causes.iter().any(|c| c.is(w))
    }

    pub fn same_fees(&self) -> bool {
        self.gone.is_empty() && self.stage == Stage::ToResign
    }
}

#[derive(Default)]
pub struct Sweep {
    pub items: Vec<Item>,
    pub unread: Vec<(String, u64, Fault)>,
}

fn quoted(cells: &Cells) -> Vec<(String, String)> {
    miknah_draft::picks::all(cells).into_iter().map(|p| (p.address.to_ascii_lowercase(), p.quote.to_ascii_lowercase())).collect()
}

pub fn causes_of(c: &Ctx, t: &Terms, r: &Record, voided: bool, fits: &[Fit], now: u64) -> R<Vec<Cause>> {
    if voided {
        return Ok(vec![Cause::plain(Why::Key)]);
    }
    let mut out = by_the_bench(t, fits)?;
    out.extend(offers::ends_moved(c, t)?.into_iter().map(Cause::plain));
    out.extend(soon(r, now, t).then(|| Cause::plain(Why::Expiry)));
    Ok(out)
}

fn by_the_bench(t: &Terms, fits: &[Fit]) -> R<Vec<Cause>> {
    let mut out = Vec::new();
    for (x, f) in t.candidates.iter().zip(fits) {
        let why = match f {
            Fit::Not(Unfit::CovenantMoved) => Why::Covenant,
            Fit::Not(Unfit::QuoteMoved | Unfit::QuoteWithdrawn) => Why::Quote,
            Fit::Unread(why) => return Err(Fault::down("C8", crate::cands::E_OFFER_CAND_UNREAD, format!("{}:{why}", x.who.address()))),
            _ => continue,
        };
        out.push(Cause { why, address: x.who.address().to_ascii_lowercase(), guild: matches!(x.who, Who::Guild(_)) });
    }
    Ok(out)
}

fn soon(r: &Record, now: u64, t: &Terms) -> bool {
    t.expiry.saturating_sub(now) <= (t.expiry.saturating_sub(r.created) / 4).min(SOON_MOST)
}

fn one_of(c: &Ctx, nets: &mut offers::Nets<'_>, r: Record, p: &Paper) -> R<Option<Item>> {
    let t = &p.payload.terms;
    let (net, at) = nets.on(t.chain_id)?;
    let j = offers::judged(c, &net, at, &r, p)?;
    let f = &j.facts;
    if f.taken || f.resigned || f.expired {
        return Ok(None);
    }
    let now = chain_view::now(&net, at)?.0.timestamp;
    let fits = if f.voided { Vec::new() } else { offers::fits_of(c, t) };
    let alive = f.voided || fits.contains(&Fit::Choosable);
    let causes = causes_of(c, t, &r, f.voided, &fits, now)?;
    if causes.is_empty() {
        return Ok(None);
    }
    let mut cells = compose::cells_of(&p.payload.document)?;
    let held = miknah_draft::picks::all(&cells);
    let me = c.party_on(t.chain_id)?;
    let mut parties = vec![me.as_str()];
    if t.names_paying() {
        parties.push(&t.paying_key);
    }
    let asked = Asked { net: &net, at };
    let was = crate::fees::shown(t, None).today(&asked, t);
    let (mut values, mut gone, mut panels) = (Vec::new(), Vec::new(), Vec::new());
    for (x, got) in held.iter().zip(crate::cands::each_again(c, &held, &crate::cands::Pick { chain: t.chain_id, token: &t.token, fee: Some(t.fee), parties: &parties }, true)) {
        match got {
            Again::Now(n) => {
                panels.push((n.address, n.members));
                values.push(n.value);
            }
            Again::No(why) => gone.push((x.address.to_ascii_lowercase(), why)),
            Again::Unread(why) => return Err(Fault::down("C8", crate::cands::E_OFFER_CAND_UNREAD, format!("{}:{why}", x.address))),
        }
    }
    let before = quoted(&cells);
    let none = values.is_empty();
    compose::lay(&mut cells, "candidates", miknah_galeed::Value::Arr(values));
    compose::lay(&mut cells, "autoResign", miknah_galeed::Value::Bool(false));
    let moved = quoted(&cells).iter().any(|x| !before.contains(x));
    let fresh = if none { None } else { miknah_draft::trial::terms_of(&cells) };
    let new = fresh.as_ref().map_or_else(|| crate::fees::shown(t, None), |n| crate::fees::shown(n, None).today(&asked, n));
    let (stake, room) = match &fresh {
        Some(n) => (offers::staked(&asked, n)?, offers::room_of(&asked, n, Party::Serving)?),
        None => (U256::ZERO, U256::ZERO),
    };
    let stage = match () {
        () if none => Stage::NoCandidate,
        () if moved => Stage::FeesMoved,
        () => Stage::ToResign,
    };
    let members = panels.iter().map(|(_, m)| m.len()).max().unwrap_or(0);
    let panels = crate::cands::panel_kept(&panels);
    let classes = t.claim_types.iter().cloned().zip(p.payload.enclosures.iter().cloned()).collect();
    let days = t.expiry.saturating_sub(r.created).div_ceil(DAY).clamp(1, 365);
    Ok(Some(Item { id: r.id.clone(), title: book::title(&p.payload.document), terms: t.clone(), causes, by_consent: field(&r, "by") == Some("consent"), void: f.voided, days, was, now: new, stage, gone, stake, alive, record: r, cells, classes, fresh, members, panels, room }))
}

pub fn sweep(c: &Ctx, only: &dyn Fn(&Record) -> bool) -> R<Sweep> {
    let mut out = Sweep::default();
    if c.party != Party::Serving {
        return Ok(out);
    }
    let all = book::list(c, Kind::Offer)?;
    let followed: Vec<String> = all.iter().filter_map(|r| field(r, WAS).map(str::to_string)).collect();
    let mut nets = offers::Nets::new(c);
    for r in all {
        if field(&r, RESIGNED).is_some() || field(&r, offers::ACTIVATED).is_some() || followed.contains(&r.id) || !only(&r) {
            continue;
        }
        let p = crate::drafts::payload_of(c, &r)?;
        let chain = p.payload.terms.chain_id;
        if c.asked_chain.is_some_and(|x| x != chain) || offered::expired(c.now, p.payload.terms.expiry) {
            continue;
        }
        let id = r.id.clone();
        match one_of(c, &mut nets, r, &p) {
            Ok(x) => out.items.extend(x),
            Err(e) => out.unread.push((id, chain, e)),
        }
    }
    Ok(out)
}

pub fn elsewhere(c: &Ctx) -> R<u64> {
    let mut nets = offers::Nets::new(c);
    let mut n = 0;
    for r in book::list(c, Kind::Offer)?.into_iter().filter(|r| field(r, RESIGNED).is_none() && field(r, offers::ACTIVATED).is_none()) {
        let p = crate::drafts::payload_of(c, &r)?;
        let t = &p.payload.terms;
        if offered::expired(c.now, t.expiry) || offers::ends_moved(c, t)?.is_empty() {
            continue;
        }
        let gone = nets.on(t.chain_id).and_then(|(net, at)| offers::judged(c, &net, at, &r, &p)).is_ok_and(|j| j.facts.taken || j.facts.voided);
        n += u64::from(!gone);
    }
    Ok(n)
}

pub fn figures(items: &[&Item]) -> String {
    digest_of(items.iter().map(|i| (i.id.as_str(), i.now.digest.as_str())))
}

fn digest_of<'a>(all: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let all = all.into_iter().map(|(id, fees)| format!("{id}:{fees}")).collect::<Vec<_>>().join("\n");
    miknah_galeed::hash::hex_encode(&miknah_galeed::hash::sha256(all.as_bytes()))
}

fn row(i: &Item) -> Out {
    let paying = &i.terms.paying_key;
    let fees = |x: &Shown| x.rows().into_iter().find(|(k, _)| *k == "fees").map_or(Out::Null, |(_, v)| v);
    let mut m = vec![
        ("candidates", Out::A(i.causes.iter().filter(|c| !c.address.is_empty()).map(|c| Out::O(vec![("address", s(&c.address)), ("why", s(c.why.word()))])).collect())),
        ("chainId", Out::N(i.chain())),
        ("days", Out::N(i.days)),
        ("form", s(if i.by_consent { "consent" } else { "sig" })),
        ("gone", Out::A(i.gone.iter().map(|(a, w)| Out::O(vec![("address", s(a)), ("why", s(*w))])).collect())),
        ("id", s(&i.id)),
        ("liveUntil", Out::N(i.terms.expiry)),
        ("paying", if miknah_terms::form::is_zero_hex(paying) { Out::Null } else { s(paying) }),
        ("reasons", crate::answer::strs(i.causes.iter().fold(Vec::new(), |mut v: Vec<&str>, c| { if !v.contains(&c.why.word()) { v.push(c.why.word()); } v }))),
        ("state", s(i.stage.word())),
        ("title", s(&i.title)),
        ("voided", Out::B(i.void)),
    ];
    if i.stage == Stage::FeesMoved {
        m.extend([("feesNew", fees(&i.now)), ("feesOld", fees(&i.was))]);
    }
    Out::O(m)
}

fn cause_of(f: &Flags) -> R<Option<Cause>> {
    let Some(word) = f.one("--reason") else { return Ok(None) };
    Why::of(word).map(|w| Some(Cause::plain(w))).ok_or_else(|| Fault::Arg(format!("--reason 取 {}", Why::ALL.map(Why::word).join("、"))))
}

fn asked(c: &Ctx, f: &Flags) -> R<Sweep> {
    let why = cause_of(f)?;
    let ids = f.many("--id");
    let mut got = sweep(c, &|r| ids.is_empty() || ids.contains(&r.id))?;
    got.items.retain(|i| why.as_ref().is_none_or(|w| i.causes.iter().any(|c| c.why == w.why)));
    Ok(got)
}

fn updates(c: &Ctx, f: &Flags) -> R<Out> {
    let got = asked(c, f)?;
    let can: Vec<&Item> = got.items.iter().filter(|i| i.stage != Stage::NoCandidate).collect();
    let m: Rows = vec![("count", crate::answer::count(got.items.len())), ("feesDigest", s(figures(&can))), ("items", Out::A(got.items.iter().map(row).collect())), ("sweptAt", Out::N(c.now))];
    if got.unread.is_empty() {
        return Ok(ok(m));
    }
    Ok(crate::answer::undone(&got.unread.into_iter().map(|(id, _, e)| (id, e)).collect::<Vec<_>>(), m))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    Same,
    Again,
    Days(u64),
}

fn registers(i: &Item, by: Option<&str>) -> bool {
    i.void && by == Some("consent")
}

fn anew(c: &Ctx, i: &Item, until: Until) -> R<Written> {
    let t = &i.terms;
    if i.stage == Stage::NoCandidate {
        return Err(Fault::down("C8", "E_OFFER_NONE_CHOOSABLE", i.gone.iter().map(|(a, w)| format!("{a}:{w}")).collect::<Vec<_>>().join(", ")));
    }
    let bytes = crate::drafts::payload_of(c, &i.record)?.payload.enclosures;
    for b in bytes.iter().skip(t.claim_types.len()) {
        book::keep_annex(c, b, offers::author(&i.record))?;
    }
    let (key, payout, fund) = (c.party_on(t.chain_id)?, c.payout(t.chain_id)?, c.fund(t.chain_id)?);
    let mut p = Parties::open(&key, &payout, &fund);
    if t.names_paying() {
        (p.paying_key, p.paying_fund) = (t.paying_key.clone(), t.paying_fund.clone());
    }
    let expiry = match until {
        Until::Same => t.expiry,
        Until::Again => c.now.saturating_add(i.days * DAY),
        Until::Days(n) => c.now.saturating_add(n * DAY),
    };
    book::write(c, &i.cells, &p, true, crate::drafts::nonce()?, expiry, &i.classes)
}

pub struct Signed {
    pub id: String,
    pub now: String,
    pub until: u64,
    pub rows: Rows,
}

fn signed(c: &Ctx, run: &Sending<'_>, i: &Item, until: Until, by_consent: bool, auto: bool) -> R<Signed> {
    let p = anew(c, i, until)?;
    crate::fees::room(&p.terms, i.members)?;
    offers::small_enough(&p, by_consent)?;
    let (now, expiry) = (book::paper_id("o-", &p.terms.terms_hash), p.terms.expiry);
    let why = i.causes.first().map(Cause::kept).unwrap_or_default();
    let of = |k: &str| field(&i.record, k).unwrap_or_default();
    let words = offers::author(&i.record);
    let rows = offers::sign_one(c, run, p, by_consent, ["", of("template"), of("draft"), words.name()], &[(WAS, &i.id), (FOR, &why), (AUTO, if auto { "true" } else { "" }), (offers::PANELS, &i.panels)]);
    let there = rows.is_ok() || book::get(c, Kind::Offer, &now).is_ok();
    if there {
        book::change(c, Kind::Offer, &i.id, &[(RESIGNED, Some(&now))])?;
    }
    Ok(Signed { id: i.id.clone(), now, until: expiry, rows: rows? })
}

fn looked(items: &[&Item], seen: Option<&str>) -> R<()> {
    let now = figures(items);
    let rows = || vec![("feesDigest", s(&now)), ("items", Out::A(items.iter().map(|i| row(i)).collect()))];
    match seen {
        None => Err(Fault::named("E_OFFER_FEES_UNSEEN", "先不带 --send 跑一次,核对费用,再带上答出的 feesDigest").with(rows())),
        Some(x) if !x.eq_ignore_ascii_case(&now) => Err(Fault::named("E_OFFER_FEES_MOVED", "现在的费用与看过的不同").with(rows())),
        Some(_) => Ok(()),
    }
}

pub fn one(c: &Ctx, id: &str) -> R<String> {
    let got = sweep(c, &|r| r.id == id)?;
    if let Some((_, _, e)) = got.unread.into_iter().next() {
        return Err(e);
    }
    let i = got.items.first().ok_or_else(|| Fault::named(E_OFFER_NOTHING, id.to_string()))?;
    looked(&[i], Some(&digest_of([(i.id.as_str(), i.was.digest.as_str())])))?;
    let run = Sending::on(c, i.chain())?;
    granted(c, &run, &[i], None)?;
    Ok(signed(c, &run, i, Until::Again, i.by_consent, false)?.now)
}

type Grants = Vec<(miknah_chain::send::Deed, U256)>;

fn grants(c: &Ctx, run: &Sending<'_>, items: &[&Item], by: Option<&str>, at: u64) -> R<Grants> {
    let mut sums: Vec<(String, U256, U256)> = Vec::new();
    for i in items {
        let asked = Asked { net: &run.net, at };
        let (stake, room) = if registers(i, by) { (offers::staked(&asked, &i.terms)?, offers::room_of(&asked, &i.terms, Party::Serving)?) } else { (i.stake, i.room) };
        if stake.is_zero() {
            continue;
        }
        match sums.iter_mut().find(|(t, ..)| t.eq_ignore_ascii_case(&i.terms.token)) {
            Some((_, x, r)) => (*x, *r) = (miknah_standard::ladder::plus(x, &stake), miknah_standard::ladder::plus(r, &room)),
            None => sums.push((i.terms.token.clone(), stake, room)),
        }
    }
    let mut out = Vec::new();
    for (token, sum, room) in sums {
        out.extend(offers::granted(c, run, &token, (sum, room), at, None)?);
    }
    Ok(out)
}

fn granted(c: &Ctx, run: &Sending<'_>, items: &[&Item], by: Option<&str>) -> R<()> {
    let todo = grants(c, run, items, by, run.at()?)?;
    run.approve(&todo, &[], Then::Done)
}

fn chains_of(items: &[&Item]) -> Vec<u64> {
    items.iter().fold(Vec::new(), |mut v, i| {
        if !v.contains(&i.chain()) {
            v.push(i.chain());
        }
        v
    })
}

pub fn done_row(i: &Item, got: &Result<Signed, Fault>) -> Out {
    let mut m = vec![("id", s(&i.id)), ("liveUntil", Out::N(i.terms.expiry)), ("voided", Out::B(i.void))];
    match got {
        Ok(x) => {
            m.extend([("expiry", Out::N(x.until)), ("now", s(&x.now))]);
            m.extend(x.rows.iter().filter(|(k, _)| matches!(*k, "sig" | "txHash" | "already")).cloned());
        }
        Err(e) => m.extend([("now", Out::Null), ("why", s(e.token()))]),
    }
    Out::O(m)
}

fn act(c: &Ctx, run: &Sending<'_>, i: &Item, until: Until, by: Option<&str>) -> Result<Signed, Fault> {
    if registers(i, by) {
        let rows = offers::registered(c, run, &i.terms, &i.id)?;
        return Ok(Signed { id: i.id.clone(), now: i.id.clone(), until: i.terms.expiry, rows });
    }
    signed(c, run, i, until, by == Some("consent") || i.by_consent, false)
}

fn proposed(c: &Ctx, run: &Sending<'_>, items: &[&Item], until: Until) -> R<(Rows, Vec<Signed>)> {
    let co = crate::company::checked(run)?;
    let mut fresh = Vec::new();
    for i in items {
        let p = if registers(i, Some("consent")) { None } else { Some(anew(c, i, until)?) };
        if let Some(p) = &p {
            crate::fees::room(&p.terms, i.members)?;
            offers::small_enough(p, true)?;
        }
        let terms = p.as_ref().map_or_else(|| i.terms.clone(), |p| p.terms.clone());
        let bytes = match &p {
            Some(p) => p.paper(Some(""))?.bytes,
            None => book::part(c, i.record.kind.home(), &i.id, book::PAYLOAD)?,
        };
        fresh.push((p.is_some(), terms, bytes));
    }
    let deals = fresh.iter().map(|(_, t, _)| offers::deal_of(t, 0)).collect::<R<Vec<_>>>()?;
    let (mut papers, mut docs, mut others, mut windows) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, ((_, t, bytes), d)) in fresh.iter().zip(&deals).enumerate() {
        papers.push((miknah_terms::derive::offer_digest(t)?, d, vec![offers::payload_original(n, bytes.clone())]));
        docs.push((Kind::Offer, book::paper_id("o-", &t.terms_hash)));
        others.extend(t.names_paying().then(|| t.paying_key.clone()));
        windows.extend(crate::company::items_of_terms(t, None));
    }
    others.sort_unstable();
    others.dedup();
    let mut whole: Vec<(String, U256)> = Vec::new();
    for i in items {
        match whole.iter_mut().find(|(t, _)| t.eq_ignore_ascii_case(&i.terms.token)) {
            Some((_, sum)) => *sum = miknah_standard::ladder::plus(sum, &i.stake),
            None => whole.push((i.terms.token.clone(), i.stake)),
        }
    }
    let n = fresh.len();
    let mut note = vec![crate::company::note(format!("登记 {n} 份更新过的要约。旧的各份到期之前仍可被接受。"), format!("Register {n} renewed offer(s). The earlier ones may still be accepted until they expire."))];
    note.extend(crate::company::draws(run, &co, &whole)?);
    let own = items.iter().find(|i| registers(i, Some("consent"))).map_or_else(|| co.address.clone(), |i| i.terms.serving_key.clone());
    let side = crate::company::Side::Unopened { others, own };
    let got = crate::company::consents(run, &co, crate::company::Consenting { verb: "offer-resign", head: hex_of(&fresh[0].1.terms_hash), papers, docs, items: windows, note, side, contract: None })?;
    let mut signed = Vec::new();
    for (i, (anew, t, bytes)) in items.iter().zip(fresh) {
        let id = if anew { book::paper_id("o-", &t.terms_hash) } else { i.id.clone() };
        if anew {
            let (why, of) = (i.causes.first().map(Cause::kept).unwrap_or_default(), |k: &str| field(&i.record, k).unwrap_or_default());
            offers::laid(c, &t, &id, bytes, true, ["", of("template"), of("draft"), offers::author(&i.record).name()], &[(WAS, &i.id), (FOR, &why), (AUTO, ""), (offers::PANELS, &i.panels)])?;
            book::change(c, Kind::Offer, &i.id, &[(RESIGNED, Some(&id))])?;
        } else {
            book::change(c, Kind::Offer, &id, &[("by", Some("consent"))])?;
        }
        signed.push(Signed { id: i.id.clone(), now: id, until: t.expiry, rows: Vec::new() });
    }
    Ok((got.rows, signed))
}

fn resign(c: &Ctx, f: &Flags) -> R<Out> {
    let until = match f.int("--valid-days")? {
        Some(n) if !(1..=365).contains(&n) => return Err(Fault::Arg("--valid-days 取 1 至 365".into())),
        Some(n) => Until::Days(n),
        None => Until::Again,
    };
    let by = f.one("--by");
    let got = asked(c, f)?;
    let mut undone: Vec<(String, Fault)> = got.unread.into_iter().map(|(id, _, e)| (id, e)).collect();
    let known = |id: &String| got.items.iter().any(|i| i.id == *id) || undone.iter().any(|(x, _)| x == id);
    let missing: Vec<String> = f.many("--id").into_iter().filter(|id| !known(id)).collect();
    if got.items.is_empty() && undone.is_empty() {
        return Err(Fault::named(E_OFFER_NOTHING, if missing.is_empty() { "没有待重签的要约".to_string() } else { missing.join(", ") }));
    }
    undone.extend(missing.into_iter().map(|id| (id, Fault::named(E_OFFER_NOTHING, "这一份不需要重签"))));
    let can: Vec<&Item> = got.items.iter().filter(|i| i.stage != Stage::NoCandidate || registers(i, by)).collect();
    undone.extend(got.items.iter().filter(|i| !can.iter().any(|x| x.id == i.id)).map(|i| (i.id.clone(), anew(c, i, until).err().unwrap_or_else(|| Fault::named(E_OFFER_NOTHING, i.id.clone())))));
    let seen = figures(&can);
    let head = |m: &mut Rows| m.extend([("feesDigest", s(&seen)), ("until", s(match until { Until::Days(_) => "days", _ => "again" }))]);
    let papers = can.iter().any(|i| !registers(i, by));
    let mut company = Vec::new();
    for chain in chains_of(&can) {
        company.extend(c.company_at(chain)?.map(|_| chain));
    }
    if crate::company::exporting(c) {
        if papers {
            looked(&can, f.one("--fees-seen"))?;
        }
        let (mut rows, mut out) = (Vec::new(), Vec::new());
        for chain in chains_of(&can) {
            let mine: Vec<&Item> = can.iter().copied().filter(|i| i.chain() == chain).collect();
            match proposed(c, &Sending::on(c, chain)?, &mine, until) {
                Ok((written, signed)) => {
                    rows.extend(mine.iter().zip(signed).map(|(i, x)| done_row(i, &Ok(x))));
                    out.push(Out::O(written));
                }
                Err(e) => undone.extend(mine.iter().map(|i| (i.id.clone(), e.clone()))),
            }
        }
        let mut m: Rows = if let [Out::O(only)] = &out[..] { only.clone() } else { vec![("proposals", Out::A(out)), ("sent", Out::B(false))] };
        m.push(("items", Out::A(rows)));
        head(&mut m);
        return if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) };
    }
    if !company.is_empty() && c.flags.sends() {
        return Err(crate::company::proposes(None));
    }
    if !c.flags.sends() {
        let (mut calls, mut fees) = (Vec::new(), Vec::new());
        for chain in chains_of(&can) {
            let run = Sending::on(c, chain)?;
            let mine: Vec<&Item> = can.iter().copied().filter(|i| i.chain() == chain).collect();
            let at = run.at()?;
            let todo = if company.contains(&chain) { Vec::new() } else { grants(c, &run, &mine, by, at)? };
            let registered = mine.iter().filter(|i| registers(i, by) || by == Some("consent") || i.by_consent).count();
            let mut row = vec![("chainId", Out::N(chain))];
            row.extend(crate::fees::purse(&run, &mine[0].terms.token, &c.fund(chain)?, &crate::fees::Work::Offers { approvals: todo.len(), registered }, at)?);
            fees.push(Out::O(row));
            calls.extend(todo.iter().map(|(d, _)| crate::send::called(&miknah_standard::order::hex_of(&d.to), &d.data)));
        }
        let mut m = vec![("approvals", Out::A(calls)), ("chains", Out::A(fees)), ("items", Out::A(can.iter().map(|i| row(i)).collect())), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))];
        head(&mut m);
        return if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) };
    }
    if papers {
        looked(&can, f.one("--fees-seen"))?;
    }
    let (mut rows, mut done, mut txs) = (Vec::new(), 0u64, Vec::new());
    for chain in chains_of(&can) {
        let run = Sending::on(c, chain)?;
        let mine: Vec<&Item> = can.iter().copied().filter(|i| i.chain() == chain).collect();
        let stop = granted(c, &run, &mine, by).err();
        for i in mine {
            let got = match (&stop, crate::stop::between()) {
                (Some(e), _) => Err(e.clone()),
                (None, Err(e)) => Err(e.into()),
                (None, Ok(())) => {
                    crate::stop::one_done();
                    act(c, &run, i, until, by)
                }
            };
            rows.push(done_row(i, &got));
            match got {
                Ok(_) => done += 1,
                Err(e) => undone.push((i.id.clone(), e)),
            }
        }
        txs = vec![("txs", run.txs())];
    }
    let mut m = vec![("done", Out::N(done)), ("items", Out::A(rows)), ("left", Out::N(undone.len() as u64)), ("sent", Out::B(done > 0))];
    m.extend(txs);
    head(&mut m);
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

pub fn auto_on(c: &Ctx, r: &Record) -> bool {
    let Some(id) = field(r, "template").filter(|x| !x.is_empty()) else { return false };
    let on = || -> R<bool> { Ok(compose::cell(&crate::templates::cells(c, id)?, "autoResign") == Some(&miknah_galeed::Value::Bool(true))) };
    on().unwrap_or(false)
}

pub fn automatic(c: &Ctx) -> R<Vec<Signed>> {
    let mut out = Vec::new();
    if c.party != Party::Serving || c.writer_here().is_err() {
        return Ok(out);
    }
    let by_sig = |r: &Record| field(r, "by") != Some("consent");
    let got = sweep(c, &|r| by_sig(r) && auto_on(c, r))?;
    for i in got.items {
        let bench = i.causes.iter().any(|c| matches!(c.why, Why::Covenant | Why::Quote));
        let fees = i.same_fees();
        if !bench || i.alive || i.void || !fees || i.fresh.is_none() || c.company_at(i.chain())?.is_some() {
            continue;
        }
        out.extend(Sending::on(c, i.chain()).and_then(|run| signed(c, &run, &i, Until::Same, false, true)).ok());
    }
    Ok(out)
}

pub fn made_for(c: &Ctx, w: &Cause) -> R<Vec<(Record, Record)>> {
    let all = book::list(c, Kind::Offer)?;
    let old = |r: &Record| field(r, WAS).and_then(|id| all.iter().find(|x| x.id == id)).cloned();
    let made = all.iter().filter(|r| field(r, RESIGNED).is_none() && field(r, FOR).and_then(Cause::read).is_some_and(|k| k.is(w)));
    Ok(made.filter_map(|r| Some((old(r)?, r.clone()))).collect())
}

#[derive(Clone, Debug)]
pub struct Line {
    pub id: String,
    pub now: Option<String>,
    pub saved: bool,
    pub title: String,
    pub paying: Option<String>,
    pub chain: u64,
    pub token: String,
    pub fee: U256,
    pub until: u64,
    pub stage: Stage,
    pub was: Vec<Out>,
    pub new: Vec<Out>,
    pub by_consent: bool,
    pub void: bool,
    pub stake: U256,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub cause: Option<Cause>,
    pub lines: Vec<Line>,
    pub digest: String,
    pub promised: Vec<(u64, String, U256, U256)>,
    pub unread: Vec<(u64, String, String)>,
}

fn named(paying: &str) -> Option<String> {
    (!miknah_terms::form::is_zero_hex(paying)).then(|| paying.to_string())
}

fn fee_rows(x: &Shown) -> Vec<Out> {
    x.rows().into_iter().find_map(|(k, v)| if let ("fees", Out::A(a)) = (k, v) { Some(a) } else { None }).unwrap_or_default()
}

pub fn view(c: &Ctx, w: &Cause) -> R<View> {
    let got = sweep(c, &|_| true)?;
    let items: Vec<Item> = got.items.into_iter().filter(|i| i.for_the(w)).collect();
    let can: Vec<&Item> = items.iter().filter(|i| i.stage != Stage::NoCandidate).collect();
    let mut out = View { cause: items.iter().flat_map(|i| &i.causes).find(|c| c.is(w)).cloned().or_else(|| Some(w.clone())), digest: figures(&can), unread: got.unread.into_iter().map(|(_, chain, e)| (chain, e.token().to_string(), e.detail())).collect(), ..View::default() };
    for i in &can {
        let token = i.terms.token.to_ascii_lowercase();
        if out.promised.iter().any(|(ch, t, ..)| *ch == i.chain() && *t == token) {
            continue;
        }
        let net = c.net(i.chain())?;
        let asked = Asked { net: &net, at: chain_view::height(&net)?.0 };
        let fund = c.fund(i.chain())?;
        let sum = crate::funds::promised(c, &asked, &token, &fund, None)?.iter().fold(U256::ZERO, |x, p| miknah_standard::ladder::plus(&x, &p.stake));
        out.promised.push((i.chain(), token.clone(), sum, asked.balance(&token, &fund)?));
    }
    out.lines = items.iter().map(|i| Line { id: i.id.clone(), now: None, saved: true, title: i.title.clone(), paying: named(&i.terms.paying_key), chain: i.chain(), token: i.terms.token.clone(), fee: i.terms.fee, until: i.terms.expiry, stage: i.stage, was: if i.stage == Stage::FeesMoved { fee_rows(&i.was) } else { Vec::new() }, new: if i.stage == Stage::FeesMoved { fee_rows(&i.now) } else { Vec::new() }, by_consent: i.by_consent, void: i.void, stake: i.stake }).collect();
    for (old, new) in made_for(c, w)? {
        let t = crate::drafts::payload_of(c, &old)?.payload;
        out.lines.push(Line { id: old.id.clone(), now: Some(new.id.clone()), saved: field(&new, "saved").is_some(), title: book::title(&t.document), paying: named(&t.terms.paying_key), chain: t.terms.chain_id, token: t.terms.token.clone(), fee: t.terms.fee, until: t.terms.expiry, stage: Stage::ToResign, was: Vec::new(), new: Vec::new(), by_consent: false, void: false, stake: U256::ZERO });
    }
    Ok(out)
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "offer-updates" => updates(c, f),
        "offer-resign" => resign(c, f),
        _ => return None,
    })
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cause_is_kept_and_read_back_and_one_of_the_bench_names_its_judge() {
        let quote = Cause { why: Why::Quote, address: "0xA1".into(), guild: true };
        let back = Cause::read(&quote.kept()).expect("read");
        assert!(back.is(&Cause { why: Why::Covenant, address: "0xa1".into(), guild: false }), "one judge moved both: one line of offers");
        assert!(!back.is(&Cause { address: "0xb2".into(), ..quote.clone() }), "victim: one who reads the offers of another judge as answered");
        assert!(back.is(&Cause::plain(Why::Quote)) && !back.is(&Cause::plain(Why::Fund)));
        assert_eq!(Why::ALL.map(|w| Why::of(w.word())), Why::ALL.map(Some));
        assert_eq!((Cause::plain(Why::Key).kept(), Cause::read("nothing")), ("key".to_string(), None));
    }
}
