use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_standard::chain::Asked as At;
use miknah_standard::present::{self, Part};
use miknah_store::record::Kind;
use miknah_terms::derive::{offer, Party};
use miknah_vault::chains::{self as cs, Left};
use miknah_vault::settings::Settings;
use miknah_vault::store;

use crate::answer::{ok, s};
use crate::deskops::chain::{self as ops, Checked, Sheet};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{called, One, Sending};
use crate::shared::Flags;

fn home(c: &Ctx) -> R<Settings> {
    Ok(store::home_settings(&c.data, &c.who()?)?.unwrap_or_default())
}

fn sheet(f: &Flags) -> R<Vec<String>> {
    let list = |k: &str| ops::nodes_in(&f.many(k).join("\n"));
    ops::cells_of(&Sheet { preset: f.one("--preset"), kind: f.one("--chain-kind"), chain: f.int("--chain")?, label: f.one("--label"), from: f.int("--from-block")?, nodes: list("--nodes"), token: f.one("--token"), coins: list("--coins") })
}

fn asked(f: &Flags) -> R<(cs::Asked, Option<u64>)> {
    let cells = sheet(f)?;
    let wallet = cs::sheet_kind(&cells) == cs::Kind::Wallet;
    let no = |r: cs::Refused| ops::refused(&r, wallet);
    Ok((cs::asked_of(&cells).map_err(no)?, cs::from_typed(&cells).map_err(no)?))
}

fn judged(c: &Ctx, asked: &cs::Asked, from: Option<u64>) -> Checked {
    ops::check(asked, from, &|one| c.net_beside(one))
}

fn check(c: &Ctx, f: &Flags) -> R<Out> {
    let (a, from) = asked(f)?;
    let got = judged(c, &a, from);
    let mut m = got.rows();
    m.push(("added", Out::B(false)));
    match got.stop() {
        Some(stop) => Err(stop.with(m)),
        None => Ok(ok(m)),
    }
}

pub fn may_add(home: &Settings, chain: u64) -> R<()> {
    cs::may_add(home, chain).map_err(|r| ops::refused(&r, false))
}

fn add(c: &Ctx, f: &Flags) -> R<Out> {
    let (a, from) = asked(f)?;
    let chain = a.chain.chain_id;
    may_add(&home(c)?, chain)?;
    let mut got = judged(c, &a, from);
    let mut more: Rows = Vec::new();
    if f.on("--deploy") && got.unread.is_none() && !got.missing().is_empty() {
        if !got.deployable() {
            return Err(got.failed().with(refusal_rows(&got)));
        }
        let run = Sending { c, net: c.net_beside(ops::wired(&a))?, who: c.who()? };
        let parts = got.missing();
        if !c.flags.sends() {
            let calls = parts.iter().map(|p| Ok(called(k7::PUBLIC_DEPLOYER, &present::deploy(p, present::initcode(p))?.data))).collect::<R<Vec<_>>>()?;
            let mut m = got.rows();
            m.extend([("action", s(DEPLOY)), ("added", Out::B(false)), ("calls", Out::A(calls)), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
            m.extend(cost(&run, &parts).map(|wei| ("most", s(wei.to_string()))));
            return Ok(ok(m));
        }
        let (done, stopped) = deploy(&run, &parts);
        more.extend([("action", s(DEPLOY)), ("deployed", Out::A(done.iter().map(|(p, one)| deployed(p, one)).collect())), ("txs", run.txs())]);
        if let Some((name, e)) = stopped {
            let mut m = refusal_rows(&judged(c, &a, from));
            m.extend(more);
            return Ok(crate::answer::undone(&[(name.to_string(), e)], m));
        }
        let first = done.iter().filter_map(|(_, one)| one.block).min().filter(|_| done.len() == present::five().len());
        more.push(("sent", Out::B(true)));
        got = judged(c, &a, from.or(first));
        got.found |= from.is_none() && first.is_some();
    }
    if let Some(stop) = got.stop() {
        return Err(stop.with(refusal_rows(&got)).with(more));
    }
    if !got.passed() {
        return Err(got.failed().with(refusal_rows(&got)).with(more));
    }
    let who = c.who()?;
    let mut laid = false;
    store::change_home(&c.data, &who, |h| laid = got.lay(h))?;
    if !laid {
        return Err(Fault::down("desk", ops::E_NETWORK_LISTED, chain.to_string()));
    }
    crate::deskops::tokens::put(&c.data, got.coins())?;
    miknah_vault::chainx::forget_serving();
    let mut m = got.rows();
    m.retain(|(k, _)| *k != "logIndexes");
    let kept = home(c)?;
    m.push(("logIndexes", ops::said_all(&kept.chain(chain).map(|c| c.log_indexes.clone()).unwrap_or_default())));
    m.push(("added", Out::B(true)));
    m.extend(more);
    Ok(ok(m))
}

pub const DEPLOY: &str = "deployPart";

fn refusal_rows(got: &Checked) -> Rows {
    let mut m = got.rows();
    m.push(("added", Out::B(false)));
    m
}

fn deployed(p: &Part, one: &One) -> Out {
    Out::O(vec![("address", s(p.address)), ("block", one.block.map_or(Out::Null, Out::N)), ("name", s(p.name)), ("tx", s(&one.tx))])
}

fn cost(run: &Sending<'_>, parts: &[Part]) -> Option<u128> {
    let from = miknah_standard::order::addr_of("发送者", &run.who).ok()?;
    let at = run.at().ok()?;
    parts.iter().try_fold(0u128, |all, p| {
        let deed = present::deploy(p, present::initcode(p)).ok()?;
        Some(all + miknah_chain::send::price(&run.net, &from, &deed, at).ok()?.fees.cap_wei())
    })
}

fn deploy(run: &Sending<'_>, parts: &[Part]) -> (Vec<(Part, One)>, Option<(&'static str, Fault)>) {
    let mut done = Vec::new();
    for p in parts.iter() {
        let one = || -> R<One> {
            let deed = present::deploy(p, present::initcode(p))?;
            let one = run.landed(&deed, DEPLOY, &[("part".to_string(), p.name.to_string())])?;
            let at = crate::contracts::past_block(&run.net, one.block.unwrap_or(1).saturating_sub(1))?;
            match present::part_stands(&run.net, p, at)? {
                present::Stands::Yes => Ok(one),
                other => Err(Fault::down("A1", ops::E_CONTRACT_CHECK, format!("{} {other:?}", p.name))),
            }
        };
        match one() {
            Ok(x) => done.push((*p, x)),
            Err(e) => return (done, Some((p.name, e))),
        }
    }
    (done, None)
}

pub fn left_on(c: &Ctx, chain: u64) -> Left {
    let rotating = c.who().is_ok_and(|me| cs::rotating_on(&c.data, &me, chain));
    match counted(c, chain) {
        Ok((contracts, offers, owed, former)) => Left { contracts, offers, owed: Some(owed), former, rotating },
        Err(_) => Left { contracts: 0, offers: 0, owed: None, former: false, rotating },
    }
}

fn counted(c: &Ctx, chain: u64) -> R<(usize, usize, bool, bool)> {
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let got = crate::contracts::owned_on(c, &net)?;
    let every_node_answered = net.places() < miknah_chain::view::ENOUGH && got.not_found.contains(&chain);
    if let Some((_, why)) = got.unscanned.into_iter().next().filter(|_| !every_node_answered) {
        return Err(Fault::down("A3", why, chain.to_string()));
    }
    let asked = At { net: &net, at };
    let (mut live, mut owed) = (0, false);
    for x in got.rows {
        let o = match crate::book::open_at(c, net.clone(), at, &x.instance) {
            Ok(o) => o,
            Err(e) if e.token() == "E_CONTRACT_PENDING" => {
                live += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        if matches!(o.live.status.phase, 1 | 2) {
            live += 1;
            continue;
        }
        owed |= owing(c, &asked, &o)?;
    }
    Ok((live, open_offers(c, &asked)?, owed, crate::rotate::list::left_behind(c, &asked)?))
}

fn owing(c: &Ctx, asked: &At<'_>, o: &crate::book::Opening) -> R<bool> {
    let (d, l) = (&o.contract.deal, &o.live);
    let mut whom = vec![c.who()?, miknah_standard::consent::fund_now(d, l, c.party).to_string()];
    if c.party == Party::Serving {
        whom.push(miknah_standard::consent::payout_now(d, l).to_string());
    }
    for w in whom {
        if !asked.owed(d, &w)?.is_zero() || !asked.account_of(d, &w, &d.offer().token)?.1.is_zero() {
            return Ok(true);
        }
    }
    Ok(false)
}

fn open_offers(c: &Ctx, asked: &At<'_>) -> R<usize> {
    let now = miknah_chain::view::now(asked.net, asked.at)?.0.timestamp;
    let mut n = 0;
    for r in crate::book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })? {
        let p = crate::drafts::payload_of(c, &r)?;
        let t = &p.payload.terms;
        if t.chain_id == asked.net.chain() && !miknah_standard::offered::expired(now, t.expiry) && !asked.taken(&offer(t)?.struct_hash())? {
            n += 1;
        }
    }
    Ok(n)
}

fn removable(c: &Ctx, home: &Settings, chain: u64) -> R<Result<(), cs::Kept>> {
    let here = cs::here_on(&c.data, &c.who()?, chain);
    match cs::removable(home, chain, here, None) {
        Err(cs::Kept::Unread) => Ok(cs::removable(home, chain, here, Some(left_on(c, chain)))),
        other => Ok(other),
    }
}

fn list(c: &Ctx) -> R<Out> {
    let h = home(c)?;
    let ids = c.asked_chain.map_or_else(|| cs::all_chains(&h), |x| vec![x]);
    if let Some(x) = c.asked_chain.filter(|x| h.chain(*x).is_none()) {
        return Err(Fault::named(crate::home::E_CHAIN_NOT_ADDED, x.to_string()));
    }
    let rows = ids.into_iter().map(|x| Ok(ops::list_row(&h, x, Some(removable(c, &h, x)?)))).collect::<R<Vec<_>>>()?;
    Ok(ok(vec![("chains", Out::A(rows))]))
}

fn need_chain(c: &Ctx) -> R<u64> {
    c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))
}

fn remove(c: &Ctx) -> R<Out> {
    let chain = need_chain(c)?;
    let h = home(c)?;
    removable(c, &h, chain)?.map_err(|k| ops::kept(chain, k))?;
    let who = c.who()?;
    let mut services = Vec::new();
    store::change_home(&c.data, &who, |h| services = cs::take_out(h, chain))?;
    crate::deskops::tokens::drop_chain(&c.data, chain)?;
    miknah_vault::chainx::forget_serving();
    services.iter().try_for_each(|x| forget_rest_key(x))?;
    Ok(ok(vec![("chainId", Out::N(chain)), ("removed", Out::B(true))]))
}

fn forget_rest_key(service: &str) -> R<()> {
    let reads = |at: std::path::PathBuf| {
        let kept = Settings::read(&miknah_vault::home::Home::bare(at));
        kept.map_or(true, |s| s.chains.iter().flat_map(|c| &c.rest).any(|b| miknah_chain::rest::service_key(b).is_some_and(|k| k == service)))
    };
    if miknah_vault::local::homes()?.into_iter().any(|(_, at)| reads(at)) {
        return Ok(());
    }
    miknah_vault::machine::update(|m| m.rest_keys.0.retain(|(s, _)| !s.eq_ignore_ascii_case(service)))?;
    Ok(())
}

fn set_home(c: &Ctx) -> R<Out> {
    let chain = need_chain(c)?;
    let who = c.who()?;
    let mut got = Ok(false);
    let mut left = Vec::new();
    store::change_home(&c.data, &who, |h| {
        got = cs::set_home(h, chain);
        left = cs::trade_chains(h);
    })?;
    let moved = got.map_err(ops::unhomed)?;
    left.retain(|x| *x != chain);
    Ok(ok(vec![("chainId", Out::N(chain)), ("home", Out::B(true)), ("moved", Out::B(moved)), ("others", Out::A(left.into_iter().map(Out::N).collect()))]))
}

pub fn net_of(c: &Ctx, a: &cs::Asked) -> R<Net> {
    c.net_beside(ops::wired(a))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "chain-list" => list(c),
        "chain-check" => check(c, f),
        "chain-add" => add(c, f),
        "chain-remove" => remove(c),
        "chain-home" => set_home(c),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_deployment_is_said_with_its_name_address_block_and_transaction() {
        let p = present::five()[4];
        let one = One { chain: 1, what: DEPLOY.into(), tx: "0xab".into(), block: Some(9), gas_used: None, unread: None, seen: Vec::new(), nonce: None, gas_limit: 0, fee_source: "chain", record_open: None };
        let text = String::from_utf8(miknah_literals::json::write(&deployed(&p, &one))).expect("utf-8");
        assert_eq!(text, format!(r#"{{"address":"{}","block":9,"name":"Miknah","tx":"0xab"}}"#, p.address));
        assert_eq!(miknah_standard::order::hex_of(&miknah_standard::order::addr_of("", k7::PUBLIC_DEPLOYER).expect("an address")), k7::PUBLIC_DEPLOYER.to_ascii_lowercase());
    }
}
