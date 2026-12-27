use miknah_amend::compose::{self, BadCell, Sheet};
use miknah_amend::doc::{Amendment, Form};
use miknah_amend::wide::Wide;
use miknah_standard::chain::Live;
use miknah_standard::gate::Act;
use miknah_standard::order::Deal;
use miknah_standard::precheck;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, AMENDMENTS};
use crate::seen::Figures;
use crate::Told;

pub fn from_head(d: &Deal, l: &Live, last: Option<&Amendment>) -> Sheet {
    let o = d.offer();
    match last {
        Some(a) => Sheet::standing(a.deposit_periods, a.deposit_extra.to_dec(), a.bond.to_dec(), a.notice),
        None => Sheet::standing(o.deposit_periods, o.deposit_extra.to_dec(), o.bond.to_dec(), l.head.notice),
    }
}

pub fn running(l: &Live) -> Result<(), Told> {
    if l.stopped() {
        return Err(crate::told("E_AMENDMENT_STOPPED", "期已止,链上不再登记修正案"));
    }
    Ok(())
}

pub fn fresh(l: &Live, a: &Amendment) -> Result<(), Told> {
    if a.seq != l.head.seq + 1 || a.prev != l.head.hash  {
        return Err(Told { name: "E_AMENDMENT_STALE", why: format!("链头是第 {} 环,这一份是第 {} 环", l.head.seq, a.seq), index: Some(l.head.seq) });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Registered,
    ToSign,
    AwaitingOther,
    ToRegister,
    Stale,
}

impl Stage {
    pub const ALL: [Stage; 5] = [Stage::Registered, Stage::ToSign, Stage::AwaitingOther, Stage::ToRegister, Stage::Stale];

    pub const fn word(self) -> &'static str {
        match self {
            Stage::Registered => "registered",
            Stage::ToSign => "toSign",
            Stage::AwaitingOther => "awaitingOther",
            Stage::ToRegister => "toRegister",
            Stage::Stale => "stale",
        }
    }

    pub fn of_word(w: &str) -> Option<Stage> {
        Stage::ALL.into_iter().find(|s| s.word() == w)
    }
}

pub fn stage(l: &Live, a: &Amendment, consents: [bool; 2], me: Party) -> Stage {
    let [serving, paying] = consents;
    let (mine, theirs) = if me == Party::Serving { (serving, paying) } else { (paying, serving) };
    match (mine, theirs) {
        _ if a.seq != l.head.seq + 1 || a.prev != l.head.hash => Stage::Stale,
        (false, _) => Stage::ToSign,
        (true, false) => Stage::AwaitingOther,
        (true, true) => Stage::ToRegister,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct After {
    pub dues: U256,
    pub counted: U256,
    pub deposit: U256,
    pub reserve: U256,
    pub lf: Option<U256>,
    pub bond: U256,
    pub paying: Option<Wide>,
    pub serving: Option<Wide>,
    pub once: Wide,
    pub arrives: u64,
}

impl After {
    pub fn net(&self, p: Party) -> Option<&Wide> {
        if p == Party::Serving { self.serving.as_ref() } else { self.paying.as_ref() }
    }

    pub fn brings(&self, p: Party) -> Option<U256> {
        self.net(p).map(|n| n.or_zero().narrow().unwrap_or(U256::MAX))
    }

    pub fn figures(&self, a: &Amendment) -> Figures {
        let of = |x: &Option<Wide>| x.as_ref().map_or_else(|| "?".to_string(), Wide::to_dec);
        Figures::of(vec![("hash", miknah_galeed::hash::hex_encode(&a.hash)), ("dues", self.dues.to_dec()), ("deposit", self.deposit.to_dec()), ("paying", of(&self.paying)), ("serving", of(&self.serving))])
    }
}

pub fn after(d: &Deal, l: &Live, a: &Amendment) -> Result<After, u8> {
    mark(AMENDMENTS);
    let f = precheck::figures(d, l, a)?;
    let once = a.items.iter().filter(|i| matches!(i.form, Form::Once { .. })).fold(Wide::ZERO, |sum, i| sum.plus(&Wide::signed(&i.amount)));
    let arrives = a.items.iter().filter_map(|i| if let Form::Once { at } = i.form { Some(at) } else { None }).max().unwrap_or(0);
    Ok(After { dues: f.dues, counted: f.counted, deposit: f.escrow.deposit, reserve: f.escrow.reserve, lf: f.escrow.lf, bond: a.bond, paying: f.paying_net, serving: f.serving_net, once, arrives })
}

pub fn walked(d: &Deal, l: &Live, all: &[Option<Amendment>]) -> Vec<Option<After>> {
    let o = d.offer();
    let mut out = Vec::new();
    let mut at = precheck::head_escrow(d).and_then(Result::ok).and_then(|e| {
        let mut at = l.clone();
        (at.head.seq, at.head.hash, at.head.dues, at.head.counted, at.head.notice) = (0, o.terms_hash, o.fee, o.fee, o.notice);
        at.items.own.clear();
        (at.escrow.deposit, at.escrow.reserve, at.escrow.bond, at.escrow.lf) = (e.deposit, e.reserve, o.bond, e.lf?);
        Some(at)
    });
    for a in all {
        let got = a.as_ref().zip(at.as_ref()).and_then(|(a, l)| after(d, l, a).ok());
        at = a.as_ref().zip(at).zip(got.as_ref()).and_then(|((a, mut l), x)| {
            (l.head.seq, l.head.hash, l.head.dues, l.head.counted, l.head.notice) = (a.seq, a.hash, x.dues, x.counted, a.notice);
            (l.escrow.deposit, l.escrow.reserve, l.escrow.bond, l.escrow.lf) = (x.deposit, x.reserve, a.bond, x.lf?);
            let own = a.items.iter().filter_map(|i| if let Form::Own { period } = i.form { Some(miknah_standard::chain::Own { amount: i.amount.size(), period, start: 0 }) } else { None });
            l.items.own.extend(own);
            Some(l)
        });
        out.push(got);
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum No {
    Cell(String),
    Written(miknah_amend::token::Fault),
    Guard(u8),
}

impl From<BadCell> for No {
    fn from(b: BadCell) -> No {
        No::Cell(b.0)
    }
}

pub fn trial(d: &Deal, l: &Live, sheet: &Sheet) -> Result<(Vec<u8>, Amendment, After), No> {
    let (document, a) = compose::document(d.chain, &d.instance, &l.head.hash, l.head.seq + 1, sheet).map_err(No::Written)?;
    let after = after(d, l, &a).map_err(No::Guard)?;
    Ok((document, a, after))
}

pub fn changes_nothing(now: &Sheet, then: &Amendment) -> bool {
    let same = |a: &str, b: String| a == b;
    then.items.is_empty() && then.refs_add.is_empty() && then.refs_remove.is_empty() && now.deposit_periods == then.deposit_periods && same(&now.deposit_extra, then.deposit_extra.to_dec()) && same(&now.bond, then.bond.to_dec()) && now.notice == then.notice
}

pub fn register(a: Amendment, serving: Vec<u8>, paying: Vec<u8>) -> Act {
    Act::Register { amendment: Box::new(a), serving, paying }
}
