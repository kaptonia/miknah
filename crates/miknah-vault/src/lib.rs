#![forbid(unsafe_code)]

pub mod accounts;
pub mod acts;
pub mod add;
pub mod backup;
#[allow(dead_code, unused_imports)]
pub(crate) mod cryptx;
pub mod vfault;
pub mod derive;
pub mod glue;
pub mod kdf;
#[allow(dead_code, unused_imports)]
pub(crate) mod keybox;
pub mod keyfile;
pub mod keystore;
pub mod keyset;
pub mod session;
pub use miknah_store::lock;
pub mod onboard;
pub mod paper;
pub mod payout;
pub mod proxychoice;
pub mod restore;
pub mod rooms;
pub mod rules;
pub mod seam;
pub mod vault;
pub mod whole;
pub mod words;

pub mod chainx;
pub mod chains;
pub mod deploy;
pub mod family;
pub mod firstseat;
pub mod fault;
pub mod feature;
pub mod home;
#[allow(dead_code, unused_imports)]
pub(crate) mod identity;
pub mod landwire;
pub mod lang;
pub mod local;
pub mod machine;
pub mod names;
pub mod own;
pub mod places;
pub mod reading;
pub mod reads;
pub mod records;
pub mod store;
pub mod tokens;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod sign;
pub(crate) use sign::key;
pub mod register;
pub mod rekey;
pub mod roles;
pub mod settings;
pub mod trace;
pub mod turn;
pub mod update;
pub mod when;
pub(crate) use glue::{platform, task};
pub mod secret {
    pub use miknah_os::secret::*;
}

pub mod keys {
    pub use crate::sign::key::{signed_count, Address, Secret};
}

pub mod roll {
    pub use crate::identity::{Registry, Row};
}

pub mod digest {
    pub use crate::cryptx::{strangers, Sha256Stream};
}

pub mod gate {
    pub use crate::keybox::{
        add_pass, begin_lock, change_pin, check_pin, credential_now, drop_credential, drop_pass, issue_credential, local_key, lock, name_key, open_with_credential, open_with_passcode, params, pin_trouble, primary, primary_kind, recoverable, reseal, slot_count, state,
        take_credential_dropped, take_reseal_trouble, tries_left, unlock, Credential, LocalKey, Opened, PinTrouble, PrimaryKind, State, PIN_LEN,
    };
}

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::H2;

    #[inline]
    pub fn mark(feature: miknah_literals::trace::Feature) {
        miknah_literals::trace::mark(feature);
    }
}
