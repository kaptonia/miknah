use miknah_store::vault::Seat;

use crate::fault::{Fault, Known};
use crate::roles::Role;
use crate::session::{need_open, Session};
use crate::vfault::{Fault as Refused, R};

#[allow(dead_code)]
#[path = "key.rs"]
pub mod key;

pub(crate) fn secret_of(addr: &str) -> Result<key::Secret, Fault> {
    crate::records::seat_of(addr)?;
    let want = key::Address::parse(addr).ok_or_else(|| Fault::known(Known::NoIdentity, addr.to_string()))?;
    key::load_at(&crate::places::key_slot(&want))?.filter(|s| s.address() == Some(want)).ok_or_else(|| Fault::known(Known::KeyNotStored, addr.to_string()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Send,
    Agree,
    Consent,
    Post,
}

impl Purpose {
    pub const fn word(self) -> &'static str {
        match self {
            Purpose::Send => "send",
            Purpose::Agree => "agree",
            Purpose::Consent => "zikaron-consent",
            Purpose::Post => "case-messages",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    Every,
    Chain(u64),
    Handing { from: key::Address, to: key::Address },
    Former { from: key::Address, to: key::Address },
}

pub struct Signer {
    secret: key::Secret,
    address: key::Address,
    role: Role,
    purpose: Purpose,
    reach: Reach,
}

fn was_ours(row: &crate::identity::Row, role: Role, who: key::Address) -> bool {
    row.office(role).is_some_and(|o| o.generation > 0 && (o.former.contains(&who.0) || row.address(role) == Some(who)))
}

fn hands_on(from: key::Address, to: key::Address, signer: key::Address, at: [u8; 20], data: &[u8]) -> bool {
    let word = |a: key::Address| [&[0u8; 12][..], &a.0].concat();
    let args = |f: &str| miknah::cryptox::keccak256(f.as_bytes())[..4].to_vec();
    let book = key::Address::parse(miknah_literals::constants::SUCCESSION_BOOK).is_some_and(|b| b.0 == at);
    if signer == to {
        return book && data == [args("accede(address)"), word(from)].concat();
    }
    let given = at == to.0 && data.is_empty();
    let coins = data.len() == 68 && data[..36] == [args("transfer(address,uint256)"), word(to)].concat();
    signer == from && (given || coins || book && data == [args("declare(address)"), word(to)].concat())
}

fn leaves(from: key::Address, to: key::Address, at: [u8; 20], data: &[u8]) -> bool {
    hands_on(from, to, from, at, data) && !key::Address::parse(miknah_literals::constants::SUCCESSION_BOOK).is_some_and(|b| b.0 == at)
}

fn finishes(chain: u64, at: [u8; 20], data: &[u8]) -> bool {
    use miknah_literals::{constants as k7, ethbridge};
    let is = |addr: &str| key::Address::parse(addr).is_some_and(|a| a.0 == at);
    let calls = |sig: &str| data.get(..4) == Some(&miknah::cryptox::keccak256(sig.as_bytes())[..4]);
    let claims = k7::protocol(chain, k7::Protocol::CctpTransmitter).is_some_and(is) && calls("receiveMessage(bytes,bytes)");
    let portal = ethbridge::WITHDRAW_LANES.iter().any(|l| l.to == chain && is(l.portal));
    let withdraws = portal && ["proveWithdrawalTransaction((uint256,address,address,uint256,uint256,bytes),uint256,(bytes32,bytes32,bytes32,bytes32),bytes[])", "finalizeWithdrawalTransaction((uint256,address,address,uint256,uint256,bytes))"].iter().any(|f| calls(f));
    let known = |who: &[u8]| k7::spenders(chain).iter().any(|x| key::Address::parse(x).is_some_and(|a| a.0[..] == *who));
    let revokes = data.len() == 68 && calls("approve(address,uint256)") && known(&data[16..36]) && data[36..].iter().all(|b| *b == 0);
    claims || withdraws || revokes
}

fn listed(row: &crate::identity::Row, role: Role, who: key::Address) -> Result<bool, Fault> {
    for slot in [crate::places::seed_slot(&row.id), crate::places::seed_next_slot(&row.id)] {
        let Some(mut raw) = crate::keybox::get(&slot)? else { continue };
        let entropy = <[u8; crate::family::ENTROPY_BYTES]>::try_from(raw.as_slice());
        miknah_os::wipe(&mut raw);
        let Ok(mut e) = entropy else { continue };
        let made = key::derived(&e, role).and_then(|k| k.address());
        miknah_os::wipe(&mut e);
        if made == Some(who) {
            return Ok(true);
        }
    }
    Ok(false)
}

impl Signer {
    pub fn of(s: &Session, seat: Seat, address: &str, purpose: Purpose) -> R<Signer> {
        need_open(s)?;
        crate::records::bind(s.data())?;
        let want = key::Address::parse(address).ok_or_else(|| Refused::NoIdentity(address.to_string()))?;
        let (row, role) = crate::records::seat_of(address)?;
        if role != crate::vault::role_of(seat) {
            return Err(Refused::NoIdentity(format!("{address} 是{}席的钥,不签{}席的文书", crate::accounts::word(crate::vault::seat_of(role)), crate::accounts::word(seat))));
        }
        if row.current(role) != Some(want) {
            return Err(Refused::NoIdentity(format!("{address} 已不是这一席的现行钥,不再签任何文书")));
        }
        if !listed(&row, role, want)? {
            return Err(Refused::PartyKey(format!("{address} 不是由本机的助记词照派生表得出的钥,不签")));
        }
        Ok(Signer { secret: secret_of(address)?, address: want, role, purpose, reach: Reach::Every })
    }

    pub fn on(s: &Session, seat: Seat, address: &str, purpose: Purpose, chain: u64) -> R<Signer> {
        need_open(s)?;
        crate::records::bind(s.data())?;
        let want = key::Address::parse(address).ok_or_else(|| Refused::NoIdentity(address.to_string()))?;
        let (row, role) = crate::records::seat_of(address)?;
        let held = crate::accounts::office_on(s.data(), address, chain)?;
        if row.current(role) == Some(want) && held.eq_ignore_ascii_case(address) {
            return Signer::of(s, seat, address, purpose);
        }
        if role != crate::vault::role_of(seat) || !held.eq_ignore_ascii_case(address) {
            return Err(Refused::NoIdentity(format!("{address} 在第 {chain} 条链上不是这一席的现行钥,不再签任何文书")));
        }
        if !was_ours(&row, role, want) && !listed(&row, role, want)? {
            return Err(Refused::PartyKey(format!("{address} 不是由本机的助记词照派生表得出的钥,不签")));
        }
        Ok(Signer { secret: secret_of(address)?, address: want, role, purpose, reach: Reach::Chain(chain) })
    }

    pub fn handing(s: &Session, from: &str, to: &str, signer: &str) -> R<Signer> {
        need_open(s)?;
        crate::records::bind(s.data())?;
        let of = |a: &str| key::Address::parse(a).ok_or_else(|| Refused::NoIdentity(a.to_string()));
        let (from, to, want) = (of(from)?, of(to)?, of(signer)?);
        let (row, role) = crate::records::seat_of(&to.hex())?;
        let next = row.office(role).and_then(|o| o.next).map(key::Address);
        let mine = [row.current(role), next].contains(&Some(to)) && (row.current(role) == Some(from) || was_ours(&row, role, from));
        if !mine || from == to || ![from, to].contains(&want) {
            return Err(Refused::NoIdentity(format!("{signer} 不在这一席的交接里")));
        }
        Ok(Signer { secret: secret_of(signer)?, address: want, role, purpose: Purpose::Send, reach: Reach::Handing { from, to } })
    }

    pub fn former(s: &Session, from: &str, to: &str) -> R<Signer> {
        let made = Signer::handing(s, from, to, from)?;
        let to = key::Address::parse(to).ok_or_else(|| Refused::NoIdentity(to.to_string()))?;
        Ok(Signer { reach: Reach::Former { from: made.address, to }, ..made })
    }

    pub fn post(s: &Session, address: &str) -> R<Signer> {
        need_open(s)?;
        crate::records::bind(s.data())?;
        let (_, role) = crate::records::seat_of(address)?;
        Signer::of(s, crate::vault::seat_of(role), address, Purpose::Post)
    }

    pub fn address(&self) -> key::Address {
        self.address
    }

    pub fn may(&self, chain: u64, to: [u8; 20], data: &[u8]) -> bool {
        match self.reach {
            Reach::Every => true,
            Reach::Chain(c) => c == chain,
            Reach::Handing { from, to: heir } => hands_on(from, heir, self.address, to, data),
            Reach::Former { from, to: heir } => leaves(from, heir, to, data) || finishes(chain, to, data),
        }
    }

    pub fn seat(&self) -> Seat {
        crate::vault::seat_of(self.role)
    }

    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    fn meant_for(&self, asked: Purpose) -> R<()> {
        if self.purpose == asked {
            return Ok(());
        }
        Err(Refused::PartyKey(format!("这把钥是为 {} 取出的,不用来 {}", self.purpose.word(), asked.word())))
    }

    pub fn agree(&self, digest: &[u8; 32]) -> R<String> {
        self.meant_for(Purpose::Agree)?;
        let (r, s, v) = self.secret.with_sign_key(|k| miknah::cryptox::sign_digest(k, digest)).ok_or_else(|| Refused::from(Fault::known(Known::SignFailed, self.address.hex())))?;
        let mut b = [0u8; 65];
        b[..32].copy_from_slice(&r);
        b[32..64].copy_from_slice(&s);
        b[64] = v;
        Ok(miknah::hexfmt::encode(&b))
    }

    pub fn consent(&self, root: &str) -> R<miknah_glue::face::Consent> {
        self.meant_for(Purpose::Consent)?;
        let root = key::Address::parse(root).ok_or_else(|| Refused::Address(root.to_string()))?;
        let seat = crate::roles::Role::ALL.iter().position(|r| *r == self.role).unwrap_or_default();
        let role = miknah_literals::literals::CONSENT_ROLES[seat];
        let (r, a) = (root.hex(), self.address.hex());
        let sig = self.secret.with_sign_key(|k| miknah_glue::face::consent::sign(k, &r, &a, role)).ok_or_else(|| Refused::from(Fault::known(Known::SignFailed, miknah_glue::face::DOMAIN.to_string())))?;
        Ok(miknah_glue::face::Consent { root: root.0, address: self.address.0, role: role.to_string(), sig })
    }
}

fn expand(secret: &key::Secret, address: key::Address, info: &str) -> R<[u8; 32]> {
    let mut out = [0u8; 32];
    secret
        .with_sign_key(|k| hkdf::Hkdf::<sha2::Sha256>::new(None, k).expand(info.as_bytes(), &mut out))
        .map_err(|_| Refused::from(Fault::known(Known::SignFailed, address.hex())))?;
    Ok(out)
}

pub(crate) fn expanded_of(s: &Session, address: &str, info: &str) -> R<[u8; 32]> {
    need_open(s)?;
    crate::records::bind(s.data())?;
    let want = key::Address::parse(address).ok_or_else(|| Refused::NoIdentity(address.to_string()))?;
    let (row, role) = crate::records::seat_of(address)?;
    if row.current(role) != Some(want) && was_ours(&row, role, want) {
        return expand(&secret_of(address)?, want, info);
    }
    Signer::post(s, address)?.expanded(info)
}

impl Signer {
    pub fn expanded(&self, info: &str) -> R<[u8; 32]> {
        self.meant_for(Purpose::Post)?;
        expand(&self.secret, self.address, info)
    }

    pub fn text(&self, text: &str) -> R<[u8; 65]> {
        self.meant_for(Purpose::Post)?;
        let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        b.extend_from_slice(text.as_bytes());
        let digest = miknah::cryptox::keccak256(&b);
        let (r, s, v) = self.secret.with_sign_key(|k| miknah::cryptox::sign_digest(k, &digest)).ok_or_else(|| Refused::from(Fault::known(Known::SignFailed, self.address.hex())))?;
        let mut out = [0u8; 65];
        out[..32].copy_from_slice(&r);
        out[32..64].copy_from_slice(&s);
        out[64] = v;
        Ok(out)
    }
}

impl miknah_chain::send::PlainSigner for Signer {
    fn from(&self) -> Option<[u8; 20]> {
        (self.purpose == Purpose::Send).then_some(self.address.0)
    }

    fn sign_plain(&self, chain: u64, to: [u8; 20], value: u128, data: &[u8], fees: miknah_chain::send::Fees, nonce: u64) -> Result<(Vec<u8>, [u8; 32]), miknah_chain::rpc::Trouble> {
        self.meant_for(Purpose::Send).map_err(|e| miknah_chain::rpc::Trouble::NotServed(e.detail()))?;
        if !self.may(chain, to, data) {
            return Err(miknah_chain::rpc::Trouble::NotServed(format!("{} 只在交接里用,不签这一笔", self.address.hex())));
        }
        self.secret.with_tx_key(|k| miknah_chain::send::sign_plain(k, chain, to, value, data, fees, nonce))
    }

    fn seal_at(&self, dir: &std::path::Path) -> Option<miknah_chain::send::Seal> {
        self.meant_for(Purpose::Send).ok()?;
        Some(self.secret.with_tx_key(|k| miknah_chain::send::Seal::of(k, dir)))
    }
}

#[cfg(test)]
mod former_tests {
    use super::*;

    #[test]
    fn a_former_key_signs_only_what_hands_its_money_on_or_ends_what_it_began() {
        let (from, to, other) = (key::Address([1; 20]), key::Address([2; 20]), key::Address([3; 20]));
        let at = |a: &str| key::Address::parse(a).expect("an address").0;
        let call = |sig: &str, words: &[&[u8]]| [&miknah::cryptox::keccak256(sig.as_bytes())[..4], &words.concat()].concat();
        let padded = |a: &[u8; 20]| [&[0u8; 12][..], a].concat();
        let may = |chain: u64, a: [u8; 20], d: &[u8]| leaves(from, to, a, d) || finishes(chain, a, d);
        let transfer = |who: &key::Address| call("transfer(address,uint256)", &[&padded(&who.0), &[9; 32]]);
        assert!(may(1, to.0, &[]) && may(1, [7; 20], &transfer(&to)));
        assert!(!may(1, other.0, &[]) && !may(1, [7; 20], &transfer(&other)), "victim: one whose replaced key still pays a stranger");
        let (book, transmitter) = (at(miknah_literals::constants::SUCCESSION_BOOK), at("0x81D40F21F12A8F0E3252Bccb954D722d4c464B64"));
        assert!(!may(1, book, &call("declare(address)", &[&padded(&to.0)])));
        assert!(may(10, transmitter, &call("receiveMessage(bytes,bytes)", &[])) && !may(10, other.0, &call("receiveMessage(bytes,bytes)", &[])));
        assert!(!may(31_337, transmitter, &call("receiveMessage(bytes,bytes)", &[])), "a chain the list does not have");
        let router = at("0x68b3465833fb72A70ecDF485E0e4C7bD8665Fc45");
        let approve = |who: &[u8; 20], n: u8| call("approve(address,uint256)", &[&padded(who), &[n; 32]]);
        assert!(may(1, [7; 20], &approve(&router, 0)));
        assert!(!may(1, [7; 20], &approve(&router, 1)) && !may(1, [7; 20], &approve(&other.0, 0)), "victim: one whose replaced key grants an allowance");
        let portal = at("0xbEb5Fc579115071764c7423A4f12eDde41f106Ed");
        assert!(may(1, portal, &call("finalizeWithdrawalTransaction((uint256,address,address,uint256,uint256,bytes))", &[])) && !may(1, portal, &call("depositTransaction(address,uint256,uint64,bool,bytes)", &[])));
    }
}

#[cfg(test)]
mod slot_tests {
    use crate::fault::Known;
    use crate::{key, keybox, places};

    #[test]
    fn a_slot_holding_another_addresss_key_is_refused_for_that_slot_alone() {
        let _data = crate::testing::landed();
        let (a, b) = (key::generate().expect("A"), key::generate().expect("B"));
        let (addr_a, addr_b) = (a.address().expect("A's address"), b.address().expect("B's address"));
        let (slot_a, slot_b) = (places::key_slot(&addr_a), places::key_slot(&addr_b));
        assert_eq!(places::slot_address(&slot_b), Some(addr_b), "a key slot's name reads back as its address");
        assert_eq!(places::slot_address(places::key_account()), None, "the original slot is named by no address");
        assert_eq!(places::slot_address(&places::seed_slot(&addr_a.hex())), None, "nor is a seed slot");
        key::install(Some(&slot_a), &a).expect("A in its own slot");
        key::install(Some(&slot_b), &a).expect("A in B's slot");
        let refused = key::load(Some(&slot_b)).err().expect("another address's key is refused");
        assert_eq!(refused.which(), Some(Known::KeyMalformed));
        assert!(refused.tail().contains(&slot_b), "the slot is named: {}", refused.tail());
        assert_eq!(key::load(Some(&slot_a)).expect("its own key reads").and_then(|k| k.address()), Some(addr_a), "the other slot reads as before");
        key::install(Some(&slot_b), &b).expect("B back in its slot");
        assert_eq!(key::load(Some(&slot_b)).expect("reads now").and_then(|k| k.address()), Some(addr_b));
        keybox::put(places::key_account(), &[7u8; 32]).expect("the original slot");
        assert!(key::load(Some(places::key_account())).expect("the original slot reads").is_some(), "unchecked: named by no address");
    }
}
