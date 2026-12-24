use miknah_store::vault::Seat;

use crate::derive;
use crate::session::Session;
use crate::vfault::{Fault, R};

pub fn outside_key() -> Fault {
    Fault::PartyKey("私钥与密钥文件不能立为身份:密钥文件只用来重开它自己的那本密钥库(vault-rebuild);要添一个身份,用助记词导入(vault-import-words)或新建一把(vault-import)".into())
}

pub fn made(s: &Session, seat: Seat, label: &str, named: bool) -> R<String> {
    let fresh = crate::identity::fresh()?;
    crate::accounts::add_words(s, seat, label, named, &fresh, false)
}

pub fn derive_role(s: &Session, address: &str, role: &str, i: u32) -> R<(String, String)> {
    let mut phrase = s.phrase_for(address)?;
    let seed = crate::words::seed(&phrase);
    miknah_os::wipe_string(&mut phrase);
    let path = derive::path_of(role, i)?;
    let mut key = derive::at(&seed?, &path)?;
    let at = derive::address(&key);
    miknah_os::wipe(&mut key);
    Ok((path, at?))
}
