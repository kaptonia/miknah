use miknah_chain::send::{Again, Deed};
use miknah_chain::{read, view, Net};
use miknah_literals::constants as k7;
use miknah_literals::json::In;
use miknah_terms::derive::keccak;
use miknah_terms::u256::U256;

use crate::call;
use crate::chain::{holder, number, returned, Asked};
use crate::fault::{Fault, R};
use crate::order::{addr_of, b32_of, hex_of, who};
use crate::sol::{self, src_abi as at};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stands {
    Yes,
    Absent,
    Other(String),
}

impl Stands {
    pub fn ok(&self) -> bool {
        *self == Stands::Yes
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Deployer,
    Multicall,
    SuccessionBook,
    JudgeRegistry,
    Token,
    GasLimit,
}

impl Ground {
    pub const fn word(self) -> &'static str {
        match self {
            Ground::Deployer => "deployer",
            Ground::Multicall => "multicall",
            Ground::SuccessionBook => "successionBook",
            Ground::JudgeRegistry => "judgeRegistry",
            Ground::Token => "token",
            Ground::GasLimit => "gasLimit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub ground: Ground,
    pub at: String,
    pub stands: Stands,
}

fn code_hash(net: &Net, addr: &str, block: u64) -> R<Option<String>> {
    let (code, _) = view::code(net, addr, block)?;
    Ok((!code.is_empty()).then(|| hex_of(&keccak(&code))))
}

fn pinned(net: &Net, addr: &str, want: Option<&str>, block: u64) -> R<Stands> {
    Ok(match (code_hash(net, addr, block)?, want) {
        (None, _) => Stands::Absent,
        (Some(got), Some(want)) if !got.eq_ignore_ascii_case(want) => Stands::Other(got),
        _ => Stands::Yes,
    })
}

const DRAW_GAS: u64 = 8_920_000;

fn gas_limit(net: &Net, block: u64) -> R<Stands> {
    let b = read::block_whole(net, block)?;
    let limit = b.get("gasLimit").and_then(In::as_str).ok_or_else(|| Fault::Form("块头上没有 gasLimit".into())).and_then(|x| Ok(miknah_chain::seam::read_quantity(x)?))?;
    Ok(if limit >= DRAW_GAS.max(crate::gas::activation(4, 16, 0)) { Stands::Yes } else { Stands::Other(limit.to_string()) })
}

pub fn ground(net: &Net, tokens: &[String], block: u64) -> R<Vec<Row>> {
    let multicall = k7::MULTICALL3.get().copied().unwrap_or_default();
    let mut rows = Vec::new();
    for (ground, addr, want) in [(Ground::Deployer, k7::PUBLIC_DEPLOYER, None), (Ground::Multicall, multicall, None), (Ground::SuccessionBook, k7::SUCCESSION_BOOK, Some(k7::BOOK_CODE_HASH)), (Ground::JudgeRegistry, k7::judge_registry(), Some(k7::REGISTRY_CODE_HASH))] {
        rows.push(Row { ground, at: addr.to_string(), stands: pinned(net, addr, want, block)? });
    }
    let multicall_stands = rows[1].stands.ok();
    for t in tokens {
        let stands = match pinned(net, t, None, block)? {
            Stands::Yes if multicall_stands => match (Asked { net, at: block }).one(t, call::feed_decimals()?).and_then(|b| number(&sol::ERC20_DECIMALS, &b)) {
                Ok(n) if n.cmp_u(&U256::from_u64(255)) != core::cmp::Ordering::Greater => Stands::Yes,
                Ok(n) => Stands::Other(n.to_dec()),
                Err(Fault::Precheck { .. } | Fault::Abi(_)) => Stands::Other("decimals".into()),
                Err(f) => return Err(f),
            },
            other => other,
        };
        rows.push(Row { ground: Ground::Token, at: t.clone(), stands });
    }
    rows.push(Row { ground: Ground::GasLimit, at: String::new(), stands: gas_limit(net, block)? });
    Ok(rows)
}

pub use k7::Contract as Part;

pub fn five() -> [Part; 5] {
    k7::CONTRACTS
}

pub fn logic_stands(net: &Net, block: u64) -> R<bool> {
    match k7::CONTRACTS.iter().find(|p| p.code_hash.is_none()) {
        Some(logic) => Ok(part_stands(net, logic, block)?.ok()),
        None => Ok(false),
    }
}

pub fn part_stands(net: &Net, p: &Part, block: u64) -> R<Stands> {
    let stands = pinned(net, p.address, p.code_hash, block)?;
    if p.code_hash.is_some() || !stands.ok() {
        return Ok(stands);
    }
    let asks = [sol::LOGIC, sol::PROXY_CODEHASH, sol::MODULES, sol::PANEL_BOOK].map(|f| Ok::<_, Fault>((p.address.to_string(), call::view(&f, &[])?)));
    let asks = asks.into_iter().collect::<R<Vec<_>>>()?;
    let (got, _) = match (Asked { net, at: block }).all(&asks) {
        Ok(x) => x,
        Err(Fault::Precheck { .. }) => return Ok(Stands::Other("views".into())),
        Err(f) => return Err(f),
    };
    let modules = returned(&sol::MODULES, &got[2])?;
    let says = [
        holder(&sol::LOGIC, &got[0])?,
        hex_of(&returned(&sol::PROXY_CODEHASH, &got[1])?[0].word()?),
        who(&modules[at::MIKNAH_MODULES_COL_TERM])?,
        who(&modules[at::MIKNAH_MODULES_COL_BENCH])?,
        holder(&sol::PANEL_BOOK, &got[3])?,
    ];
    let want = [k7::LOGIC, k7::PROXY_CODE_HASH, k7::TERM, k7::BENCH, k7::PANEL];
    Ok(match says.iter().zip(want).find(|(s, w)| !s.eq_ignore_ascii_case(w)) {
        Some((s, _)) => Stands::Other(s.clone()),
        None => Stands::Yes,
    })
}

pub fn deploy(p: &Part, initcode: &[u8]) -> R<Deed> {
    let got = hex_of(&keccak(initcode));
    if !got.eq_ignore_ascii_case(p.initcode_hash) {
        return Err(Fault::CodeHash { want: p.initcode_hash.to_string(), got });
    }
    let data = [&keccak(p.salt.as_bytes())[..], initcode].concat();
    Ok(Deed { to: addr_of("公共部署器", k7::PUBLIC_DEPLOYER)?, value: 0, data, again: Again::Same, pushes: 0, route: false })
}

pub fn lands_at(p: &Part) -> R<String> {
    Ok(miknah_terms::derive::create2(&miknah_terms::derive::deployer(), &keccak(p.salt.as_bytes()), &b32_of("初始码的哈希", p.initcode_hash)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_five_land_where_the_table_says_and_the_logic_last() {
        let all = five();
        assert_eq!(all.iter().map(|p| p.name).collect::<Vec<_>>(), ["MiknahVerifier", "MiknahPanelBook", "MiknahTerm", "MiknahBench", "Miknah"]);
        for p in &all {
            assert!(lands_at(p).unwrap().eq_ignore_ascii_case(p.address), "{}", p.name);
        }
    }

    #[test]
    fn an_initcode_that_is_not_the_standards_is_not_deployed() {
        let p = five()[0];
        assert_eq!(deploy(&p, b"other").unwrap_err().name(), "E_A1_CODEHASH", "victim: one who pays to put another contract where the standard should stand");
    }
}
