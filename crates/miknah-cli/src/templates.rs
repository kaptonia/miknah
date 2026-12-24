use miknah_literals::json::Out;
use miknah_literals::misuse::{lang, Lang};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::compose::{self, BadCell, Cells};
use miknah_terms::derive::Party;
use miknah_terms::doc::terms;
use miknah_terms::fee::escrow;
use miknah_terms::form;
use miknah_terms::u256::U256;

use crate::answer::{count, ok, s, strs};
use crate::book;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::field;
use crate::shared::Flags;

impl From<BadCell> for Fault {
    fn from(b: BadCell) -> Fault {
        Fault::named("E_TEMPLATE_FORM", format!("{}:{}", b.cell, b.why))
    }
}

pub fn cells(c: &Ctx, id: &str) -> R<Cells> {
    book::get(c, Kind::Template, id)?;
    read_cells(&book::part(c, Box_::Templates, id, book::TEMPLATE)?)
}

fn read_cells(b: &[u8]) -> R<Cells> {
    let v = book::typed_json(b).map_err(|t| Fault::named("E_TEMPLATE_FORM", format!("template:{t}")))?;
    let v = match form::as_obj(&v).and_then(|m| m.iter().find(|(k, _)| k == "template")) {
        Some((_, inner)) => inner.clone(),
        None => v,
    };
    Ok(compose::shaped(&v)?)
}

pub fn payer(cells: &Cells) -> Option<(&str, &str)> {
    let key = compose::text_in(cells, "payingKey")?;
    Some((key, compose::text_in(cells, "payingFund").unwrap_or(key)))
}

fn onto(cells: &mut Cells, chain: u64) {
    let moved = book::cell_int(cells, "chainId") != chain;
    if moved && compose::cell(cells, "chainId").is_some() {
        cells.retain(|(k, _)| k != "token");
        cells.extend(first_token(chain).map(|t| ("token".to_string(), miknah_galeed::Value::Str(t))));
        compose::lay(cells, "candidates", miknah_galeed::Value::Arr(Vec::new()));
    }
    compose::lay(cells, "chainId", miknah_galeed::Value::Int(chain));
}

fn first_token(chain: u64) -> Option<String> {
    miknah_literals::constants::network_of(chain).and_then(|n| n.tokens.first().map(|t| t.address.to_ascii_lowercase()))
}

fn says() -> &'static compose::Says {
    if lang() == Lang::Zh { &compose::ZH } else { &compose::EN }
}

pub fn author_at(c: &Ctx, id: &str) -> R<Party> {
    Ok(book::written_by(&book::get(c, Kind::Template, id)?, c.party))
}

fn edits(c: &Ctx, f: &Flags, cells: &mut Cells) -> R<()> {
    let sets = f.many("--set");
    let sets = sets.iter().map(|one| one.split_once('=').ok_or_else(|| Fault::Arg("--set 的形是 格=值".into()))).collect::<R<Vec<_>>>()?;
    for (_, chain) in sets.iter().filter(|(name, _)| *name == "chainId") {
        let mut asked = Cells::new();
        compose::put(&mut asked, "chainId", chain)?;
        onto(cells, book::cell_int(&asked, "chainId"));
    }
    for (name, v) in sets.iter().filter(|(name, _)| *name != "chainId") {
        compose::put(cells, name, v)?;
    }
    if let Some(p) = f.one("--body-file") {
        let body = String::from_utf8(book::read_file(p, 16 << 20)?).map_err(|_| Fault::named("E_TEMPLATE_FORM", "body:不是 UTF-8 文字"))?;
        compose::put(cells, "body", &body)?;
    }
    if let Some(t) = f.one("--title") {
        compose::put(cells, "title", t)?;
    }
    if let Some(v) = f.one("--auto-resign") {
        compose::put(cells, "autoResign", v)?;
    }
    let mut annexes = book::annexes(cells);
    for gone in f.many("--annex-remove") {
        let before = annexes.len();
        annexes.retain(|(n, _)| *n != gone);
        if annexes.len() == before {
            return Err(Fault::Missing(format!("没有这一件附件:{gone}")));
        }
    }
    for one in f.many("--annex") {
        let (name, path) = one.split_once('=').ok_or_else(|| Fault::Arg("--annex 的形是 备注名=文件".into()))?;
        let sha = book::keep_annex(c, &book::read_file(path, miknah_literals::constants::FILE_MAX_BYTES)?)?;
        annexes.retain(|(n, _)| n != name);
        annexes.push((name.to_string(), sha));
    }
    let row = |(n, h): &(String, String)| miknah_galeed::Value::Obj(vec![("name_md".into(), miknah_galeed::Value::Str(n.clone())), ("sha256".into(), miknah_galeed::Value::Str(h.clone()))]);
    compose::lay(cells, "annexes", miknah_galeed::Value::Arr(annexes.iter().map(row).collect()));
    *cells = compose::settled(std::mem::take(cells))?;
    Ok(())
}

fn keep(c: &Ctx, id: &str, cells: &Cells, by: Option<Party>) -> R<Out> {
    for (name, sha) in book::annexes(cells) {
        book::annex_bytes(c, &sha).map_err(|_| Fault::named("E_TEMPLATE_FORM", format!("annexes:本机没有 {name} 的字节,请用 --annex 添进来")))?;
    }
    let body = miknah_literals::json::write(&book::out_of(&compose::value(cells)));
    let title = compose::text_in(cells, "title").unwrap_or_default();
    let r = book::put(c, Kind::Template, id, &book::fields(&[("title", title), ("by", by.map_or("", Party::name))]), &[(book::TEMPLATE.to_string(), body)])?;
    Ok(ok(head(c, &r, cells)))
}

fn head(c: &Ctx, r: &Record, cells: &Cells) -> Rows {
    let mut m = vec![
        ("candidates", count(compose::cell(cells, "candidates").and_then(form::as_arr).map_or(0, <[_]>::len))),
        ("chainId", Out::N(book::cell_int(cells, "chainId"))),
        ("id", s(&r.id)),
        ("missing", strs(compose::missing(cells, c.party))),
        ("updatedAt", Out::N(r.updated)),
    ];
    m.extend(crate::theirs::said(c.party, book::written_by(r, c.party), vec![("title", s(compose::text_in(cells, "title").unwrap_or_default()))]));
    m.extend(escrows(cells).map(|e| ("escrow", e)));
    m
}

pub fn escrow_row(t: &miknah_terms::doc::Terms, i: usize) -> Out {
    let figure = |x: Option<U256>| x.map_or(Out::Null, |x| s(x.to_dec()));
    let address = s(t.candidates[i].who.address());
    match escrow(t, i as u64) {
        Ok(e) if e.lf.is_none() => Out::O(vec![("address", address), ("paying", Out::Null), ("serving", Out::Null), ("why", s("byReference"))]),
        Ok(e) => Out::O(vec![("address", address), ("paying", figure(e.paying_total)), ("serving", figure(e.serving_total))]),
        Err(f) => Out::O(vec![("address", address), ("paying", Out::Null), ("serving", Out::Null), ("why", s(f.token.name()))]),
    }
}

fn escrows(cells: &Cells) -> Option<Out> {
    let a = |n: u8| format!("0x{}", format!("{n:02x}").repeat(20));
    let p = compose::Parties::open(&a(0x22), &a(0x22), &a(0x22));
    let types = compose::claim_types(cells).ok()?;
    let hashes: Vec<String> = (0..types.len()).map(|i| format!("0x{:064x}", i + 1)).collect();
    let t = terms(&compose::document(cells, &p, &hashes, true, 0, 1).ok()?).ok()?;
    (!t.is_draft()).then(|| Out::A((0..t.candidates.len()).map(|i| escrow_row(&t, i)).collect()))
}

fn new(c: &Ctx, f: &Flags) -> R<Out> {
    if f.one("--file").is_some() && f.one("--from").is_some() {
        return Err(Fault::Arg("--file 与 --from 只给一个".into()));
    }
    let by = f.one("--from").map(|id| author_at(c, id)).transpose()?;
    let mut made = match (f.one("--file"), f.one("--from")) {
        (Some(p), _) => read_cells(&book::read_file(p, 16 << 20)?)?,
        (_, Some(id)) => cells(c, id)?,
        _ => {
            let chain = c.chain()?;
            compose::blank(chain, first_token(chain).as_deref(), says())
        }
    };
    if let Some(chain) = c.asked_chain {
        onto(&mut made, chain);
    }
    edits(c, f, &mut made)?;
    keep(c, &book::fresh_id("t-")?, &made, by)
}

fn edit(c: &Ctx, f: &Flags) -> R<Out> {
    let id = f.need("--id")?;
    let mut held = cells(c, id)?;
    let by = author_at(c, id)?;
    if let Some(p) = f.one("--file") {
        let given = read_cells(&book::read_file(p, 16 << 20)?)?;
        if compose::cell(&given, "chainId").is_some() {
            onto(&mut held, book::cell_int(&given, "chainId"));
        }
        for (k, v) in given {
            compose::lay(&mut held, &k, v);
        }
    }
    edits(c, f, &mut held)?;
    keep(c, id, &held, Some(by))
}

fn save(c: &Ctx, f: &Flags) -> R<Out> {
    let (p, by) = match (f.one("--id"), f.one("--file")) {
        (Some(id), _) => {
            let mut found = None;
            for k in [Kind::Draft, Kind::Offer, Kind::OfferReceived] {
                found = found.or(crate::fault::present(book::get(c, k, id))?);
            }
            let r = found.ok_or_else(|| Fault::Missing(format!("本机没有这一份:{id}")))?;
            let by = if r.kind == Kind::Draft { crate::drafts::author(c, &r) } else { crate::offers::author(&r) };
            (crate::drafts::payload_of(c, &r)?.payload, by)
        }
        (_, Some(path)) => {
            let o = miknah_file::read::open(std::path::Path::new(path))?;
            let p = o.document.payload().cloned().ok_or_else(|| Fault::named("E_FILE_OTHER_KIND", o.document.kind().word()))?;
            (p, crate::seam::other(c.party))
        }
        _ => {
            let p = book::asked(c)?.need_pack()?.payload.clone();
            let by = book::author(c, &p.terms.terms_hash)?;
            (p, by)
        }
    };
    let mut made = compose::cells_of(&p.document)?;
    let first = p.terms.claim_types.len();
    for b in p.enclosures.iter().skip(first) {
        book::keep_annex(c, b)?;
    }
    if c.party == Party::Paying {
        compose::lay(&mut made, "candidates", miknah_galeed::Value::Arr(Vec::new()));
    }
    edits(c, f, &mut made)?;
    keep(c, &book::fresh_id("t-")?, &made, Some(by))
}

fn list(c: &Ctx) -> R<Out> {
    let mut rows = Vec::new();
    for r in book::list(c, Kind::Template)? {
        let cells = cells(c, &r.id)?;
        if c.asked_chain.is_some_and(|x| x != book::cell_int(&cells, "chainId")) {
            continue;
        }
        let text = |k: &str| crate::answer::maybe(compose::text_in(&cells, k).map(str::to_string));
        let mut row = vec![
            ("candidates", count(compose::cell(&cells, "candidates").and_then(form::as_arr).map_or(0, <[_]>::len))),
            ("chainId", Out::N(book::cell_int(&cells, "chainId"))),
            ("fee", text("fee")),
            ("id", s(&r.id)),
            ("period", Out::N(book::cell_int(&cells, "period"))),
            ("token", text("token")),
            ("updatedAt", Out::N(r.updated)),
        ];
        row.extend(crate::theirs::said(c.party, book::written_by(&r, c.party), vec![("title", s(field(&r, "title").unwrap_or_default()))]));
        rows.push(Out::O(row));
    }
    Ok(ok(vec![("count", count(rows.len())), ("templates", Out::A(rows))]))
}

fn bare(v: &miknah_galeed::Value, words: &[&str]) -> miknah_galeed::Value {
    use miknah_galeed::Value as V;
    match v {
        V::Obj(m) => V::Obj(m.iter().filter(|(k, _)| !words.contains(&k.as_str())).map(|(k, x)| (k.clone(), bare(x, words))).collect()),
        V::Arr(a) => V::Arr(a.iter().map(|x| bare(x, words)).collect()),
        other => other.clone(),
    }
}

const WORDS: [&str; 7] = ["annexes", "body", "claimTypes", "compliance_md", "refs", "title", "note_md"];

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let id = f.need("--id")?;
    let held = cells(c, id)?;
    let whole = compose::value(&held);
    let by = author_at(c, id)?;
    let mut m = vec![("missing", strs(compose::missing(&held, c.party)))];
    match by == c.party {
        true => m.push(("template", book::out_of(&whole))),
        false => {
            m.push(("template", book::out_of(&bare(&whole, &["title", "body", "title_md", "note_md", "name_md", "compliance_md", "id", "kind"]))));
            let words = held.iter().filter(|(k, _)| WORDS.contains(&k.as_str())).map(|(k, v)| (WORDS.into_iter().find(|w| w == k).unwrap_or_default(), book::out_of(v)));
            m.extend(crate::theirs::said(c.party, by, words.collect()));
        }
    }
    m.push(("escrow", escrows(&held).unwrap_or(Out::Null)));
    if f.on("--units-text") {
        if let (Some(fee), Some(token)) = (compose::text_in(&held, "fee"), compose::text_in(&held, "token")) {
            let d = c.decimals(book::cell_int(&held, "chainId"), token)?;
            m.extend([("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(fee, d, false)))]);
        }
    }
    Ok(ok(m))
}

fn delete(c: &Ctx, f: &Flags) -> R<Out> {
    let id = f.need("--id")?;
    book::get(c, Kind::Template, id)?;
    let live = crate::offers::standing_from(c, id)?;
    if live > 0 {
        return Err(Fault::named("E_TEMPLATE_USED", format!("还有 {live} 份要约可以被接受,到期之后才能删除")));
    }
    c.write()?.delete(&c.who()?, Kind::Template, id)?;
    Ok(ok(vec![("removed", s(id))]))
}

fn terms_read(f: &Flags) -> R<(miknah_terms::doc::Terms, Option<miknah_link::payload::Payload>)> {
    let bytes = book::read_file(f.need("--file")?, miknah_literals::constants::PACK_MAX_BYTES)?;
    if bytes.first() != Some(&b'{') {
        return Ok((terms(&bytes)?, None));
    }
    let d = miknah_file::read::judge(&bytes)?;
    let p = d.payload().cloned().ok_or_else(|| Fault::named("E_FILE_OTHER_KIND", d.kind().word()))?;
    Ok((p.terms.clone(), Some(p)))
}

fn hashes(t: &miknah_terms::doc::Terms) -> Rows {
    vec![
        ("annexHashes", strs(t.annexes.iter().map(|a| &a.sha256))),
        ("termsHash", s(miknah_galeed::hash::hex_encode(&t.terms_hash))),
        ("typeHashes", strs(t.claim_types.iter().map(|x| &x.class_hash))),
    ]
}

fn check(f: &Flags) -> R<Out> {
    let (t, _) = terms_read(f)?;
    let mut m = hashes(&t);
    m.extend([
        ("candidates", book::candidate_rows(&t)),
        ("chainId", Out::N(t.chain_id)),
        ("dues", s(t.fee.to_dec())),
        ("escrow", Out::A((0..t.candidates.len()).map(|i| escrow_row(&t, i)).collect())),
        ("expiry", Out::N(t.expiry)),
        ("notice", Out::N(t.notice)),
        ("paying", s(&t.paying_key)),
        ("period", Out::N(t.period)),
        ("serving", s(&t.serving_key)),
        ("types", count(t.claim_types.len())),
    ]);
    if !t.is_draft() {
        m.push(("offerDigest", s(miknah_galeed::hash::hex_encode(&miknah_terms::derive::offer_digest(&t)?))));
    }
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "template-new" => new(c, f),
        "template-edit" => edit(c, f),
        "template-save" => save(c, f),
        "template-list" => list(c),
        "template-show" => show(c, f),
        "template-delete" => delete(c, f),
        "terms-hash" => terms_read(f).map(|(t, _)| ok(hashes(&t))),
        "terms-check" => check(f),
        _ => return None,
    })
}
