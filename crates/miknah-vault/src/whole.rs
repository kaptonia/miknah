use std::path::Path;

use crate::backup::{self, Exported, Restored};
use crate::fault::{Fault, Known};
use crate::secret::Secret;
use crate::restore::Dest;
use crate::session::{need_open, Session};
use crate::vfault::R;

fn password(given: &str, again: &str) -> R<()> {
    Ok(backup::password_ok(&Secret::of(given), &Secret::of(again))?)
}

pub fn export(s: &Session, folder: &str, file_password: &str, again: &str, now: u64) -> R<Exported> {
    export_at(s, Dest::Folder(folder), file_password, again, now)
}

pub fn export_at(s: &Session, to: Dest<'_>, file_password: &str, again: &str, now: u64) -> R<Exported> {
    need_open(s)?;
    crate::records::bind(s.data())?;
    crate::records::all_homes_here()?;
    what_is_here(s, to, file_password, again, now)
}

fn what_is_here(s: &Session, to: Dest<'_>, file_password: &str, again: &str, now: u64) -> R<Exported> {
    need_open(s)?;
    password(file_password, again)?;
    crate::records::bind(s.data())?;
    let _turn = crate::turn::take();
    crate::store::write_gate(s.data())?;
    crate::store::clear_unnamed(s.data())?;
    crate::rooms::take_kept_back(s.data())?;
    let at = match to {
        Dest::Folder(f) => return Ok(backup::export(&crate::home::landing(f)?, file_password, now)?),
        Dest::File(f) => crate::home::landing(f)?,
    };
    if std::fs::symlink_metadata(&at).is_ok() {
        return Err(Fault::known(Known::VExists, at.display().to_string()).into());
    }
    let staging = Staging(crate::home::machine_dir()?.join(miknah_seal::land::tmp_name().map_err(Fault::from)?));
    let made = backup::export(&staging.0, file_password, now)?;
    let bytes = std::fs::read(&made.path).map_err(|e| crate::vfault::classify(&e, &made.path.display().to_string()))?;
    let at = to.land("", "", &bytes)?;
    if !std::fs::read(&at).is_ok_and(|b| b == bytes) {
        return Err(Fault::known(Known::BackupNotLanded, at.display().to_string()).into());
    }
    let noted = crate::machine::update(|m| {
        if let Some(b) = m.backup.as_mut() {
            b.path = at.display().to_string();
        }
    });
    if let Err(f) = noted {
        crate::local::note_trouble(f);
    }
    Ok(Exported { path: at, summary: made.summary })
}

struct Staging(std::path::PathBuf);

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub enum Was {
    Nothing,
    Unopened,
    Kept { at: std::path::PathBuf, missing: Option<Vec<crate::vault::Identity>> },
}

pub fn bring_back(data: &str, file: &str, file_password: &str, passcode: &str, now: u64) -> R<(Restored, Was)> {
    let at = crate::home::landing(file)?;
    crate::records::bind(&crate::home::landing(data)?.display().to_string())?;
    backup::peek(&at, file_password)?;
    let there = crate::vault::exists(data);
    let mut open = Session::locked(data);
    if !there || open.unlock(passcode).is_err() {
        return Ok((restore(data, file, file_password, passcode)?, if there { Was::Unopened } else { Was::Nothing }));
    }
    let before = open.vault()?.identities;
    let beside = at.parent().unwrap_or(&at).display().to_string();
    let kept = crate::rooms::told(what_is_here(&open, Dest::Folder(&beside), file_password, file_password, now))?.path;
    let got = restore(data, file, file_password, passcode)?;
    let after = open.unlock(passcode).and_then(|()| open.vault()).map(|v| v.identities);
    let missing = match after {
        Ok(after) => Some(before.into_iter().filter(|b| !after.iter().any(|a| a.id.eq_ignore_ascii_case(&b.id))).collect()),
        Err(e) => {
            crate::local::note_trouble(e.into());
            None
        }
    };
    Ok((got, Was::Kept { at: kept, missing }))
}

pub fn restore(data: &str, file: &str, file_password: &str, new_passcode: &str) -> R<Restored> {
    if let Some(why) = crate::keybox::pin_trouble(new_passcode) {
        return Err(Fault::known(Known::PinShape, why.as_str().to_string()).into());
    }
    let file = crate::home::landing(file)?;
    let data = crate::home::landing(data)?.display().to_string();
    crate::records::bind(&data)?;
    backup::peek(&file, file_password)?;
    let _turn = crate::turn::take();
    miknah_store::atomic::mkdirs(&data)?;
    crate::store::write_gate(&data)?;
    let got = backup::restore(Path::new(&file), file_password, backup::From::Locked(new_passcode))?;
    for at in &got.aside {
        let n = std::fs::read_dir(at).map_or(0, |d| d.count());
        crate::local::note_trouble(crate::local::set_aside_said(n, Some(at)));
    }
    crate::tokens::forget(&data);
    crate::local::forget_labels();
    crate::store::write_gate(&data)?;
    Ok(got)
}

pub const UNOPENED: (&str, &str) = ("原来那本密钥库没有打开过,里头有什么不知道", "The key store that was here was never opened; what it held is not known");

pub fn restored_says() -> [(&'static str, &'static str); 3] {
    [
        ("备份之后签出的要约不在册,到期之前仍可能被激活", "Offers signed after the backup are not in the records; until they expire they can still be activated"),
        ("备份之后登记过的同意会列成非本机发出的登记", "Consents registered after the backup are listed as registrations this device did not send"),
        ("合同会由链上补回,正文与附件须向对方索取", "Contracts are read back from the chain; ask the other party for their text and annexes"),
    ]
}
