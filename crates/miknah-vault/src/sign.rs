use miknah_store::vault::Seat;

use crate::fault::{Fault, Known};
use crate::roles::Role;
use crate::session::{need_open, Session};
use crate::vfault::{Fault as Refused, R};

#[allow(dead_code)]
#[path = "key.rs"]
pub(crate) mod key;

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
}

impl Purpose {
    pub const fn word(self) -> &'static str {
        match self {
            Purpose::Send => "send",
            Purpose::Agree => "agree",
            Purpose::Consent => "zikaron-consent",
        }
    }
}

pub struct Signer {
    secret: key::Secret,
    address: key::Address,
    role: Role,
    purpose: Purpose,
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
        Ok(Signer { secret: secret_of(address)?, address: want, role, purpose })
    }

    pub fn address(&self) -> key::Address {
        self.address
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

impl miknah_chain::send::PlainSigner for Signer {
    fn from(&self) -> Option<[u8; 20]> {
        (self.purpose == Purpose::Send).then_some(self.address.0)
    }

    fn sign_plain(&self, chain: u64, to: [u8; 20], value: u128, data: &[u8], fees: miknah_chain::send::Fees, nonce: u64) -> Result<(Vec<u8>, [u8; 32]), miknah_chain::rpc::Trouble> {
        self.meant_for(Purpose::Send).map_err(|e| miknah_chain::rpc::Trouble::NotServed(e.detail()))?;
        self.secret.with_tx_key(|k| miknah_chain::send::sign_plain(k, chain, to, value, data, fees, nonce))
    }

    fn seal_at(&self, dir: &std::path::Path) -> Option<miknah_chain::send::Seal> {
        self.meant_for(Purpose::Send).ok()?;
        Some(self.secret.with_tx_key(|k| miknah_chain::send::Seal::of(k, dir)))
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
