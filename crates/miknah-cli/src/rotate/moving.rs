use miknah_chain::send::{Again, Deed};
use miknah_chain::{view, Net};
use miknah_standard::call;
use miknah_standard::chain::Asked;
use miknah_standard::order::addr_of;
use miknah_store::vault::Seat;
use miknah_terms::u256::U256;
use miknah_vault::sign::Signer;

use super::cost;
use super::list::{self, native};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::{no_fee, One, Rest, Sending};

pub const REFUSED: &str = "TransferFailed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Ready,
    Moved,
    Short,
    Refused,
    Kept,
}

impl State {
    pub const fn word(self) -> &'static str {
        match self {
            State::Ready => "ready",
            State::Moved => "moved",
            State::Short => "short",
            State::Refused => "refused",
            State::Kept => "kept",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    pub seat: Seat,
    pub chain: u64,
    pub token: Option<String>,
    pub amount: String,
    pub fee: String,
    pub state: State,
    pub stays: Vec<String>,
    pub fixed: bool,
}

pub fn wei(x: &U256) -> u128 {
    x.to_dec().parse().unwrap_or(u128::MAX)
}

pub struct Mover<'a> {
    pub run: Sending<'a>,
    pub seat: Seat,
    pub old: &'a str,
    pub new: &'a str,
    pub chain: u64,
}

impl<'a> Mover<'a> {
    pub fn on(c: &'a Ctx, seat: Seat, old: &'a str, new: &'a str, chain: u64) -> R<Mover<'a>> {
        Ok(Mover { run: Sending { c, net: c.net(chain)?, who: old.to_string() }, seat, old, new, chain })
    }

    pub fn net(&self) -> &Net {
        &self.run.net
    }

    pub fn at(&self) -> R<Asked<'_>> {
        Ok(Asked { net: &self.run.net, at: view::height(&self.run.net)?.0 })
    }

    pub fn sends(&self, who: &str, to: &str, value: u128, data: Vec<u8>, again: Again, what: &str) -> R<()> {
        self.signs(who, &Deed { to: addr_of("收件", to)?, value, data, again, pushes: 0, route: false }, None, what).map(drop)
    }

    pub fn sends_rest(&self, rest: Rest, what: &str) -> R<u128> {
        let one = self.signs(self.old, &rest.deed, Some(rest.priced), what)?;
        Ok(self.run.left_with(&one.tx).unwrap_or(rest.deed.value))
    }

    fn signs(&self, who: &str, deed: &Deed, priced: Option<(miknah_chain::send::Priced, &'static str)>, what: &str) -> R<One> {
        self.run.c.left_to_the_desktop()?;
        let signer = Signer::handing(self.run.c.session()?, self.old, self.new, who)?;
        let run = Sending { c: self.run.c, net: self.run.net.clone(), who: who.to_string() };
        run.handed(&signer, deed, priced, what)
    }

    pub fn to_new(&self, again: Again) -> R<Deed> {
        Ok(Deed { to: addr_of("新钥", self.new)?, value: 0, data: Vec::new(), again, pushes: 0, route: false })
    }

    pub fn costs(&self, tokens: &[String]) -> R<cost::Coin> {
        let at = self.at()?;
        let mut sum = cost::Coin { wei: 0, fixed: false };
        for t in tokens {
            let amount = self.held(t)?;
            if !amount.is_zero() {
                let one = cost::coin(&at, self.old, self.new, t, &amount)?;
                sum = cost::Coin { wei: sum.wei.saturating_add(one.wei), fixed: sum.fixed || one.fixed };
            }
        }
        Ok(sum)
    }

    pub fn held(&self, token: &str) -> R<U256> {
        let at = self.at()?;
        Ok(at.held_one(token, self.old)?.unwrap_or(U256::ZERO))
    }

    fn row(&self, token: Option<&str>, amount: String, state: State) -> Moved {
        Moved { seat: self.seat, chain: self.chain, token: token.map(str::to_string), amount, fee: String::new(), state, stays: Vec::new(), fixed: false }
    }

    pub fn coin(&self, token: &str, out: &mut Vec<Moved>) -> R<bool> {
        let amount = self.held(token)?;
        if amount.is_zero() {
            return Ok(false);
        }
        let takes = || list::pushes(&self.at()?, self.old, token, self.new, &amount);
        let gone = if takes()? { self.sends(self.old, token, 0, call::transfer(self.new, &amount)?, Again::Another, "handCoin") } else { Err(Fault::named(REFUSED, token.to_string())) };
        let state = match gone {
            Ok(()) => State::Moved,
            Err(e) if e.token() != REFUSED && takes()? => return Err(e),
            Err(_) => State::Refused,
        };
        out.push(self.row(Some(token), amount.to_dec(), state));
        Ok(state == State::Refused)
    }

    pub fn coins(&self, leave: bool, out: &mut Vec<Moved>) -> (Vec<String>, Option<Fault>) {
        let (mut stays, mut stop) = (Vec::new(), None);
        for t in list::coins_of(self.run.c, self.chain) {
            let got = if leave { Ok(!self.held(&t).is_ok_and(|x| x.is_zero())) } else { self.coin(&t, out) };
            match got {
                Ok(false) => continue,
                Ok(true) => {}
                Err(e) => drop(stop.get_or_insert(e)),
            }
            stays.push(t);
        }
        (stays, stop)
    }

    pub fn rest(&self, stays: &[String], out: &mut Vec<Moved>) -> R<()> {
        let has = |m: &Mover<'_>| m.at().and_then(|at| native(at.net, m.old, at.at)).map(|x| wei(&x));
        if has(self)? == 0 {
            return Ok(());
        }
        let coins = self.costs(stays)?;
        let mut last = None;
        for tries in 0..3u128 {
            let at = self.at()?;
            let fee = cost::gives(&at, self.old, self.new)?;
            let least = coins.wei.saturating_mul(5) / 4 + fee.saturating_mul(stays.len() as u128);
            let row = |amount: u128, state: State| Moved { fee: fee.to_string(), fixed: state == State::Kept && coins.fixed, stays: if state == State::Kept { stays.to_vec() } else { Vec::new() }, ..self.row(None, amount.to_string(), state) };
            let left = self.run.rest(&self.to_new(Again::Rest)?, least.saturating_add(fee / 10 * tries))?;
            let Some(left) = left else {
                out.push(row(has(self)?, if stays.is_empty() { State::Short } else { State::Kept }));
                return Ok(());
            };
            match self.sends_rest(left, "handRest") {
                Ok(value) => {
                    out.push(row(value, State::Moved));
                    if !stays.is_empty() {
                        out.push(row(has(self).unwrap_or(least), State::Kept));
                    }
                    return Ok(());
                }
                Err(e) if no_fee(&e) => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        last.map_or(Ok(()), Err)
    }
}
