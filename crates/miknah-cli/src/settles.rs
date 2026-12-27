use miknah_file::texts::{self, Text};
use miknah_link::compose as link;
use miknah_link::transport::encode;
use miknah_literals::json::Out;
use miknah_literals::literals as lit;
use miknah_standard::chain::{Asked, Live};
use miknah_standard::consent::{act_digest, fund_now, payout_now};
use miknah_standard::gate::Act;
use miknah_standard::order::{bytes_of, hex_of, Deal};
use miknah_standard::{ladder, named};
use miknah_term::end;
use miknah_store::record::Kind;
use miknah_terms::derive::{Action, Party};
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::offers::Digest;
use crate::send::{Sending, Sent, Then};
use crate::shared::Flags;

const DAY: u64 = 86_400;

impl From<named::Told> for Fault {
    fn from(t: named::Told) -> Fault {
        Fault::Down { layer: "A1", token: t.name.to_string(), why: t.why, index: t.index }
    }
}

fn site(o: &Opening) -> link::Site {
    link::Site::of_contract(o.contract.chain, &o.contract.deal.id)
}

fn keep_text(c: &Ctx, o: &Opening, id: &str, part: &str, text: &str) -> R<()> {
    let id = format!("{}-{id}", book::contract_record(o.contract.chain, &o.contract.instance));
    book::put(c, Kind::Claim, &id, &[], &[(part.to_string(), text.as_bytes().to_vec())])?;
    Ok(())
}

fn consent_looked(c: &Ctx, f: &Flags, o: &Opening, digest: [u8; 32], then: Digest) -> R<Rows> {
    if f.one("--by").is_none() {
        return Ok(Vec::new());
    }
    crate::offers::consent_looked(&Sending::on(c, o.contract.chain)?, &o.contract.deal, digest, then)
}

fn sig_or_consent(c: &Ctx, f: &Flags, o: &Opening, digest: [u8; 32], id: &str, m: &mut Rows) -> R<(String, Option<Fault>)> {
    if f.one("--by").is_some() {
        let run = Sending::on(c, o.contract.chain)?;
        let doc = format!("{}-{id}", book::contract_record(o.contract.chain, &o.contract.instance));
        let before = c.sent.borrow().len();
        let told = crate::offers::consented(c, &run, &o.contract.deal, digest, (Kind::Claim, &doc), m);
        m.push(("txs", run.txs()));
        return match told {
            Err(e) if c.sent.borrow().len() == before => Err(e),
            told => Ok((String::new(), told.err())),
        };
    }
    let sig = c.agrees(&digest)?;
    m.push(("sig", s(&sig)));
    Ok((sig, None))
}

fn settle_offer(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    crate::contracts::need_begun(&o.live)?;
    let n = f.place("--claim")?.ok_or_else(|| Fault::Arg("要 --claim".into()))?;
    let claim = named::claim(&o.live, n).map_err(Fault::from)?.clone();
    let token = o.contract.deal.offer().token.clone();
    let amount = f.amount(|| c.decimals(o.contract.chain, &token))?.ok_or_else(|| Fault::Arg("要 --amount 或 --amount-text".into()))?;
    if amount.cmp_u(&claim.demand) == core::cmp::Ordering::Greater {
        return Err(Fault::Arg(format!("和解数额至多请求额 {}", claim.demand.to_dec())));
    }
    let expiry = match (f.int("--expiry")?, f.int("--valid-days")?) {
        (Some(e), _) => e,
        (None, Some(d)) if (1..=7).contains(&d) => o.live.now.timestamp.saturating_add(d * DAY),
        _ => return Err(Fault::Arg("--valid-days 取 1 至 7".into())),
    };
    if expiry <= o.live.now.timestamp {
        return Err(Fault::down("A1", "E_SETTLE_EXPIRED", "有效期已经过了"));
    }
    let digest = act_digest(&o.contract.deal, &Action::Settle { claim: n, amount, expiry });
    let executable = ladder::settled_at(&o.contract.deal, &o.live, &claim, &amount);
    let mut m = o.triple();
    m.extend([("amount", s(amount.to_dec())), ("claim", Out::N(n + 1)), ("digest", s(hex_of(&digest))), ("executable", executable.map_or(Out::Null, |x| s(x.to_dec()))), ("expiry", Out::N(expiry))]);
    if !c.flags.sends() {
        m.extend([("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        m.extend(consent_looked(c, f, &o, digest, if f.one("--expiry").is_some() { Digest::Same } else { Digest::Anew })?);
        return Ok(ok(m));
    }
    let (sig, lost) = sig_or_consent(c, f, &o, digest, &format!("c{n}"), &mut m)?;
    let bytes = link::settle_bytes(&site(&o), c.party, n, &amount, expiry, &sig, o.live.current(c.party))?;
    let text = encode(lit::PREFIX_SETTLE, &bytes);
    keep_text(c, &o, &format!("c{n}"), book::SETTLE_OFFER, &text)?;
    m.extend([("sent", Out::B(true)), ("text", s(text))]);
    lost.map_or_else(|| Ok(ok(m.clone())), |e| Err(e.with(m.clone())))
}

fn read(f: &Flags, flag: &str) -> R<Text> {
    Ok(texts::read(&crate::loose::text_of(f.need(flag)?)?)?)
}

fn from_other(c: &Ctx, by: Party) -> R<()> {
    if by == c.party { Err(Fault::named("E_TEXT_OWN", "这是本方发出的要约,请交给对方")) } else { Ok(()) }
}

fn here(o: &Opening, chain: u64, instance: &str) -> R<()> {
    if chain == o.contract.chain && instance.eq_ignore_ascii_case(&o.contract.instance) {
        return Ok(());
    }
    Err(Fault::Arg(format!("这段文字是另一份合同的:{}", book::number_of(chain, instance))))
}

fn slots(c: &Ctx, other: &str) -> R<(Vec<u8>, Vec<u8>)> {
    let theirs = if other.is_empty() { Vec::new() } else { bytes_of("签名", other)? };
    Ok(if c.party == Party::Serving { (Vec::new(), theirs) } else { (theirs, Vec::new()) })
}

fn settle(c: &Ctx, f: &Flags) -> R<Out> {
    let Text::Settle(x) = read(f, "--settle")? else { return Err(Fault::named("E_TEXT_KIND", "这不是和解要约")) };
    from_other(c, x.by)?;
    let o = book::asked(c)?;
    here(&o, x.chain_id, &x.instance)?;
    let (serving, paying) = slots(c, &x.sig)?;
    let run = Sending::on(c, o.contract.chain)?;
    let executable = usize::try_from(x.claim).ok().and_then(|i| o.live.claims.get(i)).and_then(|k| ladder::settled_at(&o.contract.deal, &o.live, k, &x.amount));
    let act = Act::Settle { claim: x.claim, amount: x.amount, expiry: x.expiry, serving, paying };
    let (mut m, _) = run.single(&o.contract.deal, &act, &o.tag(), "E_SUIT_ENDED", Then::Done)?;
    m.extend(o.triple());
    m.extend([("amount", s(x.amount.to_dec())), ("claim", Out::N(x.claim + 1)), ("executable", executable.map_or(Out::Null, |x| s(x.to_dec()))), ("expiry", Out::N(x.expiry))]);
    Ok(ok(m))
}

pub fn owed(asked: &Asked<'_>, d: &Deal, l: &Live) -> R<ladder::Owed> {
    let (pf, sf, sp) = (fund_now(d, l, Party::Paying), fund_now(d, l, Party::Serving), payout_now(d, l));
    let apart = |who: &str, others: &[&str]| if others.iter().any(|x| x.eq_ignore_ascii_case(who)) { Ok(U256::ZERO) } else { asked.owed(d, who) };
    Ok(ladder::Owed { paying_fund: asked.owed(d, pf)?, serving_fund: apart(sf, &[pf])?, serving_payout: apart(sp, &[pf, sf])? })
}

fn returned(o: &Opening, closes: &[u64]) -> R<(Rows, miknah_term::seen::Figures)> {
    let b = crate::standing::back(&o.net, o.at, &o.contract.deal, &o.live)?;
    let f = b.figures(closes);
    let to = &b.to;
    let rows = vec![
        ("abandons", Out::A(closes.iter().map(|i| Out::N(i + 1)).collect())),
        ("paying", s(b.paying().to_dec())),
        ("serving", s(b.serving().to_dec())),
        ("to", Out::O(vec![("payingFund", s(to.paying_fund.to_dec())), ("servingFund", s(to.serving_fund.to_dec())), ("servingPayout", s(to.serving_payout.to_dec()))])),
        crate::seen::told(&f),
    ];
    Ok((rows, f))
}

fn release_offer(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    crate::contracts::need_begun(&o.live)?;
    end::may_offer(&o.live, c.party)?;
    let digest = act_digest(&o.contract.deal, &Action::Release);
    let (back, figures) = returned(&o, &end::abandoned(&o.live, crate::seam::other(c.party)))?;
    crate::seen::agreed(c, &figures, || back.clone())?;
    let mut m = o.triple();
    m.extend(back);
    m.push(("digest", s(hex_of(&digest))));
    if !c.flags.sends() {
        m.extend([("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        m.extend(consent_looked(c, f, &o, digest, Digest::Same)?);
        return Ok(ok(m));
    }
    let (sig, lost) = sig_or_consent(c, f, &o, digest, "release", &mut m)?;
    let bytes = link::release_bytes(&site(&o), c.party, &sig, o.live.current(c.party))?;
    let text = encode(lit::PREFIX_RELEASE, &bytes);
    keep_text(c, &o, "release", book::RELEASE_OFFER, &text)?;
    m.extend([("sent", Out::B(true)), ("text", s(text))]);
    lost.map_or_else(|| Ok(ok(m.clone())), |e| Err(e.with(m.clone())))
}

fn release(c: &Ctx, f: &Flags) -> R<Out> {
    let given = match f.one("--release") {
        None => None,
        Some(_) => {
            let Text::Release(x) = read(f, "--release")? else { return Err(Fault::named("E_TEXT_KIND", "这不是放行要约")) };
            from_other(c, x.by)?;
            Some(x)
        }
    };
    let o = book::asked(c)?;
    if let Some(x) = &given {
        here(&o, x.chain_id, &x.instance)?;
    }
    let (serving, paying) = slots(c, given.as_ref().map_or("", |x| x.sig.as_str()))?;
    let run = Sending::on(c, o.contract.chain)?;
    let due = end::due(&o.live);
    let closes = if due { Vec::new() } else { end::abandoned(&o.live, c.party) };
    let (back, figures) = returned(&o, &closes)?;
    crate::seen::agreed(c, &figures, || back.clone())?;
    let (mut m, sent) = run.single(&o.contract.deal, &end::release(serving, paying), &o.tag(), "E_RELEASE_NOT_YET", Then::Done)?;
    m.extend(o.triple());
    m.extend(back);
    m.push(("due", Out::B(due)));
    if matches!(sent, Sent::Landed(_)) {
        let left = run.at().and_then(|at| owed(&Asked { net: &run.net, at }, &o.contract.deal, &o.live));
        let left = left.map(|x| ladder::plus(&ladder::plus(&x.paying_fund, &x.serving_fund), &x.serving_payout));
        if let Some(left) = left.ok().filter(|x| !x.is_zero()) {
            m.push(("owed", s(left.to_dec())));
        }
    }
    Ok(ok(m))
}

fn terminate(c: &Ctx, _f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let (d, l) = (&o.contract.deal, &o.live);
    let said = |n: &end::Notice| vec![("last", Out::N(n.last + 1)), ("notice", Out::N(n.periods)), ("releaseFrom", Out::N(n.returnable)), ("stops", Out::N(n.stops)), crate::seen::told(&n.figures())];
    let before = end::notice(d, l);
    crate::seen::agreed(c, &before.figures(), || said(&before))?;
    let (mut m, sent) = run.single(d, &end::terminate(c.party), &o.tag(), "E_NOTICE_GIVEN", Then::Done)?;
    let after = match sent {
        Sent::Landed(_) => run.at().ok().and_then(|at| miknah_standard::chain::live(&run.net, d, at).ok()).map(|l| end::notice(d, &l)),
        Sent::No | Sent::Out(_) => None,
    };
    m.extend(o.triple());
    m.extend(said(&after.unwrap_or(before)));
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "settle-offer" => settle_offer(c, f),
        "settle" => settle(c, f),
        "release-offer" => release_offer(c, f),
        "release" => release(c, f),
        "terminate" => terminate(c, f),
        _ => return None,
    })
}
