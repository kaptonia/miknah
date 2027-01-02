use std::path::{Path, PathBuf};

use miknah_export::complaint::{self as paper, Draft, Kind as Sort};
use miknah_export::{assemble, landing, names, transcript, zip, Why, E_NOT_WHOLE, E_UNWRITABLE};
use miknah_galeed::Value;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_recheck::check;
use miknah_recheck::dossier::step_in;
use miknah_recheck::report::{self, Item, State};
use miknah_statement::paper as sheet;
use miknah_store::record::Kind;
use miknah_terms::doc::Who;

use crate::answer::{ok, s};
use crate::book::{self, Opening};
use crate::fault::{present, Fault, Rows, R};
use crate::home::Ctx;
use crate::send::field;
use crate::shared::Flags;

pub const E_SELFCHECK: &str = "E_S7_SELFCHECK";

const SERIAL: &str = "exports";

fn said((name, detail): Why) -> Fault {
    if name == E_SELFCHECK {
        let more = step_in(&detail).map(|(step, token)| Out::O(vec![("step", Out::N(u64::from(step))), ("token", s(token))]));
        return Fault::down("D2", name, detail).with(more.map(|m| ("selfcheck", m)).into_iter().collect());
    }
    Fault::down("D2", name, detail)
}

fn under(f: &Flags) -> R<PathBuf> {
    std::path::absolute(f.need("--out")?).map_err(|e| Fault::Io(e.to_string()))
}

pub struct Whole {
    pub files: Vec<(String, Vec<u8>)>,
    pub dossier: miknah_dossier::check::Dossier,
    pub mark: String,
    pub unfit: usize,
    pub missing: Vec<u64>,
    pub retired: Option<u64>,
    pub report: Vec<Item>,
}

pub fn report_rows(report: &[Item]) -> Rows {
    let told: Vec<Out> = report.iter().filter(|x| x.state != State::Pass).map(Item::out).collect();
    vec![("counts", report::counts(report)), ("report", Out::A(told))]
}

pub struct Asked {
    pub compliance: Option<Value>,
    pub all: bool,
}

pub fn whole(c: &Ctx, o: &mut Opening, asked: &Asked) -> R<Whole> {
    o.need_pack()?;
    let since = o.contract.record.as_ref().and_then(|r| field(r, "block")).and_then(|b| b.parse().ok());
    let mut envelopes = Vec::new();
    for seq in 1..=o.live.head.seq {
        envelopes.extend(crate::amends::kept(c, o, seq)?);
    }
    let next = crate::amends::kept(c, o, o.live.head.seq + 1)?;
    let bytes = match &o.contract.pack {
        Some(p) if p.receipt.sig.is_empty() => {
            let instance = o.contract.instance.clone();
            let x = o.opened.clone().map_or_else(|| miknah_scan::scan::opened_at(o.events()?, &instance).map_err(Fault::from), Ok)?;
            book::pack_as_signed(&o.contract, &miknah_scan::scan::rebuild(&o.net, &x, o.at)?.init)?
        }
        _ => None,
    };
    let signed = bytes.map(|b| miknah_link::pack::pack(&b)).transpose()?;
    let pack = signed.as_ref().or(o.contract.pack.as_ref()).ok_or_else(|| Fault::named(book::E_CONTRACT_NO_PACK, "本机没有该合同的文件"))?;
    let from = assemble::Contract { pack, deal: &o.contract.deal, live: &o.live, since, envelopes: &envelopes, next: next.as_ref(), compliance: asked.compliance.as_ref() };
    let got = assemble::assemble(&o.net, &from, o.at).map_err(said)?;
    if asked.all && !got.missing.is_empty() {
        let n = got.missing.iter().map(u64::to_string).collect::<Vec<_>>().join("、");
        return Err(said((E_NOT_WHOLE.into(), format!("本机没有第 {n} 份修正案的文书"))).with(vec![("missingAmendments", Out::A(got.missing.iter().map(|n| Out::N(*n)).collect()))]));
    }
    let kept = landing::checked(&got).map_err(said)?;
    let report = checked(c, o, &kept.dossier)?;
    let stops = |x: &&Item| x.state == State::Mismatch && (asked.all || x.item != report::Name::Whole);
    if let Some(x) = report.iter().find(stops) {
        return Err(said((E_NOT_WHOLE.into(), format!("案卷与链上不符:{}", x.read))).with(report_rows(&report)));
    }
    Ok(Whole { files: kept.files, dossier: kept.dossier, mark: got.mark, unfit: got.unfit, missing: got.missing, retired: got.retired, report })
}

fn checked(c: &Ctx, o: &Opening, d: &miknah_dossier::check::Dossier) -> R<Vec<Item>> {
    let run = |kin: &[miknah_chain::Net]| check::run(&o.net, kin, d, o.at).map_err(|f| Fault::down("D1", f.name(), f.detail()));
    if o.contract.deal.by_guild() && d.index.seats.iter().any(|x| x.entry_id.is_some()) {
        return crate::cands::with_kin(c, o.contract.chain, |_, kin| run(kin))?;
    }
    run(&[])
}

fn serial(c: &Ctx, o: &Opening) -> u64 {
    let id = book::contract_record(o.contract.chain, &o.contract.instance);
    present(book::get(c, Kind::Contract, &id)).ok().flatten().and_then(|r| field(&r, SERIAL).and_then(|x| x.parse::<u64>().ok())).unwrap_or(0) + 1
}

fn note_serial(c: &Ctx, o: &Opening, n: u64) {
    let id = book::contract_record(o.contract.chain, &o.contract.instance);
    let _ = book::change(c, Kind::Contract, &id, &[(SERIAL, Some(&n.to_string()))]);
}

fn compliance(o: &Opening, conversions: Vec<Value>, serial: u64) -> Option<Value> {
    let block = o.contract.pack.as_ref().map(|p| &p.payload.terms.block)?;
    let cmp = block.get("compliance_md")?;
    let text = |keys: [&str; 2]| keys.iter().find_map(|k| cmp.get(k).and_then(Value::as_str)).map(str::to_string);
    let mut m = Vec::new();
    m.extend(text(["serving_md", "serving"]).map(|x| ("serving_md".to_string(), Value::Str(x))));
    m.extend(text(["paying_md", "paying"]).map(|x| ("paying_md".to_string(), Value::Str(x))));
    m.push(("serial".into(), Value::Str(serial.to_string())));
    m.push(("conversions".into(), Value::Arr(conversions)));
    Some(Value::Obj(m))
}

fn file_row(at: &Path, what: &str) -> Out {
    let bytes = std::fs::metadata(at).map(|m| m.len()).unwrap_or(0);
    let mut m = vec![("file", s(at.display().to_string())), ("name", s(at.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())), ("what", s(what))];
    m.extend(at.is_file().then_some(("bytes", Out::N(bytes))));
    Out::O(m)
}

fn stated(c: &Ctx, o: &Opening) -> R<miknah_statement::Statement> {
    let say = |x: &miknah_terms::u256::U256| book::sum_said(c, o.contract.chain, &o.contract.deal.offer().token, x);
    miknah_statement::statement(&o.net, &o.contract.deal, &o.live, o.at, &say).map_err(said)
}

pub type Drawn = Vec<Vec<miknah_export::pdf::Piece>>;

fn dossier(c: &Ctx, f: &Flags) -> R<Out> {
    dossier_made(c, f).map(|(out, _)| out)
}

pub fn dossier_made(c: &Ctx, f: &Flags) -> R<(Out, Drawn)> {
    let mut o = book::asked(c)?;
    o.need_pack()?;
    let out = under(f)?;
    let n = serial(c, &o);
    let wants = o.contract.pack.as_ref().is_some_and(|p| p.payload.terms.block.get("compliance_md").is_some());
    let rates = if wants { stated(c, &o)?.conversions() } else { Vec::new() };
    let page = compliance(&o, rates, n);
    let w = whole(c, &mut o, &Asked { compliance: page, all: true })?;
    let events = o.events()?.to_vec();
    let logs: Vec<_> = events.iter().map(|m| &m.log).collect();
    let periods = miknah_standard::periods::of(&o.contract.deal, &o.live, &logs);
    let id = miknah_standard::order::hex_of(&o.contract.deal.id);
    let stem = names::fresh(&out, &names::dossier(&id, c.now), &["", ".pdf", ".zip"]);
    let (pdf, pack) = (format!("{stem}.pdf"), format!("{stem}.zip"));
    let facts = transcript::Facts { seat: c.party, now: c.now, coin: book::coin_of(c, o.contract.chain, &o.contract.deal.offer().token), report: &w.report, deal: &o.contract.deal, live: &o.live, periods: &periods, retired: w.retired, zip: &pack };
    let paper = |e: String| said((E_UNWRITABLE.into(), e));
    let (doc, title) = transcript::compose(&w.files, &w.dossier, &facts).map_err(paper)?;
    let drawn = doc.drawn();
    let doc = doc.finish(&title).map_err(paper)?;
    let inside: Vec<(String, Vec<u8>)> = w.files.iter().map(|(n, b)| (format!("{stem}/{n}"), b.clone())).collect();
    let packed = zip::stored(&inside, c.now).map_err(|e| said((E_UNWRITABLE.into(), e)))?;
    let put = landing::beside(&out, &[(pdf, doc), (pack, packed)], Some((&stem, &w.files))).map_err(said)?;
    note_serial(c, &o, n);
    let ix = &w.dossier.index;
    let list = |k: &str| match ix.value.get(k) {
        Some(Value::Arr(a)) => a.len() as u64,
        _ => 0,
    };
    let rulings = ix.seats.iter().filter(|x| x.entry_id.is_some()).count() as u64;
    let manifests = events.iter().filter(|m| m.log.name == "Committed").count() as u64;
    let terminal = ix.value.get("terminal").and_then(|t| t.get("name")).and_then(Value::as_str).map(str::to_string);
    let mut m = o.triple();
    m.extend(report_rows(&w.report));
    m.extend([
        ("contents", Out::A(w.files.iter().map(|(n, b)| Out::O([vec![("name", s(n)), ("what", s(transcript::file_said(n, &w.dossier, &w.files)))], book::weighed(b)].concat())).collect())),
        ("files", Out::A(vec![file_row(&put[0], "folder"), file_row(&put[1], "transcript"), file_row(&put[2], "pack")])),
        ("fingerprint", s(transcript::finger(&w.files))),
        ("manifests", Out::N(manifests)),
        ("rulings", Out::N(rulings)),
        ("selfcheck", Out::O(vec![("amendments", Out::N(ix.amendments.len() as u64)), ("claims", Out::N(ix.claims.len() as u64)), ("entries", Out::N(ix.entries.len() as u64)), ("steps", Out::N(12)), ("texts", Out::N(ix.texts.len() as u64))])),
        ("tab", s("dossier")),
        ("terminal", terminal.map_or(Out::Null, s)),
        ("transactions", Out::N(list("transactions"))),
    ]);
    m.extend(w.retired.map(|n| ("retiredAmendment", Out::N(n))));
    m.extend((w.unfit > 0).then_some(("unlistedEntries", Out::N(w.unfit as u64))));
    Ok((ok(m), drawn))
}

fn statement(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    crate::contracts::need_books(&o.live)?;
    let out = under(f)?;
    let st = stated(c, &o)?;
    let n = serial(c, &o);
    let page = compliance(&o, st.conversions(), n);
    let unit = st.rate.as_ref().map(|r| if miknah_standard::order::is_zero(&r.unit) { (k7::network_of(o.contract.chain).map_or("ETH", |n| n.native).to_string(), Some(18)) } else { book::coin_of(c, o.contract.chain, &r.unit) }).unwrap_or_default();
    let facts = sheet::Facts { seat: c.party, now: c.now, coin: book::coin_of(c, o.contract.chain, &st.token), unit, compliance: page.as_ref() };
    let stem = names::fresh(&out, &names::statement(&st.contract_id, c.now), &[".pdf", ".csv"]);
    let doc = sheet::render(&st, &facts).map_err(|e| said((E_UNWRITABLE.into(), e)))?;
    let put = landing::together(&out, &[(format!("{stem}.pdf"), doc), (format!("{stem}.csv"), sheet::csv(&st, &facts))]).map_err(said)?;
    note_serial(c, &o, n);
    let mut m = o.triple();
    m.extend([("files", Out::A(vec![file_row(&put[0], "transcript"), file_row(&put[1], "table")])), ("statement", st.out()), ("tab", s("statement"))]);
    m.extend(sums(&st));
    m.extend(page.map(|p| ("compliance", book::out_of(&p))));
    Ok(ok(m))
}

fn sums(st: &miknah_statement::Statement) -> Rows {
    use miknah_statement::{Role, What};
    let d = |x: miknah_terms::u256::U256| s(x.to_dec());
    let mut txs: Vec<&str> = st.lines.iter().map(|l| l.tx.as_str()).collect();
    txs.sort_unstable();
    txs.dedup();
    vec![(
        "sums",
        Out::O(vec![
            ("dues", d(st.periods(What::Dues))),
            ("escrow", d(st.balance)),
            ("judge", d(st.received(Role::Judge))),
            ("paying", d(st.received(Role::Paying))),
            ("serving", d(st.received(Role::Serving))),
            ("standby", d(st.periods(What::Standby))),
            ("transactions", Out::N(txs.len() as u64)),
        ]),
    )]
}

fn documents(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let k = o.need_pack()?;
    let out = under(f)?;
    let asked = f.many("--part");
    let wants = |p: &str| asked.is_empty() || asked.iter().any(|a| a == p);
    let all = miknah_file::documents::of(&k.payload)?;
    let part = |n: &str| if n == "terms.md" { "terms" } else if n.starts_with("class-") { "classes" } else { "annexes" };
    let mut files: Vec<(String, Vec<u8>)> = all.into_iter().filter(|x| wants(part(&x.name))).map(|x| (x.name, x.bytes)).collect();
    if wants("pack") {
        let bytes = crate::contracts::pack_bytes(&o)?;
        files.push((miknah_file::names::pack(miknah_literals::misuse::lang(), &book::title(&k.payload.document)), bytes));
    }
    if files.is_empty() {
        return Err(Fault::Arg("--part 一样也没有选中".into()));
    }
    let what: Vec<String> = files.iter().map(|(n, _)| part(n).to_string()).collect();
    let put = landing::together(&out, &files).map_err(said)?;
    let last = files.len();
    let rows = put.iter().zip(&files).zip(what).enumerate().map(|(i, ((at, (n, b)), w))| {
        let w = if wants("pack") && i + 1 == last { "pack".to_string() } else { w };
        Out::O([vec![("file", s(at.display().to_string())), ("name", s(n)), ("what", s(w))], book::weighed(b)].concat())
    });
    let mut m = o.triple();
    m.extend([("files", Out::A(rows.collect())), ("tab", s("documents"))]);
    Ok(ok(m))
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    match f.one("--tab") {
        Some("statement") => statement(c, f),
        Some("documents") => documents(c, f),
        _ => dossier(c, f),
    }
}

pub struct Guild {
    pub address: String,
    pub pointer: String,
    pub card: Result<miknah_cands::guild::GuildView, String>,
}

pub fn judges(l: &miknah_standard::chain::Live) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in l.seats.iter().rev().filter(|x| x.accepted != 0) {
        let a = x.judge.to_ascii_lowercase();
        if !out.contains(&a) {
            out.push(a);
        }
    }
    out
}

fn blamed(c: &Ctx, o: &Opening) -> R<String> {
    let all = judges(&o.live);
    let none = || Fault::down("A1", "E_JUDGE_NONE", "这份合同还没有判官接过单");
    match c.flags.one("--judge") {
        Some(a) => all.into_iter().find(|x| x.eq_ignore_ascii_case(a)).ok_or_else(|| Fault::Arg(format!("--judge 不是在这份合同里接过单的判官:{a}"))),
        None => all.into_iter().next().ok_or_else(none),
    }
}

fn guilds(c: &Ctx, o: &Opening, judge: &str) -> R<Vec<Guild>> {
    let chain = o.contract.chain;
    let mut asked: Vec<String> = Vec::new();
    let of = |a: &str, v: &mut Vec<String>| {
        let a = a.to_ascii_lowercase();
        if !v.contains(&a) {
            v.push(a);
        }
    };
    let own = o.contract.deal.by_guild().then(|| o.contract.deal.picked().guild.to_ascii_lowercase());
    own.iter().for_each(|g| of(g, &mut asked));
    if let Some(p) = &o.contract.pack {
        p.payload.terms.candidates.iter().filter(|x| matches!(x.who, Who::Guild(_))).for_each(|x| of(x.who.address(), &mut asked));
    }
    for r in miknah_cands::table::read(&c.data, &c.who()?).unwrap_or_default() {
        if r.row.kind == miknah_cands::table::Side::Guild.word() {
            of(&r.row.address, &mut asked);
        }
    }
    let got = crate::cands::on_one(c, chain, &asked.iter().map(|a| (miknah_cands::table::Side::Guild, a.clone())).collect::<Vec<_>>());
    let mut out = Vec::new();
    for (a, g) in asked.into_iter().zip(got) {
        let mine = own.as_deref() == Some(a.as_str());
        let row = |card| Guild { pointer: miknah_cands::table::pointer_of(chain, &a), address: a.clone(), card };
        match g {
            Ok(miknah_cands::view::Detail::Guild(g)) => {
                if mine || g.members.iter().any(|m| [&m.listed, &m.current].iter().any(|x| x.eq_ignore_ascii_case(judge))) {
                    out.push(row(Ok(*g)));
                }
            }
            Ok(_) => {}
            Err(e) => out.extend(mine.then(|| row(Err(e.name().to_string())))),
        }
    }
    Ok(out)
}

fn guild_row(g: &Guild) -> Out {
    let mut m = vec![("address", s(&g.address)), ("pointer", s(&g.pointer))];
    match &g.card {
        Ok(v) => m.push(("card", Out::O(vec![("home", crate::answer::maybe(v.home.clone())), ("name", crate::answer::maybe(v.name.clone()))]))),
        Err(why) => m.extend([("card", Out::Null), ("refused", s(why))]),
    }
    Out::O(m)
}

const E_NO_GUILD: &str = paper::E_NO_GUILD;

fn about(c: &Ctx, o: &Opening) -> R<(String, Vec<Guild>)> {
    if c.company_at(o.contract.chain)?.is_some_and(|co| o.live.current(c.party).eq_ignore_ascii_case(&co)) {
        return Err(Fault::down("D2", paper::E_SIGNER, "公司当事方的投诉不能由本席钥签署"));
    }
    let judge = blamed(c, o)?;
    let all = guilds(c, o, &judge)?;
    Ok((judge, all))
}

fn complaint_row(o: &Opening, judge: &str, all: &[Guild]) -> Out {
    Out::O(vec![("contractId", s(miknah_standard::order::hex_of(&o.contract.deal.id))), ("guilds", Out::A(all.iter().map(guild_row).collect())), ("instance", s(&o.contract.instance)), ("judge", s(judge)), ("judges", Out::A(judges(&o.live).into_iter().map(s).collect()))])
}

fn complaint_open(c: &Ctx) -> R<Out> {
    let o = book::asked(c)?;
    let (judge, all) = about(c, &o)?;
    Ok(ok(vec![("complaint", complaint_row(&o, &judge, &all))]))
}

fn complaint_write(c: &Ctx, f: &Flags) -> R<Out> {
    let text = f.need("--text")?.to_string();
    if text.trim().is_empty() {
        return Err(Fault::down("D2", paper::E_TEXT, "投诉内容为空"));
    }
    let o = book::asked(c)?;
    let (judge, all) = about(c, &o)?;
    let row = complaint_row(&o, &judge, &all);
    let guild = match (f.one("--guild"), &all[..]) {
        (_, []) => return Err(Fault::down("D2", E_NO_GUILD, format!("已知的行会里没有收判官 {judge} 的")).with(vec![("complaint", row)])),
        (Some(g), _) => all.iter().find(|x| x.address.eq_ignore_ascii_case(g) || x.pointer.eq_ignore_ascii_case(g)).ok_or_else(|| Fault::Arg(format!("--guild 不在收这位判官的行会里:{g}")))?,
        (None, [one]) => one,
        (None, _) => return Err(Fault::Arg("收这位判官的行会不止一家,请给 --guild".into())),
    };
    let attached = |x: &String| -> R<paper::Attachment> {
        let (kind, path) = x.split_once(':').and_then(|(k, p)| Some((Sort::of(k)?, p))).unwrap_or((Sort::Other, x.as_str()));
        paper::attachment(kind, path).map_err(said)
    };
    let d = Draft {
        chain_id: o.contract.chain,
        instance: o.contract.instance.clone(),
        case_id: miknah_standard::order::hex_of(&o.contract.deal.id),
        logic: k7::LOGIC.to_string(),
        judge,
        guild: guild.pointer.clone(),
        complainant: o.live.current(c.party).to_string(),
        role: c.party,
        text,
        created_at: c.now,
        attachments: f.many("--attach").iter().map(attached).collect::<R<Vec<_>>>()?,
    };
    let refused = std::cell::RefCell::new(None);
    let sign = |digest: &[u8; 32]| {
        c.agrees(o.contract.chain, digest).map_err(|e| {
            let told = (paper::E_SIGNER.to_string(), e.detail());
            refused.replace(Some(e));
            told
        })
    };
    let at = paper::write(&under(f)?, &d, &sign).map_err(|w| refused.take().unwrap_or_else(|| said(w)))?;
    Ok(ok(vec![("complaint", row), ("file", s(at)), ("guild", s(&d.guild))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "export" => export(c, f),
        "dossier-export" => dossier(c, f),
        "statement-export" => statement(c, f),
        "complaint-open" => complaint_open(c),
        "complaint-write" => complaint_write(c, f),
        _ => return None,
    })
}
