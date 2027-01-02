use miknah_amend::compose::{self, BadCell, Sheet};
use miknah_amend::doc::Amendment;
use miknah_amend::envelope::{envelope, Envelope};
use miknah_file::read::{Document, Kind as Sort};
use miknah_literals::json::Out;
use miknah_literals::literals as lit;
use miknah_literals::misuse::lang;
use miknah_scan::scan;
use miknah_standard::chain::Asked;
use miknah_standard::company::Item;
use miknah_standard::consent::{key_of, signed_by, slot_that_stands};
use miknah_standard::order::{bytes_of, hex_of};
use miknah_standard::proposal::{self, Original};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_term::amend::{self, After, Stage};
use miknah_terms::derive::Party;

use crate::answer::{ok, s, strs};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{Sending, Then};
use crate::shared::Flags;

impl From<BadCell> for Fault {
    fn from(b: BadCell) -> Fault {
        Fault::Arg(format!("修正案的 {} 一格不成形", b.0))
    }
}

fn record_id(o: &Opening, seq: u64) -> String {
    format!("{}-a{seq}", book::contract_record(o.contract.chain, &o.contract.instance))
}

fn held(c: &Ctx, o: &Opening, seq: u64) -> R<Option<(Record, Envelope)>> {
    let id = record_id(o, seq);
    let Some(r) = crate::fault::present(book::get(c, Kind::Amendment, &id))? else { return Ok(None) };
    let e = envelope(&book::part(c, Box_::Contracts, &id, book::ENVELOPE)?)?;
    Ok(Some((r, e)))
}

pub fn kept(c: &Ctx, o: &Opening, seq: u64) -> R<Option<Envelope>> {
    Ok(held(c, o, seq)?.map(|(_, e)| e))
}

fn need(c: &Ctx, o: &Opening, seq: u64) -> R<(Record, Envelope)> {
    held(c, o, seq)?.ok_or_else(|| Fault::Missing(format!("本机没有第 {seq} 份修正案")))
}

struct Kept {
    envelope: Envelope,
    by: Party,
    replaced: Rows,
}

fn keep(c: &Ctx, o: &Opening, mut e: Envelope, by: Party) -> R<Kept> {
    let (mut by, mut replaced) = (by, Vec::new());
    if let Some((r, was)) = held(c, o, e.amendment.seq)? {
        if was.amendment.hash == e.amendment.hash {
            by = book::written_by(&r, c.party);
            e.serving_sig = e.serving_sig.or(was.serving_sig);
            e.paying_sig = e.paying_sig.or(was.paying_sig);
        } else {
            let consents = consent_words(o, &was)?.1;
            let signed: Vec<&str> = [Party::Serving, Party::Paying].into_iter().zip(consents).filter(|(_, x)| *x).map(|(p, _)| p.name()).collect();
            if !signed.is_empty() {
                replaced.push(("replaced", Out::O(vec![("hash", s(hex_of(&was.amendment.hash))), ("signed", strs(signed))])));
            }
        }
    }
    let (bytes, read) = compose::envelope_bytes(&e.document, e.serving_sig.as_deref(), e.paying_sig.as_deref())?;
    let seq = read.amendment.seq;
    book::put(c, Kind::Amendment, &record_id(o, seq), &book::fields(&[("by", by.name()), ("seq", &seq.to_string())]), &[(book::ENVELOPE.to_string(), bytes)])?;
    Ok(Kept { envelope: e, by, replaced })
}

pub fn from_head(c: &Ctx, o: &mut Opening) -> R<Sheet> {
    let last = if o.live.head.seq == 0 { None } else { Some(last_link(c, o)?) };
    Ok(amend::from_head(&o.contract.deal, &o.live, last.as_ref()))
}

fn last_link(c: &Ctx, o: &mut Opening) -> R<Amendment> {
    if let Some((_, e)) = held(c, o, o.live.head.seq)?.filter(|(_, e)| e.amendment.hash == o.live.head.hash) {
        return Ok(e.amendment);
    }
    let instance = o.contract.instance.clone();
    let opened = scan::opened_at(o.events()?, &instance)?;
    let mut built = scan::rebuild(&o.net, &opened, o.at)?;
    let last = built.links.pop().filter(|x| x.amendment.hash == o.live.head.hash);
    Ok(last.ok_or_else(|| Fault::down("A3", "E_A3_REBUILD", "链头那一份修正案还原不出,本机也没有它的文件"))?.amendment)
}

fn nets(o: &Opening, a: &Amendment) -> Rows {
    match amend::after(&o.contract.deal, &o.live, a) {
        Err(n) => vec![("net", Out::Null), ("refusedAt", Out::N(u64::from(n)))],
        Ok(x) => said(&x, a),
    }
}

fn said(x: &After, a: &Amendment) -> Rows {
    let of = |x: Option<miknah_amend::wide::Wide>| x.map_or(Out::Null, |x| s(x.to_dec()));
    let mut m = vec![
        ("bond", s(x.bond.to_dec())),
        ("counted", s(x.counted.to_dec())),
        ("deposit", s(x.deposit.to_dec())),
        ("dues", s(x.dues.to_dec())),
        ("lf", x.lf.map_or(Out::Null, |x| s(x.to_dec()))),
        ("moneyNow", Out::B(Party::ALL.iter().any(|p| x.brings(*p).is_some_and(|x| !x.is_zero())))),
        ("net", Out::O(vec![("paying", of(x.paying)), ("serving", of(x.serving))])),
        ("reserve", s(x.reserve.to_dec())),
        crate::seen::told(&x.figures(a)),
    ];
    if x.paying.is_none() || x.serving.is_none() {
        m.push(("chainDecides", Out::B(true)));
    }
    m
}

fn changes(a: &Amendment) -> Out {
    use miknah_amend::doc::Form;
    let item = |i: &miknah_amend::doc::Item| {
        let mut m = vec![("amount", s(i.amount.to_dec())), ("form", s(match i.form { Form::Once { .. } => "once", Form::Base => "base", Form::Own { .. } => "own" }))];
        match i.form {
            Form::Once { at } => m.push(("at", Out::N(at))),
            Form::Own { period } => m.push(("period", Out::N(period))),
            Form::Base => {}
        }
        Out::O(m)
    };
    Out::O(vec![
        ("bond", s(a.bond.to_dec())),
        ("depositExtra", s(a.deposit_extra.to_dec())),
        ("depositPeriods", Out::N(a.deposit_periods)),
        ("items", Out::A(a.items.iter().map(item).collect())),
        ("notice", Out::N(a.notice)),
        ("refsAdd", strs(a.refs_add.iter().map(|r| &r.address))),
        ("refsRemove", Out::A(a.refs_remove.iter().map(|n| Out::N(*n)).collect())),
    ])
}

fn words(c: &Ctx, by: Party, e: &Envelope) -> Rows {
    let titles = e.amendment.items.iter().map(|i| crate::answer::maybe(i.title.clone())).collect();
    let mut m = vec![("note", s(compose::note_of(&e.document)))];
    if e.amendment.items.iter().any(|i| i.title.is_some()) {
        m.push(("titles", Out::A(titles)));
    }
    m.extend(e.amendment.note.clone().map(|n| ("noteInBlock", s(n))));
    crate::theirs::said(c.party, by, m)
}

fn consent_words(o: &Opening, e: &Envelope) -> R<(Out, [bool; 2])> {
    let asked = Asked { net: &o.net, at: o.at };
    let digest = e.amendment.digest();
    let one = |p: Party, sig: &Option<String>| -> R<Option<&'static str>> {
        if let Some(x) = sig {
            if signed_by(&digest, &bytes_of("签名", x)?, o.live.current(p)) {
                return Ok(Some("sig"));
            }
        }
        Ok(asked.consented(key_of(&o.contract.deal, p), &digest)?.then_some("consent"))
    };
    let (a, b) = (one(Party::Serving, &e.serving_sig)?, one(Party::Paying, &e.paying_sig)?);
    Ok((Out::O(vec![("paying", b.map_or(Out::Null, s)), ("serving", a.map_or(Out::Null, s))]), [a.is_some(), b.is_some()]))
}

#[derive(Clone, Debug)]
pub struct Link {
    pub seq: u64,
    pub hash: String,
    pub stage: Stage,
    pub envelope: Option<Envelope>,
    pub by: Option<Party>,
    pub made: u64,
    pub consents: [bool; 2],
    pub after: Option<Result<After, u8>>,
    pub landed: Option<crate::standing::Landed>,
    pub overtaken: bool,
}

fn registered(c: &Ctx, o: &mut Opening) -> R<Vec<(Link, Option<Record>)>> {
    let mut all: Vec<(u64, String, crate::standing::Landed)> = Vec::new();
    let mut exact = usize::MAX;
    for m in o.events()? {
        match m.log.name {
            "Registered" => {
                let Some((seq, hash)) = m.log.args.first().and_then(|v| v.small().ok()).zip(m.log.args.get(1).and_then(|v| v.word().ok())) else { continue };
                all.push((seq, hex_of(&hash), crate::standing::Landed { tx: m.tx.clone(), block: m.block, at: None }));
            }
            "OverduePaid" | "ClaimEnded" => exact = exact.min(all.len()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (seq, hash, landed) in all {
        let kept = held(c, o, seq)?;
        let overtaken = kept.as_ref().is_some_and(|(_, e)| hex_of(&e.amendment.hash) != hash);
        let (r, e) = kept.filter(|_| !overtaken).map_or((None, None), |(r, e)| (Some(r), Some(e)));
        let (by, made) = r.as_ref().map_or((None, 0), |r| (Some(book::written_by(r, c.party)), r.created));
        out.push((Link { seq, hash, stage: Stage::Registered, envelope: e, by, made, consents: [true; 2], after: None, landed: Some(landed), overtaken }, r));
    }
    let docs: Vec<Option<Amendment>> = out.iter().map(|(l, _)| l.envelope.as_ref().map(|e| e.amendment.clone())).collect();
    for ((l, _), x) in out.iter_mut().zip(amend::walked(&o.contract.deal, &o.live, &docs)).take(exact) {
        l.after = x.map(Ok);
    }
    Ok(out)
}

fn waiting(c: &Ctx, o: &Opening) -> R<Option<(Link, Record)>> {
    let Some((r, e)) = held(c, o, o.live.head.seq + 1)? else { return Ok(None) };
    let (_, consents) = consent_words(o, &e)?;
    let a = &e.amendment;
    let stage = amend::stage(&o.live, a, consents, c.party);
    let after = Some(amend::after(&o.contract.deal, &o.live, a));
    Ok(Some((Link { seq: a.seq, hash: hex_of(&a.hash), stage, by: Some(book::written_by(&r, c.party)), made: r.created, consents, after, landed: None, overtaken: false, envelope: Some(e) }, r)))
}

pub fn next(c: &Ctx, o: &Opening) -> R<Option<Link>> {
    Ok(waiting(c, o)?.map(|(l, _)| l))
}

pub fn links(c: &Ctx, o: &mut Opening) -> R<Vec<Link>> {
    let mut out: Vec<Link> = registered(c, o)?.into_iter().map(|(l, _)| l).collect();
    for l in out.iter_mut().filter_map(|l| l.landed.as_mut()) {
        l.at = crate::standing::stamped(&o.net, l.block);
    }
    out.extend(waiting(c, o)?.map(|(l, _)| l));
    Ok(out)
}

pub fn rows(c: &Ctx, o: &mut Opening) -> R<Out> {
    let mut out = Vec::new();
    for (l, r) in registered(c, o)? {
        let mut m = vec![("hash", s(&l.hash)), ("registered", Out::B(true)), ("seq", Out::N(l.seq)), ("state", s(l.stage.word())), ("tx", s(l.landed.map(|x| x.tx).unwrap_or_default()))];
        if l.overtaken {
            m.push(("overtaken", Out::B(true)));
        }
        if let Some((r, e)) = r.zip(l.envelope) {
            m.extend([("changes", changes(&e.amendment)), ("digest", s(hex_of(&e.amendment.digest())))]);
            m.extend(words(c, book::written_by(&r, c.party), &e));
        }
        out.push(Out::O(m));
    }
    if let Some((l, r)) = waiting(c, o)? {
        if let Some(e) = l.envelope {
            let (consents, _) = consent_words(o, &e)?;
            let mut m = vec![("changes", changes(&e.amendment)), ("consents", consents), ("digest", s(hex_of(&e.amendment.digest()))), ("hash", s(l.hash)), ("registered", Out::B(false)), ("seq", Out::N(l.seq)), ("stale", Out::B(l.stage == Stage::Stale)), ("state", s(l.stage.word()))];
            m.extend(nets(o, &e.amendment));
            m.extend(words(c, book::written_by(&r, c.party), &e));
            out.push(Out::O(m));
        }
    }
    Ok(Out::A(out))
}

fn head(o: &Opening) -> Out {
    let h = &o.live.head;
    Out::O(vec![("counted", s(h.counted.to_dec())), ("dues", s(h.dues.to_dec())), ("hash", s(hex_of(&h.hash))), ("notice", Out::N(h.notice)), ("seq", Out::N(h.seq))])
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let mut m = o.triple();
    let all = rows(c, &mut o)?;
    let all = match (f.int("--seq")?, all) {
        (Some(n), Out::A(a)) => {
            let one: Vec<Out> = a.into_iter().filter(|r| matches!(r, Out::O(m) if m.iter().any(|(k, v)| *k == "seq" && matches!(v, Out::N(x) if *x == n)))).collect();
            if one.is_empty() {
                return Err(Fault::Missing(format!("没有第 {n} 份修正案")));
            }
            Out::A(one)
        }
        (_, all) => all,
    };
    m.extend([("amendments", all), ("head", head(&o))]);
    if f.on("--units-text") {
        let d = c.decimals(o.contract.chain, &o.contract.deal.offer().token)?;
        m.extend([("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(&o.live.head.dues.to_dec(), d, false)))]);
    }
    Ok(ok(m))
}

fn running(o: &Opening) -> R<()> {
    crate::contracts::need_begun(&o.live)?;
    Ok(amend::running(&o.live)?)
}

fn fresh(o: &Opening, a: &Amendment) -> R<()> {
    Ok(amend::fresh(&o.live, a)?)
}

fn draft(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    running(&o)?;
    let mut sheet = from_head(c, &mut o)?;
    if let Some(p) = f.one("--file") {
        let v = book::typed_json(&book::read_file(p, 1 << 20)?).map_err(|t| Fault::Arg(format!("起草档读不成:{t}")))?;
        sheet.read(&v)?;
    }
    for one in f.many("--set") {
        match one.split_once('=').ok_or_else(|| Fault::Arg("--set 的形是 格=值".into()))? {
            ("note", v) => sheet.note = Some(v.to_string()).filter(|n| !n.trim().is_empty()),
            (k, v) => sheet.put(k, v)?,
        }
    }
    if let Some(p) = f.one("--note-md") {
        sheet.note = Some(String::from_utf8(book::read_file(p, 1 << 20)?).map_err(|_| Fault::Arg("说明不是 UTF-8 文字".into()))?);
    }
    let (chain, at) = (o.contract.chain, o.contract.instance.clone());
    let (document, a) = compose::document(chain, &at, &o.live.head.hash, o.live.head.seq + 1, &sheet)?;
    let e = Envelope { document, amendment: a.clone(), serving_sig: None, paying_sig: None };
    let kept = keep(c, &o, e, c.party)?;
    let mut m = o.triple();
    m.extend(kept.replaced);
    m.extend([("changes", changes(&a)), ("digest", s(hex_of(&a.digest()))), ("seq", Out::N(a.seq))]);
    m.extend(nets(&o, &a));
    Ok(ok(m))
}

fn sign(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    running(&o)?;
    let (r, mut e) = need(c, &o, f.need_int("--seq")?)?;
    fresh(&o, &e.amendment)?;
    let digest = e.amendment.digest();
    let mut m = o.triple();
    m.extend([("digest", s(hex_of(&digest))), ("seq", Out::N(e.amendment.seq))]);
    m.extend(nets(&o, &e.amendment));
    if crate::company::exporting(c) {
        let run = Sending::on(c, o.contract.chain)?;
        let (bytes, _) = compose::envelope_bytes(&e.document, e.serving_sig.as_deref(), e.paying_sig.as_deref())?;
        let original = Original { kind: lit::DOC_ENVELOPE.into(), name: proposal::AMENDMENT_NAME.into(), bytes };
        let items = if o.live.status.last_set { vec![Item::until("termEnd", o.live.status.t_stop)] } else { Vec::new() };
        let n = e.amendment.seq;
        let note = crate::company::note(format!("登记同意第 {n} 份修正案。补交的数从公司钱包的额度里划,登记由本席钥代发。"), format!("Register consent to amendment {n}. Any top-up is drawn from the company wallet's allowance; registration is sent by the seat's own key."));
        m.extend(crate::company::consent_in(&run, &o, "amend-sign", digest, original, items, note, (Kind::Amendment, r.id.clone()))?);
        return Ok(ok(m));
    }
    if c.flags.sends() && crate::company::stands_for(&Sending::on(c, o.contract.chain)?, &o.contract.deal)?.is_some() {
        return Err(crate::company::proposes(None));
    }
    if !c.flags.sends() {
        m.extend([("consents", consent_words(&o, &e)?.0), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        if f.one("--by").is_some() {
            m.extend(crate::offers::consent_looked(&Sending::on(c, o.contract.chain)?, &o.contract.deal, digest, crate::offers::Digest::Same)?);
        }
        return Ok(ok(m));
    }
    if f.one("--by").is_some() {
        let run = Sending::on(c, o.contract.chain)?;
        crate::offers::consented(c, &run, &o.contract.deal, digest, (Kind::Amendment, &r.id), &mut m)?;
        o.at = run.at()?;
        m.push(("txs", run.txs()));
    } else {
        let sig = c.agrees(o.contract.chain, &digest)?;
        m.push(("sig", s(&sig)));
        match c.party {
            Party::Serving => e.serving_sig = Some(sig),
            Party::Paying => e.paying_sig = Some(sig),
        }
        e = keep(c, &o, e, book::written_by(&r, c.party))?.envelope;
    }
    m.extend([("consents", consent_words(&o, &e)?.0), ("sent", Out::B(true))]);
    Ok(ok(m))
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let (r, e) = need(c, &o, f.need_int("--seq")?)?;
    let bytes = book::part(c, Box_::Contracts, &r.id, book::ENVELOPE)?;
    let name = miknah_file::names::amendment(lang(), &crate::contracts::title_of(&o.contract), e.amendment.seq, e.is_complete());
    let at = book::landing(c, book::author(c, &o.contract.deal.offer().terms_hash)?, f.need("--out")?, &name, true)?;
    let mut m = at.save(&bytes)?;
    m.push(("consents", consent_words(&o, &e)?.0));
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let opened = crate::drafts::opened(c, f.need("--file")?, Sort::Amendment)?;
    let Document::Amendment(e) = opened.document else { return Err(Fault::named("E_FILE_OTHER_KIND", "amendment")) };
    let (chain, instance) = (e.amendment.chain_id, e.amendment.instance.clone());
    if c.asked_chain.is_some_and(|x| x != chain) {
        return Err(Fault::named(book::E_CONTRACT_NONE, format!("这份修正案在第 {chain} 条链上")));
    }
    let o = book::open(c, chain, &instance)?;
    fresh(&o, &e.amendment)?;
    let digest = e.amendment.digest();
    let merged = *e;
    for (p, sig) in [(Party::Serving, &merged.serving_sig), (Party::Paying, &merged.paying_sig)] {
        if let Some(x) = sig {
            if !signed_by(&digest, &bytes_of("签名", x)?, o.live.current(p)) {
                crate::settles::signed_by_now(&Asked { net: &o.net, at: o.at }, &digest, x, o.live.current(p))?;
            }
        }
    }
    let Kept { envelope: merged, by, replaced } = keep(c, &o, merged, crate::seam::other(c.party))?;
    let mut m = o.triple();
    m.extend(replaced);
    m.extend([("changes", changes(&merged.amendment)), ("consents", consent_words(&o, &merged)?.0), ("digest", s(hex_of(&digest))), ("seq", Out::N(merged.amendment.seq))]);
    m.extend(nets(&o, &merged.amendment));
    m.extend(words(c, by, &merged));
    Ok(ok(m))
}

fn register(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    running(&o)?;
    let (_, e) = need(c, &o, f.need_int("--seq")?)?;
    fresh(&o, &e.amendment)?;
    let (asked, digest) = (Asked { net: &o.net, at: o.at }, e.amendment.digest());
    let slot = |p: Party, x: &Option<String>| -> R<Vec<u8>> {
        let given = x.as_deref().map(|x| bytes_of("签名", x)).transpose()?.unwrap_or_default();
        Ok(slot_that_stands(&asked, key_of(&o.contract.deal, p), &digest, given)?)
    };
    let act = amend::register(e.amendment.clone(), slot(Party::Serving, &e.serving_sig)?, slot(Party::Paying, &e.paying_sig)?);
    if let Ok(x) = amend::after(&o.contract.deal, &o.live, &e.amendment) {
        crate::seen::agreed(c, &x.figures(&e.amendment), || said(&x, &e.amendment))?;
    }
    let run = Sending::on(c, o.contract.chain)?;
    let (mut m, _) = run.single(&o.contract.deal, &act, &o.tag(), "E_AMENDMENT_STALE", Then::Done)?;
    m.extend(o.triple());
    m.extend([("digest", s(hex_of(&digest))), ("seq", Out::N(e.amendment.seq))]);
    m.extend(nets(&o, &e.amendment));
    Ok(ok(m))
}

pub fn unregistered(c: &Ctx, o: &Opening) -> R<Vec<u64>> {
    let next = o.live.head.seq + 1;
    let Some((_, e)) = held(c, o, next)? else { return Ok(Vec::new()) };
    let (_, both) = consent_words(o, &e)?;
    Ok(if both == [true, true] { vec![next] } else { Vec::new() })
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "amend-draft" => draft(c, f),
        "amend-show" => show(c, f),
        "amend-sign" => sign(c, f),
        "amend-export" => export(c, f),
        "amend-import" => import(c, f),
        "amend-register" => register(c, f),
        _ => return None,
    })
}
