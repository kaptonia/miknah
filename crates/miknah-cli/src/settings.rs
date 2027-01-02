use miknah_literals::json::Out;
use miknah_store::record::Kind;
use miknah_store::settings::{Identity, TokenRow};
use miknah_store::vault::Seat;
use miknah_vault::store;

use crate::answer::{ok, s};
use crate::deskops::tokens;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::{flag_on, Flags};

fn changed(c: &Ctx, who: &str, f: impl FnOnce(&mut Identity)) -> R<()> {
    let blank = |d: &str, a: &str| match store::read_identity(d, a) {
        Err(miknah_store::fault::Fault::Missing(_)) => Ok(Identity::default()),
        other => other,
    };
    store::identity_turn(&c.data, who, blank, |t| {
        f(t);
        (true, Ok(()))
    })?;
    Ok(())
}

fn zikaron(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who()?;
    let dir = f.one("--zikaron-dir").unwrap_or_default().trim().to_string();
    if !dir.is_empty() && !std::path::Path::new(&dir).is_dir() {
        return Err(Fault::down("A4", "E_NOT_A_DIRECTORY", dir));
    }
    changed(c, &who, |t| t.zikaron_dir = dir.clone())?;
    Ok(ok(vec![("address", s(who)), ("dir", s(dir))]))
}

fn zikaron_link(c: &Ctx, f: &Flags) -> R<Out> {
    let (who, on) = (c.who()?, flag_on(f, "--on")?);
    changed(c, &who, |t| t.zikaron_link = Some(on))?;
    Ok(ok(vec![("address", s(who)), ("on", Out::B(on))]))
}

fn token_chain(c: &Ctx) -> R<u64> {
    let chain = c.chain()?;
    let listed = store::home_settings(&c.data, &c.who()?)?.is_some_and(|h| h.chain(chain).is_some());
    if listed { Ok(chain) } else { Err(Fault::named(crate::home::E_CHAIN_NOT_ADDED, chain.to_string())) }
}

fn row(r: &TokenRow) -> crate::fault::Rows {
    vec![("chainId", Out::N(r.chain)), ("label", s(&r.label)), ("token", s(&r.address))]
}

fn token_add(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = token_chain(c)?;
    let r = tokens::add(&c.data, chain, f.need("--token")?, f.one("--label").unwrap_or_default(), f.one("--decimals"), f.one("--anyway").is_some(), c.net(chain))?;
    let mut m = row(&r);
    m.extend([("decimals", r.decimals.map_or(Out::Null, |d| Out::N(u64::from(d)))), ("decimalsSource", s(&r.source))]);
    Ok(ok(m))
}

pub fn using(c: &Ctx, chain: u64, token: &str) -> R<Vec<String>> {
    let mut out = Vec::new();
    for r in crate::book::list(c, Kind::Template)? {
        let cells = crate::templates::cells(c, &r.id)?;
        if crate::book::cell_int(&cells, "chainId") == chain && miknah_terms::compose::text_in(&cells, "token").is_some_and(|t| t.eq_ignore_ascii_case(token)) {
            out.push(crate::send::field(&r, "title").filter(|t| !t.is_empty()).unwrap_or(&r.id).to_string());
        }
    }
    for r in crate::book::list(c, if c.seat == Seat::Serving { Kind::Offer } else { Kind::OfferReceived })? {
        let t = crate::drafts::payload_of(c, &r)?.payload.terms;
        if t.chain_id == chain && t.token.eq_ignore_ascii_case(token) && t.expiry > c.now {
            out.push(r.id);
        }
    }
    Ok(out)
}

fn token_remove(c: &Ctx, f: &Flags) -> R<Out> {
    let (chain, token) = (token_chain(c)?, f.need("--token")?);
    let used = using(c, chain, token)?;
    Ok(ok(row(&tokens::remove(&c.data, chain, token, &used)?)))
}

fn token_decimals(c: &Ctx, f: &Flags) -> R<Out> {
    let (chain, token) = (token_chain(c)?, f.need("--token")?.to_ascii_lowercase());
    let d = tokens::decimals(&c.data, chain, &token, f.need("--decimals")?)?;
    Ok(ok(vec![("chainId", Out::N(chain)), ("decimals", Out::N(u64::from(d))), ("token", s(token))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "settings-zikaron" => zikaron(c, f),
        "settings-zikaron-link" => zikaron_link(c, f),
        "settings-token-add" => token_add(c, f),
        "settings-token-remove" => token_remove(c, f),
        "settings-token-decimals" => token_decimals(c, f),
        _ => return None,
    })
}
