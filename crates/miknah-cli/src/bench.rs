use miknah_literals::json::Out;
use miknah_standard::chain::{live, Live};
use miknah_standard::gate::Act;
use miknah_standard::order::{b32_of, hex_of, Deal};
use miknah_standard::run::Seen;
use miknah_standard::{ladder, named, periods, state};
use miknah_term::{end, pay};
use miknah_terms::u256::U256;
use miknah_watch::draw::Auto;
use miknah_watch::seat::{self, Drew};

use crate::answer::{ok, s};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, open_sends, One, Sending, Sent, Then, Told, SUBMITTED};
use crate::shared::Flags;

pub fn one_period(run: &Sending<'_>, o: &Opening, n: u64, then: Then) -> R<One> {
    let mut tag = o.tag();
    tag.push(("period".into(), n.to_string()));
    in_flight(run, o, n)?;
    match run.whole(&o.contract.deal, &pay::pay(n), &tag, then)? {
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

fn period_row(o: &Opening, n: u64, tx: Option<&str>, why: Option<&Fault>) -> Out {
    let r = pay::row(&o.contract.deal, &o.live, n);
    let mut m = vec![
        ("due", Out::N(r.due)),
        ("dues", s(r.dues.to_dec())),
        ("n", Out::N(n)),
        ("period", Out::N(n + 1)),
        ("sent", Out::B(tx.is_some())),
        ("standby", s(r.standby.to_dec())),
        ("total", s(r.total.to_dec())),
    ];
    m.extend(tx.map(|t| ("tx", s(t))));
    m.extend(why.map(|w| ("why", s(w.token()))));
    Out::O(m)
}

fn figures(o: &Opening, todo: &[u64]) -> miknah_term::seen::Figures {
    let rows = todo.iter().flat_map(|n| pay::row(&o.contract.deal, &o.live, *n).figures().rows().to_vec()).collect();
    miknah_term::seen::Figures::of(rows)
}

pub(crate) fn at_once(run: &Sending<'_>, o: &Opening, first: u64, total: &U256) -> R<Vec<(miknah_chain::send::Deed, U256)>> {
    let mut needs = run.needs(&o.contract.deal, &pay::pay(first), run.at()?)?;
    if let [one] = needs.as_mut_slice() {
        one.amount = *total;
    }
    run.allowed(&o.contract.deal.offer().token, &needs)
}

pub fn pay(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    crate::contracts::need_begun(&o.live)?;
    let run = Sending::on(c, o.contract.chain)?;
    let mut m = o.triple();
    m.extend([("action", s("pay")), ("fund", s(miknah_standard::consent::fund_now(&o.contract.deal, &o.live, miknah_terms::derive::Party::Paying)))]);
    let given = f.place("--period")?;
    let asked = match (given, pay::asked(&o.contract.deal, &o.live, given)) {
        (_, got) => got,
    };
    let todo = asked?;
    if f.on("--units-text") {
        let (d, one) = (c.decimals(o.contract.chain, &o.contract.deal.offer().token)?, pay::row(&o.contract.deal, &o.live, todo[0]).dues);
        m.extend([("amountDecimals", Out::N(u64::from(d))), ("amountText", s(miknah_literals::units::units_text(&one.to_dec(), d, false)))]);
    }
    let mut rows: Vec<Out> = Vec::new();
    if f.on("--all-due") {
        rows.extend(pay::from_the_deposit(&o.contract.deal, &o.live).into_iter().map(|(n, t)| period_row(&o, n, None, Some(&t.into()))));
    }
    let shown = figures(&o, &todo);
    let company = crate::company::stands_for(&run, &o.contract.deal)?;
    if company.is_some() && c.flags.sends() && !crate::company::exporting(c) {
        return Err(crate::company::proposes(None));
    }
    let total = todo.iter().fold(U256::ZERO, |sum, n| ladder::plus(&sum, &pay::row(&o.contract.deal, &o.live, *n).total));
    if crate::company::exporting(c) || company.is_some() {
        rows.extend(todo.iter().map(|n| period_row(&o, *n, None, None)));
        if crate::company::exporting(c) {
            crate::seen::agreed(c, &shown, || vec![("periods", Out::A(rows.clone())), ("total", s(total.to_dec()))])?;
            m.extend(crate::company::paid(&run, &o, &todo)?);
        } else {
            m.extend([("sent", Out::B(false)), ("why", s(crate::company::E_PROPOSES)), crate::fees::purse_row(&run, &o.contract.deal, &o.live, miknah_terms::derive::Party::Paying)?]);
        }
        m.extend([("periods", Out::A(rows)), ("total", s(total.to_dec())), crate::seen::told(&shown)]);
        return Ok(ok(m));
    }
    if !c.flags.sends() {
        let mut first = run.preview(&o.contract.deal, &pay::pay(todo[0]))?;
        if todo.len() > 1 {
            let approvals = if run.guarded() { Vec::new() } else { at_once(&run, &o, todo[0], &total)? };
            let each = if run.guarded() { todo.len() } else { approvals.len() };
            first.retain(|(k, _)| !matches!(*k, "networkFee" | "approvals"));
            first.push(crate::fees::network(&run, crate::fees::several(&run, &[(miknah_standard::gate::Name::Pay, todo.len())], each), each + todo.len(), true, run.at()?));
            if !approvals.is_empty() {
                first.push(("approvals", Out::A(approvals.iter().map(|(a, _)| crate::send::called(&hex_of(&a.to), &a.data)).collect())));
            }
        }
        rows.extend(todo.iter().map(|n| period_row(&o, *n, None, None)));
        m.extend(first);
        m.push(crate::fees::purse_row(&run, &o.contract.deal, &o.live, miknah_terms::derive::Party::Paying)?);
        m.extend([("periods", Out::A(rows)), ("total", s(total.to_dec())), crate::seen::told(&shown)]);
        return Ok(ok(m));
    }
    crate::seen::agreed(c, &shown, || vec![("periods", Out::A(todo.iter().map(|n| period_row(&o, *n, None, None)).collect())), ("total", s(total.to_dec()))])?;
    if todo.len() > 1 && !run.guarded() {
        run.approve(&at_once(&run, &o, todo[0], &total)?, &o.tag(), Then::More)?;
    }
    let mut undone: Vec<(String, Fault)> = Vec::new();
    let last = todo.last().copied();
    for n in todo {
        if !undone.is_empty() {
            let stop = undone[0].1.clone();
            rows.push(period_row(&o, n, None, Some(&stop)));
            continue;
        }
        let reread = if n > periods::next_payable(&o.contract.deal, &o.live) || !c.sent.borrow().is_empty() {
            book::open_now(c, run.net.clone(), &o.contract.instance.clone()).map(|x| o = x)
        } else {
            Ok(())
        };
        let then = if Some(n) == last { Then::Done } else { Then::More };
        match reread.and_then(|()| one_period(&run, &o, n, then)) {
            Ok(one) => rows.push(period_row(&o, n, Some(&one.tx), None)),
            Err(e) => {
                rows.push(period_row(&o, n, None, Some(&e)));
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

fn drew(run: &Sending<'_>, d: &Deal, one: &One) -> Option<Drew> {
    let now = || run.at().and_then(|at| Ok(live(&run.net, d, at)?)).ok();
    seat::drew(&one.seen).or_else(|| one.blind().then(now).flatten().and_then(|l| seat::drew_live(&l)))
}

pub fn draw(run: &Sending<'_>, d: &Deal, l: &Live) -> R<Rows> {
    draw_with(run, d, l, None)
}

fn draw_with(run: &Sending<'_>, d: &Deal, l: &Live, given: Option<seat::Roster>) -> R<Rows> {
    let roster = match given {
        Some(g) => g,
        None => seat::roster(&run.net, run.at()?, l).map_err(|(name, detail)| Fault::down("K5", name, detail))?,
    };
    let act = seat::redraw(roster);
    let tag = vec![("contract".to_string(), book::contract_record(d.chain, &d.instance))];
    if !run.c.flags.sends() {
        return run.preview(d, &act);
    }
    let _turn = miknah_watch::send::turn(d.chain, &d.instance).ok_or_else(|| Fault::down("A1", "E_DRAW_BUSY", "这份合同正在抽签"))?;
    crate::contracts::past_block(&run.net, l.status.draw_block)?;
    match run.whole(d, &act, &tag, Then::Done)? {
        Told::Landed(one) => {
            let mut m = vec![("sent", Out::B(true))];
            m.extend(drew(run, d, &one).map(|x| match x {
                Drew::Judge(judge) => ("drawn", s(judge)),
                Drew::Voided => ("voided", Out::B(true)),
                Drew::NoJudge => ("noJudge", Out::B(true)),
                Drew::Armed => ("armed", Out::B(true)),
            }));
            Ok(m)
        }
        Told::Out(_) => Ok(vec![("sent", Out::B(true)), ("state", s(SUBMITTED))]),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::down("A1", "E_DRAW_NONE", says)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Over,
    Seated,
    Waits,
    Drew(Option<Drew>),
}

pub fn keep_drawing(c: &Ctx, chain: u64, instance: &str) -> R<Kept> {
    let run = Sending::on(c, chain)?;
    let at = run.at()?;
    let o = match book::open_at(c, run.net.clone(), at, instance) {
        Err(e) if e.name() == "E_CONTRACT_PENDING" => return Ok(Kept::Waits),
        got => got?,
    };
    let (d, l) = (&o.contract.deal, &o.live);
    if !miknah_watch::draw::watched(d.by_guild(), &l.status) {
        return Ok(Kept::Over);
    }
    if !l.status.pending_draw {
        return Ok(Kept::Seated);
    }
    let Some(auto) = miknah_watch::draw::by_itself(d, l, c.party, run.net.block_ms()) else { return Ok(Kept::Waits) };
    let after = |net: &miknah_chain::Net| miknah_chain::view::height(net).map_err(Fault::from).and_then(|(b, _)| Ok(live(net, d, b)?));
    match by_itself(&run, d, l, &auto) {
        Ok(got) => {
            if matches!(got, Some(Drew::Judge(_))) {
                seated(&run, d);
            }
            Ok(Kept::Drew(got))
        }
        Err(_) if after(&run.net).is_ok_and(|now| !now.status.pending_draw || now.status.draw_block != l.status.draw_block) => Ok(Kept::Drew(None)),
        Err(e) => Err(e),
    }
}

fn by_itself(run: &Sending<'_>, d: &Deal, l: &Live, a: &Auto) -> R<Option<Drew>> {
    let act = seat::redraw(seat::roster(&run.net, run.at()?, l).map_err(|(name, detail)| Fault::down("K5", name, detail))?);
    let _turn = miknah_watch::send::turn(a.chain(), a.instance()).ok_or_else(|| Fault::down("A1", "E_DRAW_BUSY", "这份合同正在抽签"))?;
    let tag = vec![("contract".to_string(), book::contract_record(a.chain(), a.instance()))];
    match run.whole(d, &act, &tag, Then::Done)? {
        Told::Landed(one) => Ok(drew(run, d, &one)),
        Told::Out(_) => Ok(None),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::down("A1", "E_DRAW_NONE", says)),
    }
}

fn seating_sends(run: &Sending<'_>, o: &mut Opening, does: state::Then) -> R<usize> {
    let by_hand = does == state::Then::Redraw && !o.contract.deal.quote.auto_accept && crate::company::stands_for(run, &o.contract.deal)?.is_none();
    Ok(usize::from(by_hand && !crate::evidence::dossier_stands(run.c, o).unwrap_or(false)))
}

fn seated(run: &Sending<'_>, d: &Deal) -> Option<(&'static str, Out)> {
    let outbox = crate::contracts::delivered(run, &d.instance);
    crate::post::evidence::seated_anew(run.c, d.chain, &d.instance);
    outbox.map(|x| ("outbox", x))
}

fn names_a_judge(m: &Rows) -> bool {
    m.iter().any(|(k, _)| *k == "drawn")
}

fn redraw(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    if !o.live.status.pending_draw {
        return Err(Fault::down("A1", "E_DRAW_NONE", "当前没有待抽的签"));
    }
    let does = if state::draw_lapsed(&o.live) { state::Then::Void } else { state::judge_goes(&o.contract.deal, &o.live) };
    let seating = if c.flags.sends() { 0 } else { seating_sends(&run, &mut o, does)? };
    let (d, l) = (&o.contract.deal, &o.live);
    let members: Vec<String> = f.many("--member").into_iter().map(|a| a.to_ascii_lowercase()).collect();
    let given = if members.is_empty() { None } else { Some(seat::Roster { members, amanah_hashes: f.many("--amanah").iter().map(|h| b32_of("--amanah", h).map_err(|_| Fault::Arg("--amanah 要是 32 字节的哈希".into()))).collect::<R<Vec<_>>>()? }) };
    let mut m = o.triple();
    m.extend([("action", s("redraw")), ("drawBlock", Out::N(l.status.draw_block)), ("panelSize", Out::N(l.panel.size))]);
    if !c.flags.sends() {
        m.push(("then", crate::contracts::then_row(does)));
    }
    m.extend(draw_with(&run, d, l, given)?);
    let lost = l.now.block > l.status.draw_block.saturating_add(miknah_standard::state::SEED_BLOCKS);
    if lost && does != state::Then::Void && !c.flags.sends() {
        crate::fees::also(&run, &mut m, miknah_standard::gate::Name::Redraw, 1);
    }
    if !c.flags.sends() {
        crate::fees::also(&run, &mut m, miknah_standard::gate::Name::Commit, seating);
    }
    let mut undone = Vec::new();
    if m.iter().any(|(k, _)| *k == "armed") {
        m.retain(|(k, _)| !matches!(*k, "armed" | "sent"));
        match run.at().and_then(|at| Ok(live(&run.net, d, at)?)).and_then(|now| draw(&run, d, &now)) {
            Ok(r) => m.extend(r),
            Err(e) => {
                m.push(("armed", Out::B(true)));
                undone.push(("redraw".to_string(), e));
            }
        }
    }
    if names_a_judge(&m) {
        m.extend(seated(&run, d));
    }
    if c.flags.sends() {
        m.push(("txs", run.txs()));
    }
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

fn foretold(c: &Ctx, d: &Deal, l: &Live) -> Option<(&'static str, Out)> {
    let word = miknah_standard::state::state(d, l, c.party).0;
    miknah_standard::state::then(d, l, word).filter(|_| !c.flags.sends()).map(|t| ("then", crate::contracts::then_row(t)))
}

fn advance(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let (d, l) = (&o.contract.deal, &o.live);
    if let Some(t) = named::standing(l).filter(|t| t.name == "E_CONTRACT_ENDED") {
        return Err(t.into());
    }
    let at = match f.place("--seat")? {
        Some(n) => n,
        None => seat::due(l).ok_or_else(|| Fault::down("A1", "E_ADVANCE_NOTHING", "尚无到期事项"))?,
    };
    let run = Sending::on(c, o.contract.chain)?;
    let (mut m, sent) = run.single(d, &Act::Advance { seat: at }, &o.tag(), "E_ADVANCE_NOTHING", Then::More)?;
    m.extend(o.triple());
    m.push(("seat", Out::N(at + 1)));
    let (Sent::Landed(one) | Sent::Out(one)) = sent else {
        if at == seat::due(l).unwrap_or(u64::MAX) {
            m.extend(foretold(c, d, l));
        }
        if let Some(after) = seat::leaves_none(d, l, at) {
            let then = seat::left_open(l).into_iter().map(|i| {
                let mut row = vec![("claim", Out::N(i + 1))];
                row.extend(crate::claims::would_end(d, &after, &l.claims[i as usize]));
                Out::O(row)
            });
            m.extend([("claims", Out::A(then.collect())), ("did", s("noJudge"))]);
        }
        if let Some((act, n)) = seat::follows(d, l, at) {
            crate::fees::also(&run, &mut m, act, n);
            let does = state::judge_goes(d, l);
            crate::fees::also(&run, &mut m, miknah_standard::gate::Name::Commit, seating_sends(&run, &mut o, does)?);
        }
        return Ok(ok(m));
    };
    let mut claims = crate::claims::ends(&one.seen);
    let mut undone = Vec::new();
    let now = match run.at().and_then(|at| Ok(live(&run.net, d, at)?)) {
        Ok(now) => now,
        Err(e) => {
            m.push(("next", s(format!("{}-contract-show --contract {} --chain {}", c.party.name(), d.instance, d.chain))));
            return Ok(crate::answer::undone(&[("read".to_string(), e)], m));
        }
    };
    let word = match seat::drew_live(&now).filter(|_| one.blind()) {
        Some(Drew::Voided) => "voided",
        Some(Drew::NoJudge) => "noJudge",
        Some(Drew::Armed) => "drawArmed",
        Some(Drew::Judge(_)) | None => seat::did(&one.seen),
    };
    if word == "noJudge" {
        for i in seat::left_open(&now) {
            let x = &now.claims[i as usize];
            match run.whole(d, &Act::AdvanceClaim { claim: i }, &o.tag(), Then::Done) {
                Ok(Told::Landed(one)) => claims.extend(crate::claims::ends(&one.seen)),
                Ok(Told::Out(_)) => {
                    let mut row = vec![("claim", Out::N(i + 1)), ("state", s(SUBMITTED))];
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
        if names_a_judge(&m) {
            m.extend(seated(&run, d));
        }
    }
    m.retain(|(k, _)| *k != "txs");
    m.extend([("claims", Out::A(claims)), ("did", s(word)), ("txs", run.txs())]);
    if undone.is_empty() { Ok(ok(m)) } else { Ok(crate::answer::undone(&undone, m)) }
}

fn swept(seen: &[Seen]) -> Vec<(String, U256)> {
    seat::paid_to(seen)
}

fn owed_at(c: &Ctx, o: &Opening, run: &Sending<'_>) -> R<Vec<String>> {
    let (d, l) = (&o.contract.deal, &o.live);
    let mut whom = end::addresses(d, l, c.party, &[]);
    if !l.escrow.unpaid.is_zero() {
        let asked = miknah_standard::chain::Asked { net: &run.net, at: o.at };
        for k in end::addresses(d, l, c.party, &c.keys_on(o.contract.chain)?) {
            if !whom.contains(&k) && !asked.owed(d, &k)?.is_zero() {
                whom.push(k);
            }
        }
    }
    Ok(whom)
}

pub const E_SWEEP_REFUSED: &str = "E_SWEEP_REFUSED";

fn sweep(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let d = &o.contract.deal;
    let token = f.one("--token").map_or_else(|| d.offer().token.clone(), str::to_ascii_lowercase);
    let whom = match f.one("--who") {
        Some(w) => vec![w.to_ascii_lowercase()],
        None => owed_at(c, &o, &run)?,
    };
    let asked = miknah_standard::chain::Asked { net: &run.net, at: o.at };
    let overdue = ladder::landing(d, &o.live, false).overdue;
    let (mut items, mut moved, mut undone, mut owing, mut fees) = (Vec::new(), false, Vec::new(), U256::ZERO, Vec::new());
    for who in whom {
        let owed = asked.owed(d, &who)?;
        owing = ladder::plus(&owing, &owed);
        let act = end::sweep(&who, &token);
        let mut m = vec![("owed", s(owed.to_dec())), ("token", s(&token)), ("who", s(&who))];
        if !c.flags.sends() {
            let checked = miknah_standard::precheck::check(&run.net, d, &act, &run.who, o.at).map_err(|e| run.told(d, &act, o.at, e))?;
            moved |= !checked.idle;
            m.push(("sent", Out::B(false)));
            if checked.idle {
                m.push(("why", s("E_SWEEP_NOTHING")));
            } else {
                m.push(("tx", crate::send::called(&act.to(d), &act.data(d)?)));
                fees.push(crate::fees::priced(&run, d, &act, &checked, o.at).and_then(|x| x.parse::<u128>().ok()));
            }
        } else {
            match run.whole(d, &act, &o.tag(), Then::Done) {
                Ok(Told::Landed(one)) => {
                    moved = true;
                    let (own, others): (Vec<_>, Vec<_>) = swept(&one.seen).into_iter().partition(|(to, _)| to.eq_ignore_ascii_case(&who));
                    let got = own.iter().fold(U256::ZERO, |a, (_, b)| ladder::plus(&a, b));
                    m.extend([("sent", Out::B(true)), ("swept", if one.blind() { Out::Null } else { s(got.to_dec()) }), ("tx", s(one.tx))]);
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
    } else if !fees.is_empty() {
        let n = fees.len();
        let most = fees.into_iter().sum::<Option<u128>>().map(|x| x.to_string());
        m.push(crate::fees::network(&run, most, n, false, o.at));
    }
    if !undone.is_empty() {
        return Ok(crate::answer::undone(&undone, m));
    }
    if !moved {
        let kept = c.flags.sends() && !c.sent.borrow().is_empty();
        if !kept {
            return Err(Fault::down("A1", "E_SWEEP_NOTHING", "没有待取回的款项"));
        }
        let mut left: Rows = m.into_iter().filter(|(k, _)| *k == "items").collect();
        left.push(("owed", s(owing.to_dec())));
        return Err(Fault::down("A1", E_SWEEP_REFUSED, "代币没有收下,款项仍记在合同里").with(left));
    }
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "advance" => advance(c, f),
        "redraw" => redraw(c, f),
        "sweep" => sweep(c, f),
        _ => return None,
    })
}
