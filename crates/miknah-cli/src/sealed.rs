use miknah_seal::keybox::{self, Vault};
use miknah_seal::{Code, Trouble};

pub use crate::home::{open_session as open, store_refused as refused, this_machines};

pub(crate) struct Unlocked {
    pub(crate) account: String,
}

pub(crate) const UNFOUND: &str = "\u{0}machine unfound\u{0}";

pub(crate) fn unfound(e: &miknah_os::machine::Unread) -> String {
    let (token, detail) = unread_word(e);
    format!("{UNFOUND}{token}\u{0}{detail}")
}

fn unlock(now: u64, open: &mut dyn FnMut(u64, Option<&str>)) {
    let pass = std::env::var_os(miknah_seal::credential::PASS_ENV).map(|v| v.into_string().unwrap_or_else(|_| String::from("\u{0}")));
    open(now, pass.as_deref());
    drop(pass);
}

pub fn by_credential<T>(now: u64, open: impl FnOnce(u64, Option<&str>) -> Result<T, Trouble>) -> Result<T, Trouble> {
    let mut open = Some(open);
    let mut got = None;
    unlock(now, &mut |now, pass| {
        if let Some(o) = open.take() {
            got = Some(o(now, pass));
        }
    });
    got.unwrap_or_else(|| Err(Trouble::new(Code::CredentialPassMissing, String::new())))
}

pub(crate) fn unlocked(now: u64, home: &std::path::Path) -> Result<Unlocked, Trouble> {
    let machine = crate::desk::machine_of(home).map_err(|e| Trouble::new(Code::CredentialMissing, unfound(&e)))?;
    let account = miknah_seal::credential::find(&machine)?;
    let mk = by_credential(now, |now, pass| miknah_seal::credential::open(&machine, &account, now, pass))?;
    let mk: [u8; 32] = mk.bytes().try_into().map_err(|_| Trouble::new(Code::CredentialShape, account.clone()))?;
    keybox::hold_master(&mk);
    let vault = Vault::new(machine.clone(), miknah_seal::places::keybox_file_for(&account), miknah_seal::places::keybox_lock_file_for(&account));
    if !keybox::master_is_this(&vault)? {
        miknah_seal::credential::remove(&machine, &account)?;
        return Err(Trouble::new(Code::CredentialShape, format!("{} master", miknah_seal::credential::path(&machine, &account).display())));
    }
    miknah_chain::action::keep_in(std::sync::Arc::new(miknah_send::checked::Logs(miknah_send::checked::Sealed(machine.clone()))));
    Ok(Unlocked { account })
}

pub fn word(c: Code) -> String {
    let mut out = String::new();
    for (i, ch) in format!("{c:?}").chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(ch.to_ascii_uppercase());
    }
    out
}

pub(crate) fn unread_word(e: &miknah_os::machine::Unread) -> (&'static str, String) {
    use miknah_os::machine::Unread;
    match e {
        Unread::NoHome => ("NO_HOME", miknah_os::HOME_VAR.to_string()),
        Unread::NotAbsolute(p) => ("NOT_ABSOLUTE", p.display().to_string()),
        Unread::PointerShape(p) => ("POINTER_SHAPE", p.display().to_string()),
        Unread::Pointer(p, err) => ("POINTER_UNREAD", format!("{}: {err}", p.display())),
    }
}
