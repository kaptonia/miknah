use miknah_chain::Net;
use miknah_file::texts::{self, Text};
use miknah_literals::json::Out;
use miknah_scan::consents::{self, OwnPaper, Verdict, Watched};
use miknah_standard::consent::Paper;
use miknah_standard::order::hex_of;
use miknah_store::consents::Consent;
use miknah_store::record::Kind;
use miknah_store::seam::Box_;
use miknah_terms::derive::{offer_digest, Party};

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{present, Fault, Rows, R};
use crate::home::Ctx;
use crate::shared::Flags;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    pub kind: Kind,
    pub id: String,
    pub title: String,
    pub paper: Paper,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub key: String,
    pub digest: String,
    pub tx: String,
    pub block: u64,
    pub at: Option<u64>,
    pub document: Option<Named>,
    pub local: bool,
    pub acknowledged: bool,
}

impl Row {
    pub fn strange(&self) -> bool {
        !self.local && !self.acknowledged
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub chain: u64,
    pub rows: Vec<Row>,
    pub why: Option<(String, String)>,
}

impl Seen {
    pub fn whole(&self) -> bool {
        self.why.is_none()
    }

    pub fn strange(&self) -> usize {
        self.rows.iter().filter(|r| r.strange()).count()
    }
}

struct Shelf {
    papers: Vec<OwnPaper>,
    named: Vec<Named>,
}

impl Shelf {
    fn put(&mut self, kind: Kind, id: &str, title: &str, paper: Paper, digest: [u8; 32]) {
        if self.papers.iter().any(|p| p.digest == digest) {
            return;
        }
        self.papers.push(OwnPaper { contract: self.named.len().to_string(), paper: paper.clone(), digest });
        self.named.push(Named { kind, id: id.to_string(), title: title.to_string(), paper });
    }
}

fn shelf(c: &Ctx, chain: u64) -> R<Shelf> {
    let mut out = Shelf { papers: Vec::new(), named: Vec::new() };
    for r in book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })? {
        let p = crate::drafts::payload_of(c, &r)?.payload;
        let t = &p.terms;
        if t.chain_id != chain {
            continue;
        }
        let title = book::title(&p.document);
        out.put(r.kind, &r.id, &title, Paper::Offer, offer_digest(t)?);
        if let Some(x) = crate::offers::stored_receipt(c, &r)? {
            let d = crate::offers::deal_with(c, t, &x.paying_key, &x.paying_fund, x.pick)?;
            out.put(r.kind, &r.id, &title, Paper::Contract, d.contract_digest());
        }
    }
    let amended = book::list(c, Kind::Amendment)?;
    let claimed = book::list(c, Kind::Claim)?;
    for k in book::all_kept(c)?.into_iter().filter(|k| k.chain == chain) {
        let (id, title) = (book::contract_record(k.chain, &k.instance), crate::contracts::title_of(&k));
        let mut links = Vec::new();
        for r in amended.iter().filter(|r| r.id.starts_with(&format!("{id}-a"))) {
            links.push(miknah_amend::envelope::envelope(&book::part(c, Box_::Contracts, &r.id, book::ENVELOPE)?)?.amendment);
        }
        let mut settles = Vec::new();
        for r in claimed.iter().filter(|r| r.id.starts_with(&format!("{id}-c"))) {
            for part in [book::SETTLE_OFFER, crate::settles::THEIRS].into_iter().filter(|p| r.part(p).is_some()) {
                let text = String::from_utf8(book::part(c, Box_::Contracts, &r.id, part)?).unwrap_or_default();
                if let Ok(Text::Settle(x)) = texts::read(&text) {
                    settles.push((x.claim, x.amount, x.expiry));
                }
            }
        }
        for (paper, digest) in miknah_standard::consent::papers(&k.deal, &links, k.deal.offer().claim_types.len() as u64, &settles) {
            out.put(Kind::Contract, &id, &title, paper, digest);
        }
    }
    Ok(out)
}

fn watched(c: &Ctx, net: &Net, at: u64, papers: &[OwnPaper]) -> R<Watched> {
    let held = present(miknah_vault::store::read_consents(&c.data, &c.who()?))?.unwrap_or_default();
    Ok(consents::watch(net, &c.keys_on(net.chain())?, &held, papers, net.standard_from(), at)?)
}

pub fn exposed(c: &Ctx, net: &Net, at: u64) -> R<Option<bool>> {
    Ok(match watched(c, net, at, &[])?.verdict {
        Verdict::Strange => Some(true),
        Verdict::Clear => Some(false),
        Verdict::Unread => None,
    })
}

pub fn on_chain(c: &Ctx, chain: u64) -> R<Seen> {
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let Shelf { papers, named } = shelf(c, chain)?;
    let w = watched(c, &net, at, &papers)?;
    let held = present(miknah_vault::store::read_consents(&c.data, &c.who()?))?.unwrap_or_default();
    let rows = w.rows.iter().map(|x| {
        let digest = hex_of(&x.digest);
        let kept = held.find(chain, &digest);
        Row {
            chain,
            key: x.key.to_ascii_lowercase(),
            tx: x.tx.clone(),
            block: x.block,
            at: crate::standing::stamped(&net, x.block),
            document: x.paper.as_ref().and_then(|(n, _)| named.get(n.parse::<usize>().ok()?)).cloned(),
            local: kept.is_some_and(|k| k.own),
            acknowledged: kept.is_some_and(|k| k.acknowledged),
            digest,
        }
    });
    let why = w.read.as_ref().err().map(|f| (f.name().to_string(), f.detail()));
    Ok(Seen { chain, rows: rows.collect(), why })
}

pub fn chains(c: &Ctx) -> R<Vec<u64>> {
    c.asked_chain.map_or_else(|| home_chains(c), |x| Ok(vec![x]))
}

pub fn home_chains(c: &Ctx) -> R<Vec<u64>> {
    let held = miknah_vault::store::home_settings(&c.data, &c.who()?)?.unwrap_or_default();
    Ok(miknah_vault::chains::trade_chains(&held))
}

pub const fn kind_word(k: Kind) -> &'static str {
    match k {
        Kind::Contract => "contract",
        _ => "offer",
    }
}

fn row(r: &Row) -> Out {
    let mut m = vec![("acknowledged", Out::B(r.acknowledged)), ("at", r.at.map_or(Out::Null, Out::N)), ("block", Out::N(r.block)), ("chainId", Out::N(r.chain)), ("digest", s(&r.digest)), ("key", s(&r.key)), ("known", Out::B(r.document.is_some())), ("local", Out::B(r.local)), ("tx", s(&r.tx))];
    m.extend(r.document.as_ref().map(|d| ("document", Out::O(vec![("id", s(&d.id)), ("kind", s(kind_word(d.kind))), ("paper", s(d.paper.name()))]))));
    Out::O(m)
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    if let Some(digest) = f.one("--acknowledge") {
        return acknowledge(c, c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?, digest);
    }
    let (mut rows, mut each, mut undone, mut strange) = (Vec::new(), Vec::new(), Vec::new(), 0u64);
    for chain in chains(c)? {
        match on_chain(c, chain) {
            Ok(x) => {
                strange += x.strange() as u64;
                rows.extend(x.rows.iter().map(row));
                each.push(Out::O(vec![("chainId", Out::N(chain)), ("read", Out::B(x.whole())), ("strange", Out::N(x.strange() as u64))]));
                if let Some((token, why)) = x.why {
                    undone.push((chain.to_string(), Fault::down("A3", token, why)));
                }
            }
            Err(e) => {
                each.push(Out::O(vec![("chainId", Out::N(chain)), ("read", Out::B(false)), ("strange", Out::Null)]));
                undone.push((chain.to_string(), e));
            }
        }
    }
    let m: Rows = vec![("chains", Out::A(each)), ("consents", Out::A(rows)), ("strange", Out::N(strange))];
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

pub const E_CONSENT_UNKNOWN: &str = "E_CONSENT_UNKNOWN";

pub fn acknowledge(c: &Ctx, chain: u64, digest: &str) -> R<Out> {
    let digest = digest.to_ascii_lowercase();
    let seen = on_chain(c, chain)?;
    let r = seen.rows.iter().find(|r| r.digest == digest).ok_or_else(|| Fault::Missing(format!("第 {chain} 条链上本方名下没有这一条登记:{digest}")))?;
    if r.document.is_none() {
        return Err(Fault::named(E_CONSENT_UNKNOWN, format!("本机没有这份文书:{digest}")).with(vec![("consent", row(r))]));
    }
    c.writer_here()?;
    let (document, at) = (r.document.as_ref().map(|d| (d.kind, d.id.clone())), r.at.unwrap_or(c.now));
    miknah_vault::store::change_consents(&c.data, &c.who()?, |held| {
        let own = held.find(chain, &digest).is_some_and(|k| k.own);
        held.put(Consent { chain, digest: digest.clone(), at, own, document, acknowledged: true });
        Ok(())
    })?;
    Ok(ok(vec![("consent", row(&Row { acknowledged: true, ..r.clone() })), ("strange", Out::N(seen.rows.iter().filter(|x| x.strange() && x.digest != digest).count() as u64))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    (verb == "consent-list").then(|| list(c, f))
}
