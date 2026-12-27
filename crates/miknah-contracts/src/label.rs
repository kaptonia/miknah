use miknah_addrbook::{Bad, Entry, Write};
use miknah_store::record::Kind;
use miknah_store::seam::Box_;

use crate::{Why, a5w, why};

pub const ADDRESS: &str = "address";
pub const NAME: &str = "name";

pub const E_ADDRESS: &str = "E_BOOK_ADDRESS";
pub const E_LABEL: &str = "E_BOOK_LABEL";
pub const E_NAMED: &str = "E_BOOK_NAMED";
pub const E_NOT_IN: &str = "E_BOOK_NOT_IN";

fn id_of(address: &str) -> String {
    format!("label-{}", address.trim().trim_start_matches("0x").to_ascii_lowercase())
}

pub fn checksum(address: &str) -> Option<String> {
    miknah_vault::payout::eip55(address).ok()
}

pub fn why_of(b: &Bad) -> Why {
    match b {
        Bad::Address => why(E_ADDRESS, b.field().to_string()),
        Bad::Label => why(E_LABEL, b.field().to_string()),
        Bad::Named(name) => why(E_NAMED, name.clone()),
        Bad::NotIn => why(E_NOT_IN, b.field().to_string()),
    }
}

pub fn field_of(code: &str) -> Option<&'static str> {
    match code {
        E_ADDRESS | E_NAMED | E_NOT_IN => Some("address"),
        E_LABEL => Some("label"),
        _ => None,
    }
}

fn raw(data: &str, me: &str) -> Result<Vec<(String, String)>, Why> {
    let s = miknah_vault::store::open_read(data).map_err(a5w)?;
    let mut out: Vec<(String, String)> = Vec::new();
    for owner in miknah_vault::store::archive_of(data, me).map_err(a5w)? {
        let rows = match s.list(&owner, Box_::Contracts) {
            Ok(r) => r,
            Err(miknah_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(a5w(e)),
        };
        out.extend(
            rows.into_iter()
                .filter(|r| r.kind == Kind::Label)
                .filter_map(|r| Some((r.field(ADDRESS)?.to_string(), r.field(NAME)?.to_string()))),
        );
    }
    Ok(out)
}

pub fn all(data: &str, me: &str) -> Result<Vec<Entry>, Why> {
    raw(data, me).map(miknah_addrbook::fold)
}

pub fn put(data: &str, writer: &str, now: u64, me: &str, writes: &[Write]) -> Result<(), Why> {
    crate::mark::mark(crate::mark::BOOK);
    if writes.is_empty() {
        return Ok(());
    }
    let s = miknah_vault::store::open_write(data, writer, now).map_err(a5w)?;
    for (address, name) in writes {
        s.put(me, Kind::Label, &id_of(address), &[(ADDRESS.into(), address.trim().to_ascii_lowercase()), (NAME.into(), name.trim().to_string())], &[], now).map_err(a5w)?;
    }
    Ok(())
}

pub enum Change<'a> {
    Add { to: &'a str, label: &'a str },
    Rename { to: &'a str, label: &'a str },
    Remove { to: &'a str },
    Readdress { was: &'a str, to: &'a str },
    Pin { to: &'a str, label: &'a str },
}

pub fn change(data: &str, writer: &str, now: u64, me: &str, c: Change<'_>) -> Result<Vec<Write>, Why> {
    let book = all(data, me)?;
    let writes = match c {
        Change::Add { to, label } => miknah_addrbook::add(&book, to, label, checksum),
        Change::Rename { to, label } => miknah_addrbook::rename(&book, to, label),
        Change::Remove { to } => miknah_addrbook::remove(&book, to),
        Change::Readdress { was, to } => miknah_addrbook::readdress(&book, was, to, checksum),
        Change::Pin { to, label } => Ok(miknah_addrbook::pin(&book, to, label)),
    }
    .map_err(|b| why_of(&b))?;
    put(data, writer, now, me, &writes)?;
    Ok(writes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_refusal_names_the_entry_it_is_about() {
        for b in [Bad::Address, Bad::Label, Bad::Named("Lin".into()), Bad::NotIn] {
            let (code, _) = why_of(&b);
            assert_eq!(field_of(&code), Some(b.field()), "{code}");
        }
    }
}
