use miknah_addrbook::{Entry, Related};
use miknah_contracts::label::{self, Change};
use miknah_contracts::near;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

fn said((name, detail): miknah_contracts::Why) -> Fault {
    if name.starts_with("E_BOOK_") { Fault::named(leak(name), detail) } else { crate::fault::store_down(&name, detail) }
}

fn leak(name: String) -> &'static str {
    [label::E_ADDRESS, label::E_LABEL, label::E_NAMED, label::E_NOT_IN].into_iter().find(|n| *n == name).unwrap_or(label::E_ADDRESS)
}

pub fn entries(c: &Ctx) -> R<Vec<Entry>> {
    label::all(&c.data, &c.who()?).map_err(said)
}

pub fn met(t: &crate::standing::Table) -> Vec<Related> {
    let of = |r: &miknah_contracts::table::Row| Related { address: r.other.to_ascii_lowercase(), chain: r.chain, instance: r.instance.clone(), number: book::number_of(r.chain, &r.instance) };
    t.rows.iter().filter(|r| !r.other.is_empty()).map(of).collect()
}

fn related_out(r: &Related) -> Out {
    let mut m = vec![("chainId", Out::N(r.chain)), ("instance", s(&r.instance)), ("number", s(&r.number))];
    m.extend(k7::explorer_of(r.chain, &r.instance).map(|u| ("explorer", s(u))));
    Out::O(m)
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let t = crate::standing::table(c)?;
    let (book, met) = (&t.names, met(&t));
    let q = f.one("--q").unwrap_or_default();
    let beside = |a: &str| Out::A(met.iter().filter(|r| miknah_addrbook::same(&r.address, a)).map(related_out).collect());
    let rows = miknah_addrbook::search(book, &met, q).into_iter().map(|h| Out::O(vec![("address", s(&h.entry.address)), ("contracts", beside(&h.entry.address)), ("label", s(&h.entry.label))]));
    let apart = near::unlabelled(book, &met, q).into_iter().map(|h| Out::O(vec![("address", s(&h.entry.address)), ("contracts", Out::A(h.orders.iter().map(related_out).collect()))]));
    let (rows, apart): (Vec<Out>, Vec<Out>) = (rows.collect(), apart.collect());
    let mut m = vec![("count", crate::answer::count(rows.len())), ("entries", Out::A(rows)), ("met", Out::A(apart))];
    m.extend(unread(&t));
    Ok(ok(m))
}

fn unread(t: &crate::standing::Table) -> Option<(&'static str, Out)> {
    (!t.read.unread.is_empty()).then(|| ("unscanned", crate::contracts::unscanned_row(&t.read.unread)))
}

fn put(c: &Ctx, to: Change<'_>) -> R<Out> {
    let named = matches!(to, Change::Add { .. } | Change::Readdress { .. } | Change::Pin { .. });
    let t = if named { crate::standing::table(c)? } else { crate::standing::Table::default() };
    let wrote = label::change(&c.data, &c.writer, c.now, &c.who()?, to).map_err(said)?;
    let (address, name) = wrote.last().cloned().unwrap_or_default();
    let mut m = vec![("address", s(&address)), ("label", s(&name))];
    if !name.is_empty() {
        m.extend(near::near(&t.names, &met(&t), &address).map(|(a, n)| ("near", Out::O(vec![("address", s(a)), ("label", s(n))]))));
        m.extend(unread(&t));
    }
    Ok(ok(m))
}

fn party_of(c: &Ctx, f: &Flags) -> R<String> {
    let chain = c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
    let at = f.need("--contract")?.to_ascii_lowercase();
    let judge = match f.one("--role") {
        None | Some("party") => false,
        Some("judge") => true,
        Some(x) => return Err(Fault::Arg(format!("--role 只收 party、judge:{x}"))),
    };
    let o = match book::open(c, chain, &at) {
        Err(e) if !judge => {
            let known = book::all_kept(c)?.into_iter().find(|k| k.chain == chain && k.instance.eq_ignore_ascii_case(&at));
            return known.map(|k| miknah_contracts::table::other_of(&k.deal.offer().serving_key, &k.deal.terms.paying_key, c.party).to_ascii_lowercase()).ok_or(e);
        }
        got => got?,
    };
    if !judge {
        return Ok(miknah_contracts::table::other_of(&o.live.serving, &o.live.paying, c.party).to_ascii_lowercase());
    }
    o.live.standing_seat().map(|x| x.judge.to_ascii_lowercase()).ok_or_else(|| Fault::down("A1", "E_JUDGE_NONE", "此刻没有在任的判官"))
}

fn add(c: &Ctx, f: &Flags) -> R<Out> {
    let to = match f.one("--to") {
        Some(a) => a.to_string(),
        None => party_of(c, f)?,
    };
    put(c, Change::Add { to: &to, label: f.need("--label")? })
}

fn labelled(c: &Ctx, f: &Flags) -> R<Out> {
    let to = party_of(c, f)?;
    let name = f.need("--label")?;
    if name.trim().is_empty() && miknah_addrbook::named(&entries(c)?, &to).is_none() {
        return Err(Fault::named(label::E_NOT_IN, "address"));
    }
    put(c, Change::Pin { to: &to, label: name })
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    let named = |k: &str| f.need(k);
    Some(match verb {
        "book-list" => list(c, f),
        "book-add" => add(c, f),
        "book-rename" => named("--to").and_then(|to| put(c, Change::Rename { to, label: named("--label")? })),
        "book-readdress" => named("--was").and_then(|was| put(c, Change::Readdress { was, to: named("--to")? })),
        "book-remove" => named("--to").and_then(|to| {
            let was = miknah_addrbook::named(&entries(c)?, to).map(|e| e.label.clone()).unwrap_or_default();
            put(c, Change::Remove { to })?;
            Ok(ok(vec![("address", s(to.trim().to_ascii_lowercase())), ("label", s(was))]))
        }),
        "contract-label" => labelled(c, f),
        _ => return None,
    })
}
