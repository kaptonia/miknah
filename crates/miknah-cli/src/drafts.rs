use miknah_file::read::{self, Document, Kind as Sort};
use miknah_literals::json::Out;
use miknah_literals::misuse::lang;
use miknah_store::record::{Kind, Record};
use miknah_terms::compose::{self, Parties};
use miknah_terms::derive::Party;
use miknah_terms::doc::Terms;

use crate::answer::{count, ok, s};
use crate::book::{self, Paper};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::field;
use crate::shared::Flags;

pub const WAY: &str = "way";
pub const OUT: &str = "out";
pub const IN: &str = "in";
const FIFTY_YEARS: u64 = 50 * 365 * 86_400;
use miknah_draft::send::AT_ONCE;

pub const TEMPLATE_OF: &str = "template";
pub const SAVED: &str = "saved";

pub fn payload_of(c: &Ctx, r: &Record) -> R<Paper> {
    book::paper_of(book::part(c, r.kind.home(), &r.id, book::PAYLOAD)?)
}

pub fn author(c: &Ctx, r: &Record) -> Party {
    if field(r, WAY) == Some(IN) { crate::seam::other(c.party) } else { c.party }
}

struct Held {
    record: Record,
    paper: Paper,
}

fn held(c: &Ctx) -> R<Vec<Held>> {
    book::list(c, Kind::Draft)?.into_iter().map(|record| payload_of(c, &record).map(|paper| Held { record, paper })).collect()
}

fn others_key(c: &Ctx, t: &Terms) -> Option<String> {
    match c.party {
        Party::Paying => Some(t.serving_key.to_ascii_lowercase()),
        Party::Serving => t.names_paying().then(|| t.paying_key.to_ascii_lowercase()),
    }
}

fn follows(c: &Ctx, new: &Held, old: &Held) -> bool {
    let (n, o) = (&new.paper.payload, &old.paper.payload);
    let came = |h: &Held| field(&h.record, WAY) == Some(IN);
    let key = others_key(c, &n.terms);
    came(new) && came(old) && new.record.id != old.record.id && new.record.created > old.record.created && key.is_some() && key == others_key(c, &o.terms) && n.chain_id == o.chain_id && book::title(&n.document) == book::title(&o.document)
}

fn state(c: &Ctx, x: &Held, all: &[Held]) -> &'static str {
    if field(&x.record, "offer").is_some() {
        return "signed";
    }
    if all.iter().any(|new| follows(c, new, x)) {
        return "superseded";
    }
    if c.party == Party::Serving { "toReview" } else { "awaitingSign" }
}

fn ends(c: &Ctx, r: &Record, t: &Terms) -> (String, String) {
    let paying = if t.names_paying() { t.paying_key.clone() } else { String::new() };
    if author(c, r) == Party::Serving { (t.serving_key.clone(), paying) } else { (paying, t.serving_key.clone()) }
}

pub fn to_review(c: &Ctx) -> R<Vec<miknah_home::facts::Draft>> {
    if c.party != Party::Serving {
        return Ok(Vec::new());
    }
    let all = held(c)?;
    let due = all.iter().filter(|x| field(&x.record, WAY) == Some(IN) && c.asked_chain.is_none_or(|y| y == x.paper.payload.chain_id) && state(c, x, &all) == "toReview");
    Ok(due.map(|x| {
        let p = &x.paper.payload;
        miknah_home::facts::Draft { chain: p.chain_id, id: x.record.id.clone(), title: book::title(&p.document), from: ends(c, &x.record, &p.terms).0, came: x.record.created }
    }).collect())
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let mut rows = Vec::new();
    let all = held(c)?;
    for x in &all {
        let (r, p) = (&x.record, &x.paper.payload);
        let way = field(r, WAY).unwrap_or(OUT);
        if f.one("--tab").is_some_and(|t| t != way) {
            continue;
        }
        if c.asked_chain.is_some_and(|x| x != p.chain_id) {
            continue;
        }
        let (from, to) = ends(c, r, &p.terms);
        let mut m = vec![("at", Out::N(r.created)), ("chainId", Out::N(p.chain_id)), ("fee", s(p.terms.fee.to_dec())), ("from", s(from)), ("id", s(&r.id)), ("token", s(&p.terms.token)), ("state", s(state(c, x, &all))), ("to", s(to))];
        m.extend(crate::theirs::said(c.party, author(c, r), vec![("title", s(book::title(&p.document)))]));
        rows.push(Out::O(m));
    }
    Ok(ok(vec![("count", count(rows.len())), ("drafts", Out::A(rows))]))
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let id = f.need("--id")?;
    book::get(c, Kind::Draft, id)?;
    let all = held(c)?;
    let x = all.iter().find(|x| x.record.id == id).ok_or_else(|| Fault::Missing(format!("本机没有这一份:{id}")))?;
    let (r, p) = (x.record.clone(), x.paper.payload.clone());
    let (from, to) = ends(c, &r, &p.terms);
    let mut m = vec![
        ("draft", Out::O(vec![("at", Out::N(r.created)), ("from", s(from)), ("id", s(&r.id)), ("saved", Out::B(field(&r, SAVED).is_some())), ("state", s(state(c, x, &all))), ("template", crate::answer::maybe(field(&r, TEMPLATE_OF).map(str::to_string))), ("to", s(to)), ("way", s(field(&r, WAY).unwrap_or(OUT)))])),
        ("judged", book::judged_ok()),
    ];
    m.extend(book::facts(&p));
    m.extend(book::with_words(c, author(c, &r), &p));
    m.extend(amount_text(c, f, &p.terms)?);
    Ok(ok(m))
}

pub fn amount_text(c: &Ctx, f: &Flags, t: &miknah_terms::doc::Terms) -> R<crate::fault::Rows> {
    if !f.on("--units-text") {
        return Ok(Vec::new());
    }
    let d = c.decimals(t.chain_id, &t.token)?;
    Ok(vec![("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(&t.fee.to_dec(), d, false)))])
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    if let Some(id) = f.one("--id") {
        let r = book::get(c, Kind::Draft, id)?;
        let p = payload_of(c, &r)?;
        let at = book::landing(c, author(c, &r), f.need("--out")?, &miknah_file::names::draft(lang(), &book::title(&p.payload.document), ""), true)?;
        let mut m = at.save(&p.bytes)?;
        book::change(c, Kind::Draft, id, &[(SAVED, Some("true"))])?;
        m.extend([("id", s(id)), ("serving", s(&p.payload.terms.serving_key))]);
        return Ok(ok(vec![("files", Out::A(vec![Out::O(m)]))]));
    }
    let cells = crate::templates::cells(c, f.need("--template")?)?;
    let chain = book::cell_int(&cells, "chainId");
    let who = c.party_on(chain)?;
    let by = book::written_by(&book::get(c, Kind::Template, f.need("--template")?)?, c.party);
    let most = usize::MAX;
    let mut to: Vec<String> = f.many("--serving").into_iter().map(|a| a.to_ascii_lowercase()).take(most).collect();
    if to.is_empty() {
        to.extend(compose::text_in(&cells, "servingKey").map(str::to_string));
    }
    if to.is_empty() && c.party == Party::Serving {
        to.push(who.clone());
    }
    let mut short: Vec<&str> = miknah_draft::cells::missing(&cells, Party::Paying);
    short.retain(|m| *m != "servingKey");
    if to.is_empty() {
        short.push("servingKey");
    }
    if !short.is_empty() {
        return Err(Fault::named("E_TEMPLATE_SHORT", short.join("、")));
    }
    if to.len() > AT_ONCE {
        return Err(Fault::Arg(format!("一次至多 {AT_ONCE} 位服务方")));
    }
    if to.iter().any(|a| !miknah_galeed::hexform::is_hex20(a)) {
        return Err(Fault::Arg("--serving 要是一个地址".into()));
    }
    if to.iter().enumerate().any(|(i, a)| to[..i].contains(a)) {
        return Err(Fault::Arg("--serving 里有同一个地址给了两次".into()));
    }
    let out = f.one("--out");
    let given = f.one("--paying").map(|p| p.split_once('=').map_or((p, p), |(k, v)| (k, v))).map(|(k, v)| (k.to_ascii_lowercase(), v.to_ascii_lowercase()));
    let given = given.map(|x| crate::company::purse_of(c, chain, x.clone()).unwrap_or(x));
    let fund = if c.party == Party::Paying { c.ways_on(chain)?.fund.set().map_or_else(|| who.clone(), str::to_string) } else { who.clone() };
    let paying = given.as_ref().map(|(k, v)| (k.as_str(), v.as_str())).or_else(|| miknah_draft::cells::payer(&cells)).or((c.party == Party::Paying).then_some((who.as_str(), fund.as_str())));
    let mut made = Vec::new();
    for serving in &to {
        let mut p = Parties::open(serving, serving, serving);
        if let Some((key, fund)) = paying {
            (p.paying_key, p.paying_fund) = (key.to_ascii_lowercase(), fund.to_ascii_lowercase());
        }
        let nonce = nonce()?;
        let paper = book::write(c, &cells, &p, false, nonce, c.now.saturating_add(FIFTY_YEARS), &[])?.paper(None)?;
        let mark = if to.len() > 1 { serving.get(2..10).unwrap_or_default() } else { "" };
        let at = out.map(|o| book::landing(c, by, o, &miknah_file::names::draft(lang(), &book::title(&paper.payload.document), mark), to.len() == 1)).transpose()?;
        made.push((serving.clone(), paper, at));
    }
    made.iter().filter_map(|(_, _, at)| at.as_ref()).try_for_each(book::Landing::free)?;
    let mut files = Vec::new();
    for (serving, paper, at) in made {
        let id = book::paper_id("d-", &paper.payload.terms.terms_hash);
        let from = f.one("--template").unwrap_or_default();
        book::put(c, Kind::Draft, &id, &book::fields(&[(WAY, OUT), (TEMPLATE_OF, from), (SAVED, if at.is_some() { "true" } else { "" })]), &[(book::PAYLOAD.to_string(), paper.bytes.clone())])?;
        let mut m = match &at {
            Some(at) => at.save(&paper.bytes)?,
            None => book::weighed(&paper.bytes),
        };
        m.extend([("id", s(id)), ("serving", s(serving))]);
        files.push(Out::O(m));
    }
    Ok(ok(vec![("files", Out::A(files))]))
}

const DRAWN: usize = 6;
const FIRST_NUMBER: u64 = 100_000_000_000_000;

fn numbered(drawn: &[u8]) -> u64 {
    FIRST_NUMBER + drawn.iter().fold(0u64, |n, x| (n << 8) | u64::from(*x))
}

pub fn nonce() -> R<u64> {
    Ok(numbered(&miknah_os::random(DRAWN).map_err(|e| Fault::Io(e.to_string()))?))
}

pub fn opened(c: &Ctx, path: &str, want: Sort) -> R<read::Opened> {
    let o = read::open(std::path::Path::new(path)).map_err(|r| Fault::of_paper(r, c.party, crate::seam::other(c.party)))?;
    if o.document.kind() != want {
        return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word()));
    }
    Ok(o)
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let o = opened(c, f.need("--file")?, Sort::Draft)?;
    let Document::Payload(p) = &o.document else { return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word())) };
    let t = &p.terms;
    let who = c.party_on(t.chain_id)?;
    let mine = match c.party {
        Party::Serving => c.keys_on(t.chain_id)?.iter().any(|k| k.eq_ignore_ascii_case(&t.serving_key)),
        Party::Paying => t.paying_key.eq_ignore_ascii_case(&who),
    };
    if !mine {
        return Err(Fault::named("E_FILE_PARTY", format!("{} {}", c.party.name(), if c.party == Party::Serving { &t.serving_key } else { &t.paying_key })));
    }
    let id = book::paper_id("d-", &t.terms_hash);
    let title = book::title(&p.document);
    let there = crate::fault::present(book::get(c, Kind::Draft, &id))?;
    let same = there.as_ref().map(|r| payload_of(c, r)).transpose()?.is_some_and(|p| p.bytes == o.bytes);
    let r = match there {
        Some(r) if same => r,
        there => {
            let fields = there.map_or_else(|| book::fields(&[(WAY, IN)]), |r| r.fields);
            book::put(c, Kind::Draft, &id, &fields, &[(book::PAYLOAD.to_string(), o.bytes.clone())])?
        }
    };
    let all = held(c)?;
    let followed = all.iter().find(|x| x.record.id == id).and_then(|new| all.iter().find(|old| field(&old.record, "offer").is_none() && follows(c, new, old))).map(|x| x.record.id.clone());
    let (from, to) = ends(c, &r, t);
    let mut m = vec![("chainId", Out::N(t.chain_id)), ("from", s(from)), ("id", s(id)), ("judged", book::judged_ok()), ("to", s(to))];
    m.extend(followed.map(|x| ("followed", s(x))));
    m.extend(crate::theirs::said(c.party, author(c, &r), vec![("title", s(title))]));
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "draft-list" => list(c, f),
        "draft-show" => show(c, f),
        "draft-export" => export(c, f),
        "draft-import" => import(c, f),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_drawn_the_number_takes_the_same_room_and_stays_within_the_standard() {
        let (least, most) = (numbered(&[0; DRAWN]), numbered(&[0xff; DRAWN]));
        assert_eq!((least.to_string().len(), most.to_string().len()), (15, 15), "victim: one who cuts his offer by the bytes he was told and is refused again");
        assert!(most < 1 << 53, "{most} is past what the standard takes for a number");
        assert_ne!(numbered(&[0, 0, 0, 0, 0, 1]), least);
    }
}
