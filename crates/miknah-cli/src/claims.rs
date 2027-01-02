use miknah_claims::answer::{self, Dispute, Paying};
use miknah_claims::file::{self, Pick};
use miknah_claims::tick;
use miknah_literals::json::Out;
use miknah_standard::chain::{Claim, Live};
use miknah_standard::gate::Name;
use miknah_standard::order::Deal;
use miknah_standard::run::Seen;
use miknah_standard::{ladder, state};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{Sending, Sent, Then};
use crate::shared::Flags;

const STEPS: [&str; 5] = ["none", "filed", "contested", "followed", "ended"];
const OUTCOMES: [&str; 7] = ["none", "paid", "executed", "ruled", "settled", "lapsed", "noJudge"];

fn word<const N: usize>(words: [&'static str; N], n: u64) -> &'static str {
    usize::try_from(n).ok().and_then(|n| words.get(n)).copied().unwrap_or("unknown")
}

pub fn outcome(n: u64) -> &'static str {
    word(OUTCOMES, n)
}

fn figure(x: Option<U256>) -> Out {
    x.map_or(Out::Null, |x| s(x.to_dec()))
}

pub fn row(d: &Deal, l: &Live, i: usize, c: &Claim) -> Rows {
    let of = if state::claimant(l, c) == 0 { Party::Serving } else { Party::Paying };
    let default = ladder::default_rung(l, c.ctype, c.rung).filter(|_| c.step != 4);
    let mut m = vec![
        ("claim", Out::N(i as u64 + 1)),
        ("claimIndex", Out::N(i as u64)),
        ("claimant", s(of.name())),
        ("default", default.map_or(Out::Null, Out::N)),
        ("defaultExecutes", default.map_or(Out::Null, |r| figure(ladder::executed(d, l, c, r)))),
        ("demand", s(c.demand.to_dec())),
        ("executable", if c.step == 4 { Out::Null } else { figure(ladder::executed(d, l, c, c.rung)) }),
        ("locked", s(ladder::plus(&c.lf_respondent, &c.lf_claimant).to_dec())),
        ("payNow", if c.step == 1 { figure(ladder::pay_now(d, l, c)) } else { Out::Null }),
        ("rung", Out::N(c.rung)),
        ("step", s(word(STEPS, c.step))),
        ("type", Out::N(c.ctype + 1)),
    ];
    m.push(("until", state::window_of(l, c).map_or(Out::Null, Out::N)));
    if c.step == 4 {
        m.extend([("executed", s(c.executed.to_dec())), ("outcome", s(outcome(c.outcome))), ("ruledRung", Out::N(c.ruled_rung))]);
    }
    m
}

pub fn rows(d: &Deal, l: &Live, only: Option<u64>) -> Out {
    Out::A(l.claims.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i as u64)).map(|(i, c)| Out::O(row(d, l, i, c))).collect())
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let only = f.place("--claim")?;
    if let Some(n) = only.filter(|n| *n >= o.live.claims.len() as u64) {
        return Err(Fault::down("A1", "E_SUIT_NONE", format!("没有第 {} 起索赔", n + 1)));
    }
    let mut m = o.triple();
    m.push(("claims", rows(&o.contract.deal, &o.live, only)));
    if f.on("--units-text") {
        let d = c.decimals(o.contract.chain, &o.contract.deal.offer().token)?;
        let texts = o.live.claims.iter().enumerate().filter(|(i, _)| only.is_none_or(|n| n == *i as u64)).map(|(_, x)| s(miknah_literals::units::units_text(&x.demand.to_dec(), d, false)));
        m.extend([("amountDecimals", Out::N(u64::from(d))), ("amountText", Out::A(texts.collect()))]);
    }
    Ok(ok(m))
}

fn picks(f: &Flags) -> R<Vec<Pick>> {
    let bad = || Fault::Arg("--type 的形是 类型=阶,类型从 1 起,阶从 0 起而第 0 阶不收".into());
    f.many("--type")
        .iter()
        .map(|x| {
            let (t, r) = x.split_once('=').ok_or_else(bad)?;
            let (t, r): (u64, u64) = (t.parse().map_err(|_| bad())?, r.parse().map_err(|_| bad())?);
            if t == 0 || r == 0 { Err(bad()) } else { Ok(Pick { ctype: t - 1, rung: r }) }
        })
        .collect()
}

fn filed_in(seen: &[Seen]) -> Vec<(u64, u64, U256)> {
    seen.iter().filter(|x| x.log.name == "ClaimFiled").filter_map(|x| Some((x.log.args.first()?.small().ok()?, x.log.args.get(1)?.small().ok()?, miknah_standard::order::amount(x.log.args.get(3)?).ok()?))).collect()
}

fn filed_since(before: &Live, after: &Live, asked: &[Pick]) -> Vec<(u64, u64, U256)> {
    let new = after.claims.iter().enumerate().skip(before.claims.len());
    new.filter(|(_, x)| asked.iter().any(|p| p.ctype == x.ctype)).map(|(i, x)| (i as u64, x.ctype, x.demand)).collect()
}

fn bearer(b: u64) -> Out {
    s(if b == 0 { "claimant" } else { "respondent" })
}

fn file(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let asked = picks(f)?;
    let evidence = crate::evidence::given(c, f, &mut o, None)?;
    let (d, l) = (&o.contract.deal, &o.live);
    file::first(d, l, c.party, &asked)?;
    let lost = crate::amends::unregistered(c, &o)?;
    let plan = file::plan(d, l, c.party, &asked);
    let figures = plan.figures(&lost);
    let said = |landed: &[(u64, u64, U256)], answers_by: &dyn Fn(Option<u64>) -> u64| {
        let rows = plan.rows.iter().map(|x| {
            let there = landed.iter().find(|(_, t, _)| *t == x.pick.ctype);
            Out::O(vec![
                ("claim", there.map_or(Out::Null, |(n, _, _)| Out::N(n + 1))),
                ("default", Out::N(x.default)),
                ("demand", figure(there.map(|(_, _, a)| *a).or(x.demand))),
                ("fee", figure(x.fee)),
                ("feeBearer", bearer(x.bearer)),
                ("respondBy", Out::N(answers_by(there.map(|(n, _, _)| *n)))),
                ("rung", Out::N(x.pick.rung)),
                ("type", Out::N(x.pick.ctype + 1)),
            ])
        });
        vec![("claims", Out::A(rows.collect())), ("held", s(plan.held.to_dec())), ("total", s(plan.total().to_dec())), ("lost", Out::A(lost.iter().map(|n| Out::N(*n)).collect())), crate::seen::told(&figures)]
    };
    let window = d.offer().response_window;
    crate::seen::agreed(c, &figures, || said(&[], &|_| l.now.timestamp.saturating_add(window)))?;
    let run = Sending::on(c, o.contract.chain)?;
    let (mut m, sent) = run.single(d, &file::file(&asked), &o.tag(), "E_SUIT_TYPE_USED", Then::Done)?;
    m.extend(sent.state());
    let mut landed = filed_in(sent.seen());
    let now = match &sent {
        Sent::Landed(_) => run.at().ok().and_then(|at| miknah_standard::chain::live(&run.net, d, at).ok()),
        Sent::No | Sent::Out(_) => None,
    };
    if let (Sent::Landed(one), Some(now)) = (&sent, &now) {
        if one.blind() {
            landed = filed_since(l, now, &asked);
        }
    }
    let after = now.unwrap_or_else(|| ladder::landing(d, l, true).live);
    m.extend(said(&landed, &|n| n.and_then(|n| after.claims.get(usize::try_from(n).ok()?)).map_or(l.now.timestamp.saturating_add(window), |c| c.respond_by)));
    m.push(("stops", Out::O(vec![("at", Out::N(after.status.t_stop)), ("lastPeriod", Out::N(after.status.last_period + 1))])));
    m.extend(o.triple());
    let about = if let [(n, _, _)] = landed[..] { Some(n) } else { None };
    crate::evidence::after(&run, f, &mut o, evidence, &sent, about, m)
}

fn claim_no(f: &Flags) -> R<u64> {
    f.place("--claim")?.ok_or_else(|| Fault::Arg("要 --claim".into()))
}

fn claim_at(l: &Live, n: u64) -> Option<&Claim> {
    usize::try_from(n).ok().and_then(|i| l.claims.get(i))
}

fn first_row(p: &Paying) -> Option<(&'static str, Out)> {
    let (a, b) = (p.first.first()?, p.first.last()?);
    Some(("first", Out::O(vec![("amount", s(p.periods().to_dec())), ("from", Out::N(a.n + 1)), ("through", Out::N(b.n + 1))])))
}

fn pay(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let n = claim_no(f)?;
    let run = Sending::on(c, o.contract.chain)?;
    let open = claim_at(&o.live, n).filter(|x| x.step == 1).cloned();
    let plan = open.as_ref().map(|x| answer::paying(&o.contract.deal, &o.live, x));
    let first: Vec<u64> = plan.iter().flat_map(|p| p.first.iter().map(|r| r.n)).collect();
    let mut tail: Rows = Vec::new();
    if let Some(p) = &plan {
        if !first.is_empty() && !f.on("--pay-periods") {
            return Err(Fault::down("A1", "E_SUIT_PERIODS_FIRST", "请先付足未付各期,再付清该项索赔;给 --pay-periods true 一并办"));
        }
        let figures = p.figures();
        tail.extend([("total", s(p.total().to_dec())), crate::seen::told(&figures)]);
        tail.extend(first_row(p));
        crate::seen::agreed(c, &figures, || [vec![("amount", figure(p.amount)), ("claim", Out::N(n + 1))], tail.clone()].concat())?;
    }
    let company = !crate::company::exporting(c) && crate::company::stands_for(&run, &o.contract.deal)?.is_some();
    if company && c.flags.sends() {
        return Err(crate::company::proposes(None));
    }
    if !c.flags.sends() && plan.is_some() {
        tail.push(crate::fees::purse_row(&run, &o.contract.deal, &o.live, c.party)?);
    }
    let paid = || Out::A(first.iter().map(|p| Out::N(p + 1)).collect());
    let amount = plan.as_ref().and_then(|p| p.amount);
    if let (Some(_), false, true) = (&plan, first.is_empty(), crate::company::exporting(c)) {
        let mut m = o.triple();
        m.extend(crate::company::answered(&run, &o, n, &first, amount)?);
        m.extend([("action", s("respondPay")), ("amount", figure(amount)), ("claim", Out::N(n + 1)), ("periods", paid())]);
        m.extend(tail);
        return Ok(ok(m));
    }
    if company && !first.is_empty() {
        let mut m = o.triple();
        m.extend([("action", s("respondPay")), ("amount", figure(amount)), ("claim", Out::N(n + 1)), ("periods", paid()), ("sent", Out::B(false)), ("why", s(crate::company::E_PROPOSES))]);
        m.extend(tail);
        return Ok(ok(m));
    }
    if let (Some(p), Some(next)) = (&plan, first.first()) {
        let approvals = crate::bench::at_once(&run, &o, *next, &p.total())?;
        if !c.flags.sends() {
            let mut m = o.triple();
            let many = [(Name::Pay, first.len()), (Name::RespondPay, 1)];
            m.push(crate::fees::network(&run, crate::fees::several(&run, &many, approvals.len()), approvals.len() + first.len() + 1, true, run.at()?));
            if !approvals.is_empty() {
                m.push(("approvals", Out::A(approvals.iter().map(|(a, _)| crate::send::called(&miknah_standard::order::hex_of(&a.to), &a.data)).collect())));
            }
            m.extend([("action", s("respondPay")), ("amount", figure(amount)), ("claim", Out::N(n + 1)), ("periods", paid()), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
            m.extend(tail);
            return Ok(ok(m));
        }
        run.approve(&approvals, &o.tag(), Then::More)?;
        for p in &first {
            crate::bench::one_period(&run, &o, *p, Then::More)?;
        }
        o = book::open_now(c, run.net.clone(), &o.contract.instance.clone())?;
    }
    let (mut m, _) = run.single(&o.contract.deal, &answer::pay(n), &o.tag(), "E_SUIT_STEP", Then::Done)?;
    m.extend(o.triple());
    m.extend([("amount", figure(amount)), ("claim", Out::N(n + 1))]);
    if !first.is_empty() {
        m.push(("periods", paid()));
    }
    m.extend(tail);
    Ok(ok(m))
}

fn dispute(c: &Ctx, f: &Flags, follow: bool) -> R<Out> {
    let mut o = book::asked(c)?;
    let n = claim_no(f)?;
    let evidence = crate::evidence::given(c, f, &mut o, Some(n))?;
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let (act, at) = if follow { (answer::follow(n), 2) } else { (answer::contest(n), 1) };
    let plan = claim_at(l, n).map(|x| if follow { answer::followed(d, l, x, c.party) } else { answer::contested(d, l, x, c.party) });
    let rows = |x: &Dispute| match x {
        Dispute::Ends { rung, executes } => vec![("default", Out::O(vec![("executes", figure(*executes)), ("rung", Out::N(*rung))]))],
        Dispute::Locks { lock: None, .. } => Vec::new(),
        Dispute::Locks { lock: Some(k), until } => vec![("fromFund", s(k.from_fund.to_dec())), ("fromRow", s(k.from_row.to_dec())), ("lock", s(k.fee.to_dec())), (if follow { "ruleBy" } else { "followBy" }, Out::N(*until))],
    };
    if let Some(p) = plan.as_ref().filter(|_| claim_at(l, n).is_some_and(|x| x.step == at)) {
        crate::seen::agreed(c, &p.figures(), || rows(p))?;
    }
    let (mut m, sent) = run.single(d, &act, &o.tag(), "E_SUIT_STEP", Then::Done)?;
    m.extend(o.triple());
    m.extend(sent.state());
    m.push(("claim", Out::N(n + 1)));
    let ended = sent.seen().iter().any(|x| x.log.name == "ClaimEnded");
    if let Some((x, p)) = claim_at(l, n).zip(plan) {
        let told = match p {
            Dispute::Locks { .. } if ended => {
                let rung = ladder::default_rung(l, x.ctype, x.rung).unwrap_or(0);
                Dispute::Ends { rung, executes: ladder::executed(d, l, x, rung) }
            }
            p => p,
        };
        m.extend(rows(&told));
        m.push(crate::seen::told(&told.figures()));
    }
    if !c.flags.sends() {
        m.push(crate::fees::purse_row(&run, d, l, c.party)?);
    }
    crate::evidence::after(&run, f, &mut o, evidence, &sent, Some(n), m)
}

pub fn ends(seen: &[Seen]) -> Vec<Out> {
    let small = |x: &Seen, i: usize| x.log.args.get(i).and_then(|v| v.small().ok());
    seen.iter()
        .filter(|x| x.log.name == "ClaimEnded")
        .map(|x| {
            let got = x.log.args.get(3).and_then(|v| miknah_standard::order::amount(v).ok());
            Out::O(vec![("claim", small(x, 0).map_or(Out::Null, |n| Out::N(n + 1))), ("executed", figure(got)), ("outcome", s(outcome(small(x, 1).unwrap_or(0)))), ("rung", small(x, 2).map_or(Out::Null, Out::N))])
        })
        .collect()
}

pub fn would_end(d: &Deal, l: &Live, x: &Claim) -> Rows {
    let end = tick::ending(d, l, x);
    end.map_or_else(Vec::new, |e| vec![("executed", figure(e.executed)), ("outcome", s(outcome(e.outcome))), ("rung", Out::N(e.rung))])
}

fn advance(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let n = claim_no(f)?;
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let (mut m, sent) = run.single(d, &tick::advance(n), &o.tag(), "E_SUIT_NOT_DUE", Then::Done)?;
    m.extend(o.triple());
    m.push(("claim", Out::N(n + 1)));
    m.extend(sent.state());
    match ends(sent.seen()).into_iter().next() {
        Some(Out::O(row)) => m.extend(row.into_iter().filter(|(k, _)| *k != "claim")),
        _ => m.extend(usize::try_from(n).ok().and_then(|i| l.claims.get(i)).map(|x| would_end(d, l, x)).unwrap_or_default()),
    }
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "claim-file" => file(c, f),
        "claim-show" => show(c, f),
        "claim-pay" => pay(c, f),
        "claim-contest" => dispute(c, f, false),
        "claim-follow" => dispute(c, f, true),
        "claim-advance" => advance(c, f),
        _ => return None,
    })
}
