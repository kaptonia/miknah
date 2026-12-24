use miknah_store::vault::{IdentityKind, Seat};

use crate::vfault::{Fault, R};
use crate::session::Session;
use crate::{keyfile, seam, vault};

pub fn add(
    s: &Session,
    bytes: &[u8],
    file_passcode: &str,
    seat: Seat,
    label: &str,
    now: u64,
) -> R<(String, IdentityKind)> {
    add_as(s, bytes, file_passcode, seat, label, true, now)
}

pub fn add_as(
    s: &Session,
    bytes: &[u8],
    file_passcode: &str,
    seat: Seat,
    label: &str,
    named: bool,
    now: u64,
) -> R<(String, IdentityKind)> {
    let _ = (s, bytes, file_passcode, seat, label, named, now);
    Err(crate::add::outside_key())
}

#[allow(clippy::too_many_arguments)]
pub fn rebuild(
    data: &str,
    bytes: &[u8],
    file_passcode: &str,
    new_passcode: &str,
    again: &str,
    seat: Seat,
    label: &str,
    _now: u64,
) -> R<(String, Option<usize>)> {
    crate::rules::twice(new_passcode, again).map_err(Fault::Rule)?;
    if !vault::exists(data) {
        let _ = (seat, label);
        return Err(crate::add::outside_key());
    }
    let got = keyfile::accept(bytes, file_passcode)?;
    crate::records::bind(data)?;
    crate::store::write_gate(data)?;
    crate::key::recover_with(&got.key, new_passcode).map_err(|e| match Fault::from(e) {
        Fault::Mnemonic(_) => Fault::NoIdentity(format!("这份密钥文件是 {} 的钥,不是这本密钥库主身份的:恢复只认主身份那一份", got.address)),
        e => e,
    })?;
    vault::settle(data);
    crate::vault::lock_now();
    Ok((got.address, Some(0)))
}

pub fn export(
    open: &Session,
    passcode: &str,
    address: &str,
    file_passcode: &str,
    again: &str,
) -> R<(String, Vec<u8>)> {
    crate::rules::file_passcode(file_passcode, again).map_err(Fault::Rule)?;
    keyfile::need_password(file_passcode)?;
    let data = open.data().to_string();
    vault::unlock(&data, passcode)?;
    secret_out(&data, address, file_passcode)
}


fn secret_out(data: &str, address: &str, file_passcode: &str) -> R<(String, Vec<u8>)> {
    let v = vault::read(data)?;
    crate::accounts::find(&v, address)?;
    let key = crate::sign::secret_of(address)?;
    let bytes = keyfile::write(&key, file_passcode)?;
    Ok((seam::keyfile_name(address), bytes))
}

#[derive(Clone, Copy, Debug)]
pub enum Dest<'a> {
    Folder(&'a str),
    File(&'a str),
}

impl Dest<'_> {
    pub(crate) fn land(&self, stem: &str, ext: &str, bytes: &[u8]) -> R<std::path::PathBuf> {
        match self {
            Dest::Folder(at) => Ok(crate::home::land_numbered(&crate::home::landing(at)?, stem, ext, bytes)?),
            Dest::File(at) => {
                let at = crate::home::landing(at)?;
                if let Some(d) = at.parent() {
                    miknah_store::atomic::mkdirs(&d.display().to_string())?;
                }
                miknah_store::landing::land_bytes_for(miknah_store::landing::Readers::Owner, &at, bytes).map_err(crate::paper::unlaid)?;
                Ok(at)
            }
        }
    }
}

pub fn export_to(open: &Session, passcode: &str, address: &str, file_passcode: &str, again: &str, dir: &str) -> R<String> {
    export_at(open, passcode, address, file_passcode, again, Dest::Folder(dir))
}

pub fn export_at(open: &Session, passcode: &str, address: &str, file_passcode: &str, again: &str, to: Dest<'_>) -> R<String> {
    crate::session::need_open(open)?;
    crate::store::write_gate(open.data())?;
    let (name, bytes) = export(open, passcode, address, file_passcode, again)?;
    miknah_literals::durable::passing("export");
    let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, "json"));
    let path = to.land(stem, ext, &bytes)?.display().to_string();
    keyfile::landed(&path, address)?;
    let (row, _) = crate::records::seat_of(address)?;
    crate::store::change_register(open.data(), |reg| crate::identity::mark(reg, &row.id, false, true, Some(&path)))?;
    Ok(path)
}

pub fn phrase_to(open: &Session, passcode: &str, address: &str, out: &crate::paper::Paper) -> R<String> {
    let data = open.data().to_string();
    vault::unlock(&data, passcode)?;
    crate::store::write_gate(&data)?;
    let mut words = vault::open_phrase(&data, address)?;
    let laid = out.write(&words);
    miknah_os::wipe_string(&mut words);
    let file = laid?;
    let marked = crate::records::seat_of(address).and_then(|(row, _)| crate::store::change_register(&data, |reg| crate::identity::mark(reg, &row.id, true, false, None)));
    if let Err(e) = marked {
        let _ = std::fs::remove_file(&file);
        return Err(e.into());
    }
    Ok(file)
}


pub fn file_name(address: &str) -> String {
    seam::keyfile_name(address)
}
