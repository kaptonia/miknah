use miknah_chain::{read, view, Net};
use miknah_file::read::{Document, Kind as Sort};
use miknah_link::payload::Payload;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_literals::literals as lit;
use miknah_literals::misuse::lang;
use miknah_scan::consents::Verdict;
use miknah_standard::chain::{Asked, Standing};
use miknah_standard::gate::Act;
use miknah_standard::offered::{self, Facts, Word};
use miknah_standard::order::{bytes_of, hex_of, ContractTerms, Deal};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::compose::{self, Parties};
use miknah_terms::derive::{offer, offer_digest, Party};
use miknah_terms::doc::{Terms, Who};
use miknah_terms::fee::escrow;
use miknah_terms::form;
use miknah_terms::u256::U256;
use miknah_vault::sign::Purpose;

use crate::answer::{count, ok, s};
use crate::book::{self, Paper, Written};
use crate::drafts::payload_of;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, Sending, Then, Told};
use crate::shared::Flags;

pub const PICK: &str = "pick";
const EXPIRY: &str = "expiry";
const DAY: u64 = 86_400;

fn logic() -> String {
    k7::LOGIC.to_ascii_lowercase()
}

pub struct Judged {
    pub word: Word,
    pub now: u64,
}

pub fn judged(c: &Ctx, net: &Net, at: u64, r: &Record, p: &Paper) -> R<Judged> {
    let t = &p.payload.terms;
    let o = offer(t)?;
    let asked = Asked { net, at };
    let now = view::now(net, at)?.0.timestamp;
    let hash = o.struct_hash();
    let taken = asked.taken(&hash)?;
    let activated = c.party == Party::Paying && taken && mine_stands(c, &asked, t, &hash)?;
    let sig = p.payload.sig.as_deref().filter(|x| !x.is_empty()).map(|x| bytes_of("签名", x)).transpose()?;
    let voided = !taken && !offered::agreed(&asked, t.chain_id, &logic(), &o, sig.as_deref())?;
    let needs_resign = c.party == Party::Serving && (!t.serving_payout.eq_ignore_ascii_case(&c.payout()?) || !t.serving_fund.eq_ignore_ascii_case(&c.fund()?) || !asked.current(&t.serving_key)?.eq_ignore_ascii_case(&t.serving_key));
    let facts = Facts {
        activated,
        superseded: superseded(c, r, &p.payload, now)?,
        taken,
        resigned: field(r, "resigned").is_some(),
        voided,
        expired: offered::expired(now, t.expiry),
        needs_resign,
        candidates_moved: false,
    };
    Ok(Judged { word: offered::state(&facts, c.party), now })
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

fn mine_stands(c: &Ctx, asked: &Asked<'_>, t: &Terms, hash: &[u8; 32]) -> R<bool> {
    let (keys, fund) = (c.keys()?, c.fund()?);
    let mut payers: Vec<(&str, &str)> = keys.iter().flat_map(|k| [(k.as_str(), k.as_str()), (k.as_str(), fund.as_str())]).collect();
    if t.names_paying() {
        payers.push((&t.paying_key, &t.paying_fund));
    }
    payers.sort_unstable();
    payers.dedup();
    let spots: Vec<String> = payers.iter().flat_map(|(k, f)| (0..t.candidates.len() as u64).map(move |p| miknah_terms::derive::instance_of(&logic(), &miknah_terms::derive::contract_id(hash, k, f, p)))).collect();
    read::ahead_codes(asked.net, &spots, asked.at);
    for i in &spots {
        if asked.standing(i)? == Standing::Ours {
            return Ok(true);
        }
    }
    Ok(false)
}

fn kind(c: &Ctx) -> Kind {
    if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived }
}

fn found(c: &Ctx, id: &str) -> R<(Record, Paper)> {
    let r = book::get(c, kind(c), id)?;
    let p = payload_of(c, &r)?;
    Ok((r, p))
}

struct Nets<'a> {
    c: &'a Ctx,
    held: Vec<(u64, Result<(Net, u64), Fault>)>,
}

impl Nets<'_> {
    fn on(&mut self, chain: u64) -> Result<(Net, u64), Fault> {
        if let Some((_, r)) = self.held.iter().find(|(c, _)| *c == chain) {
            return r.clone();
        }
        let got = self.c.net(chain).and_then(|n| Ok((n.clone(), view::height(&n)?.0)));
        self.held.push((chain, got.clone()));
        got
    }
}

fn row(c: &Ctx, nets: &mut Nets<'_>, r: &Record, p: &Paper) -> (Rows, Option<Word>, Option<Fault>) {
    let t = &p.payload.terms;
    let got = nets.on(t.chain_id).and_then(|(net, at)| judged(c, &net, at, r, p));
    let word = got.as_ref().ok().map(|j| j.word);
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
    m.extend(field(r, PICK).and_then(|n| n.parse::<u64>().ok()).map(|n| (PICK, Out::N(n))));
    m.extend(crate::theirs::said(c.party, author(r), vec![("title", s(book::title(&p.payload.document)))]));
    (m, word, got.err())
}

const DONE: [Word; 6] = [Word::Activated, Word::Superseded, Word::Taken, Word::Resigned, Word::Voided, Word::Expired];

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let mut nets = Nets { c, held: Vec::new() };
    let (mut rows, mut unread): (Vec<Out>, Vec<u64>) = (Vec::new(), Vec::new());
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
        let (m, word, stop) = row(c, &mut nets, &r, &p);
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
    Ok(ok(m))
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let (r, p) = found(c, f.need("--id")?)?;
    let mut nets = Nets { c, held: Vec::new() };
    let (head, word, stop) = row(c, &mut nets, &r, &p);
    let t = &p.payload.terms;
    let head = head.into_iter().filter(|(k, _)| *k != crate::theirs::KEY && *k != "title").collect();
    let candidates = t.candidates.iter().enumerate().map(|(i, x)| {
        Out::O(vec![
            ("address", s(x.who.address())),
            ("choosable", Out::Null),
            ("escrow", crate::templates::escrow_row(t, i)),
            ("kind", s(if matches!(x.who, Who::Judge(_)) { "judge" } else { "guild" })),
            ("quote", book::out_of(&x.quote.to_value())),
            ("quoteHash", s(hex_of(&x.quote.hash()))),
            ("why", s("unread")),
        ])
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

fn candidate_typed(text: &str) -> R<miknah_galeed::Value> {
    let text = text.trim();
    if miknah_galeed::hexform::is_hex20(&text.to_ascii_lowercase()) || form::pointer(text).is_some() {
        return Err(Fault::Arg(format!("--candidate {text}:只给了地址,而这一版不读候选的约法与报价;请给写全 judge(或 guild)、amanahHash、quote 的一份")));
    }
    let bytes = if text.starts_with('{') { text.as_bytes().to_vec() } else { book::read_file(text, 1 << 20)? };
    book::typed_json(&bytes).map_err(|t| Fault::Arg(format!("--candidate 读不成 JSON:{t}")))
}

pub const WORDS_BY: &str = "words";

pub fn author(r: &Record) -> Party {
    field(r, WORDS_BY).and_then(Party::of).unwrap_or(Party::Serving)
}

pub fn standing_from(c: &Ctx, template: &str) -> R<usize> {
    let mut nets = Nets { c, held: Vec::new() };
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
            let named = crate::templates::payer(&cells).filter(|_| f.one("--paying").is_none()).map(|(k, v)| (k.to_string(), v.to_string()));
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
                book::keep_annex(c, b)?;
            }
            classes = p.terms.claim_types.iter().cloned().zip(p.enclosures.iter().cloned()).collect();
            let typed = given.iter().map(|x| candidate_typed(x)).collect::<R<Vec<_>>>()?;
            compose::lay(&mut cells, "candidates", miknah_galeed::Value::Arr(typed));
            let cells = compose::settled(cells)?;
            let to = if p.terms.names_paying() { vec![(p.terms.paying_key.clone(), p.terms.paying_fund.clone())] } else { Vec::new() };
            (cells, to, id.to_string(), crate::drafts::author(c, &r))
        }
        _ => return Err(Fault::Arg("要 --template 或 --draft".into())),
    };
    compose::lay(&mut cells, "autoResign", miknah_galeed::Value::Bool(false));
    let short = compose::missing(&cells, Party::Serving);
    if !short.is_empty() {
        return Err(Fault::named("E_TEMPLATE_SHORT", short.join("、")));
    }
    for p in f.many("--paying") {
        let (key, fund) = p.split_once('=').unwrap_or((&p, &p));
        let (key, fund) = (key.to_ascii_lowercase(), fund.to_ascii_lowercase());
        if !miknah_galeed::hexform::is_hex20(&key) || !miknah_galeed::hexform::is_hex20(&fund) {
            return Err(Fault::Arg("--paying 的形是 地址[=金库]".into()));
        }
        to.push((key, fund));
    }
    let copies = f.int("--copies")?;
    if copies.is_some() && !to.is_empty() {
        return Err(Fault::Arg("--copies 只用在不限付款方时".into()));
    }
    let copies = copies.unwrap_or(1);
    if !(1..=10).contains(&copies) || to.len() > 20 {
        return Err(Fault::Arg("不限付款方至多 10 份,指名至多 20 位".into()));
    }
    let (who, payout, fund) = (c.who()?, c.payout()?, c.fund()?);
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
    Ok(ToSign { papers: out, words, template: f.one("--template").unwrap_or_default().to_string(), draft })
}

pub fn exposed(c: &Ctx, net: &Net, at: u64) -> R<Out> {
    let who = c.who()?;
    let held = crate::fault::present(miknah_vault::store::read_consents(&c.data, &who))?.unwrap_or_default();
    let w = miknah_scan::consents::watch(c.chain_home()?, net, &c.keys()?, &held, &[], net.standard_from(), at)?;
    Ok(match w.verdict {
        Verdict::Strange => Out::B(true),
        Verdict::Clear => Out::B(false),
        Verdict::Unsettled { .. } => Out::Null,
    })
}

fn granted(c: &Ctx, run: &Sending<'_>, token: &str, amount: U256, at: u64, but: Option<&str>) -> R<Vec<(miknah_chain::send::Deed, U256)>> {
    let (fund, asked) = (c.fund()?, Asked { net: &run.net, at });
    if !fund.eq_ignore_ascii_case(&run.who) && !asked.bound(&run.who, &fund)? {
        return Err(Fault::down("A1", "E_FUND_UNBOUND", format!("外部金库 {fund} 尚未绑定")));
    }
    let needs = run.needs_but(token, &[miknah_standard::precheck::Move { from: c.party, fund, amount }], but, at)?;
    run.allowed(token, &needs)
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
    Ok(each.into_iter().fold(U256::ZERO, |m, x| if x.cmp_u(&m) == core::cmp::Ordering::Greater { x } else { m }))
}

fn deal_of(t: &Terms, pick: u64) -> R<Deal> {
    let o = offer(t)?;
    let quote = t.candidates.get(pick as usize).ok_or_else(|| Fault::Arg("没有这一位候选".into()))?.quote.bytes.clone();
    Ok(Deal::of(t.chain_id, ContractTerms { paying_key: t.paying_key.clone(), paying_fund: t.paying_fund.clone(), offer: o, pick }, &quote)?)
}

fn sign(c: &Ctx, f: &Flags) -> R<Out> {
    let todo = papers(c, f)?;
    let first = &todo.papers.first().ok_or_else(|| Fault::State("一份也没有".into()))?.terms;
    let by_consent = f.one("--by").is_some();
    let run = Sending::on(c, first.chain_id)?;
    let at = run.at()?;
    let stake = staked(&Asked { net: &run.net, at }, first)?;
    let mut m = vec![("candidates", book::candidate_rows(first)), ("escrow", Out::A((0..first.candidates.len()).map(|i| crate::templates::escrow_row(first, i)).collect()))];
    let mut approvals = Vec::new();
    if !stake.is_zero() {
        let all = (0..todo.papers.len()).fold(U256::ZERO, |x, _| miknah_standard::ladder::plus(&x, &stake));
        approvals = granted(c, &run, &first.token, all, at, None)?;
        m.push(("exposed", exposed(c, &run.net, at)?));
    }
    if !c.flags.sends() {
        let mut rows = Vec::new();
        for p in &todo.papers {
            let mut row = vec![("expiry", Out::N(p.terms.expiry)), ("paying", s(&p.terms.paying_key))];
            if by_consent {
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
    let batch = if todo.papers.len() > 1 { book::fresh_id("b-")? } else { String::new() };
    let (mut rows, mut undone) = (Vec::new(), Vec::new());
    for p in todo.papers {
        match sign_one(c, &run, p, by_consent, [&batch, &todo.template, &todo.draft, todo.words.name()]) {
            Ok(r) => rows.push(Out::O(r)),
            Err(e) => undone.push((format!("#{}", rows.len() + undone.len() + 1), e)),
        }
    }
    m.extend([("offers", Out::A(rows)), ("sent", Out::B(undone.is_empty())), ("txs", run.txs())]);
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

fn sign_one(c: &Ctx, run: &Sending<'_>, p: Written, by_consent: bool, [batch, template, draft, words]: [&str; 4]) -> R<Rows> {
    let t = p.terms.clone();
    let digest = offer_digest(&t)?;
    let id = book::paper_id("o-", &t.terms_hash);
    let mut m = vec![("expiry", Out::N(t.expiry)), ("id", s(&id)), ("offerDigest", s(hex_of(&digest))), ("paying", s(&t.paying_key)), ("termsHash", s(hex_of(&t.terms_hash)))];
    let paper = if by_consent {
        let paper = p.paper(Some(""))?;
        consented(c, run, &deal_of(&t, 0)?, digest, (Kind::Offer, &id), &mut m)?;
        paper
    } else {
        let sig = c.signer(Purpose::Agree)?.agree(&digest)?;
        m.push(("sig", s(&sig)));
        p.paper(Some(&sig))?
    };
    let expiry = t.expiry.to_string();
    let f = book::fields(&[("batch", batch), (EXPIRY, &expiry), ("template", template), ("draft", draft), (WORDS_BY, words), ("by", if by_consent { "consent" } else { "sig" })]);
    book::put(c, Kind::Offer, &id, &f, &[(book::PAYLOAD.to_string(), paper.bytes)])?;
    if !draft.is_empty() {
        book::change(c, Kind::Draft, draft, &[("offer", Some(&id))])?;
    }
    Ok(m)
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
        let at = book::landing(f.need("--out")?, &miknah_file::names::offer(lang(), &book::title(&p.payload.document), &mark, ""), ids.len() == 1)?;
        todo.push((r, p, at));
    }
    if let Some((_, _, at)) = todo.iter().find(|(_, _, at)| std::fs::symlink_metadata(at).is_ok()) {
        return Err(Fault::Exists(at.display().to_string()));
    }
    let mut files = Vec::new();
    for (r, p, at) in todo {
        let mut m = book::save(&at, &p.bytes)?;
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
    let stopped = match stood {
        Word::Expired => Some("E_OFFER_EXPIRED"),
        Word::Voided => Some("E_OFFER_KEY_RETIRED"),
        _ => None,
    };
    if let Some(why) = stopped {
        m.retain(|(k, _)| *k != "activatable");
        m.extend([("activatable", Out::B(false)), ("why", s(why))]);
    }
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let o = crate::drafts::opened(f.need("--file")?, Sort::Offer)?;
    let Document::Payload(p) = &o.document else { return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word())) };
    let t = &p.terms;
    let who = c.who()?;
    if t.names_paying() && !t.paying_key.eq_ignore_ascii_case(&who) {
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
    let mut nets = Nets { c, held: Vec::new() };
    let (_, word, _) = row(c, &mut nets, &r, &paper);
    let mut m = vec![
        ("candidates", Out::A(t.candidates.iter().map(|x| Out::O(vec![("address", s(x.who.address())), ("choosable", Out::Null), ("why", s("unread"))])).collect())),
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
    book::change(c, Kind::OfferReceived, &r.id, &[(PICK, Some(&pick.to_string()))])?;
    let x = &t.candidates[pick as usize];
    Ok(ok(vec![("candidate", s(x.who.address())), ("escrow", crate::templates::escrow_row(t, pick as usize)), (PICK, Out::N(pick)), ("quoteHash", s(hex_of(&x.quote.hash())))]))
}

pub fn deal_with(t: &Terms, who: &str, fund: &str, pick: u64) -> R<Deal> {
    let mut d = deal_of(t, pick)?;
    d.terms.paying_key = who.to_string();
    d.terms.paying_fund = fund.to_string();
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
        Word::Voided => return Err(Fault::down("A1", "E_OFFER_KEY_RETIRED", "服务方的签名不成立,又没有登记过同意")),
        _ => {}
    }
    let d = deal_with(t, &run.who, &c.fund()?, pick)?;
    let at = run.at()?;
    let stake = stake(&Asked { net: &run.net, at }, t, pick, Party::Paying)?;
    let fund = c.fund()?;
    let approvals = granted(c, &run, &t.token, stake, at, Some(&r.id))?;
    let digest = d.contract_digest();
    let mut m = vec![("contractDigest", s(hex_of(&digest))), ("contractId", s(hex_of(&d.id))), ("expiry", Out::N(t.expiry)), ("instance", s(&d.instance)), (PICK, Out::N(pick)), ("escrow", crate::templates::escrow_row(t, pick as usize))];
    if !c.flags.sends() {
        m.extend([("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        if f.one("--by").is_some() {
            m.extend(consent_looked(&run, &d, digest, Digest::Same)?);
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
        c.signer(Purpose::Agree)?.agree(&digest)?
    };
    let bytes = miknah_link::compose::receipt_bytes(&p.payload, &run.who, &fund, pick, &sig)?;
    let mut held = r.fields.clone();
    held.retain(|(k, _)| k != PICK);
    held.push((PICK.into(), pick.to_string()));
    book::put(c, Kind::OfferReceived, &r.id, &held, &[(book::RECEIPT.to_string(), bytes.clone())])?;
    m.extend([("receiptText", s(miknah_link::transport::encode(lit::PREFIX_RECEIPT, &bytes))), ("sent", Out::B(true)), ("txs", run.txs())]);
    Ok(ok(m))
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
