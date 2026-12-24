use miknah_galeed::Value;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_scan::panel::OnBook;
use miknah_standard::chain::{live, Live};
use miknah_standard::gate::Act;
use miknah_standard::order::{b32_of, hex_of, Deal};
use miknah_standard::run::Seen;
use miknah_standard::{ladder, named, periods, state};
use miknah_store::parts::{evidence_item, evidence_list};
use miknah_store::record::Kind;
use miknah_store::seam::Box_;
use miknah_terms::u256::U256;
use miknah_zikaron as a4;

use crate::answer::{ok, s, strs};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, open_sends, One, Sending, Sent, Then, Told, SUBMITTED};
use crate::shared::Flags;

const MEDIA: &str = "application/octet-stream";

pub struct Evidence {
    pub digest: [u8; 32],
    pub bytes: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
    pub links: Vec<String>,
    pub same: Vec<String>,
}

fn subject(o: &Opening) -> Value {
    let t = |x: &str| Value::Str(x.to_string());
    Value::Obj(vec![
        ("chainId".into(), Value::Int(o.contract.chain)),
        ("codeHash".into(), t(k7::PROXY_CODE_HASH)),
        ("contract".into(), t(&o.contract.instance)),
        ("id".into(), Value::Str(hex_of(&o.contract.deal.id))),
        ("kind".into(), t("evm")),
    ])
}

fn gather(c: &Ctx, f: &Flags, o: &Opening) -> R<Option<Evidence>> {
    let dir = f.one("--manifest-dir").map(std::path::PathBuf::from);
    let kit = match f.one("--kit") {
        None => None,
        Some(k) => {
            let (home, manual) = crate::vaultverbs::zikaron_dir(c, f)?;
            let got = a4::survey(&home, manual.as_deref())?;
            let named = got.kits.iter().find(|x| x.path == k || x.id == k).cloned();
            Some(named.ok_or_else(|| Fault::down("A4", "E_ZK_NO_SUCH_KIT", k))?)
        }
    };
    if dir.is_none() && kit.is_none() {
        return Ok(None);
    }
    let got = a4::pack::gathered(kit.as_ref(), dir.as_deref(), MEDIA).map_err(|e| match miknah_evidence::listing::charset_refused(&e.detail()) {
        Some(name) => Fault::Arg(format!("文件名「{name}」里有清单不支持的字符(只支持 ASCII 可见字符),请改名后再提交")),
        None => e.into(),
    })?;
    if got.files.is_empty() {
        return Err(Fault::named("E_EVIDENCE_NONE", "没有可以提交的文件"));
    }
    let (_, bytes, digest) = a4::pack::manifest(subject(o), &c.who()?, got.files.clone(), f.one("--note").map(str::to_string)).map_err(|t| Fault::down("K6", t.name(), "清单写不成"))?;
    let held = a4::origins::held(&got.origins, &bytes).map_err(|(name, why)| Fault::down("A4", name, why))?;
    let files = held.into_files().into_iter().map(|(name, _, bytes)| (name, bytes)).collect();
    Ok(Some(Evidence { digest, bytes, files, links: got.links, same: got.already.into_iter().map(|a| a.was).collect() }))
}

pub fn from_dir(c: &Ctx, f: &Flags, o: &Opening) -> R<Option<Evidence>> {
    gather(c, f, o)
}

fn shelf(o: &Opening) -> String {
    format!("{}-evidence", book::contract_record(o.contract.chain, &o.contract.instance))
}

fn nth(n: u32) -> std::num::NonZeroU32 {
    std::num::NonZeroU32::new(n).unwrap_or(std::num::NonZeroU32::MIN)
}

fn stored(c: &Ctx, o: &Opening, digest: &[u8; 32]) -> R<Option<Vec<u8>>> {
    let Some(r) = crate::fault::present(book::get(c, Kind::Claim, &shelf(o)))? else { return Ok(None) };
    for n in 1..=u32::try_from(r.parts.len()).unwrap_or(0) {
        let name = evidence_list(nth(n));
        if r.part(&name).is_some() {
            let b = book::part(c, Box_::Contracts, &r.id, &name)?;
            if miknah_evidence::sheet::manifest(&b).is_ok_and(|d| d == *digest) {
                return Ok(Some(b));
            }
        }
    }
    Ok(None)
}

fn keep(c: &Ctx, o: &Opening, e: &Evidence) -> R<()> {
    if stored(c, o, &e.digest)?.is_some() {
        return Ok(());
    }
    let id = shelf(o);
    let held = crate::fault::present(book::get(c, Kind::Claim, &id))?;
    let n = (1..).find(|n| held.as_ref().is_none_or(|r| r.part(&evidence_list(nth(*n))).is_none())).unwrap_or(1);
    let mut parts: Vec<(String, Vec<u8>)> = e.files.iter().enumerate().map(|(i, (_, b))| (evidence_item(nth(n), i as u32), b.clone())).collect();
    parts.push((evidence_list(nth(n)), e.bytes.clone()));
    let was = held.map(|r| r.fields).unwrap_or_default();
    book::put(c, Kind::Claim, &id, &was, &parts)?;
    Ok(())
}

fn evidence_rows(e: &Evidence) -> Rows {
    let mut m = vec![("files", strs(e.files.iter().map(|(n, _)| n))), ("manifest", s(hex_of(&e.digest)))];
    if !e.links.is_empty() {
        m.push(("links", strs(&e.links)));
    }
    if !e.same.is_empty() {
        m.push(("sameContent", strs(&e.same)));
    }
    m
}

pub fn then_commit(run: &Sending<'_>, o: &Opening, e: Option<Evidence>, mut m: Rows) -> R<Out> {
    let Some(e) = e else { return Ok(ok(m)) };
    m.extend(evidence_rows(&e));
    if !run.c.flags.sends() {
        return Ok(ok(m));
    }
    keep(run.c, o, &e)?;
    let got = run.whole(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), Then::Done);
    m.retain(|(k, _)| *k != "txs");
    m.push(("txs", run.txs()));
    match got {
        Ok(_) => Ok(ok(m)),
        Err(f) => Ok(crate::answer::undone(&[("commit".to_string(), f)], m)),
    }
}

fn commit(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let e = match gather(c, f, &o)? {
        Some(e) => e,
        None => {
            let bytes = match (f.one("--manifest-file"), f.one("--manifest")) {
                (Some(p), _) => book::read_file(p, 1 << 24)?,
                (_, Some(h)) => {
                    let digest = b32_of("清单", h).map_err(|_| Fault::Arg("--manifest 要是一枚 32 字节的哈希".into()))?;
                    stored(c, &o, &digest)?.ok_or_else(|| Fault::named("E_EVIDENCE_LIST", "本机没有这一份清单"))?
                }
                _ => return Err(Fault::named("E_EVIDENCE_NONE", "没有可以提交的文件")),
            };
            let digest = miknah_evidence::sheet::manifest(&bytes).map_err(|f| Fault::named("E_EVIDENCE_LIST", format!("证据清单读不出:{f:?}")))?;
            Evidence { digest, bytes, files: Vec::new(), links: Vec::new(), same: Vec::new() }
        }
    };
    let mut m = o.triple();
    m.extend(evidence_rows(&e));
    let mine = c.keys()?;
    let before = o.events()?.iter().find(|x| x.log.name == "Committed" && x.log.args.get(2).and_then(|v| v.word().ok()) == Some(e.digest) && x.log.args.iter().any(|v| miknah_standard::order::who(v).is_ok_and(|a| mine.iter().any(|k| k.eq_ignore_ascii_case(&a))))).map(|x| x.tx.clone());
    if let Some(tx) = before {
        m.extend([("action", s("commit")), ("already", Out::B(true)), ("sent", Out::B(false)), ("txHash", s(tx))]);
        return Ok(ok(m));
    }
    let run = Sending::on(c, o.contract.chain)?;
    if c.flags.sends() {
        keep(c, &o, &e)?;
    }
    let (rows, _) = run.single(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), "E_EVIDENCE_NONE", Then::Done)?;
    m.extend(rows);
    if o.live.status.pending_draw || o.live.status.standing == 0 && !o.live.status.no_judge {
        m.push(("outbox", Out::A(vec![Out::O(vec![("manifest", s(hex_of(&e.digest))), ("state", s("draw"))])])));
    }
    Ok(ok(m))
}

pub fn one_period(run: &Sending<'_>, o: &Opening, n: u64, then: Then) -> R<One> {
    let mut tag = o.tag();
    tag.push(("period".into(), n.to_string()));
    in_flight(run, o, n)?;
    match run.whole(&o.contract.deal, &Act::Pay { period: n }, &tag, then)? {
        Told::Landed(one) | Told::Out(one) => Ok(one),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::State(says.to_string())),
    }
}

fn in_flight(run: &Sending<'_>, o: &Opening, n: u64) -> R<()> {
    let (tag, period) = (book::contract_record(o.contract.chain, &o.contract.instance), n.to_string());
    for r in open_sends(run.c, &run.who, o.contract.chain)? {
        if field(&r, "what") != Some("pay") || field(&r, "contract") != Some(tag.as_str()) || field(&r, "period") != Some(period.as_str()) {
            continue;
        }
        use miknah_chain::fate::Fate;
        match crate::send::judged(run.c, &run.net, &run.who, &r)?.fate {
            Some(Fate::Held { .. }) | None => {
                return Err(Fault::named("E_PAY_IN_FLIGHT", format!("第 {} 期的付款正在上链", n + 1)).with(vec![("tx", s(format!("0x{}", r.id)))]));
            }
            _ => {}
        }
    }
    Ok(())
}

fn period_row(o: &Opening, n: u64, tx: Option<&str>, why: Option<&Fault>) -> (Out, U256) {
    let (d, l) = (&o.contract.deal, &o.live);
    let dues = ladder::dues_of(d, l, n, n);
    let standby = ladder::standby(d, l, &dues);
    let total = ladder::plus(&dues, &standby);
    let mut m = vec![
        ("due", Out::N(u64::try_from(ladder::due_at(d, l, n)).unwrap_or(u64::MAX))),
        ("dues", s(dues.to_dec())),
        ("n", Out::N(n)),
        ("period", Out::N(n + 1)),
        ("sent", Out::B(tx.is_some())),
        ("standby", s(standby.to_dec())),
        ("total", s(total.to_dec())),
    ];
    m.extend(tx.map(|t| ("tx", s(t))));
    m.extend(why.map(|w| ("why", s(w.token()))));
    (Out::O(m), total)
}

fn due_now(o: &Opening) -> Vec<u64> {
    let (d, l) = (&o.contract.deal, &o.live);
    let first = periods::next_payable(d, l);
    (first..first.saturating_add(4_096)).take_while(|n| periods::begun(d, l, *n)).collect()
}

fn not_now(o: &Opening, n: u64) -> Fault {
    named::period(&o.contract.deal, &o.live, n).map_or_else(|| Fault::State("这一期此刻付得".into()), Fault::from)
}

pub fn pay(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    crate::contracts::need_begun(&o.live)?;
    let run = Sending::on(c, o.contract.chain)?;
    let mut m = o.triple();
    m.extend([("action", s("pay")), ("fund", s(miknah_standard::consent::fund_now(&o.contract.deal, &o.live, miknah_terms::derive::Party::Paying)))]);
    if f.on("--units-text") {
        let d = c.decimals(o.contract.chain, &o.contract.deal.offer().token)?;
        m.extend([("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(&o.live.head.dues.to_dec(), d, false)))]);
    }
    let todo = match f.place("--period")? {
        Some(n) => {
            if named::period(&o.contract.deal, &o.live, n).is_some() {
                return Err(not_now(&o, n));
            }
            vec![n]
        }
        None => {
            let due = due_now(&o);
            if due.is_empty() {
                return Err(not_now(&o, periods::next_payable(&o.contract.deal, &o.live)));
            }
            due
        }
    };
    let mut rows: Vec<Out> = Vec::new();
    if let Some(d) = ladder::landing(&o.contract.deal, &o.live, false).overdue.filter(|_| f.on("--all-due")) {
        rows.extend((d.from..=d.through).map(|n| period_row(&o, n, None, Some(&not_now(&o, n))).0));
    }
    if !c.flags.sends() {
        let first = run.preview(&o.contract.deal, &Act::Pay { period: todo[0] })?;
        let mut total = U256::ZERO;
        for n in &todo {
            let (r, t) = period_row(&o, *n, None, None);
            rows.push(r);
            total = ladder::plus(&total, &t);
        }
        m.extend(first);
        m.extend([("periods", Out::A(rows)), ("total", s(total.to_dec()))]);
        return Ok(ok(m));
    }
    let mut undone: Vec<(String, Fault)> = Vec::new();
    let last = todo.last().copied();
    for n in todo {
        if !undone.is_empty() {
            let stop = undone[0].1.clone();
            rows.push(period_row(&o, n, None, Some(&stop)).0);
            continue;
        }
        let reread = if n > periods::next_payable(&o.contract.deal, &o.live) || !c.sent.borrow().is_empty() {
            run.at().and_then(|at| book::open_at(c, run.net.clone(), at, &o.contract.instance.clone())).map(|x| o = x)
        } else {
            Ok(())
        };
        let then = if Some(n) == last { Then::Done } else { Then::More };
        match reread.and_then(|()| one_period(&run, &o, n, then)) {
            Ok(one) => rows.push(period_row(&o, n, Some(&one.tx), None).0),
            Err(e) => {
                rows.push(period_row(&o, n, None, Some(&e)).0);
                undone.push((format!("{}", n + 1), e));
            }
        }
    }
    m.extend([("periods", Out::A(rows)), ("sent", Out::B(undone.is_empty())), ("txs", run.txs())]);
    if let Some(one) = c.sent.borrow().iter().rev().find(|x| x.what == "pay") {
        m.extend(one.rows());
    }
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

pub fn draw(run: &Sending<'_>, d: &Deal, l: &Live) -> R<Rows> {
    draw_with(run, d, l, None)
}

fn draw_with(run: &Sending<'_>, d: &Deal, l: &Live, given: Option<(Vec<String>, Vec<[u8; 32]>)>) -> R<Rows> {
    let at = run.at()?;
    let (members, amanah_hashes) = match given {
        Some(g) => g,
        None => {
            let e = (OnBook { net: &run.net, at }).of_hash(&l.panel.root, &hex_of(&l.panel.hash))?.ok_or_else(|| Fault::down("K5", "E_POOL_PANEL_HASH", "名册簿上找不到冻结的那一份名册"))?;
            let hashes = e.amanah_hashes.iter().map(|h| b32_of("约法", h).map_err(Fault::from)).collect::<R<Vec<_>>>()?;
            (e.members, hashes)
        }
    };
    let act = Act::Redraw { members, amanah_hashes };
    let tag = vec![("contract".to_string(), book::contract_record(d.chain, &d.instance))];
    if !run.c.flags.sends() {
        return run.preview(d, &act);
    }
    crate::contracts::past_block(&run.net, l.status.draw_block)?;
    match run.whole(d, &act, &tag, Then::Done)? {
        Told::Landed(one) => {
            let mut m = vec![("sent", Out::B(true))];
            m.extend(drew(&one.seen));
            Ok(m)
        }
        Told::Out(_) => Ok(vec![("sent", Out::B(true)), ("state", s(SUBMITTED))]),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::down("A1", "E_DRAW_NONE", says)),
    }
}

fn has(seen: &[Seen], name: &str) -> bool {
    seen.iter().any(|x| x.log.name == name)
}

fn drew(seen: &[Seen]) -> Rows {
    if let Some(judge) = seen.iter().find(|x| x.log.name == "Seated").and_then(|x| x.log.args.iter().find_map(|v| miknah_standard::order::who(v).ok())) {
        return vec![("drawn", s(judge))];
    }
    for (name, key) in [("Closed", "voided"), ("NoJudge", "noJudge"), ("DrawArmed", "armed")] {
        if has(seen, name) {
            return vec![(key, Out::B(true))];
        }
    }
    Vec::new()
}

fn redraw(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    if !l.status.pending_draw {
        return Err(Fault::down("A1", "E_DRAW_NONE", "当前没有待抽的签"));
    }
    let members: Vec<String> = f.many("--member").into_iter().map(|a| a.to_ascii_lowercase()).collect();
    let given = if members.is_empty() { None } else { Some((members, f.many("--amanah").iter().map(|h| b32_of("--amanah", h).map_err(|_| Fault::Arg("--amanah 要是 32 字节的哈希".into()))).collect::<R<Vec<_>>>()?)) };
    let mut m = o.triple();
    m.push(("action", s("redraw")));
    m.extend(draw_with(&run, d, l, given)?);
    if c.flags.sends() {
        m.push(("txs", run.txs()));
    }
    Ok(ok(m))
}

fn due_seat(l: &Live) -> Option<u64> {
    (0..l.seats.len() as u64).find(|n| state::seat_due(l, *n).is_some()).or_else(|| state::draw_lapsed(l).then_some(0))
}

fn did(seen: &[Seen]) -> &'static str {
    if has(seen, "Closed") {
        "voided"
    } else if has(seen, "NoJudge") {
        "noJudge"
    } else if has(seen, "DrawArmed") {
        "drawArmed"
    } else {
        let lapsed = seen.iter().filter(|x| x.log.name == "ClaimEnded").any(|x| x.log.args.get(1).and_then(|v| v.small().ok()) == Some(5));
        if lapsed { "lapsed" } else { "executed" }
    }
}

fn advance(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let (d, l) = (&o.contract.deal, &o.live);
    if let Some(t) = named::standing(l).filter(|t| t.name == "E_CONTRACT_ENDED") {
        return Err(t.into());
    }
    let seat = match f.place("--seat")? {
        Some(n) => n,
        None => due_seat(l).ok_or_else(|| Fault::down("A1", "E_ADVANCE_NOTHING", "尚无到期事项"))?,
    };
    let run = Sending::on(c, o.contract.chain)?;
    let (mut m, sent) = run.single(d, &Act::Advance { seat }, &o.tag(), "E_ADVANCE_NOTHING", Then::More)?;
    m.extend(o.triple());
    m.push(("seat", Out::N(seat + 1)));
    let (Sent::Landed(one) | Sent::Out(one)) = sent else {
        let ruling = state::seat_due(l, seat) == Some(state::Due::Ruling);
        if ruling && !d.by_guild() {
            let after = Live { status: miknah_standard::chain::Status { no_judge: true, ..l.status.clone() }, ..l.clone() };
            let then = l.claims.iter().enumerate().filter(|(_, x)| matches!(x.step, 2 | 3)).map(|(i, x)| {
                let mut row = vec![("claim", Out::N(i as u64 + 1))];
                row.extend(crate::claims::would_end(d, &after, x));
                Out::O(row)
            });
            m.extend([("claims", Out::A(then.collect())), ("did", s("noJudge"))]);
        }
        return Ok(ok(m));
    };
    let word = did(&one.seen);
    let mut claims = crate::claims::ends(&one.seen);
    let mut undone = Vec::new();
    let now = live(&run.net, d, run.at()?)?;
    if word == "noJudge" {
        for (i, x) in now.claims.iter().enumerate().filter(|(_, x)| matches!(x.step, 2 | 3)) {
            match run.whole(d, &Act::AdvanceClaim { claim: i as u64 }, &o.tag(), Then::Done) {
                Ok(Told::Landed(one)) => claims.extend(crate::claims::ends(&one.seen)),
                Ok(Told::Out(_)) => {
                    let mut row = vec![("claim", Out::N(i as u64 + 1)), ("state", s(SUBMITTED))];
                    row.extend(crate::claims::would_end(d, &now, x));
                    claims.push(Out::O(row));
                }
                Ok(Told::Idle(says) | Told::Quiet(_, says)) => undone.push((format!("claim {}", i + 1), Fault::down("A1", "E_SUIT_NOT_DUE", says))),
                Err(e) => undone.push((format!("claim {}", i + 1), e)),
            }
        }
    }
    if word == "drawArmed" {
        match draw(&run, d, &now) {
            Ok(r) => m.extend(r.into_iter().filter(|(k, _)| *k != "sent")),
            Err(e) => undone.push(("redraw".to_string(), e)),
        }
    }
    m.retain(|(k, _)| *k != "txs");
    m.extend([("claims", Out::A(claims)), ("did", s(word)), ("txs", run.txs())]);
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

fn swept(seen: &[Seen]) -> Vec<(String, U256)> {
    let of = |x: &Seen| Some((miknah_standard::order::who(x.log.args.first()?).ok()?, miknah_standard::order::amount(x.log.args.get(2)?).ok()?));
    seen.iter().filter(|x| x.log.name == "Swept").filter_map(of).collect()
}

fn sweep(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let d = &o.contract.deal;
    let token = f.one("--token").map_or_else(|| d.offer().token.clone(), str::to_ascii_lowercase);
    let mut whom: Vec<String> = match f.one("--who") {
        Some(w) => vec![w.to_ascii_lowercase()],
        None => {
            let mine = miknah_standard::consent::fund_now(d, &o.live, c.party).to_string();
            let mut v = vec![run.who.clone(), mine];
            if c.party == miknah_terms::derive::Party::Serving {
                v.push(miknah_standard::consent::payout_now(d, &o.live).to_string());
            }
            v
        }
    };
    whom.iter_mut().for_each(|w| *w = w.to_ascii_lowercase());
    let mut unique: Vec<String> = Vec::new();
    for w in whom {
        if !unique.contains(&w) {
            unique.push(w);
        }
    }
    let asked = miknah_standard::chain::Asked { net: &run.net, at: o.at };
    let overdue = ladder::landing(d, &o.live, false).overdue;
    let (mut items, mut moved, mut undone) = (Vec::new(), false, Vec::new());
    for who in unique {
        let owed = asked.owed(d, &who)?;
        let act = Act::Sweep { who: who.clone(), token: token.clone() };
        let mut m = vec![("owed", s(owed.to_dec())), ("token", s(&token)), ("who", s(&who))];
        if !c.flags.sends() {
            let checked = miknah_standard::precheck::check(&run.net, d, &act, &run.who, o.at).map_err(|e| run.told(d, &act, o.at, e))?;
            moved |= !checked.idle;
            m.push(("sent", Out::B(false)));
            if checked.idle {
                m.push(("why", s("E_SWEEP_NOTHING")));
            } else {
                m.push(("tx", crate::send::called(&act.to(d), &act.data(d)?)));
            }
        } else {
            match run.whole(d, &act, &o.tag(), Then::Done) {
                Ok(Told::Landed(one)) => {
                    moved = true;
                    let (own, others): (Vec<_>, Vec<_>) = swept(&one.seen).into_iter().partition(|(to, _)| to.eq_ignore_ascii_case(&who));
                    let got = own.iter().fold(U256::ZERO, |a, (_, b)| ladder::plus(&a, b));
                    m.extend([("sent", Out::B(true)), ("swept", s(got.to_dec())), ("tx", s(one.tx))]);
                    if !others.is_empty() {
                        m.push(("elsewhere", Out::A(others.into_iter().map(|(to, x)| Out::O(vec![("amount", s(x.to_dec())), ("who", s(to))])).collect())));
                    }
                }
                Ok(Told::Out(one)) => {
                    moved = true;
                    m.extend([("sent", Out::B(true)), ("state", s(SUBMITTED)), ("tx", s(one.tx))]);
                }
                Ok(Told::Idle(says)) => m.extend([("sent", Out::B(false)), ("why", s(says))]),
                Ok(Told::Quiet(one, says)) => m.extend([("sent", Out::B(true)), ("tx", s(one.tx)), ("why", s(says))]),
                Err(e) => {
                    m.extend([("sent", Out::B(false)), ("why", s(e.token()))]);
                    undone.push((who.clone(), e));
                }
            }
        }
        items.push(Out::O(m));
    }
    let mut m = o.triple();
    m.extend([("action", s("sweep")), ("items", Out::A(items)), ("sent", Out::B(c.flags.sends() && moved && undone.is_empty()))]);
    m.extend(overdue.map(|x| ("overdue", Out::O(vec![("amount", s(x.amount.to_dec())), ("through", Out::N(x.through + 1))]))));
    if c.flags.sends() {
        m.push(("txs", run.txs()));
    }
    if !undone.is_empty() {
        return Ok(crate::answer::undone(&undone, m));
    }
    if !moved {
        return Err(Fault::down("A1", "E_SWEEP_NOTHING", "没有待取回的款项"));
    }
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "commit" => commit(c, f),
        "advance" => advance(c, f),
        "redraw" => redraw(c, f),
        "sweep" => sweep(c, f),
        _ => return None,
    })
}
