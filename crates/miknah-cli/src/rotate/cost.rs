use miknah_chain::send::{limit_of, new_state, price, Again, Deed, Fees, Priced};
use miknah_literals::constants as k7;
use miknah_standard::call;
use miknah_standard::chain::Asked;
use miknah_standard::order::{addr_of, hex_of};

use super::list::native;
use super::moving::wei;
use crate::fault::R;

const ACCEDE_TIMES: u64 = 2;
const COIN_GAS: u64 = 100_000;
const LEG_GAS: u64 = 350_000;

pub struct Coin {
    pub wei: u128,
    pub fixed: bool,
}

fn plain(to: &str, value: u128, data: Vec<u8>) -> R<Deed> {
    Ok(Deed { to: addr_of("收件", to)?, value, data, again: Again::Another, pushes: 0, route: false })
}

fn asks(at: &Asked<'_>, from: &str, deed: &Deed) -> R<Priced> {
    Ok(price(at.net, &addr_of("发送者", from)?, deed, at.at)?)
}

fn someone(old: &str) -> R<String> {
    Ok(hex_of(&addr_of("旧钥", old)?.map(|b| b ^ 0x5a)))
}

pub fn declare(at: &Asked<'_>, old: &str, new: &str) -> R<Priced> {
    asks(at, old, &plain(k7::SUCCESSION_BOOK, 0, call::succession_declare(new)?)?)
}

pub fn accede(at: &Asked<'_>, old: &str, new: &str) -> R<u128> {
    Ok(asks(at, new, &plain(k7::SUCCESSION_BOOK, 0, call::succession_accede(old)?)?)?.fees.cap_wei())
}

pub fn accede_by(declare: &Priced) -> u128 {
    let gas = declare.estimated.saturating_mul(ACCEDE_TIMES);
    Fees { gas_limit: limit_of(gas, 0, false).unwrap_or(gas), ..declare.fees }.cap_wei()
}

pub fn gives(at: &Asked<'_>, old: &str, new: &str) -> R<u128> {
    Ok(asks(at, old, &plain(new, 1, Vec::new())?)?.fees.cap_wei())
}

pub fn coin(at: &Asked<'_>, old: &str, new: &str, token: &str, amount: &miknah_terms::u256::U256) -> R<Coin> {
    if let Ok(p) = asks(at, old, &plain(token, 0, call::transfer(new, amount)?)?) {
        return Ok(Coin { wei: p.fees.cap_wei(), fixed: false });
    }
    coin_fixed(at, old)
}

pub fn coin_fixed(at: &Asked<'_>, old: &str) -> R<Coin> {
    let gas = COIN_GAS.saturating_add(new_state(at.net, &addr_of("旧钥", old)?));
    Ok(Coin { wei: miknah_chain::send::suggested_fees(at.net)?.at_gas(limit_of(gas, 0, false).unwrap_or(gas)), fixed: true })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Later {
    pub moves: u128,
    pub record: u128,
    pub allow: u128,
}

pub fn offer(at: &Asked<'_>, old: &str) -> R<(u128, u128)> {
    let (record, allow) = crate::fees::offer_gas(new_state(at.net, &addr_of("旧钥", old)?));
    let fees = miknah_chain::send::suggested_fees(at.net)?;
    Ok((fees.at_gas(record), fees.at_gas(allow)))
}

pub fn later(at: &Asked<'_>, old: &str, new: Option<&str>, coins: &[(&str, miknah_terms::u256::U256)], (declared, offers): (bool, bool)) -> R<(Later, bool)> {
    let to = new.map_or_else(|| someone(old), |x| Ok(x.to_string()))?;
    let (mut x, mut fixed) = (Later { moves: if native(at.net, old, at.at)?.is_zero() { 0 } else { gives(at, old, &to)?.saturating_mul(if declared { 2 } else { 1 }) }, ..Later::default() }, offers);
    for (token, amount) in coins {
        let one = coin(at, old, &to, token, amount)?;
        (x.moves, fixed) = (x.moves.saturating_add(one.wei), fixed || one.fixed);
    }
    if offers {
        (x.record, x.allow) = offer(at, old)?;
    }
    Ok((x, fixed))
}

pub fn leg(at: &Asked<'_>, old: &str, new: Option<&str>, declared: bool) -> R<(u128, u128)> {
    let has = |key: &str| native(at.net, key, at.at).map(|x| wei(&x));
    match new {
        Some(new) if declared => Ok((accede(at, old, new)?, has(new)?)),
        _ => {
            let to = new.map_or_else(|| someone(old), |x| Ok(x.to_string()))?;
            let first = declare(at, old, &to)?;
            let passed = new.map_or(Ok(0), has)?;
            let give = if has(old)? == 0 { 0 } else { gives(at, old, &to)? };
            Ok((first.fees.cap_wei().saturating_add(accede_by(&first)).saturating_add(give), passed))
        }
    }
}

pub fn leg_fixed(at: &Asked<'_>, old: &str) -> R<(u128, u128)> {
    let gas = LEG_GAS.saturating_add(new_state(at.net, &addr_of("旧钥", old)?).saturating_mul(3));
    Ok((miknah_chain::send::suggested_fees(at.net)?.at_gas(gas), 0))
}
