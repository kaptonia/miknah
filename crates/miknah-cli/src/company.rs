use std::path::PathBuf;

use miknah_export::landing;
use miknah_literals::json::Out;
use miknah_standard::chain::{live, Asked, Live};
use miknah_standard::company::{self, Company, Item, Shut, Verdict};
use miknah_standard::consent::key_of;
use miknah_standard::gate::{Act, Gate};
use miknah_standard::order::{b32_of, hex_of, Deal};
use miknah_standard::proposal::{self, Original, Step};
use miknah_standard::{ladder, precheck, state};
use miknah_store::record::{Kind, Record};
use miknah_store::settings::Identity;
use miknah_terms::doc::Terms;
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{present, Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, Sending};
use crate::shared::{flag_on, Flags};

pub const EXPORT: &str = "--export-proposal";
pub const COMPANY: &str = "--company";
pub const TIME_CHECK: &str = "--time-check";

pub const E_PROPOSES: &str = "E_V_COMPANY_PROPOSES";
pub const E_FORM: &str = "E_S9_COMPANY_FORM";
pub const E_WRITE: &str = "E_APP_WRITE";

pub const WHY: &str = "公司模式:这一步由公司表决执行,本席不签不发";

pub fn exporting(c: &Ctx) -> bool {
    c.flags.one(EXPORT).is_some()
}

pub fn proposes(f: Option<&'static str>) -> Fault {
    Fault::down("G3", E_PROPOSES, f.unwrap_or("这份合同由公司作当事方,请给 --export-proposal"))
}

fn stop(gate: Gate, why: String, more: Rows) -> Fault {
    Fault::Precheck { gate: gate.word(), why: why.into(), contract: None }.with(more)
}

fn shut(gate: Gate, x: &Shut, head: &str) -> Fault {
    stop(gate, format!("{head}:{} 处 {}({})", x.at, x.kind.word(), x.why), vec![("at", s(x.at)), ("kind", s(x.kind.word()))])
}

pub fn checked(run: &Sending<'_>) -> R<Company> {
    let chain = run.net.chain();
    let address = run.c.company_at(chain)?.ok_or_else(|| Fault::named(E_FORM, "请给 --company,或先用 settings-company 打开公司模式"))?;
    company::open(&run.net, &address, run.at()?)?.map_err(|x| shut(Gate::Company, &x, "公司核对不过"))
}

pub enum Side {
    Nobody,
    Unopened { others: Vec<String>, own: String },
    Opened { other: String, own: String },
}

pub struct Export {
    pub verb: &'static str,
    pub head: String,
    pub steps: Vec<Step>,
    pub more: Vec<Original>,
    pub items: Vec<Item>,
    pub note: Vec<String>,
    pub side: Side,
    pub looks: Vec<Look>,
    pub contract: Option<String>,
}

fn holder(run: &Sending<'_>, co: &Company, other: &str) -> R<()> {
    match company::holds(&run.net, &co.address, other, run.at()?)? {
        Ok(false) => Ok(()),
        Ok(true) => Err(stop(Gate::Holder, format!("对方 {other} 持有本公司席位,该席位可以否决这份提案"), vec![("kind", s("holds"))])),
        Err(x) => Err(shut(Gate::Holder, &x, "无法读取本公司席位")),
    }
}

fn current(run: &Sending<'_>, co: &Company, own: &str) -> R<()> {
    let now = Asked { net: &run.net, at: run.at()? }.current(own)?;
    if now.eq_ignore_ascii_case(&co.address) {
        return Ok(());
    }
    Err(stop(Gate::Current, format!("该方的现行钥是 {now},不是公司 {}", co.address), Vec::new()))
}

fn row(r: &company::Row) -> Out {
    Out::O(vec![("available", Out::N(r.available)), ("item", s(r.name)), ("short", Out::N(r.short)), ("who", s(&r.who))])
}

fn time_row(v: &Verdict, gate: bool) -> Out {
    Out::O(vec![("bound", Out::N(v.bound)), ("enough", Out::B(v.enough)), ("gate", Out::B(gate)), ("rows", Out::A(v.rows.iter().map(row).collect()))])
}

fn time_gate(c: &Ctx) -> R<bool> {
    match c.flags.one(TIME_CHECK) {
        Some(x) => Ok(x == "on"),
        None => Ok(c.identity()?.time_check_on()),
    }
}

fn item_words(name: &str) -> (&'static str, &'static str) {
    match name {
        "offerExpiry" => ("要约有效期", "The offer"),
        "responseWindow" => ("应诉窗", "The response window"),
        "followWindow" => ("跟进窗", "The follow-up window"),
        "claimWindow" => ("索赔窗", "The claim window"),
        "rulingWindow" => ("裁决期", "The ruling window"),
        "periodDue" => ("付款期限", "The payment deadline"),
        "termEnd" => ("止期", "The end of the term"),
        "settleExpiry" => ("和解有效期", "The settlement offer"),
        "acceptWindow" => ("接单窗", "The acceptance window"),
        _ => ("期限", "The deadline"),
    }
}

pub fn lasts(secs: u64) -> (String, String) {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3_600, secs % 3_600 / 60);
    let zh = [(d, "天"), (h, "小时"), (m, "分")].iter().filter(|(n, _)| *n > 0).map(|(n, u)| format!("{n} {u}")).collect::<Vec<_>>();
    let en = [(d, "d"), (h, "h"), (m, "min")].iter().filter(|(n, _)| *n > 0).map(|(n, u)| format!("{n} {u}")).collect::<Vec<_>>();
    if zh.is_empty() { (format!("{secs} 秒"), format!("{secs} s")) } else { (zh.join(" "), en.join(" ")) }
}

fn say(zh: impl Into<String>, en: impl Into<String>) -> String {
    use miknah_literals::misuse::{lang, Lang};
    match lang() {
        Lang::Zh => zh.into(),
        Lang::En => en.into(),
    }
}

fn summed(run: &Sending<'_>, token: &str, x: &U256) -> String {
    book::sum_said(run.c, run.net.chain(), token, x)
}

fn short_said(v: &Verdict) -> Option<String> {
    let r = v.shortest()?;
    let ((name, name_en), (left, left_en), (most, most_en)) = (item_words(r.name), lasts(r.available), lasts(v.bound));
    let who = if r.who.is_empty() { String::new() } else { format!(" {}", r.who) };
    Some(say(format!("{name}{who} 剩 {left},公司执行最长需 {most}。"), format!("{name_en}{who} has {left_en} left; the company may need up to {most_en}.")))
}

fn landed(run: &Sending<'_>, stem: &str, files: &[(String, Vec<u8>)]) -> R<PathBuf> {
    let dir = std::path::absolute(run.c.flags.need(EXPORT)?).map_err(|e| Fault::Io(e.to_string()))?;
    landing::folder(&dir, stem, landing::Name::Next, files).map_err(|(name, why)| Fault::down("D2", if name == miknah_export::E_UNWRITABLE { E_WRITE } else { "E_V_EXISTS" }, why))
}

fn sha(b: &[u8]) -> [u8; 32] {
    miknah_galeed::hash::sha256(b)
}

pub struct Written {
    pub rows: Rows,
    pub id: String,
}

fn stands(run: &Sending<'_>, co: &Company, side: &Side) -> R<()> {
    let (others, own) = match side {
        Side::Nobody => return Ok(()),
        Side::Unopened { others, own } => (others.as_slice(), own),
        Side::Opened { other, own } => (std::slice::from_ref(other), own),
    };
    others.iter().try_for_each(|o| holder(run, co, o))?;
    current(run, co, own)
}

pub fn write(run: &Sending<'_>, co: &Company, e: Export) -> R<Written> {
    stands(run, co, &e.side)?;
    let gate = time_gate(run.c)?;
    let now = miknah_chain::view::now(&run.net, run.at()?)?.0.timestamp;
    let verdict = company::time_check(co.calendar_bound, now, &e.items);
    if !verdict.enough && gate {
        return Err(stop(Gate::Time, short_said(&verdict).unwrap_or_default(), vec![("time", time_row(&verdict, gate))]));
    }
    let mut note = e.note.clone();
    note.extend(short_said(&verdict));
    let structural_first = e.steps.len();
    let (p, kept) = proposal::assemble(run.net.chain(), e.steps, e.more, e.verb, note.join("\n"), &sha)?;
    let bytes = p.bytes()?;
    let mut files = vec![(proposal::PROPOSAL_NAME.to_string(), bytes.clone())];
    files.extend(kept.into_iter().map(|o| (o.name, o.bytes)));
    let stem = format!("miknah-{}-{}", e.verb, e.head.trim_start_matches("0x").get(..8).unwrap_or_default().to_ascii_lowercase());
    let folder = landed(run, &stem, &files)?;
    let digest = hex_of(&p.digest()?);
    let id = book::fresh_id("p-")?;
    let chain = run.net.chain().to_string();
    let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let place = folder.display().to_string();
    let looks: Vec<String> = e.looks.iter().map(Look::kept).collect();
    let from = run.at()?.to_string();
    let f = book::fields(&[
        ("chain", &chain),
        ("company", &co.address),
        ("verb", e.verb),
        ("contract", e.contract.as_deref().unwrap_or_default()),
        ("folder", &place),
        ("name", &name),
        ("digest", &digest),
        ("look", &looks.join(";")),
        ("from", &from),
    ]);
    book::put(run.c, Kind::Proposal, &id, &f, &[])?;
    let docs = p.documents.iter().map(|d| Out::O(vec![("kind", s(&d.kind)), ("name", s(&d.name)), ("sha256", s(hex_of(&d.sha256)))]));
    let rows = vec![
        ("company", company_row(co)),
        ("face", Out::A(note.into_iter().map(Out::S).collect())),
        (
            "proposal",
            Out::O(vec![
                ("calls", Out::N(structural_first as u64)),
                ("digest", s(&digest)),
                ("documents", Out::A(docs.collect())),
                ("file", s(folder.join(proposal::PROPOSAL_NAME).display().to_string())),
                ("folder", s(&place)),
                ("proposalHash", s(hex_of(&sha(&bytes)))),
                ("structural", Out::B(p.structural())),
            ]),
        ),
        ("sent", Out::B(false)),
        ("time", time_row(&verdict, gate)),
        ("why", s(WHY)),
    ];
    Ok(Written { rows, id })
}

pub fn company_row(co: &Company) -> Out {
    Out::O(vec![("address", s(&co.address)), ("agreement", s(co.agreement)), ("calendarBound", Out::N(co.calendar_bound)), ("ledger", s(&co.ledger)), ("wallet", s(&co.wallet))])
}

pub fn takes(act: &Act, l: Option<&Live>) -> bool {
    match act {
        Act::Consent { .. } | Act::AcceptFunding { .. } | Act::Pay { .. } | Act::FileClaim { .. } | Act::RespondPay { .. } | Act::Contest { .. } | Act::FollowUp { .. } | Act::Settle { .. } | Act::Terminate { .. } | Act::Commit { .. } => true,
        Act::Release { .. } => l.is_none_or(release_votes),
        _ => false,
    }
}

pub fn release_votes(l: &Live) -> bool {
    !state::releasable(l)
}

pub fn verb_of(act: &Act) -> &'static str {
    match act {
        Act::FileClaim { .. } => "claim-file",
        Act::RespondPay { .. } => "claim-pay",
        Act::Contest { .. } => "claim-contest",
        Act::FollowUp { .. } => "claim-follow",
        Act::Settle { .. } => "settle",
        Act::Terminate { .. } => "terminate",
        Act::Release { .. } => "release",
        Act::Commit { .. } => "commit",
        _ => "",
    }
}

pub fn stands_for(run: &Sending<'_>, d: &Deal) -> R<Option<String>> {
    let Some(co) = run.c.company_at(run.net.chain())? else { return Ok(None) };
    let now = Asked { net: &run.net, at: run.at()? }.current(key_of(d, run.c.party))?;
    Ok(now.eq_ignore_ascii_case(&co).then_some(co))
}

pub fn items_of(d: &Deal, l: &Live, act: &Act) -> Vec<Item> {
    let claim = |n: u64| usize::try_from(n).ok().and_then(|i| l.claims.get(i));
    match act {
        Act::Pay { period } if !ladder::past_due(d, l, *period) => vec![Item::until("periodDue", u64::try_from(ladder::due_at(d, l, *period)).unwrap_or(u64::MAX))],
        Act::FileClaim { filings } if l.stopped() => filings.iter().filter_map(|f| l.types.get(usize::try_from(f.claim_type).ok()?)).map(|t| Item::until("claimWindow", state::filing_ends(l, t))).collect(),
        Act::RespondPay { claim: n, .. } | Act::Contest { claim: n, .. } => claim(*n).map(|x| Item::until("responseWindow", x.respond_by)).into_iter().collect(),
        Act::FollowUp { claim: n, .. } => claim(*n).map(|x| Item::until("followWindow", x.follow_by)).into_iter().collect(),
        Act::Settle { expiry, .. } => vec![Item::until("settleExpiry", *expiry)],
        Act::Commit { .. } => {
            if let Some(x) = l.standing_seat().filter(|x| x.accepted == 0) {
                return vec![Item::until("acceptWindow", x.window_end)];
            }
            l.claims.iter().filter(|x| x.step == 3).filter_map(|x| state::window_of(l, x)).min().map(|at| Item::until("rulingWindow", at)).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

pub fn items_of_terms(t: &Terms, only: Option<u64>) -> Vec<Item> {
    let mut out = vec![Item::until("offerExpiry", t.expiry), Item::window("responseWindow", t.response_window), Item::window("followWindow", t.follow_up_window)];
    out.extend(t.claim_types.iter().enumerate().map(|(i, x)| Item::Window { name: "claimWindow", who: (i + 1).to_string(), secs: x.claim_window }));
    let picked = t.candidates.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i as u64));
    out.extend(picked.map(|(_, x)| Item::Window { name: "rulingWindow", who: x.who.address().to_string(), secs: x.quote.ruling_window }));
    out
}

fn parties(run: &Sending<'_>, d: &Deal, l: &Live) -> Side {
    let other = crate::seam::other(run.c.party);
    Side::Opened { other: l.current(other).to_string(), own: key_of(d, run.c.party).to_string() }
}

pub fn act(run: &Sending<'_>, d: &Deal, act: &Act) -> R<Rows> {
    let co = checked(run)?;
    let l = live(&run.net, d, run.at()?)?;
    if !takes(act, Some(&l)) {
        return Err(Fault::Arg(format!("{EXPORT} 不用在这一步:任何人都可以发,由本席钥直接发")));
    }
    let mut e = Export { verb: verb_of(act), head: d.instance.clone(), steps: Vec::new(), more: run.c.papers.take(), items: items_of(d, &l, act), note: Vec::new(), side: parties(run, d, &l), looks: vec![Look::of(act)], contract: Some(book::contract_record(d.chain, &d.instance)) };
    stands(run, &co, &std::mem::replace(&mut e.side, Side::Nobody))?;
    precheck::check(&run.net, d, act, &co.address, run.at()?).map_err(|f| allowance_told(run, d, &co, act, f))?;
    e.steps = vec![proposal::of_act(d, act)?];
    e.note = vec![said_of(run, d, act)];
    write(run, &co, e).map(|w| w.rows)
}

pub fn paid(run: &Sending<'_>, o: &book::Opening, periods: &[u64]) -> R<Rows> {
    let co = checked(run)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let (steps, note) = pays(run, d, l, &co, periods)?;
    let items = periods.iter().flat_map(|n| items_of(d, l, &Act::Pay { period: *n })).collect();
    let looks = periods.iter().map(|n| Look::Paid(*n)).collect();
    write(run, &co, Export { verb: "pay", head: d.instance.clone(), steps, more: Vec::new(), items, note, side: parties(run, d, l), looks, contract: Some(book::contract_record(d.chain, &d.instance)) }).map(|w| w.rows)
}

pub fn answered(run: &Sending<'_>, o: &book::Opening, claim: u64, first: &[u64], amount: Option<U256>) -> R<Rows> {
    let co = checked(run)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let act = Act::RespondPay { claim, sig: Vec::new() };
    let (mut steps, mut note) = pays(run, d, l, &co, first)?;
    covered(run, d, l, &co, first, amount.unwrap_or(U256::ZERO))?;
    steps.push(proposal::of_act(d, &act)?);
    note.push(said_of(run, d, &act));
    write(run, &co, Export { verb: "claim-pay", head: d.instance.clone(), steps, more: Vec::new(), items: items_of(d, l, &act), note, side: parties(run, d, l), looks: vec![Look::Claim(claim, 4)], contract: Some(book::contract_record(d.chain, &d.instance)) }).map(|w| w.rows)
}

fn covered(run: &Sending<'_>, d: &Deal, l: &Live, co: &Company, first: &[u64], amount: U256) -> R<()> {
    let (token, fund) = (&d.offer().token, miknah_standard::consent::fund_now(d, l, run.c.party));
    let asked = Asked { net: &run.net, at: run.at()? };
    let before = if fund.eq_ignore_ascii_case(&co.wallet) { first.iter().fold(U256::ZERO, |x, n| ladder::plus(&x, &miknah_term::pay::row(d, l, *n).total)) } else { U256::ZERO };
    let (need, has) = (ladder::plus(&before, &amount), asked.balance(token, &fund)?);
    if has.cmp_u(&need) == core::cmp::Ordering::Less {
        let short = ladder::less(&need, &has);
        return Err(Fault::down("A1", "E_FUND_SHORT", format!("公司钱包 {fund} 余额不足,还差 {}", summed(run, token, &short))).with(vec![("short", s(short.to_dec())), ("fund", s(fund))]));
    }
    if asked.allowance(token, &fund)?.cmp_u(&amount) == core::cmp::Ordering::Less {
        return Err(Fault::down("A1", "E_FUND_ALLOWANCE", format!("公司钱包 {fund} 的额度不足,请先用 fund-allow --export-proposal 导出额度提案")).with(vec![("company", s(&co.address)), ("fund", s(fund))]));
    }
    Ok(())
}

fn allowance_told(run: &Sending<'_>, d: &Deal, co: &Company, act: &Act, f: miknah_standard::fault::Fault) -> Fault {
    let short = f.refusal().is_some_and(|r| r.name == "TransferFailed");
    let at = run.at().unwrap_or_default();
    let moves = if short { precheck::moves(&run.net, d, act, &co.address, at).ok() } else { None };
    let Some(moves) = moves else { return run.told(d, act, at, f) };
    match run.needs_but(&d.offer().token, &moves, None, at) {
        Ok(needs) => needs.iter().find_map(|n| short_of(run, &d.offer().token, co, n)).unwrap_or_else(|| run.told(d, act, at, f)),
        Err(e) => e,
    }
}

fn short_of(run: &Sending<'_>, token: &str, co: &Company, n: &miknah_standard::fund::Need) -> Option<Fault> {
    if !n.fund.eq_ignore_ascii_case(&co.wallet) {
        return None;
    }
    if let Some(short) = n.short() {
        return Some(Fault::down("A1", "E_FUND_SHORT", format!("公司钱包 {} 余额不足,还差 {}", n.fund, summed(run, token, &short))).with(vec![("short", s(short.to_dec())), ("fund", s(&n.fund))]));
    }
    (n.allowed.cmp_u(&n.amount) == core::cmp::Ordering::Less).then(|| Fault::down("A1", "E_FUND_ALLOWANCE", format!("公司钱包 {} 的额度不足,请先用 fund-allow --export-proposal 导出额度提案", n.fund)).with(vec![("fund", s(&n.fund))]))
}

pub fn pays(run: &Sending<'_>, d: &Deal, l: &Live, co: &Company, periods: &[u64]) -> R<(Vec<Step>, Vec<String>)> {
    let token = &d.offer().token;
    let (mut steps, mut note, mut sum) = (Vec::new(), Vec::new(), U256::ZERO);
    for n in periods {
        let total = miknah_term::pay::row(d, l, *n).total;
        sum = ladder::plus(&sum, &total);
        steps.push(proposal::wallet_pay(&co.wallet, token, &d.instance, &total)?);
        steps.push(proposal::of_act(d, &Act::Credit { period: *n })?);
        let paid = summed(run, token, &total);
        note.push(say(format!("付第 {} 期,{paid}。这一期若先被付掉,整份提案执行失败,重新导出即可。", n + 1), format!("Pay period {}, {paid}. If that period is paid first, the whole proposal fails; export it again.", n + 1)));
    }
    let has = Asked { net: &run.net, at: run.at()? }.balance(token, &co.wallet)?;
    if has.cmp_u(&sum) == core::cmp::Ordering::Less {
        let short = ladder::less(&sum, &has);
        return Err(Fault::down("A1", "E_FUND_SHORT", format!("公司钱包 {} 余额不足,还差 {}", co.wallet, summed(run, token, &short))).with(vec![("short", s(short.to_dec())), ("fund", s(&co.wallet))]));
    }
    Ok((steps, note))
}

fn said_of(run: &Sending<'_>, d: &Deal, act: &Act) -> String {
    let n = |c: &u64| (c + 1).to_string();
    match act {
        Act::FileClaim { filings } => say(format!("起诉 {} 项索赔。起诉之后止期即定。", filings.len()), format!("File {} claim(s). Filing fixes the end of the term.", filings.len())),
        Act::RespondPay { claim, .. } => say(format!("付清第 {} 项索赔的请求额,从公司钱包的额度里划。", n(claim)), format!("Pay claim {} in full, drawn from the company wallet's allowance.", n(claim))),
        Act::Contest { claim, .. } => say(format!("对第 {} 项索赔提出争议。", n(claim)), format!("Contest claim {}.", n(claim))),
        Act::FollowUp { claim, .. } => say(format!("跟进第 {} 项索赔,交判官裁决。", n(claim)), format!("Follow up claim {} so that the judge rules.", n(claim))),
        Act::Settle { claim, amount, .. } => {
            let sum = summed(run, &d.offer().token, amount);
            say(format!("同意第 {} 项索赔以 {sum} 和解。", n(claim)), format!("Accept the settlement of claim {} at {sum}.", n(claim)))
        }
        Act::Terminate { .. } => say("通知终止。通知期从执行那一刻所在的一期起算。", "Give notice of termination. The notice runs from the period in which this executes."),
        Act::Release { .. } => say("同意提前放行,合同随即结束。", "Agree to an early release; the contract ends at once."),
        Act::Commit { .. } => say("上交一份证据清单。原件另以密文包交给判官。", "Commit an evidence manifest. The originals go to the judge in a sealed package."),
        _ => String::new(),
    }
}

pub struct Consenting<'e> {
    pub verb: &'static str,
    pub head: String,
    pub papers: Vec<([u8; 32], &'e Deal, Vec<Original>)>,
    pub docs: Vec<(Kind, String)>,
    pub items: Vec<Item>,
    pub note: Vec<String>,
    pub side: Side,
    pub contract: Option<String>,
}

pub fn consents(run: &Sending<'_>, co: &Company, x: Consenting<'_>) -> R<Written> {
    let party = run.c.party;
    let (mut steps, mut more, mut looks) = (Vec::new(), Vec::new(), Vec::new());
    for (digest, d, originals) in x.papers {
        let under = key_of(d, party).to_string();
        steps.push(proposal::of_act(d, &Act::Consent { party: under.clone(), digest })?);
        more.extend(originals);
        looks.push(Look::Consented(under, digest));
    }
    let known: Vec<([u8; 32], (Kind, String))> = looks.iter().filter_map(|l| if let Look::Consented(_, d) = l { Some(*d) } else { None }).zip(x.docs).collect();
    let got = write(run, co, Export { verb: x.verb, head: x.head, steps, more, items: x.items, note: x.note, side: x.side, looks, contract: x.contract })?;
    let chain = run.net.chain();
    miknah_vault::store::change_consents(&run.c.data, &run.who, |held| {
        for (digest, doc) in &known {
            if held.find(chain, &hex_of(digest)).is_none() {
                held.put(miknah_store::consents::Consent { chain, digest: hex_of(digest), at: run.c.now, own: true, document: Some(doc.clone()), acknowledged: false });
            }
        }
        Ok(())
    })?;
    Ok(got)
}

pub fn consent_in(run: &Sending<'_>, o: &book::Opening, verb: &'static str, digest: [u8; 32], original: Original, items: Vec<Item>, note: String, doc: (Kind, String)) -> R<Rows> {
    let co = checked(run)?;
    let d = &o.contract.deal;
    let got = consents(
        run,
        &co,
        Consenting { verb, head: d.instance.clone(), papers: vec![(digest, d, vec![original])], docs: vec![doc], items, note: vec![note], side: parties(run, d, &o.live), contract: Some(book::contract_record(d.chain, &d.instance)) },
    )?;
    Ok(got.rows)
}

pub fn note(zh: impl Into<String>, en: impl Into<String>) -> String {
    say(zh, en)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Look {
    Consented(String, [u8; 32]),
    Bound(String, String),
    Allowed(String, String, String),
    Paid(u64),
    Filed(Vec<u64>),
    Claim(u64, u64),
    Noticed,
    Closed,
    Committed([u8; 32]),
    Handed(String, String),
    Taken(String, String),
}

impl Look {
    fn of(act: &Act) -> Look {
        match act {
            Act::Pay { period } => Look::Paid(*period),
            Act::FileClaim { filings } => Look::Filed(filings.iter().map(|f| f.claim_type).collect()),
            Act::RespondPay { claim, .. } | Act::Settle { claim, .. } => Look::Claim(*claim, 4),
            Act::Contest { claim, .. } => Look::Claim(*claim, 2),
            Act::FollowUp { claim, .. } => Look::Claim(*claim, 3),
            Act::Terminate { .. } => Look::Noticed,
            Act::Commit { manifest } => Look::Committed(*manifest),
            _ => Look::Closed,
        }
    }

    fn kept(&self) -> String {
        let list = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        match self {
            Look::Consented(k, d) => format!("consent {k} {}", hex_of(d)),
            Look::Bound(w, k) => format!("bound {w} {k}"),
            Look::Allowed(w, t, a) => format!("allow {w} {t} {a}"),
            Look::Paid(n) => format!("paid {n}"),
            Look::Filed(v) => format!("filed {}", list(v)),
            Look::Claim(n, step) => format!("claim {n} {step}"),
            Look::Noticed => "noticed".into(),
            Look::Closed => "closed".into(),
            Look::Committed(d) => format!("committed {}", hex_of(d)),
            Look::Handed(a, b) => format!("handed {a} {b}"),
            Look::Taken(a, b) => format!("taken {a} {b}"),
        }
    }

    fn read(text: &str) -> Option<Look> {
        let w: Vec<&str> = text.split(' ').collect();
        let own = |i: usize| w.get(i).map(|x| x.to_string());
        let num = |i: usize| w.get(i).and_then(|x| x.parse::<u64>().ok());
        let b32 = |i: usize| b32_of("摘要", w.get(i)?).ok();
        Some(match *w.first()? {
            "consent" => Look::Consented(own(1)?, b32(2)?),
            "bound" => Look::Bound(own(1)?, own(2)?),
            "allow" => Look::Allowed(own(1)?, own(2)?, own(3)?),
            "paid" => Look::Paid(num(1)?),
            "filed" => Look::Filed(w.get(1)?.split(',').filter_map(|x| x.parse().ok()).collect()),
            "claim" => Look::Claim(num(1)?, num(2)?),
            "noticed" => Look::Noticed,
            "closed" => Look::Closed,
            "committed" => Look::Committed(b32(1)?),
            "handed" => Look::Handed(own(1)?, own(2)?),
            "taken" => Look::Taken(own(1)?, own(2)?),
            _ => return None,
        })
    }

    fn of_contract(&self) -> bool {
        !matches!(self, Look::Consented(..) | Look::Bound(..) | Look::Allowed(..) | Look::Handed(..) | Look::Taken(..))
    }
}

fn topic(a: &str) -> String {
    format!("0x{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

fn allowed(asked: &Asked<'_>, wallet: &str, token: Option<&str>, from: u64) -> R<Vec<miknah_literals::json::In>> {
    let name = hex_of(&miknah_terms::derive::keccak(b"Allowed(address,address,uint256)"));
    let topics = vec![vec![name], token.map(topic).into_iter().collect(), vec![topic(miknah_literals::constants::LOGIC)]];
    let ask = miknah_chain::logs::LogAsk::named(Some(wallet), topics, 2, from, miknah_chain::seam::Upto::Block(asked.at));
    Ok(miknah_chain::logs::logs_asked(asked.net, &ask)?.0)
}

fn allowed_since(asked: &Asked<'_>, wallet: &str, token: &str, amount: &str, from: u64) -> R<bool> {
    let want = U256::from_dec(amount).unwrap_or(U256::ZERO);
    Ok(allowed(asked, wallet, Some(token), from)?.iter().any(|r| r.get("data").and_then(miknah_literals::json::In::as_str).and_then(|d| b32_of("数", d).ok()).is_some_and(|w| U256::from_be(&w) == want)))
}

fn seen(asked: &Asked<'_>, l: Option<(&Live, &[miknah_scan::scan::Moment])>, look: &Look, from: u64) -> R<bool> {
    if let (true, Some((live, _))) = (look.of_contract(), l) {
        if live.status.phase == 3 {
            return Ok(true);
        }
    }
    let on = |f: &dyn Fn(&Live) -> bool| l.is_some_and(|(x, _)| f(x));
    Ok(match look {
        Look::Consented(k, d) => asked.consented(k, d)?,
        Look::Bound(w, k) => asked.bound(k, w)?,
        Look::Allowed(w, t, a) => allowed_since(asked, w, t, a, from)?,
        Look::Paid(n) => on(&|x| x.status.settled > *n),
        Look::Filed(v) => on(&|x| v.iter().all(|t| x.types.get(*t as usize).is_some_and(|t| t.filed))),
        Look::Claim(n, step) => on(&|x| x.claims.get(*n as usize).is_some_and(|c| c.step >= *step)),
        Look::Noticed => on(&|x| x.status.last_set),
        Look::Closed => false,
        Look::Committed(d) => l.is_some_and(|(_, evs)| evs.iter().any(|m| m.log.name == "Committed" && m.log.args.get(2).and_then(|v| v.word().ok()) == Some(*d))),
        Look::Handed(a, b) => company::successor(asked.net, a, asked.at)?.is_some_and(|x| x.eq_ignore_ascii_case(b)),
        Look::Taken(a, b) => asked.current(a)?.eq_ignore_ascii_case(b),
    })
}

fn looks_of(r: &Record) -> Vec<Look> {
    field(r, "look").unwrap_or_default().split(';').filter_map(Look::read).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub id: String,
    pub chain: u64,
    pub verb: String,
    pub contract: String,
    pub name: String,
    pub folder: String,
    pub at: u64,
}

fn kept(r: &Record) -> Kept {
    let get = |k: &str| field(r, k).unwrap_or_default().to_string();
    Kept { id: r.id.clone(), chain: get("chain").parse().unwrap_or(0), verb: get("verb"), contract: get("contract"), name: get("name"), folder: get("folder"), at: r.created }
}

pub fn all_kept(c: &Ctx) -> R<Vec<Kept>> {
    Ok(book::list(c, Kind::Proposal)?.iter().map(kept).collect())
}

pub fn kept_row(k: &Kept) -> Out {
    Out::O(vec![("at", Out::N(k.at)), ("folder", s(&k.folder)), ("id", s(&k.id)), ("name", s(&k.name)), ("verb", s(&k.verb))])
}

fn let_go(c: &Ctx, id: &str) {
    let gone = || -> R<()> {
        c.write()?.delete(&c.who()?, Kind::Proposal, id)?;
        Ok(())
    };
    let _ = gone();
}

pub fn on_contract(c: &Ctx, o: &mut book::Opening) -> R<Vec<Kept>> {
    let tag = book::contract_record(o.contract.chain, &o.contract.instance);
    let mine: Vec<Record> = book::list(c, Kind::Proposal)?.into_iter().filter(|r| field(r, "contract") == Some(tag.as_str())).collect();
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let events = o.events()?.to_vec();
    let asked = Asked { net: &o.net, at: o.at };
    settled(c, mine, |look, from| seen(&asked, Some((&o.live, &events)), look, from))
}

fn settled(c: &Ctx, mine: Vec<Record>, seen: impl Fn(&Look, u64) -> R<bool>) -> R<Vec<Kept>> {
    let mut out = Vec::new();
    for r in mine {
        let (looks, from) = (looks_of(&r), field(&r, "from").and_then(|x| x.parse().ok()).unwrap_or(0));
        let done = !looks.is_empty() && looks.iter().map(|l| seen(l, from)).collect::<R<Vec<bool>>>()?.into_iter().all(|x| x);
        if done { let_go(c, &r.id) } else { out.push(kept(&r)) }
    }
    Ok(out)
}

pub fn elsewhere(c: &Ctx, net: &miknah_chain::Net) -> R<Vec<Kept>> {
    let on = net.chain().to_string();
    let mine: Vec<Record> = book::list(c, Kind::Proposal)?.into_iter().filter(|r| field(r, "chain") == Some(on.as_str()) && field(r, "contract").is_none_or(str::is_empty)).collect();
    if mine.is_empty() {
        return Ok(Vec::new());
    }
    let asked = Asked { net, at: miknah_chain::view::height(net)?.0 };
    settled(c, mine, |look, from| seen(&asked, None, look, from))
}

pub fn bind(c: &Ctx) -> R<Out> {
    let run = Sending::on(c, c.chain()?)?;
    let co = checked(&run)?;
    let bound = Asked { net: &run.net, at: run.at()? }.bound(&co.address, &co.wallet)?;
    let mut m = vec![("bound", Out::B(bound)), ("chainId", Out::N(run.net.chain())), ("fund", s(&co.wallet))];
    let w = write(
        &run,
        &co,
        Export { verb: "fund-bind", head: co.address.clone(), steps: vec![proposal::wallet_fund(&co.wallet)?], more: Vec::new(), items: Vec::new(), note: vec![say("公司钱包认下在 MIKNAH 合同里替公司出钱。", "The company wallet agrees to fund the company's MIKNAH contracts.")], side: Side::Nobody, looks: vec![Look::Bound(co.wallet.clone(), co.address.clone())], contract: None },
    )?;
    m.extend(w.rows);
    Ok(ok(m))
}

pub fn allow(run: &Sending<'_>, token: &str, want: &U256, was: &U256) -> R<Rows> {
    let co = checked(run)?;
    let mut steps = Vec::new();
    if !was.is_zero() && !want.is_zero() && was != want {
        steps.push(proposal::wallet_allow(&co.wallet, token, &U256::ZERO)?);
    }
    steps.push(proposal::wallet_allow(&co.wallet, token, want)?);
    let note = if want.is_zero() {
        say("把公司钱包给 MIKNAH 标准合约的额度归零。已登记而没有激活的要约因此激活不成。", "Set the company wallet's allowance for the MIKNAH standard contract to zero. Offers registered but not activated can then no longer be activated.")
    } else {
        let sum = book::allowance_said(run.c, run.net.chain(), token, want);
        say(format!("公司钱包给 MIKNAH 标准合约额度 {sum},用于激活、付清索赔、补足诉讼费与修正案补交;付期费不用额度。须过半席位赞成。"), format!("Give the MIKNAH standard contract an allowance of {sum} from the company wallet, used for activation, paying claims, litigation fees and amendment top-ups; periodic payments do not use it. A majority of seats must affirm."))
    };
    let w = write(run, &co, Export { verb: "fund-allow", head: co.address.clone(), steps, more: Vec::new(), items: Vec::new(), note: vec![note], side: Side::Nobody, looks: vec![Look::Allowed(co.wallet.clone(), token.to_ascii_lowercase(), want.to_dec())], contract: None })?;
    Ok(w.rows)
}

fn coins(asked: &Asked<'_>, wallet: &str) -> R<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for r in allowed(asked, wallet, None, asked.net.standard_from())? {
        let word = r.get("topics").and_then(miknah_literals::json::In::as_arr).and_then(|t| t.get(1)).and_then(miknah_literals::json::In::as_str).unwrap_or_default();
        let token = format!("0x{}", word.get(26..66).ok_or_else(|| Fault::State(format!("授权事件读不成:{word}")))?).to_ascii_lowercase();
        if !out.contains(&token) && !miknah_chain::view::code(asked.net, &token, asked.at)?.0.is_empty() && !asked.allowance(&token, wallet)?.is_zero() {
            out.push(token);
        }
    }
    Ok(out)
}

pub struct Leaving {
    pub contracts: Vec<(String, String)>,
    pub waiting: u64,
}

pub fn leaving(c: &Ctx, net: &miknah_chain::Net, co: &str) -> R<Leaving> {
    let at = miknah_chain::view::height(net)?.0;
    let got = crate::contracts::owned_on(c, net)?;
    if let Some((_, why)) = got.unscanned.first() {
        return Err(Fault::down("A2", "E_CHAIN_UNREAD", why.clone()));
    }
    let mut contracts = Vec::new();
    for x in got.rows {
        match book::open_at(c, net.clone(), at, &x.instance) {
            Ok(o) if o.live.status.phase != 3 && o.live.current(c.party).eq_ignore_ascii_case(co) => contracts.push((x.instance.clone(), crate::contracts::title_of(&o.contract))),
            Ok(_) => {}
            Err(e) if matches!(e.token(), book::E_CONTRACT_NONE | "E_CONTRACT_PENDING") => {}
            Err(e) => return Err(e),
        }
    }
    Ok(Leaving { contracts, waiting: company::proposals_waiting(net, co, at)? })
}

pub fn succeed(c: &Ctx, f: &Flags) -> R<Out> {
    let run = Sending::on(c, c.chain()?)?;
    let co = checked(&run)?;
    let (to, from) = (f.one("--to").map(str::to_ascii_lowercase), f.one("--was").map(str::to_ascii_lowercase));
    let asked = Asked { net: &run.net, at: run.at()? };
    let other = to.as_ref().or(from.as_ref()).ok_or_else(|| Fault::Arg("公司换代要 --to(交给哪家公司)或 --was(接下哪家公司)".into()))?;
    if to.is_some() && from.is_some() {
        return Err(Fault::Arg("--to 与 --was 只给一枚".into()));
    }
    if other.eq_ignore_ascii_case(&co.address) {
        return Err(Fault::Arg("两家公司是同一个地址".into()));
    }
    company::open(&run.net, other, asked.at)?.map_err(|x| shut(Gate::Company, &x, "对方公司核对不过"))?;
    let mut m = vec![("action", s("succession")), ("chainId", Out::N(run.net.chain()))];
    let e = if let Some(new) = &to {
        let left = leaving(c, &run.net, &co.address)?;
        m.extend([
            ("contracts", Out::A(left.contracts.iter().map(|(i, t)| Out::O(vec![("fund", s(&co.wallet)), ("instance", s(i)), ("payout", s(&co.ledger)), ("title", s(t))])).collect())),
            ("new", s(new)),
            ("old", s(&co.address)),
            ("proposalsWaiting", Out::N(left.waiting)),
        ]);
        let mut steps = Vec::new();
        for token in coins(&asked, &co.wallet)?.into_iter() {
            steps.push(proposal::wallet_allow(&co.wallet, &token, &U256::ZERO)?);
        }
        steps.push(proposal::declare(new)?);
        steps.push(proposal::set_successor(&co.address, new)?);
        let mut note = vec![say(format!("本公司由 {new} 继任。执行之后本公司不能再发、也不能再执行任何提案,未执行的一并作废。"), format!("{new} succeeds this company. Once this executes, this company can neither make nor execute any proposal, and those not executed are void."))];
        if !left.contracts.is_empty() {
            note.push(say(format!("{} 份在途合同的金库与收款仍是本公司的钱包与账本。请先结清,或由双方另签写新公司的合同。", left.contracts.len()), format!("{} contract(s) in progress still use this company's wallet and ledger. Settle them first, or sign new ones with the new company.", left.contracts.len())));
        }
        Export { verb: "vault-rotate", head: co.address.clone(), steps, more: Vec::new(), items: Vec::new(), note, side: Side::Nobody, looks: vec![Look::Handed(co.address.clone(), new.clone())], contract: None }
    } else {
        m.extend([("new", s(&co.address)), ("old", s(other))]);
        let note = vec![say(format!("本公司接任 {other} 的记录。请在 {other} 执行它的那一份之后再执行。"), format!("This company takes up the record of {other}. Execute this only after {other} has executed its own."))];
        Export { verb: "vault-rotate", head: co.address.clone(), steps: vec![proposal::accede(other)?], more: Vec::new(), items: Vec::new(), note, side: Side::Nobody, looks: vec![Look::Taken(other.clone(), co.address.clone())], contract: None }
    };
    m.extend(write(&run, &co, e)?.rows);
    Ok(ok(m))
}

fn changed(c: &Ctx, f: impl FnOnce(&mut Identity)) -> R<()> {
    let blank = |d: &str, a: &str| match miknah_vault::store::read_identity(d, a) {
        Err(miknah_store::fault::Fault::Missing(_)) => Ok(Identity::default()),
        other => other,
    };
    miknah_vault::store::identity_turn(&c.data, &c.who()?, blank, |t| {
        f(t);
        (true, Ok(()))
    })?;
    Ok(())
}

pub fn purse_of(c: &Ctx, chain: u64, (key, fund): (String, String)) -> R<(String, String)> {
    if key != fund {
        return Ok((key, fund));
    }
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    match company::open(&net, &key, at)? {
        Ok(co) => Ok((key, co.wallet)),
        Err(x) if x.kind == company::Kind::Mismatch => Ok((key, fund)),
        Err(x) => Err(shut(Gate::Company, &x, "付款方地址是不是公司读不出")),
    }
}

pub fn look(c: &Ctx, chain: u64, address: &str) -> R<Company> {
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    company::open(&net, address, at)?.map_err(|x| shut(Gate::Company, &x, "公司核对不过"))
}

fn set_company(c: &Ctx, f: &Flags) -> R<Out> {
    let (who, on) = (c.who()?, flag_on(f, "--on")?);
    let chain = c.chain()?;
    let held = c.identity()?;
    let mut m = vec![("address", s(who)), ("chainId", Out::N(chain)), ("on", Out::B(on))];
    if !on {
        changed(c, |t| t.company_mode = Some(false))?;
        m.extend(held.company_at(chain).map(|a| ("company", s(a))));
        return Ok(ok(m));
    }
    let asked = f.one(COMPANY).map(str::to_ascii_lowercase).or_else(|| held.company_at(chain).map(str::to_string));
    let address = asked.ok_or_else(|| Fault::named(E_FORM, "请给 --company:公司在这条链上的地址"))?;
    let co = look(c, chain, &address)?;
    changed(c, |t| {
        t.company_mode = Some(true);
        t.move_company(chain, &co.address);
    })?;
    m.extend([("agreement", s(co.agreement)), ("calendarBound", Out::N(co.calendar_bound)), ("company", s(&co.address)), ("ledger", s(&co.ledger)), ("wallet", s(&co.wallet))]);
    Ok(ok(m))
}

fn set_time(c: &Ctx, f: &Flags) -> R<Out> {
    let (who, on) = (c.who()?, flag_on(f, "--on")?);
    changed(c, |t| t.time_check = Some(on))?;
    Ok(ok(vec![("address", s(who)), ("on", Out::B(on))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "settings-company" => set_company(c, f),
        "settings-time-check" => set_time(c, f),
        "fund-bind" if exporting(c) => bind(c),
        "vault-rotate" if exporting(c) => succeed(c, f),
        _ => return None,
    })
}

pub fn identity_of(data: &str, who: &str) -> R<Identity> {
    Ok(present(miknah_vault::store::read_identity(data, who))?.unwrap_or_default())
}

pub fn no_evidence(c: &Ctx) -> R<()> {
    let given = ["--manifest-dir", "--file", "--note", "--dossier"].iter().any(|k| c.flags.one(k).is_some());
    if exporting(c) && given { Err(Fault::Arg("公司的证据另写一份提案:commit --export-proposal".into())) } else { Ok(()) }
}

pub fn draws(run: &Sending<'_>, co: &Company, stakes: &[(String, U256)]) -> R<Vec<String>> {
    let asked = Asked { net: &run.net, at: run.at()? };
    let mut out = Vec::new();
    for (token, stake) in stakes.iter().filter(|(_, x)| !x.is_zero()) {
        let held = crate::funds::promised(run.c, &asked, token, &co.wallet, None)?.iter().fold(U256::ZERO, |x, p| ladder::plus(&x, &p.stake));
        let (allowed, bound) = (asked.allowance(token, &co.wallet)?, asked.bound(&co.address, &co.wallet)?);
        if bound && allowed.cmp_u(&ladder::plus(&held, stake)) != core::cmp::Ordering::Less {
            continue;
        }
        let [drawn, given, out_already] = [stake, &allowed, &held].map(|x| summed(run, token, x));
        let more = if held.is_zero() { (String::new(), String::new()) } else { (format!(",其余在外的另许了 {out_already}"), format!(", and {out_already} more is promised to others still open")) };
        out.push(say(
            format!("激活时要从公司钱包划 {drawn}{};此刻{},额度 {given}。请另以 fund-bind、fund-allow 两份提案补齐。", more.0, if bound { "钱包已绑定" } else { "钱包尚未绑定" }),
            format!("Activation draws {drawn} from the company wallet{}; the wallet is {} and its allowance is {given}. Complete these with separate fund-bind and fund-allow proposals.", more.1, if bound { "bound" } else { "not bound yet" }),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_proposal_waits_for_is_read_back_as_it_was_kept() {
        let (a, b, d) = (format!("0x{}", "11".repeat(20)), format!("0x{}", "22".repeat(20)), [7u8; 32]);
        let all = [
            Look::Consented(a.clone(), d),
            Look::Bound(a.clone(), b.clone()),
            Look::Allowed(a.clone(), b.clone(), "5".into()),
            Look::Paid(3),
            Look::Filed(vec![0, 2]),
            Look::Claim(1, 4),
            Look::Noticed,
            Look::Closed,
            Look::Committed(d),
            Look::Handed(a.clone(), b.clone()),
            Look::Taken(a, b),
        ];
        for l in &all {
            assert_eq!(Look::read(&l.kept()).as_ref(), Some(l));
        }
        assert_eq!(Look::read("other 1"), None);
        assert_eq!(all.iter().filter(|l| l.of_contract()).count(), 6);
    }

    #[test]
    fn a_length_of_time_is_said_in_the_largest_units() {
        assert_eq!((lasts(3 * 86_400 + 7_200).0, lasts(59).0, lasts(3_660).1), ("3 天 2 小时".into(), "59 秒".into(), "1 h 1 min".into()));
    }
}
