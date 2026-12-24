use core::cmp::Ordering::Less;

use miknah_chain::send::{self, Again, Deed, Priced};
use miknah_chain::{view, Net};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::call;
use crate::chain::Asked;
use crate::fault::{self, Fault, R};
use crate::ladder::plus;
use crate::order::{addr_of, hex_of};
use crate::precheck::Move;

pub fn approving(token: &str, amount: &U256) -> R<Deed> {
    Ok(Deed { to: addr_of("结算币", token)?, value: 0, data: call::approve(amount)?, again: Again::Another, pushes: 0, route: false })
}

pub fn binding(key: &str) -> R<Deed> {
    let data = call::view(&crate::sol::ACCEPT_FUNDING, &[crate::order::address("绑定到的钥", key)?])?;
    Ok(Deed { to: addr_of("标准合约", miknah_literals::constants::LOGIC)?, value: 0, data, again: Again::Same, pushes: 0, route: false })
}

pub fn deadline_passed(name: &str) -> bool {
    matches!(name, "Expired" | "SettleExpired" | "WindowClosed")
}

pub fn takes(net: &Net, deed: &Deed, from: &str, at: u64) -> R<bool> {
    Ok(view::preview(net, from, &hex_of(&deed.to), &hex_of(&deed.data), at)?.is_ok())
}

pub fn steps(net: &Net, token: &str, from: &str, amount: &U256, at: u64) -> R<Vec<Deed>> {
    let one = approving(token, amount)?;
    let was = Asked { net, at }.allowance(token, from)?;
    if was.is_zero() || amount.is_zero() || takes(net, &one, from, at)? {
        return Ok(vec![one]);
    }
    Ok(vec![approving(token, &U256::ZERO)?, one])
}

pub fn priced(net: &Net, deed: &Deed, from: &str, at: u64) -> R<Priced> {
    let p = send::price(net, &addr_of("发送者", from)?, deed, at)?;
    let (held, _) = view::balance(net, from, at)?;
    let held = U256::from_dec(&held).unwrap_or(U256::ZERO);
    let need = U256::from_dec(&p.need_wei.to_string()).unwrap_or(U256::MAX);
    if held.cmp_u(&need) == Less {
        return Err(Fault::refused(fault::FEE_SHORT, None, None, format!("第 {} 条链上 {from} 有 {} wei,要 {}", net.chain(), held.to_dec(), need.to_dec())));
    }
    Ok(p)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    pub fund: String,
    pub amount: U256,
    pub has: U256,
    pub allowed: U256,
    pub promised: U256,
}

impl Need {
    pub fn short(&self) -> Option<U256> {
        (self.has.cmp_u(&self.amount) == Less).then(|| crate::ladder::less(&self.amount, &self.has))
    }

    pub fn unallowed(&self) -> bool {
        self.allowed.cmp_u(&plus(&self.promised, &self.amount)) == Less
    }

    pub fn allowance(&self) -> U256 {
        plus(if self.allowed.cmp_u(&self.promised) == Less { &self.promised } else { &self.allowed }, &self.amount)
    }
}

pub fn needs(net: &Net, token: &str, moves: &[Move], at: u64, promised: &dyn Fn(Party, &str) -> R<U256>) -> R<Vec<Need>> {
    let mut sums: Vec<(Party, String, U256)> = Vec::new();
    for m in moves {
        match sums.iter_mut().find(|(_, f, _)| f.eq_ignore_ascii_case(&m.fund)) {
            Some((_, _, s)) => *s = plus(s, &m.amount),
            None => sums.push((m.from, m.fund.clone(), m.amount)),
        }
    }
    let asked = Asked { net, at };
    sums.into_iter().map(|(side, fund, amount)| Ok(Need { has: asked.balance(token, &fund)?, allowed: asked.allowance(token, &fund)?, promised: promised(side, &fund)?, fund, amount })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_allowance_already_promised_to_others_is_not_counted_twice() {
        let n = U256::from_u64;
        let need = |allowed, promised, amount| Need { fund: String::new(), amount: n(amount), has: n(1000), allowed: n(allowed), promised: n(promised) };
        for (allowed, promised, amount, short, then) in [(50, 0, 50, false, 100), (50, 50, 50, true, 100), (0, 50, 50, true, 100), (120, 50, 50, false, 170), (99, 50, 50, true, 149), (0, 0, 0, false, 0)] {
            let x = need(allowed, promised, amount);
            assert_eq!((x.unallowed(), x.allowance()), (short, n(then)), "{allowed} {promised} {amount}: victim: a second payer whose activation fails because the first one's took the allowance");
        }
    }
}
