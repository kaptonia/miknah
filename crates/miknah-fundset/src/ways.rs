use miknah_literals::json::{In, Out};
use miknah_store::settings::Identity;
use miknah_store::vault::Seat;

use crate::fault::{Fault, R};

const K_FUND_OWN: &str = "fundOwn";
const K_PAYOUT_OWN: &str = miknah_vault::payout::OWN;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub at: String,
    pub kept: String,
    pub own: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ways {
    pub fund: Place,
    pub payout: Option<Place>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cell {
    Fund(Seat),
    Payout,
}

impl Cell {
    fn kept(self, t: &Identity) -> &str {
        match self {
            Cell::Fund(Seat::Serving) => &t.serving_fund,
            Cell::Fund(Seat::Paying) => &t.paying_fund,
            Cell::Payout => &t.payout,
        }
    }

    fn slot(self, t: &mut Identity) -> &mut String {
        match self {
            Cell::Fund(Seat::Serving) => &mut t.serving_fund,
            Cell::Fund(Seat::Paying) => &mut t.paying_fund,
            Cell::Payout => &mut t.payout,
        }
    }

    const fn own_member(self) -> &'static str {
        match self {
            Cell::Fund(_) => K_FUND_OWN,
            Cell::Payout => K_PAYOUT_OWN,
        }
    }

    fn view(self, t: &Identity, addr: &str) -> Place {
        let kept = Some(self.kept(t)).filter(|s| miknah_galeed::hexform::is_hex20(s)).map(str::to_ascii_lowercase).unwrap_or_default();
        let own = match t.extra.iter().find(|(n, _)| n == self.own_member()).map(|(_, v)| v) {
            Some(In::Bool(b)) => *b,
            _ => kept.is_empty() || kept.eq_ignore_ascii_case(addr),
        };
        Place { at: if own { addr.to_ascii_lowercase() } else { kept.clone() }, kept, own }
    }
}

pub fn view(t: &Identity, seat: Seat, addr: &str) -> Ways {
    Ways { fund: Cell::Fund(seat).view(t, addr), payout: (seat == Seat::Serving).then(|| Cell::Payout.view(t, addr)) }
}

fn identity(data: &str, addr: &str) -> miknah_store::fault::R<Identity> {
    match miknah_vault::store::read_identity(data, addr) {
        Err(miknah_store::fault::Fault::Missing(_)) => Ok(Identity::default()),
        other => other,
    }
}

pub fn read(data: &str, seat: Seat, addr: &str) -> R<Ways> {
    Ok(view(&identity(data, addr)?, seat, addr))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Edit {
    pub fund: Option<String>,
    pub fund_own: Option<bool>,
    pub payout: Option<String>,
    pub payout_own: Option<bool>,
}

pub fn save(data: &str, writer: &str, now: u64, seat: Seat, addr: &str, e: &Edit) -> R<Ways> {
    crate::mark::mark(crate::mark::FEATURE);
    let judged = judge(e, addr)?;
    let s = miknah_vault::store::open_write(data, writer, now)?;
    let (t, ()) = miknah_vault::store::identity_turn(s.data(), addr, identity, |t| {
        apply(t, seat, &judged);
        (true, Ok(()))
    })?;
    Ok(view(&t, seat, addr))
}

pub fn address(typed: &str, addr: &str) -> R<String> {
    let a = miknah_vault::payout::accept(typed.trim()).map_err(|e| Fault::Address(e.detail()))?;
    if a.bytes().skip(2).all(|b| b == b'0') {
        return Err(Fault::Address(format!("{a} 是零地址")));
    }
    if a.eq_ignore_ascii_case(addr) {
        return Err(Fault::Address(format!("{a} 就是本席的钥,用本席的钥请给 own")));
    }
    Ok(a)
}

fn judge(e: &Edit, addr: &str) -> R<Edit> {
    let at = |a: &Option<String>| a.as_deref().map(|a| address(a, addr)).transpose();
    Ok(Edit { fund: at(&e.fund)?, fund_own: e.fund_own, payout: at(&e.payout)?, payout_own: e.payout_own })
}

fn own(t: &mut Identity, member: &str, on: bool) {
    t.extra.retain(|(n, _)| n != member);
    t.extra.push((member.to_string(), In::Bool(on)));
}

fn apply(t: &mut Identity, seat: Seat, j: &Edit) {
    let cells = [(Cell::Fund(seat), &j.fund, j.fund_own), (Cell::Payout, &j.payout, j.payout_own)];
    for (cell, given, on) in cells {
        if let Some(a) = given {
            *cell.slot(t) = a.clone();
            own(t, cell.own_member(), false);
        }
        if let Some(on) = on {
            own(t, cell.own_member(), on);
        }
    }
}

impl Place {
    pub fn set(&self) -> Option<&str> {
        Some(self.at.as_str()).filter(|a| !a.is_empty())
    }
}

pub fn fund_rows(w: &Ways) -> Vec<(&'static str, Out)> {
    vec![("fund", Out::S(w.fund.at.clone())), ("own", Out::B(w.fund.own))]
}

pub fn payout_rows(w: &Ways, addr: &str) -> Vec<(&'static str, Out)> {
    let p = w.payout.as_ref();
    vec![("key", Out::S(addr.to_ascii_lowercase())), ("payout", Out::S(p.map(|p| p.at.clone()).unwrap_or_default())), ("payoutOwn", Out::B(p.is_some_and(|p| p.own)))]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "0x00000000000000000000000000000000000000a1";
    const OUTSIDE: &str = "0x00000000000000000000000000000000000000b2";
    const OTHER: &str = "0x00000000000000000000000000000000000000c3";

    fn with(edits: &[Edit], seat: Seat) -> Ways {
        let mut t = Identity::default();
        for e in edits {
            apply(&mut t, seat, &judge(e, ME).expect("taken"));
        }
        view(&Identity::open(&t.seal()).expect("reads back"), seat, ME)
    }

    #[test]
    fn a_seat_that_set_nothing_pays_from_its_own_key_and_is_paid_to_it() {
        let own = Place { at: ME.into(), kept: String::new(), own: true };
        assert_eq!(with(&[], Seat::Serving), Ways { fund: own.clone(), payout: Some(own.clone()) });
        assert_eq!(with(&[], Seat::Paying), Ways { fund: own, payout: None }, "the paying side is paid nowhere but its fund");
    }

    #[test]
    fn an_address_given_is_used_and_kept_under_the_switch() {
        let given = Edit { fund: Some(OUTSIDE.into()), ..Edit::default() };
        assert_eq!(with(&[given.clone()], Seat::Paying).fund, Place { at: OUTSIDE.into(), kept: OUTSIDE.into(), own: false });
        let on = Edit { fund_own: Some(true), ..Edit::default() };
        assert_eq!(with(&[given.clone(), on.clone()], Seat::Paying).fund, Place { at: ME.into(), kept: OUTSIDE.into(), own: true }, "victim: one who turns the switch on for a day and has to find his vault's address again");
        let off = Edit { fund_own: Some(false), ..Edit::default() };
        assert_eq!(with(&[given, on, off.clone()], Seat::Paying).fund.at, OUTSIDE);
        assert_eq!(with(&[off], Seat::Paying).fund.set(), None, "off with no address: no fund is set, and none is made up");
    }

    #[test]
    fn the_fund_and_the_payout_change_each_alone() {
        let w = with(&[Edit { fund: Some(OUTSIDE.into()), ..Edit::default() }, Edit { payout: Some(OTHER.into()), ..Edit::default() }], Seat::Serving);
        assert_eq!((w.fund.at.as_str(), w.payout.as_ref().map(|p| p.at.as_str())), (OUTSIDE, Some(OTHER)), "victim: a party whose income goes to the vault he set for the bond");
        let back = with(&[Edit { fund: Some(OUTSIDE.into()), payout: Some(OTHER.into()), ..Edit::default() }, Edit { payout_own: Some(true), ..Edit::default() }], Seat::Serving);
        assert_eq!((back.fund.at.as_str(), back.payout.map(|p| p.at)), (OUTSIDE, Some(ME.into())));
    }

    #[test]
    fn a_bad_address_changes_nothing_and_ones_own_key_is_the_switch() {
        for bad in ["", "0x", "0x12", "0x0000000000000000000000000000000000000000", ME, "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAEd"] {
            let e = Edit { payout: Some(OTHER.into()), fund: Some(bad.into()), ..Edit::default() };
            assert_eq!(judge(&e, ME).map_err(|f| f.name()), Err("E_VAULT_ADDRESS"), "victim: one who mistypes the place his money goes to: {bad}");
        }
        assert_eq!(address("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed", ME).as_deref(), Ok("0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed"));
    }

    #[test]
    fn what_the_vault_crate_wrote_before_reads_the_same() {
        let kept = Identity { payout: OTHER.into(), ..Identity::default() };
        assert_eq!(view(&kept, Seat::Serving, ME).payout.map(|p| (p.at, p.own)), Some((OTHER.into(), false)));
        let mine = Identity { serving_fund: ME.into(), ..Identity::default() };
        assert!(view(&mine, Seat::Serving, ME).fund.own);
    }
}
