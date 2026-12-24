use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_scan::{consents, succession};
use miknah_standard::chain::Asked;
use miknah_standard::fund;
use miknah_standard::order::hex_of;
use miknah_store::record::Kind;
use miknah_terms::derive::{offer, Party};
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::{called, Sending};
use crate::shared::Flags;

fn token_of(c: &Ctx, f: &Flags, chain: u64) -> R<String> {
    if let Some(t) = f.one("--token") {
        return Ok(t.to_ascii_lowercase());
    }
    let first = k7::network_of(chain).and_then(|n| n.tokens.first().map(|t| t.address.to_ascii_lowercase()));
    first.or_else(|| miknah_vault::tokens::list(&c.data).into_iter().find(|t| t.chain == chain).map(|t| t.address.to_ascii_lowercase())).ok_or_else(|| Fault::Arg("这条链没有出厂的结算币,要 --token".into()))
}

type Unscanned = Vec<(u64, String)>;

fn in_use(c: &Ctx, asked: &Asked<'_>, token: &str, fund: &str) -> R<(Out, U256, Unscanned)> {
    let chain = asked.net.chain();
    let known: Vec<(u64, String)> = book::all_kept(c)?.into_iter().filter(|k| k.chain == chain).map(|k| (chain, k.instance)).collect();
    let got = crate::contracts::found(c, std::slice::from_ref(asked.net), c.party, &c.keys()?, &known)?;
    let mut unscanned = got.unscanned;
    let mut all: Vec<String> = known.into_iter().map(|(_, at)| at).collect();
    for (_, o) in got.contracts {
        if !all.iter().any(|x| x.eq_ignore_ascii_case(&o.instance)) {
            all.push(o.instance);
        }
    }
    let mut contracts = Vec::new();
    for at in all {
        let o = match book::open_at(c, asked.net.clone(), asked.at, &at) {
            Ok(o) => o,
            Err(e) if matches!(e.token(), book::E_CONTRACT_NONE | "E_CONTRACT_PENDING") => continue,
            Err(e) => {
                unscanned.push((chain, e.token().to_string()));
                continue;
            }
        };
        let (d, l) = (&o.contract.deal, &o.live);
        let mine = d.offer().token.eq_ignore_ascii_case(token) && miknah_standard::consent::fund_now(d, l, c.party).eq_ignore_ascii_case(fund);
        if mine && matches!(l.status.phase, 1 | 2) {
            contracts.push(Out::O(vec![("contractId", s(hex_of(&d.id))), ("instance", s(&d.instance)), ("number", s(book::number_of(chain, &d.instance)))]));
        }
    }
    let promised = promised(c, asked, token, fund, None)?;
    let sum = promised.iter().fold(U256::ZERO, |x, p| miknah_standard::ladder::plus(&x, &p.stake));
    let offers = promised.into_iter().map(|p| Out::O(vec![("amount", s(p.stake.to_dec())), ("expiry", Out::N(p.expiry)), ("id", s(p.id))]));
    Ok((Out::O(vec![("contracts", Out::A(contracts)), ("offers", Out::A(offers.collect()))]), sum, unscanned))
}

pub struct Promised {
    pub id: String,
    pub expiry: u64,
    pub stake: U256,
}

pub fn promised(c: &Ctx, asked: &Asked<'_>, token: &str, fund: &str, but: Option<&str>) -> R<Vec<Promised>> {
    let now = miknah_chain::view::now(asked.net, asked.at)?.0.timestamp;
    let mut out = Vec::new();
    for r in book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })?.into_iter().filter(|r| Some(r.id.as_str()) != but) {
        let p = crate::drafts::payload_of(c, &r)?;
        let t = &p.payload.terms;
        let (from, pick) = match c.party {
            Party::Serving => (t.serving_fund.clone(), None),
            Party::Paying => match crate::offers::stored_receipt(c, &r)? {
                Some(x) => (x.paying_fund, Some(x.pick)),
                None => continue,
            },
        };
        let here = t.chain_id == asked.net.chain() && t.token.eq_ignore_ascii_case(token) && from.eq_ignore_ascii_case(fund);
        if here && !miknah_standard::offered::expired(now, t.expiry) && !asked.taken(&offer(t)?.struct_hash())? {
            let stake = match pick {
                None => crate::offers::staked(asked, t)?,
                Some(n) => crate::offers::stake(asked, t, n, Party::Paying)?,
            };
            out.push(Promised { id: r.id, expiry: t.expiry, stake });
        }
    }
    Ok(out)
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let token = token_of(c, f, chain)?;
    let (who, fund) = (c.who()?, c.fund()?);
    let net = c.net(chain)?;
    let (at, reading) = miknah_chain::view::height(&net)?;
    let asked = Asked { net: &net, at };
    let own = fund.eq_ignore_ascii_case(&who);
    let bound = own || asked.bound(&who, &fund)?;
    let (balance, allowance) = (asked.balance(&token, &fund)?, asked.allowance(&token, &fund)?);
    let least = if balance.cmp_u(&allowance) == core::cmp::Ordering::Less { balance } else { allowance };
    let (used, sum, unscanned) = in_use(c, &asked, &token, &fund)?;
    let mut m = vec![
        ("agreement", s(if reading.single() { "single" } else { "agreed" })),
        ("allowance", s(allowance.to_dec())),
        ("available", s(miknah_standard::ladder::less(&least, &sum).to_dec())),
        ("balance", s(balance.to_dec())),
        ("bound", Out::B(bound)),
        ("chainId", Out::N(chain)),
        ("exposed", crate::offers::exposed(c, &net, at)?),
        ("fund", s(fund)),
        ("inUse", used),
        ("own", Out::B(own)),
        ("token", s(token)),
    ];
    m.extend(not_scanned(&unscanned));
    Ok(ok(m))
}

fn not_scanned(rows: &[(u64, String)]) -> crate::fault::Rows {
    if rows.is_empty() { Vec::new() } else { vec![("unscanned", crate::contracts::unscanned_row(rows))] }
}

fn bind(c: &Ctx) -> R<Out> {
    let (who, fund) = (c.who()?, c.fund()?);
    if fund.eq_ignore_ascii_case(&who) {
        return Err(Fault::down("A1", "E_FUND_OWN", "金库就是本席的钥,无须绑定"));
    }
    let chain = c.chain()?;
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let bound = Asked { net: &net, at }.bound(&who, &fund)?;
    Ok(ok(binding(chain, &who, &fund, bound)?))
}

fn binding(chain: u64, who: &str, fund: &str, bound: bool) -> R<crate::fault::Rows> {
    let deed = fund::binding(who)?;
    let to = hex_of(&deed.to);
    Ok(vec![("bound", Out::B(bound)), ("call", called(&to, &deed.data)), ("chainId", Out::N(chain)), ("fund", s(fund)), ("qr", s(format!("ethereum:{to}@{chain}/acceptFunding?address={who}")))])
}

fn allow(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let run = Sending::on(c, chain)?;
    let token = f.need("--token")?.to_ascii_lowercase();
    let want = f.amount(|| c.decimals(chain, &token))?.ok_or_else(|| Fault::Arg("要 --amount 或 --amount-text".into()))?;
    let fund = c.fund()?;
    let asked = Asked { net: &run.net, at: run.at()? };
    let was = asked.allowance(&token, &fund)?;
    let (used, _, unscanned) = in_use(c, &asked, &token, &fund)?;
    let steps = fund::steps(&run.net, &token, &fund, &want, asked.at)?;
    let mut m = vec![("action", s("approve")), ("allowance", s(want.to_dec())), ("chainId", Out::N(chain)), ("fund", s(&fund)), ("inUse", used), ("token", s(&token)), ("was", s(was.to_dec()))];
    m.extend(not_scanned(&unscanned));
    let calls = || Out::A(steps.iter().map(|d| called(&token, &d.data)).collect());
    if !fund.eq_ignore_ascii_case(&run.who) {
        m.push(("call", calls()));
        if c.flags.sends() {
            return Err(Fault::named("E_FUND_NOT_YOURS", format!("金库 {fund} 不是本席的钥,请由它自己的钱包发送")).with(m));
        }
        m.extend([("sent", Out::B(false)), ("why", s("E_FUND_NOT_YOURS"))]);
        return Ok(ok(m));
    }
    if !c.flags.sends() {
        m.extend([("calls", calls()), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    if want == was {
        m.extend([("already", Out::B(true)), ("sent", Out::B(false))]);
        return Ok(ok(m));
    }
    let mut last = None;
    for (i, d) in steps.iter().enumerate() {
        last = Some(if i + 1 < steps.len() { run.step(d, &[])? } else { run.deed(d, "approve", &[])? });
    }
    m.push(("sent", Out::B(true)));
    m.extend(last.map(|o| o.rows()).unwrap_or_default());
    m.push(("txs", run.txs()));
    Ok(ok(m))
}

fn history(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let me = c.who()?;
    let who = f.one("--who").map_or_else(|| me.clone(), str::to_ascii_lowercase);
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let keys = if who == me { c.keys()? } else { vec![who.clone()] };
    let (mut cases, mut unscanned) = (Vec::new(), Vec::new());
    for party in [Party::Serving, Party::Paying] {
        let mut got = crate::contracts::found(c, std::slice::from_ref(&net), party, &keys, &[])?;
        unscanned.append(&mut got.unscanned);
        for (_, o) in got.contracts {
            cases.push((o.block, Out::O(vec![("block", Out::N(o.block)), ("contractId", s(hex_of(&o.contract_id))), ("instance", s(&o.instance)), ("number", s(book::number_of(chain, &o.instance))), ("seat", s(party.name())), ("tx", s(&o.tx))])));
        }
    }
    cases.sort_by_key(|(b, _)| *b);
    let held = crate::fault::present(miknah_vault::store::read_consents(&c.data, &me))?.unwrap_or_default();
    let w = consents::watch(c.chain_home()?, &net, &keys, &held, &[], net.standard_from(), at)?;
    let read = Out::O(vec![("index", Out::B(w.read_whole[0])), ("nodes", Out::B(w.read_whole[1]))]);
    let mut said = Vec::new();
    for x in &w.rows {
        let digest = hex_of(&x.digest);
        let own = held.find(chain, &digest);
        said.push(Out::O(vec![("block", Out::N(x.block)), ("digest", s(&digest)), ("key", s(&x.key)), ("local", Out::B(own.is_some_and(|o| o.own))), ("tx", s(&x.tx))]));
    }
    let lines = succession::lines(&net, &keys, at)?;
    let mut line: Vec<(u64, Out)> = lines.declarations.iter().map(|d| (d.block_number, Out::O(vec![("block", Out::N(d.block_number)), ("key", s(&d.emitter)), ("kind", s("Declared")), ("to", s(&d.to))]))).collect();
    line.extend(lines.accessions.iter().map(|a| (a.block_number, Out::O(vec![("block", Out::N(a.block_number)), ("key", s(&a.emitter)), ("kind", s("Acceded")), ("to", s(&a.holder))]))));
    line.sort_by_key(|(b, _)| *b);
    let rows = |v: Vec<(u64, Out)>| Out::A(v.into_iter().map(|(_, o)| o).collect());
    let mut m = vec![("chainId", Out::N(chain)), ("history", Out::O(vec![("cases", rows(cases)), ("consents", Out::A(said)), ("keys", rows(line))])), ("sources", read), ("who", s(who))];
    m.extend(not_scanned(&unscanned));
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "fund-show" => show(c, f),
        "fund-bind" => bind(c),
        "fund-allow" => allow(c, f),
        "history" => history(c, f),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outside_fund_is_told_the_one_call_its_own_wallet_makes() {
        let (key, fund) = (format!("0x{}", "11".repeat(20)), format!("0x{}", "22".repeat(20)));
        let m = Out::O(binding(8453, &key, &fund, false).expect("a call"));
        let text = String::from_utf8(miknah_literals::json::write(&m)).expect("utf-8");
        let to = k7::LOGIC.to_ascii_lowercase();
        assert!(text.contains(&format!("ethereum:{to}@8453/acceptFunding?address={key}")), "{text}");
        assert!(text.contains(&format!("{}{}", "0".repeat(24), "11".repeat(20))) && text.contains(&format!("\"to\":\"{to}\"")), "victim: one whose fund binds itself to another key: {text}");
        assert!(text.contains("\"bound\":false"));
    }
}
