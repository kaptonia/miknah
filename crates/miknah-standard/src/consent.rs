use miknah_amend::doc::Amendment;
use miknah_literals::constants as k7;
use miknah_terms::derive::{Action, Party};
use miknah_terms::sig;
use miknah_terms::u256::U256;

use crate::chain::{Asked, Live};
use crate::fault::R;
use crate::order::{hex_of, Deal};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Paper {
    Offer,
    Contract,
    Amendment { seq: u64 },
    Act(Action),
}

impl Paper {
    pub fn name(&self) -> &'static str {
        match self {
            Paper::Offer => "Offer",
            Paper::Contract => "ContractTerms",
            Paper::Amendment { .. } => "Amendment",
            Paper::Act(a) => a.name(),
        }
    }
}

pub fn act_digest(d: &Deal, a: &Action) -> [u8; 32] {
    d.digest(&a.struct_hash())
}

pub fn papers(d: &Deal, amendments: &[Amendment], claims: u64, settles: &[(u64, U256, u64)]) -> Vec<(Paper, [u8; 32])> {
    let mut out = vec![(Paper::Offer, d.offer_digest()), (Paper::Contract, d.contract_digest())];
    out.extend(amendments.iter().map(|a| (Paper::Amendment { seq: a.seq }, a.digest())));
    let filed = d.offer().claim_types.iter().enumerate().flat_map(|(t, c)| (1..c.ladder.len()).map(move |r| Action::FileClaim { claim_type: t as u64, rung: r as u64 }));
    let of_claim = (0..claims).flat_map(|claim| [Action::RespondPay { claim }, Action::Contest { claim }, Action::FollowUp { claim }]);
    let settled = settles.iter().map(|(claim, amount, expiry)| Action::Settle { claim: *claim, amount: *amount, expiry: *expiry });
    out.extend(filed.chain(of_claim).chain(settled).chain([Action::Terminate, Action::Release]).map(|a| (Paper::Act(a), act_digest(d, &a))));
    out
}

pub fn signed_by(digest: &[u8; 32], slot: &[u8], key: &str) -> bool {
    !slot.is_empty() && sig::verify(digest, &hex_of(slot), &key.to_ascii_lowercase()).is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    Current,
    Former,
    Nobody,
}

pub fn whose(asked: &Asked<'_>, digest: &[u8; 32], slot: &str, current: &str) -> R<Whose> {
    let Ok(signer) = sig::signer(digest, slot) else { return Ok(Whose::Nobody) };
    if signer.eq_ignore_ascii_case(current) {
        return Ok(Whose::Current);
    }
    Ok(if asked.current(&signer)?.eq_ignore_ascii_case(current) { Whose::Former } else { Whose::Nobody })
}

pub struct Consenting<'a> {
    pub key: &'a str,
    pub current: &'a str,
    pub digest: [u8; 32],
    pub slot: &'a [u8],
    pub sender: &'a str,
}

impl Consenting<'_> {
    pub fn given(&self, asked: &Asked<'_>) -> R<bool> {
        if !self.slot.is_empty() {
            return Ok(signed_by(&self.digest, self.slot, self.current));
        }
        Ok(self.sender.eq_ignore_ascii_case(self.current) || asked.consented(self.key, &self.digest)?)
    }

    pub fn opens(&self, asked: &Asked<'_>) -> R<bool> {
        if !self.slot.is_empty() && !self.key.eq_ignore_ascii_case(self.current) {
            return Ok(false);
        }
        self.given(asked)
    }
}

pub fn slot_that_stands(asked: &Asked<'_>, key: &str, digest: &[u8; 32], slot: Vec<u8>) -> R<Vec<u8>> {
    if slot.is_empty() || signed_by(digest, &slot, &asked.current(key)?) || !asked.consented(key, digest)? {
        return Ok(slot);
    }
    Ok(Vec::new())
}

pub fn key_of(d: &Deal, p: Party) -> &str {
    match p {
        Party::Serving => &d.offer().serving_key,
        Party::Paying => &d.terms.paying_key,
    }
}

pub fn fund_now<'a>(d: &'a Deal, l: &'a Live, p: Party) -> &'a str {
    let (fund, key) = match p {
        Party::Serving => (&d.offer().serving_fund, &d.offer().serving_key),
        Party::Paying => (&d.terms.paying_fund, &d.terms.paying_key),
    };
    if fund.eq_ignore_ascii_case(key) { l.current(p) } else { fund }
}

pub fn payout_now<'a>(d: &'a Deal, l: &'a Live) -> &'a str {
    let o = d.offer();
    if o.serving_payout.eq_ignore_ascii_case(&o.serving_key) { l.current(Party::Serving) } else { &o.serving_payout }
}

pub fn from_logic(emitter: &str) -> bool {
    emitter.eq_ignore_ascii_case(k7::LOGIC)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ladder::tests::live;
    use crate::order::tests::{a, deal};

    #[test]
    fn every_digest_a_contract_can_be_consented_to_is_named_once() {
        let d = deal(|_| {});
        let all = papers(&d, &[], 2, &[(1, U256::from_u64(40), 9)]);
        let names: Vec<&str> = all.iter().map(|(p, _)| p.name()).collect();
        assert_eq!(names, ["Offer", "ContractTerms", "FileClaim", "FileClaim", "FileClaim", "RespondPay", "Contest", "FollowUp", "RespondPay", "Contest", "FollowUp", "Settle", "Terminate", "Release"]);
        let mut digests: Vec<[u8; 32]> = all.iter().map(|(_, x)| *x).collect();
        digests.sort_unstable();
        digests.dedup();
        assert_eq!(digests.len(), all.len(), "victim: one told a stranger's consent is a paper of his own");
    }

    #[test]
    fn a_fund_written_as_the_partys_key_follows_the_key_and_any_other_address_stays() {
        let d = deal(|_| {});
        let mut l = live(&d, 10_000);
        l.paying = a(0x22);
        assert_eq!((fund_now(&d, &l, Party::Paying), fund_now(&d, &l, Party::Serving)), (a(0x22).as_str(), a(1).as_str()), "victim: one who grants the allowance from a key the contract no longer pulls from");
        let elsewhere = deal(|o| (o.serving_fund, o.serving_payout) = (a(6), a(7)));
        l.serving = a(0x11);
        assert_eq!((fund_now(&elsewhere, &l, Party::Serving), payout_now(&elsewhere, &l)), (a(6).as_str(), a(7).as_str()));
        assert_eq!(payout_now(&d, &l), a(0x11));
    }
}
