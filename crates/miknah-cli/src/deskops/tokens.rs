use miknah_chain::Net;
use miknah_standard::present::{self, Stands};
use miknah_store::settings::TokenRow;
use miknah_vault::{store, tokens};

use crate::fault::{Fault, R};

pub const R_FIXED: &str = "token-decimals-fixed";
pub const R_MANUAL: &str = "token-decimals-manual";
pub const R_NOTIFIES: &str = "token-notifies";

const INTERFACE_BOOK: &str = "0x1820a4B7618BdE71Dce8cdc73aAB6C95905faD24";

fn notifies(net: &Net, token: &str, at: u64) -> R<bool> {
    if miknah_chain::view::code(net, INTERFACE_BOOK, at)?.0.is_empty() {
        return Ok(false);
    }
    let hash = |x: &str| miknah::cryptox::keccak256(x.as_bytes());
    let who = miknah_standard::order::addr_of("币", token)?;
    let data = [&hash("getInterfaceImplementer(address,bytes32)")[..4], &[0u8; 12], &who, &hash("ERC777Token")].concat();
    let got = miknah_chain::view::call(net, INTERFACE_BOOK, &miknah_standard::order::hex_of(&data), at)?.0;
    Ok(got.trim_start_matches("0x").bytes().any(|b| b != b'0'))
}

fn no(name: &str, why: impl Into<String>) -> Fault {
    Fault::down("desk", name, why)
}

fn edit<X>(data: &str, change: impl FnOnce(&mut Vec<TokenRow>) -> R<X>) -> R<X> {
    let (_, got) = store::change_global(data, |g| {
        let mut rows = g.tokens.clone().map_or_else(tokens::factory, tokens::with_unseen_networks);
        let got = change(&mut rows);
        if got.is_ok() && (g.tokens.is_some() || rows != tokens::factory()) {
            g.tokens = Some(rows);
        }
        Ok(got)
    })?;
    got
}

fn same(r: &TokenRow, chain: u64, address: &str) -> bool {
    r.chain == chain && r.address.eq_ignore_ascii_case(address)
}

pub fn put(data: &str, more: Vec<TokenRow>) -> R<()> {
    edit(data, |rows| {
        for m in more {
            if !rows.iter().any(|r| same(r, m.chain, &m.address)) {
                rows.push(m);
            }
        }
        Ok(())
    })
}

pub fn drop_chain(data: &str, chain: u64) -> R<()> {
    edit(data, |rows| {
        rows.retain(|r| r.chain != chain || tokens::builtin(r));
        Ok(())
    })
}

fn typed(d: &str) -> R<u8> {
    tokens::manual_decimals(d).map_err(|name| no(name, d))
}

pub fn add(data: &str, chain: u64, address: &str, label: &str, decimals: Option<&str>, anyway: bool, net: R<Net>) -> R<TokenRow> {
    let (address, label) = tokens::admit(&tokens::list(data), chain, address, label).map_err(|name| no(name, address.trim()))?;
    let row = |d: Option<u8>, source: &str| TokenRow { chain, address: address.clone(), label: label.clone(), decimals: d, source: source.to_string() };
    let read = net.and_then(|net| {
        let (at, r) = miknah_chain::view::height(&net)?;
        let stands = present::token_stands(&net, &address, true, at)?;
        let told = !anyway && matches!(stands.0, Stands::Yes) && notifies(&net, &address, at)?;
        Ok((stands, r.single(), told))
    });
    if let Ok((_, _, true)) = &read {
        return Err(no(R_NOTIFIES, address));
    }
    let read = read.map(|(stands, single, _)| (stands, single));
    let made = match (read, decimals) {
        (Ok(((Stands::Yes, Some(d)), single)), _) => row(Some(d), if single { tokens::FROM_CHAIN_SINGLE } else { tokens::FROM_CHAIN }),
        (Ok(((Stands::Absent, _), _)), _) => return Err(no(tokens::R_NO_CODE, address)),
        (_, Some(d)) => row(Some(typed(d)?), tokens::FROM_MANUAL),
        (Ok(_), None) => return Err(no(R_MANUAL, address)),
        (Err(_), None) => row(None, tokens::FROM_PENDING),
    };
    edit(data, |rows| {
        if rows.iter().any(|r| same(r, chain, &made.address)) {
            return Err(no(tokens::R_REPEATED, made.address.clone()));
        }
        rows.push(made.clone());
        Ok(())
    })?;
    Ok(made)
}

pub fn remove(data: &str, chain: u64, address: &str, used: &[String]) -> R<TokenRow> {
    let row = tokens::find(&tokens::list(data), chain, address).cloned().ok_or_else(|| no(tokens::R_UNKNOWN, address))?;
    if !used.is_empty() {
        return Err(Fault::State(format!("{} 还有模板或未到期的要约在用:{}", row.label, used.join("、"))));
    }
    edit(data, |rows| {
        rows.retain(|r| !same(r, chain, &row.address));
        Ok(())
    })?;
    Ok(row)
}

pub fn decimals(data: &str, chain: u64, address: &str, given: &str) -> R<u8> {
    let d = typed(given)?;
    edit(data, |rows| match rows.iter_mut().find(|r| same(r, chain, address.trim())) {
        None => Err(no(tokens::R_UNKNOWN, address)),
        Some(r) if !matches!(r.source.as_str(), tokens::FROM_MANUAL | tokens::FROM_PENDING) => Err(no(R_FIXED, r.address.clone())),
        Some(r) => {
            r.decimals = Some(d);
            r.source = tokens::FROM_MANUAL.to_string();
            Ok(())
        }
    })?;
    Ok(d)
}
