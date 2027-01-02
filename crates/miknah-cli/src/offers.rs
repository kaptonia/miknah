use miknah_chain::{view, Net};
use miknah_file::read::{Document, Kind as Sort};
use miknah_link::payload::Payload;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_literals::literals as lit;
use miknah_literals::misuse::lang;
use miknah_standard::chain::Asked;
use miknah_standard::gate::Act;
use miknah_standard::offered::{self, Facts, Word};
use miknah_standard::order::{bytes_of, hex_of, ContractTerms, Deal};
use miknah_standard::proposal::{self, Original};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::compose::{self, Parties};
use miknah_terms::derive::{offer, offer_digest, Party};
use miknah_terms::doc::{Terms, Who};
use miknah_terms::fee::escrow;
use miknah_terms::form;
use miknah_terms::u256::U256;

use crate::answer::{count, ok, s};
use crate::book::{self, Paper, Written};
use crate::drafts::payload_of;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, Sending, Then, Told};
use crate::shared::Flags;

pub const PICK: &str = "pick";
pub const PANELS: &str = "panels";
const EXPIRY: &str = "expiry";
pub const DAY: u64 = 86_400;

fn logic() -> String {
    k7::LOGIC.to_ascii_lowercase()
}

pub struct Judged {
    pub word: Word,
    pub facts: Facts,
    pub registered: bool,
}

pub fn judged(c: &Ctx, net: &Net, at: u64, r: &Record, p: &Paper) -> R<Judged> {
    let t = &p.payload.terms;
    let o = offer(t)?;
    let asked = Asked { net, at };
    let now = view::now(net, at)?.0.timestamp;
    let hash = o.struct_hash();
    let taken = asked.taken(&hash)?;
    let activated = c.party == Party::Paying && taken && mine_opened(c, &asked, t, &hash)?;
    let _ = c.decimals(t.chain_id, &t.token);
    let sig = p.payload.sig.as_deref().filter(|x| !x.is_empty()).map(|x| bytes_of("签名", x)).transpose()?;
    let stands = offered::agreed(&asked, t.chain_id, &logic(), &o, sig.as_deref())?;
    let by_key = sig.as_deref().is_some_and(|s| miknah_standard::consent::signed_by(&o.digest(t.chain_id, &logic()), s, &t.serving_key));
    let current = asked.current(&t.serving_key)?.eq_ignore_ascii_case(&t.serving_key);
    let by_company = c.party == Party::Paying || c.company_at(t.chain_id)?.is_some_and(|co| co.eq_ignore_ascii_case(&t.serving_key));
    let unregistered = !taken && !stands && sig.is_none() && current && by_company;
    let needs_resign = c.party == Party::Serving && !ends_moved(c, t)?.is_empty();
    let facts = Facts {
        activated,
        superseded: superseded(c, r, &p.payload, now)?,
        taken,
        resigned: field(r, "resigned").is_some(),
        voided: !taken && !stands && !unregistered,
        expired: offered::expired(now, t.expiry),
        unregistered,
        needs_resign,
        candidates_moved: false,
    };
    Ok(Judged { word: offered::state(&facts, c.party), facts, registered: stands && !(by_key && current) })
}

pub fn ends_moved(c: &Ctx, t: &Terms) -> R<Vec<crate::renew::Why>> {
    let ways = c.ways_on(t.chain_id)?;
    let own = |a: &str| a.eq_ignore_ascii_case(&t.serving_key) && c.keys_on(t.chain_id).is_ok_and(|k| k.iter().any(|k| k.eq_ignore_ascii_case(a)));
    let same = |written: &str, now: &miknah_fundset::ways::Place| written.eq_ignore_ascii_case(&now.at) || now.own && own(written);
    let mut out = Vec::new();
    if ways.payout.as_ref().is_some_and(|p| p.set().is_some() && !same(&t.serving_payout, p)) {
        out.push(crate::renew::Why::Payout);
    }
    if ways.fund.set().is_some() && !same(&t.serving_fund, &ways.fund) {
        out.push(crate::renew::Why::Fund);
    }
    Ok(out)
}

pub fn could_open(c: &Ctx, asked: &Asked<'_>, r: &Record, p: &Payload) -> R<bool> {
    let t = &p.terms;
    let sig = p.sig.as_deref().filter(|x| !x.is_empty()).map(|x| bytes_of("签名", x)).transpose()?;
    if !offered::agreed(asked, t.chain_id, &logic(), &offer(t)?, sig.as_deref())? {
        return Ok(false);
    }
    let Some(x) = stored_receipt(c, r)?.filter(|_| c.party == Party::Paying) else { return Ok(true) };
    let signed = !x.sig.is_empty() && asked.current(&x.paying_key)?.eq_ignore_ascii_case(&x.paying_key);
    let digest = || -> R<[u8; 32]> { Ok(deal_with(c, t, &x.paying_key, &x.paying_fund, x.pick)?.contract_digest()) };
    Ok(signed || asked.consented(&x.paying_key, &digest()?)?)
}

fn superseded(c: &Ctx, r: &Record, p: &Payload, now: u64) -> R<bool> {
    if c.party == Party::Serving || !offered::expired(now, p.terms.expiry) {
        return Ok(false);
    }
    Ok(same_words(c, &r.id, p)?.into_iter().any(|(_, x)| x.terms.expiry > p.terms.expiry))
}

fn same_words<'c>(c: &'c Ctx, but: &str, p: &Payload) -> R<Vec<&'c (String, Payload)>> {
    Ok(received(c)?.iter().filter(|(id, x)| id != but && book::same_but_number(x, p)).collect())
}

fn received(c: &Ctx) -> R<&[(String, Payload)]> {
    if let Some(held) = c.received.get() {
        return Ok(held);
    }
    let held = book::list(c, Kind::OfferReceived)?.into_iter().map(|r| Ok((r.id.clone(), payload_of(c, &r)?.payload))).collect::<R<Vec<_>>>()?;
    Ok(c.received.get_or_init(|| held))
}

fn mine_opened(c: &Ctx, asked: &Asked<'_>, t: &Terms, hash: &[u8; 32]) -> R<bool> {
    let mut spots: Vec<String> = book::all_kept(c)?.into_iter().filter(|k| k.chain == t.chain_id && k.deal.offer().terms_hash == t.terms_hash).map(|k| k.instance).collect();
    let (keys, fund) = (c.keys_on(t.chain_id)?, c.ways_on(t.chain_id)?.fund.at);
    let mut payers: Vec<(&str, &str)> = keys.iter().flat_map(|k| [(k.as_str(), k.as_str()), (k.as_str(), fund.as_str())]).collect();
    if t.names_paying() {
        payers.push((&t.paying_key, &t.paying_fund));
    }
    payers.sort_unstable();
    payers.dedup();
    spots.extend(payers.iter().flat_map(|(k, f)| (0..t.candidates.len() as u64).map(move |p| miknah_terms::derive::instance_of(&logic(), &miknah_terms::derive::contract_id(hash, k, f, p)))));
    Ok(asked.opened(&spots)?.contains(&true))
}

fn kind(c: &Ctx) -> Kind {
    if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived }
}

fn found(c: &Ctx, id: &str) -> R<(Record, Paper)> {
    let r = book::get(c, kind(c), id)?;
    let p = payload_of(c, &r)?;
    Ok((r, p))
}

pub struct Nets<'a> {
    c: &'a Ctx,
    held: Vec<(u64, Result<(Net, u64), Fault>)>,
}

impl<'a> Nets<'a> {
    pub fn new(c: &'a Ctx) -> Nets<'a> {
        Nets { c, held: Vec::new() }
    }

    pub fn on(&mut self, chain: u64) -> Result<(Net, u64), Fault> {
        if let Some((_, r)) = self.held.iter().find(|(c, _)| *c == chain) {
            return r.clone();
        }
        let got = self.c.net(chain).and_then(|n| Ok((n.clone(), view::height(&n)?.0)));
        self.held.push((chain, got.clone()));
        got
    }
}

fn moved(fits: impl FnOnce() -> Vec<miknah_cands::fit::Fit>) -> bool {
    use miknah_cands::fit::{Fit, Why};
    fits().iter().any(|f| matches!(f, Fit::Not(Why::CovenantMoved | Why::QuoteMoved | Why::QuoteWithdrawn)))
}

fn row(c: &Ctx, nets: &mut Nets<'_>, r: &Record, p: &Paper, fits: impl FnOnce() -> Vec<miknah_cands::fit::Fit>) -> (Rows, Option<Word>, Option<Fault>) {
    let t = &p.payload.terms;
    let got = nets.on(t.chain_id).and_then(|(net, at)| judged(c, &net, at, r, p));
    let word = got.as_ref().ok().map(|j| if j.word == Word::Open && moved(fits) { Word::CandidatesMoved } else { j.word });
    let other = if c.party == Party::Serving { &t.paying_key } else { &t.serving_key };
    let mut m = vec![
        ("chainId", Out::N(t.chain_id)),
        ("expiry", Out::N(t.expiry)),
        ("fee", s(t.fee.to_dec())),
        ("id", s(&r.id)),
        ("other", if form::is_zero_hex(other) { Out::Null } else { s(other) }),
        ("state", word.map_or(Out::Null, |w| s(w.word()))),
        ("token", s(&t.token)),
    ];
    m.extend(field(r, "batch").map(|b| ("batch", s(b))));
    if c.party == Party::Serving {
        m.extend([("by", s(field(r, "by").unwrap_or("sig"))), ("saved", Out::B(field(r, "saved").is_some()))]);
    }
    m.extend(field(r, PICK).and_then(|n| n.parse::<u64>().ok()).map(|n| (PICK, Out::N(n))));
    m.extend(crate::theirs::said(c.party, author(r), vec![("title", s(book::title(&p.payload.document)))]));
    (m, word, got.err())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kin {
    pub newer: Option<String>,
    pub older: Option<(String, u64)>,
    pub twin: Option<(u64, String, String)>,
    pub contract: Option<(u64, String)>,
}

pub fn kin_of(c: &Ctx, r: &Record, p: &Payload) -> R<Kin> {
    let mut out = Kin::default();
    for k in book::all_kept(c)? {
        let Some(held) = &k.pack else { continue };
        if held.payload.terms.terms_hash == p.terms.terms_hash {
            out.contract = Some((k.chain, k.instance.clone()));
        } else if c.party == Party::Paying && book::same_but_number(&held.payload, p) {
            out.twin = Some((k.chain, k.instance.clone(), book::title(&held.payload.document)));
        }
    }
    if c.party == Party::Paying {
        for (id, x) in same_words(c, &r.id, p)? {
            if x.terms.expiry > p.terms.expiry {
                out.newer = Some(id.clone());
            } else {
                out.older = Some((id.clone(), book::get(c, Kind::OfferReceived, id)?.created));
            }
        }
    }
    Ok(out)
}

pub struct Looked {
    pub got: Result<Judged, Fault>,
    pub contract: Option<(u64, String)>,
    pub fits: Vec<miknah_cands::fit::Fit>,
    pub members: Vec<usize>,
    pub wants: Vec<crate::renew::Cause>,
}

pub fn looked(c: &Ctx, r: &Record, p: &Paper) -> Looked {
    let t = &p.payload.terms;
    let (fits, members): (Vec<_>, Vec<_>) = fits_beside(c, t).into_iter().unzip();
    let mut nets = Nets::new(c);
    let got = nets.on(t.chain_id).and_then(|(net, at)| judged(c, &net, at, r, p));
    let taken = got.as_ref().is_ok_and(|j| j.facts.taken);
    let contract = taken.then(|| nets.on(t.chain_id).and_then(|(net, _)| crate::contracts::owned_on(c, &net)).ok()).flatten().and_then(|m| m.rows.into_iter().find(|x| x.terms_hash == Some(t.terms_hash))).map(|x| (x.chain, x.instance));
    let got = got.map(|j| if j.word == Word::Open && moved(|| fits.clone()) { Judged { word: Word::CandidatesMoved, ..j } } else { j });
    let live = got.as_ref().ok().filter(|j| c.party == Party::Serving && !j.facts.taken && !j.facts.resigned && !j.facts.expired);
    let wants = live.and_then(|j| crate::renew::causes_of(c, t, r, j.facts.voided, &fits, c.now).ok()).unwrap_or_default();
    Looked { got, contract, fits, members, wants }
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub id: String,
    pub title: String,
    pub chain: u64,
    pub expiry: u64,
    pub terms_hash: [u8; 32],
    pub word: Option<Word>,
    pub none_left: bool,
    pub causes: Vec<crate::renew::Cause>,
    pub auto_unsaved: Option<crate::renew::Cause>,
}

fn seen(c: &Ctx, r: &Record, p: &Paper, word: Option<Word>, fits: Option<Vec<miknah_cands::fit::Fit>>, now: Option<u64>) -> Seen {
    use miknah_cands::fit::Fit;
    use crate::renew::{causes_of, Cause, AUTO, FOR};
    let t = &p.payload.terms;
    let live = word.is_some_and(|w| !DONE.contains(&w) || w == Word::Voided);
    let resigned = field(r, "resigned").is_some();
    let causes = match (&fits, now) {
        (Some(fits), Some(now)) if live && !resigned && c.party == Party::Serving && !offered::expired(now, t.expiry) => causes_of(c, t, r, word == Some(Word::Voided), fits, now).unwrap_or_default(),
        _ => Vec::new(),
    };
    let none_left = fits.as_ref().is_some_and(|f| moved(|| f.clone()) && !f.contains(&Fit::Choosable));
    let auto = field(r, AUTO) == Some("true") && field(r, "saved").is_none() && !resigned && word.is_some_and(|w| !DONE.contains(&w));
    Seen { id: r.id.clone(), title: book::title(&p.payload.document), chain: t.chain_id, expiry: t.expiry, terms_hash: t.terms_hash, word, none_left, causes, auto_unsaved: auto.then(|| field(r, FOR).and_then(Cause::read)).flatten() }
}

const DONE: [Word; 6] = [Word::Activated, Word::Superseded, Word::Taken, Word::Resigned, Word::Voided, Word::Expired];

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    listed(c, f).map(|(out, _)| out)
}

pub fn listed(c: &Ctx, f: &Flags) -> R<(Out, Vec<Seen>)> {
    let mut nets = Nets::new(c);
    let (mut rows, mut unread, mut all): (Vec<Out>, Vec<u64>, Vec<Seen>) = (Vec::new(), Vec::new(), Vec::new());
    for r in book::list(c, kind(c))? {
        let p = payload_of(c, &r)?;
        let t = &p.payload.terms;
        if c.asked_chain.is_some_and(|x| x != t.chain_id) {
            continue;
        }
        if let Some(q) = f.one("--q") {
            let said = format!("{} {} {} {}", book::title(&p.payload.document), t.paying_key, t.serving_key, r.id).to_lowercase();
            if !said.contains(&q.to_lowercase()) {
                continue;
            }
        }
        let held = std::cell::OnceCell::new();
        let fits = || held.get_or_init(|| fits_of(c, t)).clone();
        let (m, word, stop) = row(c, &mut nets, &r, &p, fits);
        if matches!(word, Some(Word::NeedsResign | Word::CandidatesMoved | Word::Open)) {
            let _ = fits();
        }
        let now = nets.on(t.chain_id).and_then(|(net, at)| Ok(view::now(&net, at)?.0.timestamp)).ok();
        all.push(seen(c, &r, &p, word, held.get().cloned().or_else(|| (word == Some(Word::Voided)).then(Vec::new)), now));
        let done = word.is_some_and(|w| DONE.contains(&w));
        if match f.one("--tab") {
            Some("done") => !done,
            Some("active") => done,
            Some("out") => c.party == Party::Paying,
            Some("in") => c.party == Party::Serving,
            _ => false,
        } {
            continue;
        }
        if stop.is_some() && !unread.contains(&t.chain_id) {
            unread.push(t.chain_id);
        }
        rows.push(Out::O(m));
    }
    let mut m = vec![("count", count(rows.len())), ("offers", Out::A(rows))];
    if !unread.is_empty() {
        m.push(("unscanned", Out::A(unread.into_iter().map(Out::N).collect())));
    }
    Ok((ok(m), all))
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let (r, p) = found(c, f.need("--id")?)?;
    let mut nets = Nets::new(c);
    let t = &p.payload.terms;
    let fits = fits_of(c, t);
    let (head, word, stop) = row(c, &mut nets, &r, &p, || fits.clone());
    let head = head.into_iter().filter(|(k, _)| *k != crate::theirs::KEY && *k != "title").collect();
    let candidates = t.candidates.iter().enumerate().map(|(i, x)| {
        let mut m = crate::cands::fit_rows(&fits[i]);
        m.extend(vec![
            ("address", s(x.who.address())),
            ("escrow", crate::templates::escrow_row(t, i)),
            ("kind", s(if matches!(x.who, Who::Judge(_)) { "judge" } else { "guild" })),
            ("quote", book::out_of(&x.quote.to_value())),
            ("quoteHash", s(hex_of(&x.quote.hash()))),
        ]);
        Out::O(m)
    });
    let own = |i: usize| escrow(t, i as u64).ok().and_then(|e| if c.party == Party::Serving { e.serving_total } else { e.paying_total });
    let mut m = vec![
        ("candidates", Out::A(candidates.collect())),
        ("escrow", Out::A((0..t.candidates.len()).map(|i| own(i).map_or(Out::Null, |x| s(x.to_dec()))).collect())),
        ("expiry", Out::N(t.expiry)),
        ("judged", book::judged_ok()),
        ("offer", Out::O(head)),
        ("offerDigest", s(hex_of(&offer_digest(t)?))),
        ("taken", word.map_or(Out::Null, |w| Out::B(matches!(w, Word::Taken | Word::Activated)))),
    ];
    m.extend(book::facts(&p.payload));
    if stop.is_some() {
        m.push(("unscanned", Out::A(vec![Out::N(t.chain_id)])));
    }
    m.extend(book::with_words(c, author(&r), &p.payload));
    m.extend(crate::drafts::amount_text(c, f, t)?);
    Ok(ok(m))
}

pub fn fits_of(c: &Ctx, t: &Terms) -> Vec<miknah_cands::fit::Fit> {
    fits_beside(c, t).into_iter().map(|(f, _)| f).collect()
}

fn fits_beside(c: &Ctx, t: &Terms) -> Vec<(miknah_cands::fit::Fit, usize)> {
    let me = c.party_on(t.chain_id).unwrap_or_default();
    let mut parties = vec![t.serving_key.as_str()];
    if t.names_paying() {
        parties.push(&t.paying_key);
    } else if c.party == Party::Paying {
        parties.push(&me);
    }
    crate::cands::fits_beside(c, t, &parties)
}

fn candidate_typed(c: &Ctx, cells: &compose::Cells, text: &str) -> R<miknah_galeed::Value> {
    let text = text.trim();
    if miknah_galeed::hexform::is_hex20(&text.to_ascii_lowercase()) || form::pointer(text).is_some() {
        let who = c.who()?;
        let token = compose::text_in(cells, "token").unwrap_or_default();
        let fee = compose::text_in(cells, "fee").and_then(U256::from_dec);
        return crate::cands::taken_up(c, text, &crate::cands::Pick { chain: book::cell_int(cells, "chainId"), token, fee, parties: &crate::templates::parties(c, cells, &who) });
    }
    let bytes = if text.starts_with('{') { text.as_bytes().to_vec() } else { book::read_file(text, 1 << 20)? };
    book::typed_json(&bytes).map_err(|t| Fault::Arg(format!("--candidate 读不成 JSON:{t}")))
}

pub const WORDS_BY: &str = "words";

pub fn author(r: &Record) -> Party {
    field(r, WORDS_BY).and_then(Party::of).unwrap_or(Party::Serving)
}

pub fn standing_from(c: &Ctx, template: &str) -> R<usize> {
    let mut nets = Nets::new(c);
    let mut live = 0;
    for r in book::list(c, Kind::Offer)?.into_iter().filter(|r| field(r, "template") == Some(template) && field(r, ACTIVATED).is_none()) {
        let p = payload_of(c, &r)?;
        if offered::expired(c.now, p.payload.terms.expiry) {
            continue;
        }
        let (net, at) = nets.on(p.payload.chain_id)?;
        live += usize::from(!DONE.contains(&judged(c, &net, at, &r, &p)?.word));
    }
    Ok(live)
}

pub const ACTIVATED: &str = "activated";

struct ToSign {
    papers: Vec<Written>,
    was: Option<crate::fees::Shown>,
    members: usize,
    panels: String,
    words: Party,
    template: String,
    draft: String,
}

type Drafted = Vec<(miknah_terms::doc::ClaimType, Vec<u8>)>;

fn papers(c: &Ctx, f: &Flags) -> R<ToSign> {
    let days = f.need_int("--valid-days")?;
    if !(1..=365).contains(&days) {
        return Err(Fault::Arg("--valid-days 取 1 至 365".into()));
    }
    let given = f.many("--candidate");
    let mut classes: Drafted = Vec::new();
    let (mut cells, mut to, draft, words) = match (f.one("--template"), f.one("--draft")) {
        (Some(id), _) => {
            if !given.is_empty() {
                return Err(Fault::Arg("给 --template 时候选取模板里的,不收 --candidate".into()));
            }
            let cells = crate::templates::cells(c, id)?;
            let named = miknah_draft::cells::payer(&cells).filter(|_| f.one("--paying").is_none()).map(|(k, v)| (k.to_string(), v.to_string()));
            (cells, named.into_iter().collect(), String::new(), crate::templates::author_at(c, id)?)
        }
        (_, Some(id)) => {
            let r = book::get(c, Kind::Draft, id)?;
            let p = payload_of(c, &r)?.payload;
            if given.is_empty() {
                return Err(Fault::Arg("给 --draft 时要用 --candidate 给候选".into()));
            }
            let mut cells = compose::cells_of(&p.document)?;
            for b in p.enclosures.iter().skip(p.terms.claim_types.len()) {
                book::keep_annex(c, b, crate::drafts::author(c, &r))?;
            }
            classes = p.terms.claim_types.iter().cloned().zip(p.enclosures.iter().cloned()).collect();
            let typed = given.iter().map(|x| candidate_typed(c, &cells, x)).collect::<R<Vec<_>>>()?;
            compose::lay(&mut cells, "candidates", miknah_galeed::Value::Arr(typed));
            let cells = compose::settled(cells)?;
            let to = if p.terms.names_paying() { vec![(p.terms.paying_key.clone(), p.terms.paying_fund.clone())] } else { Vec::new() };
            (cells, to, id.to_string(), crate::drafts::author(c, &r))
        }
        _ => return Err(Fault::Arg("要 --template 或 --draft".into())),
    };
    compose::lay(&mut cells, "autoResign", miknah_galeed::Value::Bool(false));
    let short = miknah_draft::cells::missing(&cells, Party::Serving);
    if !short.is_empty() {
        return Err(Fault::named("E_TEMPLATE_SHORT", short.join("、")));
    }
    let anyone = f.many("--paying").iter().any(|p| p == ANYONE);
    if anyone && (!draft.is_empty() || f.many("--paying").len() > 1) {
        return Err(Fault::Arg(format!("--paying {ANYONE} 单独给,且不与 --draft 同用")));
    }
    if anyone {
        to.clear();
    }
    for p in f.many("--paying").iter().filter(|_| !anyone) {
        let (key, fund) = p.split_once('=').unwrap_or((p, p));
        let (key, fund) = (key.to_ascii_lowercase(), fund.to_ascii_lowercase());
        if !miknah_galeed::hexform::is_hex20(&key) || !miknah_galeed::hexform::is_hex20(&fund) {
            return Err(Fault::Arg("--paying 的形是 地址[=金库]".into()));
        }
        to.push((key, fund));
    }
    let chain = book::cell_int(&cells, "chainId");
    let to = to.into_iter().map(|x| crate::company::purse_of(c, chain, x)).collect::<R<Vec<_>>>()?;
    let copies = f.int("--copies")?;
    if copies.is_some() && !to.is_empty() {
        return Err(Fault::Arg("--copies 只用在不限付款方时".into()));
    }
    let copies = copies.unwrap_or(1);
    if !(1..=10).contains(&copies) || to.len() > 20 {
        return Err(Fault::Arg("不限付款方至多 10 份,指名至多 20 位".into()));
    }
    let who = c.party_on(chain)?;
    let (payout, fund) = (c.payout(chain)?, c.fund(chain)?);
    let (was, members, panels) = refreshed(c, &mut cells, &who, &to)?;
    let expiry = c.now.saturating_add(days * DAY);
    let mut out = Vec::new();
    let each: Vec<Option<(String, String)>> = if to.is_empty() { (0..copies).map(|_| None).collect() } else { to.into_iter().map(Some).collect() };
    for payer in each {
        let mut p = Parties::open(&who, &payout, &fund);
        if let Some((k, v)) = payer {
            (p.paying_key, p.paying_fund) = (k, v);
        }
        out.push(book::write(c, &cells, &p, true, crate::drafts::nonce()?, expiry, &classes)?);
    }
    Ok(ToSign { papers: out, was, members, panels, words, template: f.one("--template").unwrap_or_default().to_string(), draft })
}

fn refreshed(c: &Ctx, cells: &mut compose::Cells, who: &str, to: &[(String, String)]) -> R<(Option<crate::fees::Shown>, usize, String)> {
    let held = miknah_draft::picks::all(cells);
    let was = miknah_draft::trial::terms_of(cells).map(|t| crate::fees::shown(&t, None));
    let token = compose::text_in(cells, "token").unwrap_or_default().to_string();
    let parties: Vec<&str> = std::iter::once(who).chain(to.iter().map(|(k, _)| k.as_str())).collect();
    let fee = compose::text_in(cells, "fee").and_then(U256::from_dec);
    let fresh = crate::cands::fresh(c, &held, &crate::cands::Pick { chain: book::cell_int(cells, "chainId"), token: &token, fee, parties: &parties })?;
    let members = fresh.iter().map(|x| x.members.len()).max().unwrap_or(0);
    let panels = crate::cands::panel_kept(&fresh.iter().map(|x| (x.address.clone(), x.members.clone())).collect::<Vec<_>>());
    compose::lay(cells, "candidates", miknah_galeed::Value::Arr(fresh.into_iter().map(|x| x.value).collect()));
    Ok((was, members, panels))
}

fn batch_named(c: &Ctx, f: &Flags) -> R<Option<String>> {
    let Some(b) = f.one("--batch") else { return Ok(None) };
    let held = book::list(c, Kind::Offer)?.iter().any(|r| field(r, "batch") == Some(b));
    if held { Ok(Some(b.to_string())) } else { Err(Fault::Missing(format!("没有这一批要约:{b}"))) }
}

pub fn exposed(c: &Ctx, net: &Net, at: u64) -> R<Out> {
    Ok(crate::consents::exposed(c, net, at)?.map_or(Out::Null, Out::B))
}

pub fn granted(c: &Ctx, run: &Sending<'_>, token: &str, (amount, room): (U256, U256), at: u64, but: Option<&str>) -> R<Vec<(miknah_chain::send::Deed, U256)>> {
    let (fund, asked) = (c.fund(run.net.chain())?, Asked { net: &run.net, at });
    if !fund.eq_ignore_ascii_case(&run.who) && !asked.bound(&run.who, &fund)? {
        return Err(Fault::down("A1", "E_FUND_UNBOUND", format!("外部金库 {fund} 尚未绑定")));
    }
    let mut needs = run.needs_but(token, &[miknah_standard::precheck::Move { from: c.party, fund, amount }], but, at)?;
    needs.iter_mut().for_each(|n| n.room = room);
    run.allowed(token, &needs)
}

pub fn room_of(asked: &Asked<'_>, t: &Terms, side: Party) -> R<U256> {
    let mut most = U256::ZERO;
    for i in 0..t.candidates.len() as u64 {
        most = more(most, room_at(asked, t, i, side)?);
    }
    Ok(most)
}

pub fn room_at(asked: &Asked<'_>, t: &Terms, pick: u64, side: Party) -> R<U256> {
    if t.candidates.get(pick as usize).is_none_or(|x| x.quote.direct()) {
        return Ok(U256::ZERO);
    }
    let held = miknah_standard::precheck::opening_escrow(asked.net, &deal_of(t, pick)?, asked.at)?;
    Ok(held.map_or(U256::ZERO, |e| miknah_standard::fund::rooms(&e, &t.bond)[usize::from(side == Party::Paying)]))
}

fn more(a: U256, b: U256) -> U256 {
    if b.cmp_u(&a) == core::cmp::Ordering::Greater { b } else { a }
}

pub fn stake(asked: &Asked<'_>, t: &Terms, pick: u64, side: Party) -> R<U256> {
    let of = |e: miknah_terms::fee::Escrow| if side == Party::Serving { e.serving_total } else { e.paying_total };
    let held = match escrow(t, pick).ok() {
        Some(e) if e.lf.is_none() => miknah_standard::precheck::opening_escrow(asked.net, &deal_of(t, pick)?, asked.at)?,
        told => told,
    };
    Ok(held.and_then(of).unwrap_or(U256::ZERO))
}

pub fn staked(asked: &Asked<'_>, t: &Terms) -> R<U256> {
    let each = (0..t.candidates.len() as u64).map(|i| stake(asked, t, i, Party::Serving)).collect::<R<Vec<_>>>()?;
    Ok(each.into_iter().fold(U256::ZERO, more))
}

pub fn deal_of(t: &Terms, pick: u64) -> R<Deal> {
    let o = offer(t)?;
    let quote = t.candidates.get(pick as usize).ok_or_else(|| Fault::Arg("没有这一位候选".into()))?.quote.bytes.clone();
    Ok(Deal::of(t.chain_id, ContractTerms { paying_key: t.paying_key.clone(), paying_fund: t.paying_fund.clone(), offer: o, pick }, &quote)?)
}

pub fn small_enough(p: &Written, by_consent: bool) -> R<()> {
    let bytes = miknah_link::compose::payload_bytes(&p.document, Some(""), &p.enclosures)?.len() as u64;
    match miknah_draft::limits::bytes_over(bytes, by_consent) {
        Some(over) => Err(Fault::named("E_FILE_TOO_LARGE", format!("要约文件超出上限 {over} 字节")).with(vec![("over", Out::N(over))])),
        None => Ok(()),
    }
}

fn sign(c: &Ctx, f: &Flags) -> R<Out> {
    let todo = papers(c, f)?;
    let first = &todo.papers.first().ok_or_else(|| Fault::State("一份也没有".into()))?.terms;
    let company = c.company_at(first.chain_id)?;
    let by_consent = f.one("--by").is_some() || company.is_some();
    if company.is_some() && c.flags.sends() && !crate::company::exporting(c) {
        return Err(crate::company::proposes(None));
    }
    let run = Sending::on(c, first.chain_id)?;
    crate::fees::room(first, todo.members)?;
    todo.papers.iter().try_for_each(|p| small_enough(p, by_consent))?;
    let batch_of = batch_named(c, f)?;
    let at = run.at()?;
    let fees = crate::fees::shown(first, None).today(&Asked { net: &run.net, at }, first);
    let stake = staked(&Asked { net: &run.net, at }, first)?;
    let mut m = vec![("candidates", book::candidate_rows(first)), ("escrow", Out::A((0..first.candidates.len()).map(|i| crate::templates::escrow_row(first, i)).collect())), ("warnings", crate::templates::warnings(first))];
    m.extend(fees.rows());
    let mut approvals = Vec::new();
    if !stake.is_zero() {
        let each = |one: &U256| (0..todo.papers.len()).fold(U256::ZERO, |x, _| miknah_standard::ladder::plus(&x, one));
        let room = room_of(&Asked { net: &run.net, at }, first, Party::Serving)?;
        if company.is_none() {
            approvals = granted(c, &run, &first.token, (each(&stake), each(&room)), at, None)?;
        }
        m.push(("exposed", exposed(c, &run.net, at)?));
    }
    if !c.flags.sends() {
        let work = crate::fees::Work::Offers { approvals: approvals.len(), registered: if by_consent { todo.papers.len() } else { 0 } };
        m.extend(crate::fees::purse(&run, &first.token, &c.fund(first.chain_id)?, &work, at)?);
    }
    fees.agreed(c, todo.was.as_ref())?;
    if crate::company::exporting(c) {
        m.extend(proposed(c, &run, todo, batch_of, &stake)?);
        return Ok(ok(m));
    }
    if !c.flags.sends() {
        let mut rows = Vec::new();
        for p in &todo.papers {
            let mut row = vec![("expiry", Out::N(p.terms.expiry)), ("paying", s(&p.terms.paying_key))];
            if by_consent && company.is_none() {
                row.extend(consent_looked(&run, &deal_of(&p.terms, 0)?, offer_digest(&p.terms)?, Digest::Anew)?);
            }
            rows.push(Out::O(row));
        }
        m.extend([("offers", Out::A(rows)), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        if !approvals.is_empty() {
            m.push(("approvals", Out::A(approvals.iter().map(|(a, _)| crate::send::called(&hex_of(&a.to), &a.data)).collect())));
        }
        return Ok(ok(m));
    }
    run.approve(&approvals, &[], Then::Done)?;
    let batch = match batch_of {
        Some(b) => b,
        None if todo.papers.len() > 1 => book::fresh_id("b-")?,
        None => String::new(),
    };
    let (mut rows, mut undone) = (Vec::new(), Vec::new());
    for p in todo.papers {
        if let Err(stop) = crate::stop::between() {
            undone.push((format!("#{}", rows.len() + undone.len() + 1), stop));
            continue;
        }
        crate::stop::one_done();
        match sign_one(c, &run, p, by_consent, [&batch, &todo.template, &todo.draft, todo.words.name()], &[(PANELS, &todo.panels)]) {
            Ok(r) => rows.push(Out::O(r)),
            Err(e) => undone.push((format!("#{}", rows.len() + undone.len() + 1), e)),
        }
    }
    if rows.is_empty() && crate::stop::stopped() {
        return Err(crate::stop::cancelled());
    }
    m.extend([("offers", Out::A(rows)), ("sent", Out::B(undone.is_empty())), ("txs", run.txs())]);
    if !batch.is_empty() {
        m.push(("batch", s(&batch)));
    }
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

fn proposed(c: &Ctx, run: &Sending<'_>, todo: ToSign, batch: Option<String>, stake: &U256) -> R<Rows> {
    let co = crate::company::checked(run)?;
    let first = &todo.papers[0].terms;
    let mut others: Vec<String> = todo.papers.iter().filter(|p| p.terms.names_paying()).map(|p| p.terms.paying_key.clone()).collect();
    others.sort_unstable();
    others.dedup();
    let deals = todo.papers.iter().map(|p| deal_of(&p.terms, 0)).collect::<R<Vec<_>>>()?;
    let papers = todo.papers.iter().map(|p| p.paper(Some(""))).collect::<R<Vec<_>>>()?;
    let mut each = Vec::new();
    for (i, (p, d)) in todo.papers.iter().zip(&deals).enumerate() {
        each.push((offer_digest(&p.terms)?, d, vec![payload_original(i, papers[i].bytes.clone())]));
    }
    let n = todo.papers.len();
    let mut note = vec![crate::company::note(format!("登记 {n} 份要约。登记之后收不回,到期之前可以被接受;每接受一份开一份合同。"), format!("Register {n} offer(s). A registered offer cannot be withdrawn and may be accepted until it expires; each acceptance opens a contract."))];
    let whole = (0..n).fold(U256::ZERO, |x, _| miknah_standard::ladder::plus(&x, stake));
    note.extend(crate::company::draws(run, &co, &[(first.token.clone(), whole)])?);
    let docs = todo.papers.iter().map(|p| (Kind::Offer, book::paper_id("o-", &p.terms.terms_hash))).collect();
    let got = crate::company::consents(
        run,
        &co,
        crate::company::Consenting { verb: "offer-sign", head: hex_of(&first.terms_hash), papers: each, docs, items: crate::company::items_of_terms(first, None), note, side: crate::company::Side::Unopened { others, own: co.address.clone() }, contract: None },
    )?;
    let batch = match batch {
        Some(b) => b,
        None if n > 1 => book::fresh_id("b-")?,
        None => String::new(),
    };
    let mut rows = Vec::new();
    for (p, paper) in todo.papers.iter().zip(papers) {
        let t = &p.terms;
        let id = book::paper_id("o-", &t.terms_hash);
        laid(c, t, &id, paper.bytes, true, [&batch, &todo.template, &todo.draft, todo.words.name()], &[(PANELS, &todo.panels)])?;
        rows.push(Out::O(vec![("expiry", Out::N(t.expiry)), ("id", s(&id)), ("offerDigest", s(hex_of(&offer_digest(t)?))), ("paying", s(&t.paying_key)), ("termsHash", s(hex_of(&t.terms_hash)))]));
    }
    let mut m = got.rows;
    m.push(("offers", Out::A(rows)));
    m.extend((!batch.is_empty()).then(|| ("batch", s(&batch))));
    Ok(m)
}

pub fn payload_original(i: usize, bytes: Vec<u8>) -> Original {
    let name = if i == 0 { proposal::PAYLOAD_NAME.to_string() } else { proposal::PAYLOAD_NAME.replace(".json", &format!("-{}.json", i + 1)) };
    Original { kind: lit::DOC_LINK.into(), name, bytes }
}

pub fn laid(c: &Ctx, t: &Terms, id: &str, bytes: Vec<u8>, by_consent: bool, [batch, template, draft, words]: [&str; 4], more: &[(&str, &str)]) -> R<()> {
    let expiry = t.expiry.to_string();
    let f = book::fields(&[&[("batch", batch), (EXPIRY, &expiry), ("template", template), ("draft", draft), (WORDS_BY, words), ("by", if by_consent { "consent" } else { "sig" })], more].concat());
    book::put(c, Kind::Offer, id, &f, &[(book::PAYLOAD.to_string(), bytes)])?;
    if !draft.is_empty() {
        book::change(c, Kind::Draft, draft, &[("offer", Some(id))])?;
    }
    Ok(())
}

pub fn sign_one(c: &Ctx, run: &Sending<'_>, p: Written, by_consent: bool, [batch, template, draft, words]: [&str; 4], more: &[(&str, &str)]) -> R<Rows> {
    let t = p.terms.clone();
    let digest = offer_digest(&t)?;
    let id = book::paper_id("o-", &t.terms_hash);
    let mut lost = None;
    let mut m = vec![("expiry", Out::N(t.expiry)), ("id", s(&id)), ("offerDigest", s(hex_of(&digest))), ("paying", s(&t.paying_key)), ("termsHash", s(hex_of(&t.terms_hash)))];
    let paper = if by_consent {
        let paper = p.paper(Some(""))?;
        let before = c.sent.borrow().len();
        let told = consented(c, run, &deal_of(&t, 0)?, digest, (Kind::Offer, &id), &mut m);
        if told.is_err() && c.sent.borrow().len() == before {
            return told.map(|()| m);
        }
        lost = told.err();
        paper
    } else {
        let sig = c.agrees(t.chain_id, &digest)?;
        m.push(("sig", s(&sig)));
        p.paper(Some(&sig))?
    };
    laid(c, &t, &id, paper.bytes, by_consent, [batch, template, draft, words], more)?;
    match lost {
        Some(e) => Err(e.with(m)),
        None => Ok(m),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Digest {
    Same,
    Anew,
}

pub fn consent_looked(run: &Sending<'_>, d: &Deal, digest: [u8; 32], then: Digest) -> R<Rows> {
    let under = miknah_standard::consent::key_of(d, run.c.party).to_string();
    let looked = run.preview(d, &Act::Consent { party: under, digest })?;
    let mut m: Rows = looked.iter().filter(|(k, _)| *k == "tx").cloned().collect();
    if looked.iter().any(|(k, _)| *k == "idle") {
        m.push(("already", Out::B(true)));
    }
    if then == Digest::Anew {
        m.push(("digestChanges", Out::B(true)));
    }
    Ok(m)
}

pub fn registered(c: &Ctx, run: &Sending<'_>, t: &Terms, id: &str) -> R<Rows> {
    let mut m = Vec::new();
    consented(c, run, &deal_of(t, 0)?, offer_digest(t)?, (Kind::Offer, id), &mut m)?;
    book::change(c, Kind::Offer, id, &[("by", Some("consent"))])?;
    Ok(m)
}

pub fn consented(c: &Ctx, run: &Sending<'_>, d: &Deal, digest: [u8; 32], doc: (Kind, &str), m: &mut Rows) -> R<()> {
    let who = run.who.clone();
    miknah_vault::store::change_consents(&c.data, &who, |held| {
        if held.find(d.chain, &hex_of(&digest)).is_none() {
            held.put(miknah_store::consents::Consent { chain: d.chain, digest: hex_of(&digest), at: c.now, own: true, document: Some((doc.0, doc.1.to_string())), acknowledged: false });
        }
        Ok(())
    })?;
    let under = miknah_standard::consent::key_of(d, c.party).to_string();
    match run.whole(d, &Act::Consent { party: under, digest }, &[], Then::Done)? {
        Told::Landed(one) | Told::Out(one) => m.push(("txHash", s(one.tx))),
        Told::Idle(_) => m.push(("already", Out::B(true))),
        Told::Quiet(_, says) => return Err(Fault::State(says.to_string())),
    }
    Ok(())
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    let ids = f.many("--id");
    let mut todo = Vec::new();
    for id in &ids {
        let (r, p) = found(c, id)?;
        let t = &p.payload.terms;
        let mark = if form::is_zero_hex(&t.paying_key) { if ids.len() > 1 { r.id.get(2..8).unwrap_or_default().to_string() } else { String::new() } } else if ids.len() > 1 { t.paying_key.get(2..10).unwrap_or_default().to_string() } else { String::new() };
        let at = book::landing(c, author(&r), f.need("--out")?, &miknah_file::names::offer(lang(), &book::title(&p.payload.document), &mark, ""), ids.len() == 1)?;
        todo.push((r, p, at));
    }
    todo.iter().try_for_each(|(_, _, at)| at.free())?;
    let mut files = Vec::new();
    for (r, p, at) in todo {
        let mut m = at.save(&p.bytes)?;
        m.push(("id", s(&r.id)));
        book::change(c, Kind::Offer, &r.id, &[("saved", Some("true"))])?;
        files.push(Out::O(m));
    }
    Ok(ok(vec![("files", Out::A(files))]))
}

fn paste(c: &Ctx, f: &Flags) -> R<Out> {
    let text = crate::loose::text_of(f.need("--receipt")?)?;
    let miknah_file::texts::Text::Receipt(r) = miknah_file::texts::read(&text)? else {
        return Err(Fault::named("E_TEXT_KIND", "这不是回执"));
    };
    let id = book::paper_id("o-", &miknah_terms::derive::hash32(&r.terms_hash));
    if f.one("--id").is_some_and(|x| x != id) {
        return Err(Fault::named("E_RECEIPT_NO_OFFER", "回执不属于点名的这份要约"));
    }
    let (held, p) = found(c, &id).map_err(|_| Fault::named("E_RECEIPT_NO_OFFER", "本机没有该回执所属的要约"))?;
    let bound = miknah_link::receipt::bind_receipt(&p.payload, &r)?;
    let t = &p.payload.terms;
    let net = c.net(t.chain_id)?;
    let at = view::height(&net)?.0;
    let asked = Asked { net: &net, at };
    let stood = judged(c, &net, at, &held, &p)?.word;
    if stood == Word::Taken {
        return Err(Fault::down("A1", "E_OFFER_TAKEN", "该要约已被接受"));
    }
    let consent = match (r.sig.is_empty(), asked.consented(&r.paying_key, &miknah_terms::derive::digest(t.chain_id, &bound.instance, &bound.contract_id))?) {
        (false, _) => "sig",
        (true, true) => "consent",
        (true, false) => return Err(Fault::down("A1", "E_ACTIVATE_BY_PAYER", "须由付款方自行激活")),
    };
    let bytes = miknah_galeed::canon::canonical(&r.value).map_err(|t| Fault::State(t.name().into()))?;
    book::put(c, Kind::Offer, &id, &held.fields, &[(book::RECEIPT.to_string(), bytes)])?;
    let i = usize::try_from(r.pick).unwrap_or(usize::MAX);
    let mut m = vec![
        ("activatable", Out::B(true)),
        ("candidate", s(t.candidates.get(i).map(|x| x.who.address().to_string()).unwrap_or_default())),
        ("consent", s(consent)),
        ("contractId", s(hex_of(&bound.contract_id))),
        ("escrow", crate::templates::escrow_row(t, i)),
        ("id", s(id)),
        ("instance", s(&bound.instance)),
        ("paying", s(&r.paying_key)),
        ("payingFund", s(&r.paying_fund)),
        ("pick", Out::N(r.pick)),
    ];
    let retired = consent == "sig" && !asked.current(&r.paying_key)?.eq_ignore_ascii_case(&r.paying_key);
    let stopped = match stood {
        Word::Expired => Some("E_OFFER_EXPIRED"),
        Word::Voided | Word::Unregistered => Some("E_OFFER_KEY_RETIRED"),
        _ if retired => Some("E_TEXT_KEY_RETIRED"),
        _ => None,
    };
    if let Some(why) = stopped {
        m.retain(|(k, _)| *k != "activatable");
        m.extend([("activatable", Out::B(false)), ("why", s(why))]);
    }
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let o = crate::drafts::opened(c, f.need("--file")?, Sort::Offer)?;
    let Document::Payload(p) = &o.document else { return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word())) };
    let t = &p.terms;
    let who = c.keys_on(t.chain_id)?;
    if t.names_paying() && !who.iter().any(|k| k.eq_ignore_ascii_case(&t.paying_key)) {
        return Err(Fault::named("E_FILE_PARTY", format!("{} {}", c.party.name(), t.paying_key)));
    }
    let id = book::paper_id("r-", &t.terms_hash);
    let title = book::title(&p.document);
    let followed = same_words(c, &id, p)?.first().map(|(old, _)| old.clone());
    let held = crate::fault::present(book::get(c, Kind::OfferReceived, &id))?;
    let same = held.as_ref().map(|r| payload_of(c, r)).transpose()?.is_some_and(|p| p.bytes == o.bytes);
    let r = match held {
        Some(r) if same => r,
        held => book::put(c, Kind::OfferReceived, &id, &held.map(|r| r.fields).unwrap_or_default(), &[(book::PAYLOAD.to_string(), o.bytes.clone())])?,
    };
    let paper = book::paper_of(o.bytes.clone())?;
    let mut nets = Nets::new(c);
    let fits = fits_of(c, t);
    let (_, word, _) = row(c, &mut nets, &r, &paper, || fits.clone());
    let mut m = vec![
        ("candidates", Out::A(t.candidates.iter().zip(&fits).map(|(x, f)| Out::O([vec![("address", s(x.who.address()))], crate::cands::fit_rows(f)].concat())).collect())),
        ("chainId", Out::N(t.chain_id)),
        ("expiry", Out::N(t.expiry)),
        ("id", s(id)),
        ("serving", s(&t.serving_key)),
        ("state", word.map_or(Out::Null, |w| s(w.word()))),
        ("termsHash", s(hex_of(&t.terms_hash))),
    ];
    m.extend(followed.map(|x| ("followed", s(x))));
    m.extend(crate::theirs::said(c.party, Party::Serving, vec![("title", s(title))]));
    Ok(ok(m))
}

pub fn picked(t: &Terms, said: Option<&str>, r: &Record) -> R<u64> {
    let placed = |n: &str| n.parse::<u64>().ok().filter(|n| *n < t.candidates.len() as u64);
    let by_word = |x: &str| {
        let x = x.trim().to_ascii_lowercase();
        let n = t.candidates.iter().position(|c| c.who.address() == x).or_else(|| x.parse::<usize>().ok()?.checked_sub(1).filter(|n| *n < t.candidates.len()));
        n.map(|n| n as u64).ok_or_else(|| Fault::named("E_OFFER_CAND_OUT", format!("{x} 不在这份要约的候选里")))
    };
    match (said, field(r, PICK)) {
        (Some(x), _) => by_word(x),
        (None, Some(n)) => placed(n).ok_or_else(|| Fault::State("记下的候选不在这份要约里".into())),
        (None, None) if t.candidates.len() == 1 => Ok(0),
        (None, None) => Err(Fault::Arg("要 --candidate,或先用 offer-choose 选定一位".into())),
    }
}

fn choose(c: &Ctx, f: &Flags) -> R<Out> {
    let (r, p) = found(c, f.need("--id")?)?;
    let t = &p.payload.terms;
    let pick = picked(t, f.one("--candidate"), &r)?;
    crate::cands::standing_still(c, t, pick, &[&t.serving_key, &c.party_on(t.chain_id)?])?;
    book::change(c, Kind::OfferReceived, &r.id, &[(PICK, Some(&pick.to_string()))])?;
    let x = &t.candidates[pick as usize];
    let mut m = vec![("candidate", s(x.who.address())), ("escrow", crate::templates::escrow_row(t, pick as usize)), (PICK, Out::N(pick)), ("quoteHash", s(hex_of(&x.quote.hash())))];
    m.extend(crate::fees::shown(t, Some(pick)).rows());
    Ok(ok(m))
}

pub const ANYONE: &str = "any";
pub const E_FUND_NAMED: &str = "E_FUND_NAMED";

pub fn deal_with(c: &Ctx, t: &Terms, who: &str, fund: &str, pick: u64) -> R<Deal> {
    let named = t.names_paying();
    let follows = named && t.paying_fund.eq_ignore_ascii_case(&t.paying_key) && fund.eq_ignore_ascii_case(who) && (c.party == Party::Serving || c.keys_on(t.chain_id)?.iter().any(|k| k.eq_ignore_ascii_case(&t.paying_key)));
    if named && !follows && !t.paying_fund.eq_ignore_ascii_case(fund) {
        return Err(Fault::down("K2", E_FUND_NAMED, format!("要约写定的付款方金库是 {},这里用的是 {fund}", t.paying_fund)).with(vec![("fund", s(&t.paying_fund))]));
    }
    let mut d = deal_of(t, pick)?;
    d.terms.paying_key = if named { t.paying_key.clone() } else { who.to_string() };
    d.terms.paying_fund = if follows { t.paying_fund.clone() } else { fund.to_string() };
    let quote = d.quote.bytes.clone();
    Ok(Deal::of(t.chain_id, d.terms, &quote)?)
}

fn receipt(c: &Ctx, f: &Flags) -> R<Out> {
    let (r, p) = found(c, f.need("--id")?)?;
    let t = &p.payload.terms;
    let pick = picked(t, f.one("--candidate"), &r)?;
    let run = Sending::on(c, t.chain_id)?;
    let j = judged(c, &run.net, run.at()?, &r, &p)?;
    match j.word {
        Word::Taken | Word::Activated => return Err(Fault::down("A1", "E_OFFER_TAKEN", "该要约已被接受")),
        Word::Expired => return Err(Fault::down("A1", "E_OFFER_EXPIRED", "该要约已过期")),
        Word::Voided | Word::Unregistered => return Err(Fault::down("A1", "E_OFFER_KEY_RETIRED", "服务方的签名不成立,又没有登记过同意")),
        _ => {}
    }
    let (company, me) = (c.company_at(t.chain_id)?, c.party_on(t.chain_id)?);
    if company.is_some() && c.flags.sends() && !crate::company::exporting(c) {
        return Err(crate::company::proposes(None));
    }
    let fees = crate::fees::shown(t, Some(pick));
    let members = crate::cands::standing_still(c, t, pick, &[&t.serving_key, &me])?;
    crate::fees::room(t, members.len())?;
    fees.agreed(c, None)?;
    let d = deal_with(c, t, &me, &c.fund(t.chain_id)?, pick)?;
    if company.is_none() && !d.terms.paying_key.eq_ignore_ascii_case(&run.who) && f.one("--by").is_none() {
        return Err(Fault::down("A1", "E_ACTIVATE_BY_PAYER", "要约写的付款方钥已换下,回执上的签名不成立,须由付款方自行激活"));
    }
    let at = run.at()?;
    let asked = Asked { net: &run.net, at };
    let (stake, room) = (stake(&asked, t, pick, Party::Paying)?, room_at(&asked, t, pick, Party::Paying)?);
    let approvals = if company.is_some() { Vec::new() } else { granted(c, &run, &t.token, (stake, room), at, Some(&r.id))? };
    let digest = d.contract_digest();
    let mut m = vec![("contractDigest", s(hex_of(&digest))), ("contractId", s(hex_of(&d.id))), ("expiry", Out::N(t.expiry)), ("instance", s(&d.instance)), (PICK, Out::N(pick)), ("escrow", crate::templates::escrow_row(t, pick as usize))];
    m.extend(fees.rows());
    let receipt = |sig: &str| miknah_link::compose::receipt_bytes(&p.payload, &d.terms.paying_key, &d.terms.paying_fund, pick, sig);
    if crate::company::exporting(c) {
        let co = crate::company::checked(&run)?;
        let originals = vec![payload_original(0, p.bytes.clone()), Original { kind: lit::DOC_RECEIPT.into(), name: proposal::RECEIPT_NAME.into(), bytes: receipt("")? }];
        let mut note = vec![crate::company::note("登记同意这份合同。执行之后由本席钥激活,激活时从公司钱包划托管的钱。", "Register consent to this contract. The seat's own key activates it afterwards, drawing the escrow from the company wallet.")];
        note.extend(crate::company::draws(&run, &co, &[(t.token.clone(), stake)])?);
        let x = crate::company::Consenting {
            verb: "receipt-sign",
            head: hex_of(&t.terms_hash),
            papers: vec![(digest, &d, originals)],
            docs: vec![(Kind::OfferReceived, r.id.clone())],
            items: crate::company::items_of_terms(t, Some(pick)),
            note,
            side: crate::company::Side::Unopened { others: vec![t.serving_key.clone()], own: d.terms.paying_key.clone() },
            contract: None,
        };
        m.extend(crate::company::consents(&run, &co, x)?.rows);
        let bytes = receipt("")?;
        m.push(("receiptText", s(miknah_link::transport::encode(lit::PREFIX_RECEIPT, &bytes))));
        keep_receipt(c, &r, t, pick, members, bytes)?;
        return Ok(ok(m));
    }
    if !c.flags.sends() {
        m.extend([("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        let mut records = 0;
        if f.one("--by").is_some() && company.is_none() {
            let looked = consent_looked(&run, &d, digest, Digest::Same)?;
            records = usize::from(!looked.iter().any(|(k, _)| *k == "already"));
            m.extend(looked);
        }
        if approvals.len() + records > 0 {
            m.push(crate::fees::sends(&run, &crate::fees::Work::Offers { approvals: approvals.len(), registered: records }, at));
        }
        if !approvals.is_empty() {
            m.push(("approvals", Out::A(approvals.iter().map(|(a, _)| crate::send::called(&hex_of(&a.to), &a.data)).collect())));
        }
        return Ok(ok(m));
    }
    run.approve(&approvals, &[], Then::Done)?;
    let sig = if f.one("--by").is_some() {
        consented(c, &run, &d, digest, (Kind::OfferReceived, &r.id), &mut m)?;
        String::new()
    } else {
        c.agrees(t.chain_id, &digest)?
    };
    let bytes = receipt(&sig)?;
    keep_receipt(c, &r, t, pick, members, bytes.clone())?;
    m.extend([("receiptText", s(miknah_link::transport::encode(lit::PREFIX_RECEIPT, &bytes))), ("sent", Out::B(true)), ("txs", run.txs())]);
    Ok(ok(m))
}

fn keep_receipt(c: &Ctx, r: &Record, t: &Terms, pick: u64, members: Vec<String>, bytes: Vec<u8>) -> R<()> {
    let mut held = r.fields.clone();
    held.retain(|(k, _)| k != PICK && k != PANELS);
    held.push((PICK.into(), pick.to_string()));
    let panels = crate::cands::panel_kept(&[(t.candidates[pick as usize].who.address().to_string(), members)]);
    held.extend((!panels.is_empty()).then(|| (PANELS.to_string(), panels)));
    book::put(c, Kind::OfferReceived, &r.id, &held, &[(book::RECEIPT.to_string(), bytes)])?;
    Ok(())
}

pub fn stored_receipt(c: &Ctx, r: &Record) -> R<Option<miknah_link::receipt::Receipt>> {
    if r.part(book::RECEIPT).is_none() {
        return Ok(None);
    }
    Ok(Some(miknah_link::receipt::receipt(&book::part(c, Box_::Templates, &r.id, book::RECEIPT)?)?))
}

pub fn one(c: &Ctx, id: &str) -> R<(Record, Paper)> {
    found(c, id)
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "offer-list" => list(c, f),
        "offer-show" => show(c, f),
        "offer-sign" => sign(c, f),
        "offer-export" => export(c, f),
        "receipt-paste" => paste(c, f),
        "offer-import" => import(c, f),
        "offer-choose" => choose(c, f),
        "receipt-sign" => receipt(c, f),
        _ => return None,
    })
}
