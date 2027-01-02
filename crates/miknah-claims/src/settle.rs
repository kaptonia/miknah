use miknah_link::action::Settle;
use miknah_standard::chain::{Claim, Live};
use miknah_standard::consent::{act_digest, signed_by};
use miknah_standard::gate::Act;
use miknah_standard::ladder;
use miknah_standard::named;
use miknah_standard::order::{bytes_of, Deal};
use miknah_term::seen::Figures;
use miknah_terms::derive::{Action, Party};
use miknah_terms::u256::U256;

use crate::mark::{mark, CLAIMS};
use crate::{told, Told};

const DAY: u64 = 86_400;

pub const DAYS: core::ops::RangeInclusive<u64> = 1..=7;

pub const HELD: [u64; 3] = [1, 3, 7];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrittenOff {
    pub periods: u64,
    pub amount: U256,
}

pub fn written_off(d: &Deal, l: &Live, c: &Claim) -> Option<WrittenOff> {
    let unpaid = usize::try_from(c.ctype).ok().and_then(|t| l.types.get(t)).and_then(|t| t.ladder.get(usize::try_from(c.rung).ok()?)).is_some_and(|g| g.unpaid_bps != 0);
    if !unpaid || c.step == 4 {
        return None;
    }
    ladder::unpaid(d, l).map(|(periods, amount)| WrittenOff { periods, amount })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    pub claim: u64,
    pub amount: U256,
    pub expiry: u64,
    pub demand: U256,
    pub executable: Option<U256>,
    pub writes_off: Option<WrittenOff>,
}

pub fn until(l: &Live, days: u64) -> Option<u64> {
    DAYS.contains(&days).then(|| l.now.timestamp.saturating_add(days * DAY))
}

pub fn half(c: &Claim) -> U256 {
    c.demand.mul_div_small(1, 2).unwrap_or(U256::ZERO)
}

pub const E_OVER: &str = "E_V_ARG";

pub fn terms(d: &Deal, l: &Live, claim: u64, amount: U256, expiry: u64) -> Result<Terms, Told> {
    mark(CLAIMS);
    let c = named::claim(l, claim)?;
    if amount.cmp_u(&c.demand) == core::cmp::Ordering::Greater {
        return Err(told(E_OVER, ""));
    }
    if expiry <= l.now.timestamp {
        return Err(told("E_SETTLE_EXPIRED", "有效期已经过了"));
    }
    Ok(Terms { claim, amount, expiry, demand: c.demand, executable: ladder::settled_at(d, l, c, &amount), writes_off: written_off(d, l, c) })
}

impl Terms {
    pub fn digest(&self, d: &Deal) -> [u8; 32] {
        act_digest(d, &Action::Settle { claim: self.claim, amount: self.amount, expiry: self.expiry })
    }

    pub fn figures(&self) -> Figures {
        let off = self.writes_off.map_or_else(String::new, |w| format!("{}:{}", w.periods, w.amount.to_dec()));
        Figures::of(vec![("executable", self.executable.as_ref().map_or_else(|| "?".to_string(), U256::to_dec)), ("writesOff", off)])
    }
}

pub fn signed_now(d: &Deal, l: &Live, x: &Settle) -> bool {
    let digest = act_digest(d, &Action::Settle { claim: x.claim, amount: x.amount, expiry: x.expiry });
    let sig = bytes_of("签名", &x.sig).unwrap_or_default();
    let first = if x.by == Party::Serving { &d.offer().serving_key } else { &d.terms.paying_key };
    x.sig.is_empty() || signed_by(&digest, &sig, l.current(x.by)) && signed_by(&digest, &sig, first)
}

pub fn stands(l: &Live, x: &Settle) -> bool {
    named::claim(l, x.claim).is_ok() && x.expiry > l.now.timestamp
}

pub fn accept(x: &Settle, serving: Vec<u8>, paying: Vec<u8>) -> Act {
    Act::Settle { claim: x.claim, amount: x.amount, expiry: x.expiry, serving, paying }
}

pub fn pays(l: &Live, c: &Claim) -> Party {
    if miknah_standard::state::claimant(l, c) == Party::Serving.number() { Party::Paying } else { Party::Serving }
}
