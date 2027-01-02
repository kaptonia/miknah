use miknah_draft::annex;
use miknah_draft::bad::Bad;
use miknah_draft::cells::missing;
use miknah_literals::json::Out;
use miknah_literals::misuse::{lang, Lang};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::compose::{self, BadCell, Cells};
use miknah_terms::derive::Party;
use miknah_terms::doc::terms;
use miknah_terms::fee::{escrow, Escrow};
use miknah_terms::form;
use miknah_terms::u256::U256;

use miknah_draft::warn::{Times, Warn};
use crate::answer::{count, ok, s, strs};
use crate::book;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::field;
use crate::shared::Flags;

impl From<Bad> for Fault {
    fn from(b: Bad) -> Fault {
        Fault::named("E_TEMPLATE_FORM", format!("{}:{}", b.cell, b.why))
    }
}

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

fn onto(c: &Ctx, cells: &mut Cells, chain: u64) {
    miknah_draft::cells::onto(cells, chain, first_token(c, chain));
}

pub fn first_token(c: &Ctx, chain: u64) -> Option<String> {
    c.session().ok()?;
    miknah_draft::cells::first_token(chain).or_else(|| miknah_vault::tokens::list(&c.data).into_iter().find(|t| t.chain == chain).map(|t| t.address.to_ascii_lowercase()))
}

pub fn says() -> &'static compose::Says {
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
        onto(c, cells, book::cell_int(&asked, "chainId"));
    }
    let coin = compose::text_in(cells, "token").map(str::to_string);
    for (name, v) in sets.iter().filter(|(name, _)| *name != "chainId") {
        compose::put(cells, name, v)?;
    }
    if !sets.iter().any(|(name, _)| *name == "candidates") {
        miknah_draft::cells::moved_coin(cells, coin.as_deref());
    }
    if let Some(p) = f.one("--body-file") {
        let body = String::from_utf8(book::read_file(p, miknah_literals::constants::FILE_MAX_BYTES)?).map_err(|_| Fault::named("E_TEMPLATE_FORM", "body:不是 UTF-8 文字"))?;
        compose::put(cells, "body", &body)?;
    }
    if let Some(t) = f.one("--title") {
        compose::put(cells, "title", t)?;
    }
    if let Some(v) = f.one("--auto-resign") {
        compose::put(cells, "autoResign", v)?;
    }
    picks(c, f, cells)?;
    let mut annexes = book::annexes(cells);
    for gone in f.many("--annex-remove") {
        let before = annexes.len();
        annexes.retain(|(n, _)| *n != gone);
        if annexes.len() == before {
            return Err(Fault::Missing(format!("没有这一件附件:{gone}")));
        }
    }
    let added = f.many("--annex");
    let classes = if added.is_empty() { Vec::new() } else { book::class_hashes(c, cells) };
    let mut travels = if added.is_empty() { 0 } else { book::weight(c, cells) };
    for one in added {
        let (name, path) = one.split_once('=').ok_or_else(|| Fault::Arg("--annex 的形是 备注名=文件".into()))?;
        let bytes = book::read_file(path, miknah_literals::constants::FILE_MAX_BYTES)?;
        annexes.retain(|(n, _)| n != name);
        travels += book::weighs(bytes.len());
        let sha = miknah_galeed::hash::hex_encode(&miknah_galeed::hash::sha256(&bytes));
        annex::admit(&annexes, &classes, &sha, travels).map_err(|no| annex_no(no, name))?;
        let file = std::path::Path::new(path).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        annexes.push((name.to_string(), book::keep_annex_of(c, &bytes, &file)?));
    }
    annex::lay(cells, &annexes);
    *cells = miknah_draft::cells::settled(std::mem::take(cells))?;
    Ok(())
}

fn annex_no(no: annex::No, name: &str) -> Fault {
    match no {
        annex::No::Full => Fault::named("E_TEMPLATE_FORM", format!("annexes:E_TERMS_ANNEXES 附件至多 {} 个", miknah_literals::constants::ANNEXES_MAX)),
        annex::No::Held => Fault::named("E_TEMPLATE_FORM", format!("annexes:E_TERMS_DUP_ANNEX {name} 已添加")),
        annex::No::ClassDocument => Fault::named("E_TEMPLATE_FORM", format!("annexes:E_TERMS_DUP_ANNEX {name} 与类别文书相同")),
        annex::No::TooLarge => Fault::named("E_FILE_TOO_LARGE", format!("加上 {name} 之后,要约文件将超过 {} 字节", miknah_literals::constants::FILE_MAX_BYTES)),
    }
}

pub fn parties<'a>(c: &Ctx, cells: &'a Cells, who: &'a str) -> Vec<&'a str> {
    let named = if c.party == Party::Serving { compose::text_in(cells, "payingKey") } else { compose::text_in(cells, "servingKey") };
    std::iter::once(who).chain(named).collect()
}

fn picks(c: &Ctx, f: &Flags, cells: &mut Cells) -> R<()> {
    for gone in f.many("--candidate-remove") {
        let at = miknah_roster::adapter::pointer(gone.trim()).map_or(gone.as_str(), |(_, a)| a);
        if !miknah_draft::picks::drop(cells, at.trim()) {
            return Err(Fault::Missing(format!("没有这一位候选:{gone}")));
        }
    }
    let asked = f.many("--candidate");
    if asked.is_empty() {
        return Ok(());
    }
    let who = c.party_on(book::cell_int(cells, "chainId"))?;
    let token = compose::text_in(cells, "token").unwrap_or_default().to_string();
    let fee = compose::text_in(cells, "fee").and_then(U256::from_dec);
    for one in asked {
        let got = crate::cands::taken_up(c, &one, &crate::cands::Pick { chain: book::cell_int(cells, "chainId"), token: &token, fee, parties: &parties(c, cells, &who) })?;
        miknah_draft::picks::lay(cells, got);
    }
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
        ("missing", strs(missing(cells, c.party))),
        ("updatedAt", Out::N(r.updated)),
    ];
    m.extend(crate::theirs::said(c.party, book::written_by(r, c.party), vec![("title", s(compose::text_in(cells, "title").unwrap_or_default()))]));
    m.extend(escrows(cells).map(|e| ("escrow", e)));
    m
}

fn figured(address: &str, got: &Result<Escrow, miknah_terms::token::Fault>) -> Out {
    let figure = |x: Option<U256>| x.map_or(Out::Null, |x| s(x.to_dec()));
    let address = s(address);
    match got {
        Ok(e) if e.lf.is_none() => Out::O(vec![("address", address), ("dueOf", s(e.due_of.to_dec())), ("paying", Out::Null), ("serving", Out::Null), ("why", s("byReference"))]),
        Ok(e) => Out::O(vec![("address", address), ("dueOf", s(e.due_of.to_dec())), ("paying", figure(e.paying_total)), ("serving", figure(e.serving_total))]),
        Err(f) => Out::O(vec![("address", address), ("paying", Out::Null), ("serving", Out::Null), ("why", s(f.token.name()))]),
    }
}

pub fn warnings(t: &miknah_terms::doc::Terms) -> Out {
    warned(&t.claim_types, t.bond.is_zero(), &Times { period: t.period, due_offset: t.due_offset, in_advance: t.in_advance, response: t.response_window, follow_up: t.follow_up_window })
}

fn warned(types: &[miknah_terms::doc::ClaimType], bond_is_zero: bool, times: &Times) -> Out {
    let of = |w: Warn| {
        let mut m = vec![("name", s(w.word()))];
        match w {
            Warn::LowerUnpaid { kind, low, high } => m.extend([("high", Out::N(high as u64)), ("low", Out::N(low as u64)), ("type", Out::N(kind as u64 + 1))]),
            Warn::DefaultRung { kind, rung } => m.extend([("rung", Out::N(rung)), ("type", Out::N(kind as u64 + 1))]),
            Warn::NoClaimWindow { kind } => m.push(("type", Out::N(kind as u64 + 1))),
            Warn::LastUnpaid { kind, window, needs } => m.extend([("needs", Out::N(needs)), ("type", Out::N(kind as u64 + 1)), ("window", Out::N(window))]),
            Warn::NoBond | Warn::NoResponse | Warn::NoFollowUp => {}
        }
        Out::O(m)
    };
    Out::A(miknah_draft::warn::of(types, bond_is_zero, times).into_iter().map(of).collect())
}

pub fn escrow_row(t: &miknah_terms::doc::Terms, i: usize) -> Out {
    figured(t.candidates[i].who.address(), &escrow(t, i as u64))
}

fn escrows(cells: &Cells) -> Option<Out> {
    let all = miknah_draft::trial::escrows(cells);
    (!all.is_empty()).then(|| Out::A(all.iter().map(|(a, e)| figured(a, e)).collect()))
}

fn new(c: &Ctx, f: &Flags) -> R<Out> {
    if f.one("--file").is_some() && f.one("--from").is_some() {
        return Err(Fault::Arg("--file 与 --from 只给一个".into()));
    }
    let by = f.one("--from").map(|id| author_at(c, id)).transpose()?;
    let mut made = match (f.one("--file"), f.one("--from")) {
        (Some(p), _) => read_cells(&book::read_file(p, 2 * miknah_literals::constants::FILE_MAX_BYTES)?)?,
        (_, Some(id)) => cells(c, id)?,
        _ => {
            let chain = c.chain()?;
            miknah_draft::cells::blank(chain, first_token(c, chain).as_deref(), says())
        }
    };
    if let Some(chain) = c.asked_chain {
        onto(c, &mut made, chain);
    }
    edits(c, f, &mut made)?;
    keep(c, &book::fresh_id("t-")?, &made, by)
}

fn edit(c: &Ctx, f: &Flags) -> R<Out> {
    let id = f.need("--id")?;
    let mut held = cells(c, id)?;
    let by = author_at(c, id)?;
    if let Some(p) = f.one("--file") {
        let given = read_cells(&book::read_file(p, 2 * miknah_literals::constants::FILE_MAX_BYTES)?)?;
        if compose::cell(&given, "chainId").is_some() {
            onto(c, &mut held, book::cell_int(&given, "chainId"));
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
            let o = miknah_file::read::open(std::path::Path::new(path)).map_err(|r| Fault::of_paper(r, c.party, crate::seam::other(c.party)))?;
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
        book::keep_annex(c, b, by)?;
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
            ("who", strs(miknah_draft::picks::addresses(&cells))),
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
    let mut m = vec![("missing", strs(missing(&held, c.party)))];
    match by == c.party {
        true => m.push(("template", book::out_of(&whole))),
        false => {
            m.push(("template", book::out_of(&bare(&whole, &["title", "body", "title_md", "note_md", "name_md", "compliance_md", "id", "kind"]))));
            let words = held.iter().filter(|(k, _)| WORDS.contains(&k.as_str())).map(|(k, v)| (WORDS.into_iter().find(|w| w == k).unwrap_or_default(), book::out_of(v)));
            m.extend(crate::theirs::said(c.party, by, words.collect()));
        }
    }
    m.push(("escrow", escrows(&held).unwrap_or(Out::Null)));
    m.push(("warnings", warned(&compose::claim_types(&held).unwrap_or_default(), compose::text_in(&held, "bond").is_none_or(|b| b == "0"), &Times::of(&held))));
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
