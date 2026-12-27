use miknah_chain::send::{Again, Deed};
use miknah_chain::{read, view, Net};
use miknah_literals::constants as k7;
use miknah_literals::json::In;
use miknah_terms::derive::keccak;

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

pub fn gas_needed() -> u64 {
    DRAW_GAS.max(crate::gas::activation(4, 16, 0))
}

pub fn gas_cap(net: &Net, block: u64) -> R<u64> {
    let b = read::block_whole(net, block)?;
    let limit = b.get("gasLimit").and_then(In::as_str).ok_or_else(|| Fault::Form("块头上没有 gasLimit".into())).and_then(|x| Ok(miknah_chain::seam::read_quantity(x)?))?;
    Ok(limit.min(k7::TX_GAS_MAX))
}

fn gas_limit(net: &Net, block: u64) -> R<Stands> {
    let cap = gas_cap(net, block)?;
    Ok(if cap >= gas_needed() { Stands::Yes } else { Stands::Other(cap.to_string()) })
}

pub fn below() -> [(Ground, &'static str, Option<&'static str>); 4] {
    let multicall = k7::MULTICALL3.get().copied().unwrap_or_default();
    [(Ground::Deployer, k7::PUBLIC_DEPLOYER, None), (Ground::Multicall, multicall, None), (Ground::SuccessionBook, k7::SUCCESSION_BOOK, Some(k7::BOOK_CODE_HASH)), (Ground::JudgeRegistry, k7::judge_registry(), Some(k7::REGISTRY_CODE_HASH))]
}

pub fn below_stands(net: &Net, one: &(Ground, &'static str, Option<&'static str>), block: u64) -> R<Stands> {
    pinned(net, one.1, one.2, block)
}

pub fn token_stands(net: &Net, token: &str, multicall_stands: bool, block: u64) -> R<(Stands, Option<u8>)> {
    let stands = pinned(net, token, None, block)?;
    if stands != Stands::Yes || !multicall_stands {
        return Ok((stands, None));
    }
    match (Asked { net, at: block }).one(token, call::feed_decimals()?).and_then(|b| number(&sol::ERC20_DECIMALS, &b)) {
        Ok(n) => Ok(match n.to_dec().parse::<u8>() {
            Ok(d) => (Stands::Yes, Some(d)),
            Err(_) => (Stands::Other(n.to_dec()), None),
        }),
        Err(Fault::Precheck { .. } | Fault::Abi(_)) => Ok((Stands::Other("decimals".into()), None)),
        Err(f) => Err(f),
    }
}

pub fn ground(net: &Net, tokens: &[String], block: u64) -> R<Vec<Row>> {
    let mut rows = Vec::new();
    for one in &below() {
        rows.push(Row { ground: one.0, at: one.1.to_string(), stands: below_stands(net, one, block)? });
    }
    let multicall_stands = rows[1].stands.ok();
    for t in tokens {
        rows.push(Row { ground: Ground::Token, at: t.clone(), stands: token_stands(net, t, multicall_stands, block)?.0 });
    }
    rows.push(Row { ground: Ground::GasLimit, at: String::new(), stands: gas_limit(net, block)? });
    Ok(rows)
}

pub fn block_ms(net: &Net, head: u64) -> R<Option<u64>> {
    let back = head.min(1_000);
    if back == 0 {
        return Ok(None);
    }
    let (new, old) = (view::now(net, head)?.0.timestamp, view::now(net, head - back)?.0.timestamp);
    Ok(new.checked_sub(old).map(|secs| secs.saturating_mul(1_000) / back).filter(|ms| *ms > 0))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfound {
    Head,
    NoCode,
    OtherCode,
    OneNode,
    Disagree(u64),
    NoHistory(u64),
}

impl Unfound {
    pub fn token(&self) -> String {
        match self {
            Unfound::Head => "head".into(),
            Unfound::NoCode => "no-code".into(),
            Unfound::OtherCode => "other-code".into(),
            Unfound::OneNode => "one-node".into(),
            Unfound::Disagree(b) => format!("disagree:{b}"),
            Unfound::NoHistory(b) => format!("no-history:{b}"),
        }
    }

    pub fn of_token(t: &str) -> Option<Unfound> {
        let at = |b: &str| b.parse().ok();
        match t.split_once(':') {
            Some(("disagree", b)) => at(b).map(Unfound::Disagree),
            Some(("no-history", b)) => at(b).map(Unfound::NoHistory),
            _ => [Unfound::Head, Unfound::NoCode, Unfound::OtherCode, Unfound::OneNode].into_iter().find(|u| u.token() == t),
        }
    }
}

fn stood(net: &Net, p: &Part, block: u64) -> Result<bool, Unfound> {
    match view::code(net, p.address, block) {
        Ok((_, r)) if r.single() => Err(Unfound::OneNode),
        Ok((code, _)) => Ok(!code.is_empty()),
        Err(_) if net.places() < 2 => Err(Unfound::OneNode),
        Err(miknah_chain::Fault::Disagree(_)) => Err(Unfound::Disagree(block)),
        Err(_) => Err(Unfound::NoHistory(block)),
    }
}

pub fn start_of(net: &Net, parts: &[Part]) -> Result<u64, Unfound> {
    let head = view::height(net).map_err(|_| Unfound::Head)?.0;
    let mut first = head;
    for p in parts {
        match part_stands(net, p, head) {
            Ok(Stands::Yes) => {}
            Ok(Stands::Absent) => return Err(Unfound::NoCode),
            Ok(Stands::Other(_)) => return Err(Unfound::OtherCode),
            Err(_) => return Err(stood(net, p, head).err().unwrap_or(Unfound::Head)),
        }
        if first == 0 || (first < head && !stood(net, p, first)?) {
            continue;
        }
        let (mut without, mut with) = (0, first);
        while without + 1 < with {
            let mid = without + (with - without) / 2;
            if stood(net, p, mid)? {
                with = mid;
            } else {
                without = mid;
            }
        }
        first = with;
    }
    Ok(first.max(1))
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

const INITCODES: [(&str, &[u8]); 5] = [
    ("MiknahVerifier", include_bytes!("../initcode/MiknahVerifier.bin")),
    ("MiknahPanelBook", include_bytes!("../initcode/MiknahPanelBook.bin")),
    ("MiknahTerm", include_bytes!("../initcode/MiknahTerm.bin")),
    ("MiknahBench", include_bytes!("../initcode/MiknahBench.bin")),
    ("Miknah", include_bytes!("../initcode/Miknah.bin")),
];

pub fn initcode(p: &Part) -> &'static [u8] {
    INITCODES.iter().find(|(n, _)| *n == p.name).map_or(&[], |(_, b)| b)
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
    fn the_bytes_carried_are_the_standards_own() {
        for p in five() {
            let deed = deploy(&p, initcode(&p)).unwrap_or_else(|f| panic!("{}: {}", p.name, f.detail()));
            assert_eq!(hex_of(&deed.to), k7::PUBLIC_DEPLOYER.to_ascii_lowercase());
        }
    }

    #[test]
    fn each_way_a_start_block_is_not_found_is_read_back_from_its_word() {
        for u in [Unfound::Head, Unfound::NoCode, Unfound::OtherCode, Unfound::OneNode, Unfound::Disagree(7), Unfound::NoHistory(9)] {
            assert_eq!(Unfound::of_token(&u.token()), Some(u));
        }
        assert_eq!(Unfound::of_token("elsewhere"), None);
    }

    #[test]
    fn an_initcode_that_is_not_the_standards_is_not_deployed() {
        let p = five()[0];
        assert_eq!(deploy(&p, b"other").unwrap_err().name(), "E_A1_CODEHASH", "victim: one who pays to put another contract where the standard should stand");
    }
}
