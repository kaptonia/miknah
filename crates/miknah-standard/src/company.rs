use miknah_chain::view::{self, Agreement};
use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_literals::literals::COMPANY_VIEWS;
use miknah_terms::derive::{self, keccak};

use crate::abi::Val;
use crate::chain::{number, returned};
use crate::fault::{Fault, R};
use crate::order::{address, hex_of, who};
use crate::sol::Fun;

pub const CALENDAR_BOUND: Fun = Fun { name: "calendarBound", sig: COMPANY_VIEWS[0], returns: "(uint256)" };
pub const WALLET: Fun = Fun { name: "wallet", sig: COMPANY_VIEWS[1], returns: "(address)" };
pub const LEDGER: Fun = Fun { name: "ledger", sig: COMPANY_VIEWS[2], returns: "(address)" };
pub const HOLDS: Fun = Fun { name: "holds", sig: COMPANY_VIEWS[3], returns: "(bool)" };
pub const FOUNDING_SALT: Fun = Fun { name: "foundingSalt", sig: "foundingSalt()", returns: "(bytes32)" };
pub const SUCCESSOR: Fun = Fun { name: "successor", sig: "successor()", returns: "(address)" };

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Unread,
    Disagree,
    Mismatch,
}

impl Kind {
    pub const fn word(self) -> &'static str {
        match self {
            Kind::Unread => "unread",
            Kind::Disagree => "disagree",
            Kind::Mismatch => "mismatch",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shut {
    pub kind: Kind,
    pub at: &'static str,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Company {
    pub address: String,
    pub wallet: String,
    pub ledger: String,
    pub calendar_bound: u64,
    pub agreement: &'static str,
}

pub fn unread(at: &'static str, f: Fault) -> Shut {
    match &f {
        Fault::Chain { token, .. } if token == miknah_chain::Fault::Disagree(String::new()).name() => Shut { kind: Kind::Disagree, at, why: format!("节点之间答得不一样:{}", f.detail()) },
        _ => Shut { kind: Kind::Unread, at, why: format!("读不到:{}", f.detail()) },
    }
}

fn ask(net: &Net, at: u64, company: &str, f: &Fun, vals: &[Val]) -> Result<(Val, bool), Shut> {
    let asked = || -> R<(Val, bool)> {
        let (raw, r) = view::call(net, company, &hex_of(&crate::call::view(f, vals)?), at)?;
        let v = returned(f, &crate::order::bytes_of("答", &raw)?)?;
        Ok((v.into_iter().next().ok_or_else(|| Fault::Abi(f.sig.into()))?, r.agreement == Agreement::Single))
    };
    asked().map_err(|e| unread(f.name, e))
}

fn code_hash(net: &Net, at: u64, address: &str, site: &'static str, want: &str) -> Result<(), Shut> {
    let (code, _) = view::code(net, address, at).map_err(|e| unread(site, e.into()))?;
    let got = hex_of(&keccak(&code));
    if !code.is_empty() && (got.eq_ignore_ascii_case(want)) {
        return Ok(());
    }
    let why = if code.is_empty() { format!("{address} 上没有合约") } else { format!("{address} 上的代码哈希是 {got},CHELEK 的是 {want}") };
    Err(Shut { kind: Kind::Mismatch, at: site, why })
}

fn organ(company: &str, logic: &str, n: u8) -> String {
    let mut salt = [0u8; 32];
    salt[31] = n;
    derive::create2(&company.to_ascii_lowercase(), &salt, &keccak(&derive::initcode(&logic.to_ascii_lowercase())))
}

pub fn wallet_of(company: &str) -> String {
    organ(company, k7::CHELEK_IDENTITY.wallet_logic, 0)
}

pub fn ledger_of(company: &str) -> String {
    organ(company, k7::CHELEK_IDENTITY.ledger_logic, 1)
}

pub fn founded_at(salt: &[u8; 32]) -> String {
    derive::create2(&derive::deployer(), salt, &keccak(&derive::initcode(&k7::CHELEK_IDENTITY.logic.to_ascii_lowercase())))
}

fn same(site: &'static str, says: &str, want: &str, what: &str) -> Result<(), Shut> {
    if says.eq_ignore_ascii_case(want) { Ok(()) } else { Err(Shut { kind: Kind::Mismatch, at: site, why: format!("{what}推出的地址是 {want},这里是 {says}") }) }
}

pub fn open(net: &Net, company: &str, at: u64) -> R<Result<Company, Shut>> {
    crate::mark::mark(miknah_literals::trace::Feature::G3);
    address("公司地址", company)?;
    Ok(opened(net, &company.to_ascii_lowercase(), at))
}

fn opened(net: &Net, company: &str, at: u64) -> Result<Company, Shut> {
    let id = k7::CHELEK_IDENTITY;
    let calls: Vec<(String, String)> = [CALENDAR_BOUND, WALLET, LEDGER, FOUNDING_SALT].iter().map(|f| (company.to_string(), hex_of(&f.selector()))).collect();
    view::ahead_reads(net, &[company.to_string(), wallet_of(company), ledger_of(company)], &[], &calls, at);
    code_hash(net, at, company, "company", id.proxy_code_hash)?;
    let form = |site: &'static str| move |f: Fault| unread(site, f);
    let (salt, mut single) = ask(net, at, company, &FOUNDING_SALT, &[])?;
    same("company", company, &founded_at(&salt.word().map_err(form("company"))?), "创立盐与逻辑")?;
    let (bound, one) = ask(net, at, company, &CALENDAR_BOUND, &[])?;
    single |= one;
    let (wallet, one) = ask(net, at, company, &WALLET, &[])?;
    single |= one;
    let (ledger, one) = ask(net, at, company, &LEDGER, &[])?;
    single |= one;
    let (wallet, ledger) = (who(&wallet).map_err(form("wallet"))?, who(&ledger).map_err(form("ledger"))?);
    same("wallet", &wallet, &wallet_of(company), "公司地址与钱包逻辑")?;
    same("ledger", &ledger, &ledger_of(company), "公司地址与账本逻辑")?;
    code_hash(net, at, &wallet, "wallet", id.wallet_code_hash)?;
    code_hash(net, at, &ledger, "ledger", id.ledger_code_hash)?;
    let calendar_bound = bound.small().map_err(form("calendarBound"))?;
    Ok(Company { address: company.to_string(), wallet, ledger, calendar_bound, agreement: if single { Agreement::Single.word() } else { Agreement::Agreed.word() } })
}

pub fn holds(net: &Net, company: &str, whom: &str, at: u64) -> R<Result<bool, Shut>> {
    let of = [address("对方", whom)?];
    Ok(ask(net, at, company, &HOLDS, &of).and_then(|(v, _)| v.boolean().map_err(|e| unread(HOLDS.name, e))))
}

pub fn successor(net: &Net, company: &str, at: u64) -> R<Option<String>> {
    let raw = crate::chain::call_raw(net, company, &crate::call::view(&SUCCESSOR, &[])?, at)?;
    Ok(Some(crate::chain::holder(&SUCCESSOR, &raw.value)?).filter(|a| !crate::order::is_zero(a)))
}

pub fn proposals_waiting(net: &Net, company: &str, at: u64) -> R<u64> {
    const COUNT: Fun = Fun { name: "proposalCount", sig: "proposalCount()", returns: "(uint256)" };
    const OF: Fun = Fun { name: "proposalOf", sig: "proposalOf(uint256)", returns: "" };
    let raw = crate::chain::call_raw(net, company, &crate::call::view(&COUNT, &[])?, at)?;
    let all = number(&COUNT, &raw.value)?.to_dec().parse::<u64>().unwrap_or(0);
    let now = view::now(net, at)?.0.timestamp;
    let mut open = 0;
    for i in all.saturating_sub(PROPOSALS_LOOKED)..all {
        let mut data = OF.selector().to_vec();
        data.extend(crate::abi::encode(&[Val::u64(i)]));
        let words = crate::chain::call_raw(net, company, &data, at)?.value;
        let word = |n: usize| words.get(n * 32..n * 32 + 32).and_then(|w| <[u8; 32]>::try_from(w).ok()).map(|w| miknah_terms::u256::U256::from_be(&w)).and_then(|x| x.to_dec().parse::<u64>().ok()).unwrap_or(0);
        let (state, expiry) = (word(1), word(4));
        open += u64::from(state == 0 && (expiry == 0 || expiry >= now));
    }
    Ok(open)
}

const PROPOSALS_LOOKED: u64 = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Window { name: &'static str, who: String, secs: u64 },
    Deadline { name: &'static str, who: String, at: u64 },
}

impl Item {
    pub fn window(name: &'static str, secs: u64) -> Item {
        Item::Window { name, who: String::new(), secs }
    }

    pub fn until(name: &'static str, at: u64) -> Item {
        Item::Deadline { name, who: String::new(), at }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub who: String,
    pub available: u64,
    pub short: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Verdict {
    pub bound: u64,
    pub now: u64,
    pub enough: bool,
    pub rows: Vec<Row>,
}

impl Verdict {
    pub fn shortest(&self) -> Option<&Row> {
        self.rows.iter().filter(|r| r.short > 0).min_by_key(|r| r.available)
    }
}

fn short_of(available: u64, bound: u64) -> u64 {
    if available > bound { 0 } else { (bound - available).saturating_add(1) }
}

pub fn time_check(bound: u64, now: u64, items: &[Item]) -> Verdict {
    let rows: Vec<Row> = items
        .iter()
        .map(|it| {
            let (name, who, available) = match it {
                Item::Window { name, who, secs } => (*name, who.clone(), *secs),
                Item::Deadline { name, who, at } => (*name, who.clone(), at.saturating_sub(now)),
            };
            Row { name, who, available, short: short_of(available, bound) }
        })
        .collect();
    Verdict { bound, now, enough: rows.iter().all(|r| r.short == 0), rows }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_must_be_longer_than_the_companys_slowest_vote() {
        let v = time_check(100, 0, &[Item::window("w", 101), Item::window("w", 100), Item::window("w", 99)]);
        assert_eq!((v.enough, v.rows.iter().map(|r| r.short).collect::<Vec<_>>(), v.shortest().map(|r| r.available)), (false, vec![0, 1, 2], Some(99)));
        let d = [Item::until("offerExpiry", 1_000)];
        assert_eq!((time_check(100, 950, &d).rows[0].available, time_check(100, 950, &d).rows[0].short), (50, 51));
        assert_eq!((time_check(100, 2_000, &d).rows[0].available, time_check(100, 2_000, &d).enough), (0, false));
        assert!(time_check(u64::MAX, 0, &[Item::window("w", u64::MAX)]).rows[0].short == 1 && time_check(100, 0, &[]).enough);
    }

}
