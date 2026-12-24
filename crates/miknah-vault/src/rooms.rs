use std::path::{Path, PathBuf};

use miknah_store::lock::Mode;

use crate::fault::{Fault, Known};
use crate::roles::Role;
use crate::session::{need_open, Session};
use crate::vfault::R;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Size {
    pub bytes: u64,
    pub records: u64,
    pub items: u64,
}

pub struct Changed {
    pub home: PathBuf,
    pub fresh: bool,
    pub mode: Mode,
}

fn seat_home(s: &Session, address: &str) -> R<(String, Role, PathBuf)> {
    need_open(s)?;
    crate::records::bind(s.data())?;
    let (row, seat) = crate::records::seat_of(address)?;
    let home = row.home(seat).ok_or_else(|| Fault::known(Known::SeatUnseated, address.to_string()))?;
    Ok((row.id, seat, home))
}

pub fn measure(s: &Session, address: &str) -> R<Size> {
    let (_, _, home) = seat_home(s, address)?;
    let backed = crate::machine::read()?.backup;
    Ok(Size { bytes: crate::home::Home::open(&home)?.usage()?, records: crate::backup::count_now()?, items: crate::backup::measured(backed.as_ref())? })
}

fn point(data: &str, id: &str, seat: Role, to: &Path) -> R<()> {
    let to = to.display().to_string();
    crate::store::change_register(data, |reg| Ok(crate::identity::seat_home_set(reg, id, seat, &to)))?;
    crate::local::forget_labels();
    Ok(())
}

pub fn change(s: &Session, address: &str, to: &str) -> R<Changed> {
    let to = crate::home::landing(to)?;
    need_open(s)?;
    let _turn = crate::turn::take();
    crate::store::write_gate(s.data())?;
    take_kept_back(s.data())?;
    let (id, seat, old) = seat_home(s, address)?;
    let leaving = !crate::home::same_place(&old, &to);
    let there = old.is_dir();
    if leaving && there {
        crate::settings::outside_home(&old, &to)?;
    }
    crate::home::may_open_at(&to)?;
    let fresh = matches!(crate::home::place_of(&to)?, crate::home::Place::Absent | crate::home::Place::Empty);
    if fresh {
        crate::store::home_born(&to, seat)?;
        crate::local::carry_settings(&old, &crate::home::Home::open(&to)?)?;
    } else {
        its_own(&to, &id, seat, false)?;
        if crate::local::read_label(&to)?.is_none() {
            return Err(Fault::known(Known::NotAHome, to.display().to_string()).into());
        }
    }
    point(s.data(), &id, seat, &to)?;
    let laid = its_own(&to, &id, seat, true).and_then(|()| lay(s, address)).and_then(|()| Ok(taken_up(&to, (leaving && there).then_some(&old))?));
    if let Err(e) = laid {
        point(s.data(), &id, seat, &old)?;
        return Err(e);
    }
    if leaving && !there {
        crate::local::note_trouble(Fault::known(Known::HomeUnreachable, old.display().to_string()));
    }
    Ok(Changed { home: to, fresh, mode: miknah_store::writer::mode_of(s.data()).unwrap_or(Mode::Writer) })
}

fn taken_up(now: &Path, left: Option<&PathBuf>) -> Result<(), Fault> {
    crate::machine::update(|m| {
        m.homes.retain(|h| !crate::home::same_place(Path::new(h), now));
        if let Some(old) = left.filter(|old| !m.homes.iter().any(|h| crate::home::same_place(Path::new(h), old))) {
            m.homes.push(old.display().to_string());
        }
    })
    .map(drop)
}

pub fn kept() -> R<Vec<String>> {
    let reg = crate::register::read()?.unwrap_or_default();
    Ok(crate::machine::read()?.homes.into_iter().filter(|h| crate::identity::owner_of(&reg, Path::new(h)).is_none()).collect())
}

pub fn forget(s: &Session, at: &str) -> R<PathBuf> {
    let at = crate::home::landing(at)?;
    need_open(s)?;
    let _turn = crate::turn::take();
    crate::store::write_gate(s.data())?;
    take_kept_back(s.data())?;
    let is = |h: &str| crate::home::same_place(Path::new(h), &at);
    let reg = crate::register::read()?.unwrap_or_default();
    let seated = reg.rows.iter().flat_map(|r| Role::ALL.into_iter().filter_map(|x| r.home(x))).any(|h| crate::home::same_place(&h, &at));
    if seated {
        return Err(crate::vfault::Fault::Down { token: IN_USE, detail: said(at.display(), ("正在用的数据夹不能从册上去掉", "a data folder in use cannot be taken off the record")) });
    }
    if !crate::machine::read()?.homes.iter().any(|h| is(h)) {
        return Err(crate::vfault::Fault::Down { token: NOT_KEPT, detail: said(at.display(), ("册上没有记着这个旧夹", "no such folder is on the record")) });
    }
    crate::machine::update(|m| m.homes.retain(|h| !is(h)))?;
    Ok(at)
}

const IN_USE: &str = "E_V_STATE";
const NOT_KEPT: &str = "E_V_MISSING";

fn said(at: impl std::fmt::Display, (zh, en): (&str, &str)) -> String {
    format!("{at} · {}", if crate::lang::lang() == crate::lang::Lang::Zh { zh } else { en })
}

pub(crate) fn told<T>(r: R<T>) -> R<T> {
    use crate::vfault::Fault::Down;
    r.map_err(|e| match e {
        Down { token, detail } if token.ends_with(Known::HomeUnreachable.as_str()) && kept().is_ok_and(|k| k.contains(&detail)) => {
            let next = ("换走之后还记着的旧夹;盘还在的请先接上,不会再用的用 home-change --forget 从册上去掉", "a folder changed away from and still remembered. Attach its disk, or take it off the record with home-change --forget if it will not be used again");
            Down { token, detail: said(detail, next) }
        }
        e => e,
    })
}

pub(crate) fn lend_kept(data: &str) -> Result<(), Fault> {
    let homes = crate::machine::read()?.homes;
    crate::store::change_register(data, |reg| {
        for h in homes.iter().map(Path::new).filter(|h| h.is_dir()) {
            let Some((id, seat)) = crate::local::read_label(h)?.and_then(|l| l.whose) else { continue };
            let listed = crate::identity::owner_of(reg, h).is_some() || reg.left.iter().any(|(_, _, x)| crate::home::same_place(Path::new(x), h));
            if reg.find(&id).is_some() && !listed {
                reg.left.push((id, seat, h.display().to_string()));
            }
        }
        Ok(())
    })
}

pub(crate) fn take_kept_back(data: &str) -> Result<(), Fault> {
    let reg = crate::register::read()?.unwrap_or_default();
    let lent: Vec<PathBuf> = reg.left.iter().filter(|(id, _, _)| reg.find(id).is_some()).map(|(_, _, h)| PathBuf::from(h)).collect();
    if lent.is_empty() {
        return Ok(());
    }
    crate::machine::update(|m| {
        for now in &lent {
            m.homes.retain(|h| Path::new(h).is_dir() || !renamed_with_the_key(Path::new(h), now));
            if !m.homes.iter().any(|h| crate::home::same_place(Path::new(h), now)) {
                m.homes.push(now.display().to_string());
            }
        }
    })?;
    crate::store::change_register(data, |reg| {
        let here: Vec<String> = reg.rows.iter().map(|r| r.id.to_ascii_lowercase()).collect();
        reg.left.retain(|(id, _, _)| !here.contains(&id.to_ascii_lowercase()));
        Ok(())
    })
}

fn renamed_with_the_key(was: &Path, now: &Path) -> bool {
    let base = |h: &Path| h.parent().and_then(Path::parent).map(Path::to_path_buf);
    let named = |h: &Path| h.parent().and_then(Path::file_name).is_some_and(|n| crate::names::is_home_name(&n.to_string_lossy()));
    named(was) && named(now) && was.file_name() == now.file_name() && base(was) == base(now)
}

fn its_own(home: &Path, id: &str, seat: Role, lay: bool) -> R<()> {
    Ok(crate::local::check_label(home, Some((id, seat)), lay)?)
}

fn lay(s: &Session, address: &str) -> R<()> {
    let now = crate::store::now_secs();
    Ok(crate::store::open_write(s.data(), crate::store::WRITER_UNNAMED, now)?.init_identity(address, now)?)
}

pub fn migrate(s: &Session, address: &str, to: &str) -> R<PathBuf> {
    let to = crate::home::landing(to)?;
    need_open(s)?;
    let _turn = crate::turn::take();
    crate::store::write_gate(s.data())?;
    let (id, seat, old) = seat_home(s, address)?;
    crate::local::check_label(&old, Some((id.as_str(), seat)), true)?;
    let began = to.exists();
    let picked = crate::home::machine_dir()?.join(crate::home::PICKED);
    let before = std::fs::read(&picked).ok();
    let moved = crate::settings::migrate(&crate::home::Home::open(&old)?, &to).inspect_err(|f| {
        if !began && f.which() == Some(Known::CopyMismatch) {
            let _ = std::fs::remove_dir_all(&to);
        }
    })?;
    match before {
        Some(b) => crate::home::put_at(&crate::home::machine_dir()?, crate::home::PICKED, &b)?,
        None => drop(std::fs::remove_file(&picked)),
    }
    crate::store::change_register(s.data(), |reg| Ok(crate::identity::rehome(reg, &old, moved.root())))?;
    crate::local::forget_labels();
    crate::local::check_label(moved.root(), Some((id.as_str(), seat)), true)?;
    if let Err(f) = taken_up(moved.root(), None) {
        crate::local::note_trouble(f);
    }
    Ok(moved.root().to_path_buf())
}
