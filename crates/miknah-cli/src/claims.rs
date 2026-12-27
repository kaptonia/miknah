use miknah_literals::json::Out;
use miknah_standard::chain::{Claim, Live};
use miknah_standard::gate::{Act, Filing};
use miknah_standard::order::Deal;
use miknah_standard::run::Seen;
use miknah_standard::{ladder, named, periods, state};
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

fn filings(f: &Flags) -> R<Vec<Filing>> {
    let bad = || Fault::Arg("--type 的形是 类型=阶,类型从 1 起,阶从 0 起而第 0 阶不收".into());
    f.many("--type")
        .iter()
        .map(|x| {
            let (t, r) = x.split_once('=').ok_or_else(bad)?;
            let (t, r): (u64, u64) = (t.parse().map_err(|_| bad())?, r.parse().map_err(|_| bad())?);
            if t == 0 || r == 0 { Err(bad()) } else { Ok(Filing { claim_type: t - 1, rung: r, sig: Vec::new() }) }
        })
        .collect()
}

fn filed_in(seen: &[Seen]) -> Vec<(u64, u64, U256)> {
    seen.iter().filter(|x| x.log.name == "ClaimFiled").filter_map(|x| Some((x.log.args.first()?.small().ok()?, x.log.args.get(1)?.small().ok()?, miknah_standard::order::amount(x.log.args.get(3)?).ok()?))).collect()
}

fn file(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let asked = filings(f)?;
    let evidence = crate::evidence::from_dir(c, f, &mut o)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let act = Act::FileClaim { filings: asked.clone() };
    let run = Sending::on(c, o.contract.chain)?;
    let lost = crate::amends::unregistered(c, &o)?;
    let (mut m, sent) = run.single(d, &act, &o.tag(), "E_SUIT_TYPE_USED", Then::Done)?;
    m.extend(sent.state());
    let landed = filed_in(sent.seen());
    let after = match &sent {
        Sent::Landed(_) => miknah_standard::chain::live(&run.net, d, run.at()?)?,
        Sent::No | Sent::Out(_) => ladder::landing(d, l, true).live,
    };
    let answers_by = |n: Option<u64>| n.and_then(|n| after.claims.get(usize::try_from(n).ok()?)).map_or(l.now.timestamp.saturating_add(d.offer().response_window), |c| c.respond_by);
    let claims = asked.iter().map(|x| {
        let there = landed.iter().find(|(_, t, _)| *t == x.claim_type);
        let demand = there.map(|(_, _, a)| *a).or_else(|| ladder::demand(d, l, x.claim_type, x.rung));
        let default = ladder::default_rung(l, x.claim_type, x.rung);
        let fee = demand.and_then(|a| ladder::lock(d, l, c.party.number(), &a)).map(|k| k.fee);
        Out::O(vec![
            ("claim", there.map_or(Out::Null, |(n, _, _)| Out::N(n + 1))),
            ("default", default.map_or(Out::Null, Out::N)),
            ("demand", figure(demand)),
            ("fee", figure(fee)),
            ("respondBy", Out::N(answers_by(there.map(|(n, _, _)| *n)))),
            ("rung", Out::N(x.rung)),
            ("type", Out::N(x.claim_type + 1)),
        ])
    });
    m.push(("claims", Out::A(claims.collect())));
    m.push(("lost", Out::A(lost.into_iter().map(Out::N).collect())));
    m.push(("stops", Out::O(vec![("at", Out::N(after.status.t_stop)), ("lastPeriod", Out::N(after.status.last_period + 1))])));
    m.extend(o.triple());
    crate::evidence::then_commit(&run, &o, evidence, m)
}

fn claim_no(f: &Flags) -> R<u64> {
    f.place("--claim")?.ok_or_else(|| Fault::Arg("要 --claim".into()))
}

fn pay(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let n = claim_no(f)?;
    let run = Sending::on(c, o.contract.chain)?;
    let mut paid = Vec::new();
    if let Some(claim) = usize::try_from(n).ok().and_then(|i| o.live.claims.get(i)).filter(|x| x.step == 1).cloned() {
        if named::periods_first(&o.contract.deal, &o.live, &claim) {
            if !f.on("--pay-periods") {
                return Err(Fault::down("A1", "E_SUIT_PERIODS_FIRST", "请先付足未付各期,再付清该项索赔;给 --pay-periods true 一并办"));
            }
            let first = periods::next_payable(&o.contract.deal, &o.live);
            for p in first..=o.live.status.last_period {
                if c.flags.sends() {
                    crate::bench::one_period(&run, &o, p, Then::More)?;
                }
                paid.push(Out::N(p + 1));
            }
            if c.flags.sends() {
                o = book::open_at(c, run.net.clone(), run.at()?, &o.contract.instance.clone())?;
            } else {
                let first = run.preview(&o.contract.deal, &miknah_term::pay::pay(first))?;
                let approvals = first.iter().find_map(|(k, v)| if let (&"approvals", Out::A(a)) = (k, v) { Some(a.len()) } else { None }).unwrap_or(0);
                let many = [(miknah_standard::gate::Name::Pay, paid.len()), (miknah_standard::gate::Name::RespondPay, 1)];
                let mut m = o.triple();
                m.push(crate::fees::network(&run, crate::fees::several(&run, &many, approvals * paid.len()), run.at()?));
                m.extend([("action", s("respondPay")), ("claim", Out::N(n + 1)), ("periods", Out::A(paid)), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
                return Ok(ok(m));
            }
        }
    }
    let amount = usize::try_from(n).ok().and_then(|i| o.live.claims.get(i)).and_then(|x| ladder::pay_now(&o.contract.deal, &o.live, x));
    let (mut m, _) = run.single(&o.contract.deal, &Act::RespondPay { claim: n, sig: Vec::new() }, &o.tag(), "E_SUIT_STEP", Then::Done)?;
    m.extend(o.triple());
    m.extend([("amount", figure(amount)), ("claim", Out::N(n + 1))]);
    if !paid.is_empty() {
        m.push(("periods", Out::A(paid)));
    }
    Ok(ok(m))
}

fn dispute(c: &Ctx, f: &Flags, follow: bool) -> R<Out> {
    let mut o = book::asked(c)?;
    let n = claim_no(f)?;
    let evidence = crate::evidence::from_dir(c, f, &mut o)?;
    let act = if follow { Act::FollowUp { claim: n, sig: Vec::new() } } else { Act::Contest { claim: n, sig: Vec::new() } };
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let claim = usize::try_from(n).ok().and_then(|i| l.claims.get(i));
    let (mut m, sent) = run.single(d, &act, &o.tag(), "E_SUIT_STEP", Then::Done)?;
    m.extend(o.triple());
    m.extend(sent.state());
    m.push(("claim", Out::N(n + 1)));
    let ended = sent.seen().iter().find(|x| x.log.name == "ClaimEnded");
    if let Some(x) = claim {
        if l.status.no_judge || ended.is_some() {
            let r = ladder::default_rung(l, x.ctype, x.rung);
            m.push(("default", Out::O(vec![("executes", figure(r.and_then(|r| ladder::executed(d, l, x, r)))), ("rung", r.map_or(Out::Null, Out::N))])));
        } else if let Some(k) = ladder::lock(d, l, c.party.number(), &x.demand) {
            m.extend([("fromFund", s(k.from_fund.to_dec())), ("fromRow", s(k.from_row.to_dec())), ("lock", s(k.fee.to_dec()))]);
            m.push(if follow { ("ruleBy", Out::N(l.now.timestamp.saturating_add(d.quote.ruling_window))) } else { ("followBy", Out::N(l.now.timestamp.saturating_add(d.offer().follow_up_window))) });
        }
    }
    crate::evidence::then_commit(&run, &o, evidence, m)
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
    let end = ladder::ending(d, l, x);
    end.map_or_else(Vec::new, |e| vec![("executed", figure(e.executed)), ("outcome", s(outcome(e.outcome))), ("rung", Out::N(e.rung))])
}

fn advance(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let n = claim_no(f)?;
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let (mut m, sent) = run.single(d, &Act::AdvanceClaim { claim: n }, &o.tag(), "E_SUIT_NOT_DUE", Then::Done)?;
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
