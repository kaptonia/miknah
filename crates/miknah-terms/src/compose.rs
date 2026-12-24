use miknah_galeed as k1;
use miknah_literals::constants::{ANNEXES_MAX, CANDIDATES_MAX, LOGIC};
use miknah_literals::literals as lit;

use crate::derive::Party;
use crate::doc::{claim_types_of, terms, ClaimType};
use crate::form;
use crate::token::{Fault, Token};

pub type Cells = Vec<(String, k1::Value)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Text,
    Prose,
    Int,
    Bool,
    Amount,
    Address,
    List,
    Object,
}

const CELLS: [(&str, Shape); 24] = [
    ("annexes", Shape::List),
    ("autoResign", Shape::Bool),
    ("body", Shape::Prose),
    ("bond", Shape::Amount),
    ("candidates", Shape::List),
    ("chainId", Shape::Int),
    ("claimTypes", Shape::List),
    ("compliance_md", Shape::Object),
    ("depositExtra", Shape::Amount),
    ("depositPeriods", Shape::Int),
    ("dueOffset", Shape::Int),
    ("fee", Shape::Amount),
    ("followUpWindow", Shape::Int),
    ("inAdvance", Shape::Bool),
    ("notice", Shape::Int),
    ("payingFund", Shape::Address),
    ("payingKey", Shape::Address),
    ("period", Shape::Int),
    ("refs", Shape::List),
    ("responseWindow", Shape::Int),
    ("servingKey", Shape::Address),
    ("servingRowBy", Shape::Int),
    ("title", Shape::Text),
    ("token", Shape::Address),
];

const IN_THE_BLOCK: [&str; 15] = [
    "chainId", "token", "fee", "period", "inAdvance", "dueOffset", "depositPeriods", "depositExtra", "bond", "notice", "servingRowBy", "responseWindow", "followUpWindow", "refs", "compliance_md",
];

const DAY: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadCell {
    pub cell: String,
    pub why: String,
}

impl BadCell {
    fn new(cell: &str, why: impl Into<String>) -> BadCell {
        BadCell { cell: cell.to_string(), why: why.into() }
    }
}

pub fn names() -> impl Iterator<Item = &'static str> {
    CELLS.iter().map(|(n, _)| *n)
}

pub fn cell<'a>(cells: &'a Cells, name: &str) -> Option<&'a k1::Value> {
    cells.iter().find(|(k, _)| k == name).map(|(_, v)| v)
}

pub fn text_in<'a>(cells: &'a Cells, name: &str) -> Option<&'a str> {
    cell(cells, name).and_then(form::as_str).filter(|s| !s.is_empty())
}

pub fn lay(cells: &mut Cells, name: &str, v: k1::Value) {
    cells.retain(|(k, _)| k != name);
    cells.push((name.to_string(), v));
    cells.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
}

fn int(n: u64) -> k1::Value {
    k1::Value::Int(n)
}

fn text(s: &str) -> k1::Value {
    k1::Value::Str(s.to_string())
}

fn object(rows: Vec<(&str, k1::Value)>) -> k1::Value {
    k1::Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn rung(unpaid: u64, notice: u64, periods: u64, note: &str) -> k1::Value {
    let bearer = u64::from(unpaid != 0 || notice != 0 || periods != 0);
    object(vec![("escrowBps", int(0)), ("feeBearer", int(bearer)), ("fixed", text("0")), ("note_md", text(note)), ("noticeBps", int(notice)), ("periods", int(periods)), ("prepaidBps", int(0)), ("unpaidBps", int(unpaid))])
}

fn claim(title: &str, no_judge: u64, ladder: Vec<k1::Value>) -> k1::Value {
    object(vec![("claimWindow", int(30 * DAY)), ("claimant", int(0)), ("ladder", k1::Value::Arr(ladder)), ("noJudgeRung", int(no_judge)), ("title_md", text(title))])
}

pub struct Says {
    pub unpaid: &'static str,
    pub early: &'static str,
    pub upheld_not: &'static str,
    pub all_unpaid: &'static str,
    pub all_and_notice: &'static str,
    pub one: &'static str,
    pub two: &'static str,
}

pub const ZH: Says = Says { unpaid: "欠付期费", early: "提前终止", upheld_not: "不予支持", all_unpaid: "付清未付各期", all_and_notice: "付清未付各期并付通知期", one: "赔一期", two: "赔两期" };
pub const EN: Says =
    Says { unpaid: "Unpaid fees", early: "Early exit", upheld_not: "Not upheld", all_unpaid: "All unpaid periods", all_and_notice: "All unpaid periods and the notice", one: "One period", two: "Two periods" };

pub fn blank(chain: u64, token: Option<&str>, says: &Says) -> Cells {
    let mut c: Cells = vec![
        ("annexes".into(), k1::Value::Arr(Vec::new())),
        ("autoResign".into(), k1::Value::Bool(false)),
        ("bond".into(), text("0")),
        ("candidates".into(), k1::Value::Arr(Vec::new())),
        ("chainId".into(), int(chain)),
        (
            "claimTypes".into(),
            k1::Value::Arr(vec![
                claim(says.unpaid, 1, vec![rung(0, 0, 0, says.upheld_not), rung(10_000, 0, 0, says.all_unpaid), rung(10_000, 10_000, 0, says.all_and_notice)]),
                claim(says.early, 0, vec![rung(0, 0, 0, says.upheld_not), rung(0, 0, 1, says.one), rung(0, 0, 2, says.two)]),
            ]),
        ),
        ("depositExtra".into(), text("0")),
        ("depositPeriods".into(), int(3)),
        ("dueOffset".into(), int(5 * DAY)),
        ("followUpWindow".into(), int(7 * DAY)),
        ("inAdvance".into(), k1::Value::Bool(false)),
        ("notice".into(), int(1)),
        ("period".into(), int(30 * DAY)),
        ("refs".into(), k1::Value::Arr(Vec::new())),
        ("responseWindow".into(), int(7 * DAY)),
        ("servingRowBy".into(), int(0)),
    ];
    c.extend(token.map(|t| ("token".to_string(), text(t))));
    c.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    c
}

fn shape_of(name: &str) -> Result<Shape, BadCell> {
    CELLS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s).ok_or_else(|| BadCell::new(name, "没有这一格"))
}

fn fits(shape: Shape, v: &k1::Value) -> bool {
    match shape {
        Shape::Text | Shape::Prose => form::as_str(v).is_some(),
        Shape::Int => form::as_int(v).is_some(),
        Shape::Bool => form::as_bool(v).is_some(),
        Shape::Amount => form::as_str(v).is_some_and(|s| crate::num::Signed::from_dec(s).is_some()),
        Shape::Address => form::is_nonzero_hex20(v),
        Shape::List => form::as_arr(v).is_some(),
        Shape::Object => form::as_obj(v).is_some(),
    }
}

fn read_cell(name: &str, shape: Shape, said: &str) -> Result<k1::Value, BadCell> {
    let v = match shape {
        Shape::Text | Shape::Prose | Shape::Amount => Some(text(said)),
        Shape::Address => Some(text(&said.to_ascii_lowercase())),
        Shape::Int => form::int_spelling(said).map(int),
        Shape::Bool => match said {
            "true" => Some(k1::Value::Bool(true)),
            "false" => Some(k1::Value::Bool(false)),
            _ => None,
        },
        Shape::List | Shape::Object => k1::canon::read(said.as_bytes()).ok(),
    };
    v.filter(|v| fits(shape, v)).ok_or_else(|| BadCell::new(name, "值的形不合"))
}

pub fn put(cells: &mut Cells, name: &str, said: &str) -> Result<(), BadCell> {
    let shape = shape_of(name)?;
    if said.is_empty() && !matches!(name, "chainId") {
        cells.retain(|(k, _)| k != name);
        return Ok(());
    }
    let v = read_cell(name, shape, said)?;
    lay(cells, name, v);
    Ok(())
}

pub fn read(v: &k1::Value) -> Result<Cells, BadCell> {
    settled(shaped(v)?)
}

pub fn settled(mut cells: Cells) -> Result<Cells, BadCell> {
    for (_, v) in &mut cells {
        lower_addresses(v);
    }
    one_title(&mut cells);
    checked(&cells)?;
    Ok(cells)
}

const HEX: [&str; 7] = ["address", "amanahHash", "guild", "judge", "promiseHash", "quote", "sha256"];

fn lower_addresses(v: &mut k1::Value) {
    match v {
        k1::Value::Arr(a) => a.iter_mut().for_each(lower_addresses),
        k1::Value::Obj(m) => {
            for (k, x) in m {
                match x {
                    k1::Value::Str(s) if HEX.contains(&k.as_str()) => *s = s.to_ascii_lowercase(),
                    other => lower_addresses(other),
                }
            }
        }
        _ => {}
    }
}

fn heading_of(prose: &str) -> Option<(String, &str)> {
    let from = prose.len() - prose.trim_start().len();
    let (line, rest) = prose[from..].split_once('\n').unwrap_or((&prose[from..], ""));
    let said = line.trim().strip_prefix('#')?.trim_start_matches('#').trim();
    (!said.is_empty() && title_of(prose.as_bytes()).as_deref() == Some(said)).then(|| (said.to_string(), rest))
}

fn one_title(cells: &mut Cells) {
    let (Some(title), Some(body)) = (text_in(cells, "title"), text_in(cells, "body")) else { return };
    let Some((said, rest)) = heading_of(body) else { return };
    let rest = rest.trim_start_matches(['\n', '\r']).to_string();
    if said != title || spaced(title) != title || title_of(rest.as_bytes()).as_deref() == Some(title) {
        return;
    }
    if rest.trim().is_empty() {
        cells.retain(|(k, _)| k != "body");
    } else {
        lay(cells, "body", text(&rest));
    }
}

fn spaced(title: &str) -> String {
    title.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn shaped(v: &k1::Value) -> Result<Cells, BadCell> {
    let rows = form::as_obj(v).ok_or_else(|| BadCell::new("template", "不是一张表"))?;
    let mut cells: Cells = Vec::new();
    for (k, x) in rows {
        let shape = shape_of(k)?;
        let x = match (shape, x) {
            (Shape::Address, k1::Value::Str(s)) => text(&s.to_ascii_lowercase()),
            _ => x.clone(),
        };
        if !fits(shape, &x) {
            return Err(BadCell::new(k, "值的形不合"));
        }
        lay(&mut cells, k, x);
    }
    Ok(cells)
}

pub fn value(cells: &Cells) -> k1::Value {
    k1::Value::Obj(cells.clone())
}

fn holds_fence(prose: &str) -> bool {
    prose.trim_end().split('\n').any(|l| l == lit::TERMS_FENCE_OPEN)
}

fn placeholder(i: usize) -> String {
    format!("0x{:064x}", i + 1)
}

fn hashed(cells: &Cells, class_hashes: &[String]) -> k1::Value {
    let one = |(i, v): (usize, &k1::Value)| match form::as_obj(v) {
        Some(m) => {
            let mut m: Cells = m.iter().filter(|(k, _)| k != "classHash").cloned().collect();
            m.push(("classHash".into(), k1::Value::Str(class_hashes.get(i).cloned().unwrap_or_else(|| placeholder(i)))));
            k1::Value::Obj(m)
        }
        None => v.clone(),
    };
    k1::Value::Arr(cell(cells, "claimTypes").and_then(form::as_arr).unwrap_or(&[]).iter().enumerate().map(one).collect())
}

pub fn claim_types(cells: &Cells) -> Result<Vec<ClaimType>, Fault> {
    claim_types_of(&hashed(cells, &[]), cell(cells, "inAdvance").and_then(form::as_bool).unwrap_or(false))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parties {
    pub serving_key: String,
    pub serving_payout: String,
    pub serving_fund: String,
    pub paying_key: String,
    pub paying_fund: String,
}

impl Parties {
    pub fn open(serving: &str, payout: &str, fund: &str) -> Parties {
        let zero = crate::derive::zero_address();
        Parties { serving_key: serving.into(), serving_payout: payout.into(), serving_fund: fund.into(), paying_key: zero.clone(), paying_fund: zero }
    }
}

fn block(cells: &Cells, p: &Parties, class_hashes: &[String], candidates: bool, nonce: u64, expiry: u64) -> k1::Value {
    let mut rows: Cells = cells.iter().filter(|(k, _)| IN_THE_BLOCK.contains(&k.as_str())).cloned().collect();
    let annexes = cell(cells, "annexes").cloned().unwrap_or(k1::Value::Arr(Vec::new()));
    let refs = cell(cells, "refs").cloned().unwrap_or(k1::Value::Arr(Vec::new()));
    let picked = cell(cells, "candidates").filter(|_| candidates).cloned().unwrap_or(k1::Value::Arr(Vec::new()));
    for (k, v) in [
        ("annexes", annexes),
        ("candidates", picked),
        ("claimTypes", hashed(cells, class_hashes)),
        ("expiry", int(expiry)),
        ("logic", text(&LOGIC.to_ascii_lowercase())),
        ("nonce", int(nonce)),
        ("payingFund", text(&p.paying_fund)),
        ("payingKey", text(&p.paying_key)),
        ("refs", refs),
        ("servingFund", text(&p.serving_fund)),
        ("servingKey", text(&p.serving_key)),
        ("servingPayout", text(&p.serving_payout)),
        ("v", text(lit::DOC_TERMS)),
    ] {
        lay(&mut rows, k, v);
    }
    k1::Value::Obj(rows)
}

pub fn document(cells: &Cells, p: &Parties, class_hashes: &[String], candidates: bool, nonce: u64, expiry: u64) -> Result<Vec<u8>, Fault> {
    let body = text_in(cells, "body").unwrap_or_default().trim_end();
    let mut prose = String::new();
    if let Some(t) = text_in(cells, "title").filter(|t| title_of(body.as_bytes()).as_deref() != Some(*t)) {
        prose.push_str(&format!("# {}\n\n", spaced(t)));
    }
    prose.push_str(body);
    let numbers = k1::canon::canonical(&block(cells, p, class_hashes, candidates, nonce, expiry)).map_err(|t| Fault::new(Token::Canon(t)))?;
    let mut out = prose.trim_end().to_string().into_bytes();
    if !out.is_empty() {
        out.extend_from_slice(b"\n\n");
    }
    out.extend_from_slice(lit::TERMS_FENCE_OPEN.as_bytes());
    out.push(b'\n');
    out.extend_from_slice(&numbers);
    out.push(b'\n');
    out.extend_from_slice(lit::TERMS_FENCE_CLOSE.as_bytes());
    out.push(b'\n');
    terms(&out).map(|_| out)
}

pub fn title_of(document: &[u8]) -> Option<String> {
    let prose = prose_of(document);
    let first = prose.split('\n').map(str::trim).find(|l| !l.is_empty())?;
    let said = first.trim_start_matches('#').trim();
    (!said.is_empty()).then(|| said.chars().take(120).collect())
}

pub fn prose_of(document: &[u8]) -> String {
    crate::doc::prose_of(document, lit::TERMS_FENCE_OPEN)
}

pub fn cells_of(document: &[u8]) -> Result<Cells, Fault> {
    let t = terms(document)?;
    let mut cells: Cells = Vec::new();
    for (k, v) in form::as_obj(&t.block).unwrap_or(&[]) {
        if IN_THE_BLOCK.contains(&k.as_str()) || matches!(k.as_str(), "annexes" | "candidates") {
            lay(&mut cells, k, v.clone());
        }
    }
    let bare = |v: &k1::Value| match form::as_obj(v) {
        Some(m) => k1::Value::Obj(m.iter().filter(|(k, _)| k != "classHash").cloned().collect()),
        None => v.clone(),
    };
    let claims = form::as_obj(&t.block).and_then(|m| m.iter().find(|(k, _)| k == "claimTypes")).and_then(|(_, v)| form::as_arr(v)).unwrap_or(&[]);
    lay(&mut cells, "claimTypes", k1::Value::Arr(claims.iter().map(bare).collect()));
    lay(&mut cells, "autoResign", k1::Value::Bool(false));
    let body = prose_of(document);
    if let Some(title) = title_of(document) {
        lay(&mut cells, "title", text(&title));
    }
    if !body.is_empty() {
        lay(&mut cells, "body", text(&body));
    }
    one_title(&mut cells);
    Ok(cells)
}

fn sample(cells: &Cells) -> Cells {
    let zero_free = |n: u8| k1::Value::Str(format!("0x{}", format!("{n:02x}").repeat(20)));
    let mut c = cells.clone();
    for (name, v) in [("chainId", int(1)), ("token", zero_free(0x11)), ("fee", text("1")), ("depositPeriods", int(1)), ("bond", text("1")), ("depositExtra", text("0"))] {
        if cell(&c, name).is_none() {
            lay(&mut c, name, v);
        }
    }
    for (name, v) in blank(1, None, &ZH) {
        if cell(&c, &name).is_none() {
            lay(&mut c, &name, v);
        }
    }
    c
}

fn cell_of(t: Token) -> &'static str {
    match t {
        Token::TermsChain => "chainId",
        Token::TermsToken => "token",
        Token::TermsPaying => "payingKey",
        Token::TermsPayingFund => "payingFund",
        Token::TermsServing => "servingKey",
        Token::TermsFee => "fee",
        Token::TermsPeriod => "period",
        Token::TermsAdvance => "inAdvance",
        Token::TermsDue => "dueOffset",
        Token::TermsDepositPeriods => "depositPeriods",
        Token::TermsDepositExtra | Token::TermsDeposit => "depositExtra",
        Token::TermsBond => "bond",
        Token::TermsNotice => "notice",
        Token::TermsRow => "servingRowBy",
        Token::TermsResponse => "responseWindow",
        Token::TermsFollowUp => "followUpWindow",
        Token::TermsCompliance => "compliance_md",
        t => FAMILIES.iter().find(|(head, _)| t.name().starts_with(head)).map_or("template", |(_, cell)| cell),
    }
}

const FAMILIES: [(&str, &str); 15] = [
    ("E_TERMS_REFS", "refs"),
    ("E_TERMS_ANNEXES", "annexes"),
    ("E_TERMS_DUP_ANNEX", "annexes"),
    ("E_TERMS_CANDIDATES", "candidates"),
    ("E_TERMS_DUP_JUDGE", "candidates"),
    ("E_TERMS_DUP_GUILD", "candidates"),
    ("E_TERMS_CLAIMS", "claimTypes"),
    ("E_TERMS_DUP_CLASS", "claimTypes"),
    ("E_CLAIM", "claimTypes"),
    ("E_RUNG", "claimTypes"),
    ("E_LADDER", "claimTypes"),
    ("E_CANDIDATE", "candidates"),
    ("E_QUOTE", "candidates"),
    ("E_ANNEX", "annexes"),
    ("E_REF", "refs"),
];

pub fn checked(cells: &Cells) -> Result<(), BadCell> {
    if text_in(cells, "body").is_some_and(holds_fence) {
        return Err(BadCell::new("body", "正文里有独占一行的条款围栏"));
    }
    let count = |name: &str| cell(cells, name).and_then(form::as_arr).map_or(0, <[k1::Value]>::len);
    if count("annexes") > ANNEXES_MAX {
        return Err(BadCell::new("annexes", format!("至多 {ANNEXES_MAX} 件")));
    }
    if count("candidates") > CANDIDATES_MAX {
        return Err(BadCell::new("candidates", format!("至多 {CANDIDATES_MAX} 位")));
    }
    let trial = sample(cells);
    claim_types(&trial).map_err(|f| BadCell::new("claimTypes", said(&f)))?;
    let p = Parties::open(&format!("0x{}", "22".repeat(20)), &format!("0x{}", "22".repeat(20)), &format!("0x{}", "22".repeat(20)));
    let numbers = k1::canon::canonical(&block(&trial, &p, &[], true, 0, 1)).map_err(|t| BadCell::new("template", t.name()))?;
    let whole = [lit::TERMS_FENCE_OPEN.as_bytes(), b"\n", &numbers, b"\n", lit::TERMS_FENCE_CLOSE.as_bytes(), b"\n"].concat();
    terms(&whole).map(|_| ()).map_err(|f| BadCell::new(cell_of(f.token), said(&f)))
}

fn said(f: &Fault) -> String {
    let inner = f.inner.as_ref().map_or(String::new(), |i| format!(" {}", said(i)));
    match f.index {
        Some(i) => format!("{}({i}){inner}", f.token.name()),
        None => format!("{}{inner}", f.token.name()),
    }
}

pub fn missing(cells: &Cells, seat: Party) -> Vec<&'static str> {
    let has = |name: &str| match cell(cells, name) {
        None => false,
        Some(k1::Value::Str(s)) => !s.trim().is_empty(),
        Some(k1::Value::Arr(a)) => !a.is_empty(),
        Some(_) => true,
    };
    let mut wanted = vec!["title", "chainId", "token", "fee", "body", "period", "dueOffset", "depositPeriods", "depositExtra", "bond", "notice", "servingRowBy", "inAdvance", "responseWindow", "followUpWindow", "claimTypes"];
    match seat {
        Party::Serving => wanted.push("candidates"),
        Party::Paying => wanted.push("servingKey"),
    }
    wanted.retain(|n| !has(n));
    wanted
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0x1111111111111111111111111111111111111111";
    const SERVING: &str = "0x2222222222222222222222222222222222222222";

    fn filled() -> Cells {
        let mut c = blank(1, Some(TOKEN), &ZH);
        for (k, v) in [("title", "软件维护"), ("fee", "100"), ("body", "每期一次巡检。")] {
            put(&mut c, k, v).expect(k);
        }
        settled(c).expect("holds together")
    }

    fn parties() -> Parties {
        Parties::open(SERVING, SERVING, SERVING)
    }

    #[test]
    fn a_new_sheet_lacks_only_what_a_person_must_say() {
        let c = blank(1, Some(TOKEN), &ZH);
        assert_eq!(missing(&c, Party::Serving), ["title", "fee", "body", "candidates"]);
        assert_eq!(missing(&filled(), Party::Paying), ["servingKey"]);
        assert_eq!(names().count(), 24);
    }

    #[test]
    fn a_written_document_is_read_back_by_the_law_and_into_the_same_cells() {
        let c = filled();
        let hashes = ["0x".to_string() + &"aa".repeat(32), "0x".to_string() + &"bb".repeat(32)];
        let doc = document(&c, &parties(), &hashes, false, 7, 1_900_000_000).expect("written");
        let t = terms(&doc).expect("the law reads it");
        assert!(t.is_draft() && !t.names_paying() && t.nonce == 7 && t.expiry == 1_900_000_000);
        assert_eq!(t.claim_types.iter().map(|c| c.class_hash.clone()).collect::<Vec<_>>(), hashes);
        assert_eq!(title_of(&doc).as_deref(), Some("软件维护"));
        let back = cells_of(&doc).expect("read back");
        for name in ["chainId", "token", "fee", "period", "claimTypes", "title", "bond"] {
            assert_eq!(cell(&back, name), cell(&c, name), "{name}");
        }
        let bare: Cells = c.iter().filter(|(k, _)| !matches!(k.as_str(), "refs" | "annexes")).cloned().collect();
        assert_eq!(document(&bare, &parties(), &hashes, false, 7, 1_900_000_000).expect("nothing named"), doc, "victim: one whose sheet names no other contract and is told a member is missing");
        assert_eq!(document(&back, &parties(), &hashes, false, 7, 1_900_000_000).expect("again"), doc, "a sheet read out of a document writes the same document");
    }

    #[test]
    fn a_cell_that_does_not_hold_is_named() {
        let mut c = filled();
        let of = |c: &mut Cells, k: &str, v: &str| put(c, k, v).and_then(|()| settled(c.clone()).map(drop)).err().map(|b| b.cell);
        assert_eq!(of(&mut c, "fee", "0").as_deref(), Some("fee"));
        let mut c = filled();
        assert_eq!(of(&mut c, "fee", "1.5").as_deref(), Some("fee"));
        assert_eq!(of(&mut c, "period", "0").as_deref(), Some("period"));
        let mut c = filled();
        assert_eq!(of(&mut c, "nobody", "1").as_deref(), Some("nobody"));
        assert_eq!(of(&mut c, "token", "0x12").as_deref(), Some("token"));
        assert_eq!(of(&mut c, "claimTypes", "[]").as_deref(), Some("claimTypes"));
        let mut c = filled();
        let fence = format!("第一段\n{}\n{{}}\n```", lit::TERMS_FENCE_OPEN);
        assert_eq!(of(&mut c, "body", &fence).as_deref(), Some("body"), "victim: one whose own text ends the numbers the contract is made of");
        let mut c = filled();
        assert_eq!(of(&mut c, "inAdvance", "true").as_deref(), Some("bond"), "paid ahead, the serving side stands a bond");
    }

    #[test]
    fn a_sheet_fed_back_is_the_same_sheet() {
        let c = filled();
        assert_eq!(read(&value(&c)).expect("read"), c);
    }

    fn written(prose_after: &str) -> Vec<u8> {
        let mut doc = document(&filled(), &parties(), &["0x".to_string() + &"aa".repeat(32), "0x".to_string() + &"bb".repeat(32)], false, 7, 1_900_000_000).expect("written");
        doc.extend_from_slice(prose_after.as_bytes());
        doc
    }

    #[test]
    fn what_stands_after_the_numbers_is_shown_and_goes_on_with_the_document() {
        let doc = written("\n违约金另计,每日百分之一。\n");
        terms(&doc).expect("the law binds it all the same");
        assert_eq!(prose_of(&doc), "# 软件维护\n\n每期一次巡检。\n\n违约金另计,每日百分之一。", "victim: one who signs what stood after the numbers without being shown it");
        let again = document(&cells_of(&doc).expect("read"), &parties(), &[], false, 8, 1_900_000_000).expect("written again");
        assert!(prose_of(&again) == prose_of(&doc) && title_of(&again) == title_of(&doc));
        let bare = String::from_utf8(written("\n# 冷链\n\n正文在后。")).expect("text");
        let at = bare.find(lit::TERMS_FENCE_OPEN).expect("a block");
        assert_eq!(title_of(bare[at..].as_bytes()).as_deref(), Some("冷链"));
    }

    #[test]
    fn a_title_stands_in_one_place_and_a_new_one_leaves_no_old_one() {
        let mut c = cells_of(&written("")).expect("read");
        assert_eq!(text_in(&c, "body"), Some("每期一次巡检。"));
        put(&mut c, "title", "冷链维护").expect("a title");
        let doc = document(&settled(c).expect("holds"), &parties(), &[], false, 7, 1_900_000_000).expect("written");
        assert_eq!(prose_of(&doc), "# 冷链维护\n\n每期一次巡检。", "victim: one whose new offer still names the last client");
        let mut c = filled();
        put(&mut c, "title", "每期一次巡检。").expect("a title");
        let c = settled(c).expect("holds");
        assert_eq!(prose_of(&document(&c, &parties(), &[], false, 7, 1_900_000_000).expect("written")), "每期一次巡检。");
    }

    #[test]
    fn cells_changed_together_are_judged_together_and_a_refusal_names_the_family_at_fault() {
        let mut c = filled();
        put(&mut c, "inAdvance", "true").expect("its shape is right");
        put(&mut c, "bond", "50").expect("its shape is right");
        settled(c).expect("victim: one told his bond is missing while he is giving it");
        let bad = |k: &str, v: &str| {
            let mut c = filled();
            put(&mut c, k, v).and_then(|()| settled(c).map(drop)).err().map(|b| b.cell)
        };
        assert_eq!(bad("annexes", r#"[{"name_md":"","sha256":"0x01"}]"#).as_deref(), Some("annexes"), "victim: one sent to look at his candidates for a bad attachment");
        assert_eq!(bad("refs", r#"[{"address":"0x01","chainId":1,"id":"a","kind":"evm","promiseHash":"0x01"}]"#).as_deref(), Some("refs"));
        assert_eq!(bad("candidates", r#"[{"amanahHash":"0x01","judge":"0x01","quote":"0x01"}]"#).as_deref(), Some("candidates"));
        assert_eq!(bad("servingPayout", SERVING).as_deref(), Some("servingPayout"), "taken from the settings of the day, never from a sheet");
        let mut c = filled();
        let refs = format!(r#"[{{"address":"0x{}","chainId":1,"id":"Ab","kind":"evm","promiseHash":"0x{}"}}]"#, "Ab".repeat(20), "CD".repeat(32));
        put(&mut c, "refs", &refs).expect("a list");
        let kept = String::from_utf8(k1::canon::canonical(cell(&settled(c).expect("a mixed-case address is an address"), "refs").expect("refs")).expect("bytes")).expect("text");
        assert!(kept.contains(&"ab".repeat(20)) && kept.contains(r#""id":"Ab""#), "{kept}");
    }

    #[test]
    fn a_fence_that_only_a_line_end_hides_is_held_back() {
        let mut c = filled();
        put(&mut c, "body", &format!("第一段\r\n{}\r\n", lit::TERMS_FENCE_OPEN)).expect("text");
        assert_eq!(settled(c).err().map(|b| b.cell).as_deref(), Some("body"), "victim: one whose sheet is kept and can never be signed");
        let mut c = filled();
        put(&mut c, "body", &format!("第一段\r\n{}\r\n第二段", lit::TERMS_FENCE_OPEN)).expect("text");
        let c = settled(c).expect("inside the text the line end is part of its line");
        document(&c, &parties(), &[], false, 7, 1_900_000_000).expect("and the law reads it");
    }
}
