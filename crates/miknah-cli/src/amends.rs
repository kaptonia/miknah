use miknah_amend::compose::{self, BadCell, Sheet};
use miknah_amend::doc::Amendment;
use miknah_amend::envelope::{envelope, Envelope};
use miknah_file::read::{Document, Kind as Sort};
use miknah_literals::json::Out;
use miknah_literals::misuse::lang;
use miknah_scan::scan;
use miknah_standard::chain::Asked;
use miknah_standard::consent::{key_of, signed_by, slot_that_stands};
use miknah_standard::gate::Act;
use miknah_standard::order::{bytes_of, hex_of};
use miknah_standard::precheck;
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;
use miknah_vault::sign::Purpose;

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
            let signed: Vec<&str> = [(Party::Serving, &was.serving_sig), (Party::Paying, &was.paying_sig)].into_iter().filter(|(_, x)| x.is_some()).map(|(p, _)| p.name()).collect();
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

fn standing(c: &Ctx, o: &mut Opening) -> R<Sheet> {
    let l = &o.live;
    if l.head.seq == 0 {
        let of = o.contract.deal.offer();
        return Ok(Sheet::standing(of.deposit_periods, of.deposit_extra.to_dec(), of.bond.to_dec(), l.head.notice));
    }
    let of = |a: &Amendment| Sheet::standing(a.deposit_periods, a.deposit_extra.to_dec(), a.bond.to_dec(), a.notice);
    if let Some((_, e)) = held(c, o, l.head.seq)? {
        if e.amendment.hash == l.head.hash {
            return Ok(of(&e.amendment));
        }
    }
    let instance = o.contract.instance.clone();
    let opened = scan::opened_at(o.events()?, &instance)?;
    let built = scan::rebuild(&o.net, &opened, o.at)?;
    let last = built.links.last().filter(|x| x.amendment.hash == o.live.head.hash);
    Ok(of(&last.ok_or_else(|| Fault::down("A3", "E_A3_REBUILD", "链头那一份修正案还原不出,本机也没有它的文件"))?.amendment))
}

fn nets(o: &Opening, a: &Amendment) -> Rows {
    match precheck::figures(&o.contract.deal, &o.live, a) {
        Err(n) => vec![("net", Out::Null), ("refusedAt", Out::N(u64::from(n)))],
        Ok(f) => {
            let of = |x: Option<miknah_amend::wide::Wide>| x.map_or(Out::Null, |x| s(x.to_dec()));
            let mut m = vec![
                ("bond", s(a.bond.to_dec())),
                ("deposit", s(f.escrow.deposit.to_dec())),
                ("dues", s(f.dues.to_dec())),
                ("moneyNow", Out::B([f.paying_net, f.serving_net].iter().flatten().any(|x| !x.or_zero().narrow().unwrap_or(U256::ZERO).is_zero()))),
                ("net", Out::O(vec![("paying", of(f.paying_net)), ("serving", of(f.serving_net))])),
            ];
            if f.paying_net.is_none() || f.serving_net.is_none() {
                m.push(("chainDecides", Out::B(true)));
            }
            m
        }
    }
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

pub fn rows(c: &Ctx, o: &mut Opening) -> R<Out> {
    let mut out = Vec::new();
    let registered: Vec<(u64, String, String)> = o.events()?.iter().filter(|m| m.log.name == "Registered").filter_map(|m| Some((m.log.args.first()?.small().ok()?, hex_of(&m.log.args.get(1)?.word().ok()?), m.tx.clone()))).collect();
    for (seq, hash, tx) in &registered {
        let mut m = vec![("hash", s(hash)), ("registered", Out::B(true)), ("seq", Out::N(*seq)), ("tx", s(tx))];
        if let Some((r, e)) = held(c, o, *seq)?.filter(|(_, e)| hex_of(&e.amendment.hash) == *hash) {
            m.extend([("changes", changes(&e.amendment)), ("digest", s(hex_of(&e.amendment.digest())))]);
            m.extend(words(c, book::written_by(&r, c.party), &e));
        }
        out.push(Out::O(m));
    }
    let next = o.live.head.seq + 1;
    if let Some((r, e)) = held(c, o, next)? {
        let (consents, _) = consent_words(o, &e)?;
        let mut m = vec![("changes", changes(&e.amendment)), ("consents", consents), ("digest", s(hex_of(&e.amendment.digest()))), ("hash", s(hex_of(&e.amendment.hash))), ("registered", Out::B(false)), ("seq", Out::N(next)), ("stale", Out::B(e.amendment.prev != o.live.head.hash))];
        m.extend(nets(o, &e.amendment));
        m.extend(words(c, book::written_by(&r, c.party), &e));
        out.push(Out::O(m));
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
    if o.live.stopped() {
        return Err(Fault::down("A1", "E_AMENDMENT_STOPPED", "期已止,链上不再登记修正案"));
    }
    Ok(())
}

fn fresh(o: &Opening, a: &Amendment) -> R<()> {
    if a.seq != o.live.head.seq + 1 || a.prev != o.live.head.hash {
        return Err(Fault::down("A1", "E_AMENDMENT_STALE", format!("链头是第 {} 环,这一份是第 {} 环", o.live.head.seq, a.seq)));
    }
    Ok(())
}

fn draft(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    running(&o)?;
    let mut sheet = standing(c, &mut o)?;
    if let Some(p) = f.one("--file") {
        let v = book::typed_json(&book::read_file(p, 1 << 20)?).map_err(|t| Fault::Arg(format!("起草档读不成:{t}")))?;
        sheet.read(&v)?;
    }
    for one in f.many("--set") {
        let (k, v) = one.split_once('=').ok_or_else(|| Fault::Arg("--set 的形是 格=值".into()))?;
        sheet.put(k, v)?;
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
        let sig = c.signer(Purpose::Agree)?.agree(&digest)?;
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
    let at = book::landing(f.need("--out")?, &name, true)?;
    let mut m = book::save(&at, &bytes)?;
    m.push(("consents", consent_words(&o, &e)?.0));
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let opened = crate::drafts::opened(f.need("--file")?, Sort::Amendment)?;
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
                return Err(Fault::named("E_TEXT_KEY_RETIRED", format!("{}的签名不是它现行钥签的", if p == Party::Serving { "服务方" } else { "付款方" })));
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
    let act = Act::Register { amendment: Box::new(e.amendment.clone()), serving: slot(Party::Serving, &e.serving_sig)?, paying: slot(Party::Paying, &e.paying_sig)? };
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
