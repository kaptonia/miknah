use crate::fault::{Fault, Known};
use crate::local::Doc;
use crate::roles::Role;
use miknah_store::record::{self, Kind};
use miknah_store::seam::Box_;
use std::path::{Path, PathBuf};

pub const GLOBAL_FILE: &str = "settings.json";

pub const RECORD: &str = "record";

pub const RETIRED: [&str; 0] = [];

pub fn retired(tag: &str) -> bool {
    RETIRED.contains(&tag)
}

pub fn kinds() -> impl Iterator<Item = (&'static str, Doc)> {
    Kind::ALL.into_iter().map(|k| (k.on_disk(), k.doc()))
}

pub fn word_of(d: Doc) -> Option<&'static str> {
    kinds().find(|(_, k)| *k == d).map(|(w, _)| w)
}

pub const fn single_of(d: Doc) -> Option<&'static str> {
    use miknah_store::seam;
    match d {
        Doc::IdentitySettings => Some("identity.json"),
        Doc::Candidates => Some(seam::F_CANDIDATES),
        Doc::Reading => Some(seam::F_READING),
        Doc::Consent => Some(seam::F_CONSENTS),
        Doc::ReadFloor => Some(seam::F_READ_FLOOR),
        Doc::Registry | Doc::Checked | Doc::Settings | Doc::Machine | Doc::Plan | Doc::HomeLabel | Doc::BackupIndex | Doc::GlobalSettings | Doc::MachineSealed => None,
        Doc::Template | Doc::Annex | Doc::Draft | Doc::Offer | Doc::OfferReceived | Doc::Contract | Doc::Label | Doc::Amendment | Doc::Claim | Doc::Proposal | Doc::TxReceipt | Doc::NoticeRead | Doc::CasePost | Doc::EvidenceOutbox => None,
    }
}

pub fn singles() -> impl Iterator<Item = (&'static str, Doc)> {
    Doc::ALL.into_iter().filter_map(|d| single_of(d).map(|n| (n, d)))
}

pub fn counted(d: Doc) -> bool {
    word_of(d).is_some() || matches!(d, Doc::Candidates)
}

pub fn machine_doc(rel: &str) -> Option<Doc> {
    (rel == GLOBAL_FILE).then_some(Doc::GlobalSettings)
}

pub fn home_doc(rel: &str) -> Option<Doc> {
    match rel.split('/').collect::<Vec<_>>().as_slice() {
        [file] => singles().find(|(n, _)| n == file).map(|(_, d)| d),
        [b, _, file] => {
            let word = head_word(file).or_else(|| record::part_of_file(file).map(|(_, w)| w))?;
            let k = Kind::ALL.into_iter().find(|k| k.on_disk() == word)?;
            (k.home().dir() == *b).then(|| k.doc())
        }
        _ => None,
    }
}

pub fn head_word(file: &str) -> Option<&str> {
    file.strip_prefix(RECORD).and_then(|r| r.strip_prefix('.')).filter(|w| !w.contains('.'))
}

pub fn bind(data: &str) -> Result<PathBuf, Fault> {
    let at = PathBuf::from(data);
    crate::places::offer(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(at.clone()), user_home: None });
    let now = crate::home::machine_dir()?;
    if !miknah_store::writer::same_place(&now, &at) {
        return Err(Fault::known(Known::HomeUnreachable, format!("{data} · {}", now.display())));
    }
    Ok(now)
}

pub fn seat_of(addr: &str) -> Result<(crate::identity::Row, Role), Fault> {
    let want = crate::key::Address::parse(addr).ok_or_else(|| Fault::known(Known::NoIdentity, addr.to_string()))?;
    let reg = crate::register::read()?.unwrap_or_default();
    row_of_key(&reg, want).ok_or_else(|| Fault::known(Known::NoIdentity, addr.to_string()))
}

pub fn row_of_key(reg: &crate::identity::Registry, want: crate::key::Address) -> Option<(crate::identity::Row, Role)> {
    let find = |names: &dyn Fn(&crate::identity::Row, Role) -> bool| reg.rows.iter().find_map(|row| Role::ALL.into_iter().find(|s| names(row, *s)).map(|s| (row.clone(), s)));
    let same = |a: Option<crate::key::Address>| a == Some(want);
    find(&|row, s| same(row.address(s)) || same(row.current(s)))
        .or_else(|| find(&|row, s| row.office(s).is_some_and(|o| o.former.contains(&want.0) || o.next == Some(want.0))))
}


pub fn lay_seats(row: &crate::identity::Row) -> Result<(), Fault> {
    for seat in row.seats() {
        if let Some(h) = row.home(seat) {
            crate::home::Home::open_or_create(h)?;
        }
    }
    Ok(())
}

pub fn home_recorded(addr: &str) -> Result<Option<PathBuf>, Fault> {
    let (row, seat) = seat_of(addr)?;
    Ok(row.home(seat))
}

pub fn home_here(addr: &str) -> Result<Option<PathBuf>, Fault> {
    home_recorded(addr)?.map(there).transpose()
}

fn there(home: PathBuf) -> Result<PathBuf, Fault> {
    if home.is_dir() { Ok(home) } else { Err(Fault::known(Known::HomeUnreachable, home.display().to_string())) }
}

pub fn all_homes_here() -> Result<(), Fault> {
    let reg = crate::register::read()?.unwrap_or_default();
    let seated = reg.rows.iter().flat_map(|row| Role::ALL.into_iter().filter_map(|s| row.home(s)));
    let kept = crate::machine::read()?.homes.into_iter().map(PathBuf::from);
    seated.chain(kept).try_for_each(|h| there(h).map(drop))
}

pub fn store_dir(addr: &str) -> Result<PathBuf, Fault> {
    let home = home_here(addr)?.ok_or_else(|| Fault::known(Known::SeatUnseated, addr.to_string()))?;
    Ok(home.join(crate::home::Slot::Store.as_str()))
}

pub fn box_dir(addr: &str, b: Box_) -> Result<PathBuf, Fault> {
    Ok(store_dir(addr)?.join(b.dir()))
}

pub fn record_name(b: Box_, id: &str) -> Result<String, Fault> {
    Ok(name_under(&crate::names::key()?, b, id))
}

fn name_under(nk: &crate::names::NameKey, b: Box_, id: &str) -> String {
    nk.name(match b {
        Box_::Templates => crate::names::Logical::Templates(id),
        Box_::Contracts => crate::names::Logical::Contracts(id),
        Box_::Annexes => crate::names::Logical::Annexes(id),
        Box_::Cases => crate::names::Logical::Cases(id),
        Box_::Packs => crate::names::Logical::Packs(id),
    })
}

pub fn rel_under(nk: &crate::names::NameKey, rel: &str, envelope: impl FnOnce(&str) -> Result<Option<Vec<u8>>, Fault>) -> Result<Option<String>, Fault> {
    Ok(in_box(rel, envelope)?.map(|(b, id, file)| format!("{}/{}/{}/{file}", crate::home::Slot::Store.as_str(), b.dir(), name_under(nk, b, &id))))
}

pub fn logical_under(rel: &str, envelope: impl FnOnce(&str) -> Result<Option<Vec<u8>>, Fault>) -> Result<Option<String>, Fault> {
    Ok(in_box(rel, envelope)?.map(|(b, id, file)| format!("{}/{}/{id}/{file}", crate::home::Slot::Store.as_str(), b.dir())))
}

fn in_box(rel: &str, envelope: impl FnOnce(&str) -> Result<Option<Vec<u8>>, Fault>) -> Result<Option<(Box_, String, String)>, Fault> {
    let store = crate::home::Slot::Store.as_str();
    let Some(inner) = rel.strip_prefix(store).and_then(|r| r.strip_prefix('/')) else { return Ok(None) };
    let parts: Vec<&str> = inner.split('/').collect();
    let [b, _, file] = parts.as_slice() else { return Ok(None) };
    let Some(b) = Box_::from_dir(b) else { return Ok(None) };
    if home_doc(inner).is_none() {
        return Ok(None);
    }
    let shape = || Fault::known(Known::LocalSeal, rel.to_string());
    let plain = envelope(&envelope_rel(rel).ok_or_else(shape)?)?.ok_or_else(shape)?;
    let id = miknah_store::record::Record::open(&plain).map_err(|e| Fault::known(Known::LocalSeal, format!("{rel} · {}", e.detail())))?.id;
    Ok(Some((b, id, file.to_string())))
}

pub fn envelope_rel(rel: &str) -> Option<String> {
    let (dir, _) = rel.rsplit_once('/')?;
    Some(format!("{dir}/{RECORD}."))
}

pub fn envelope_on_disk<'a>(at: &'a Path, key: &'a crate::keybox::LocalKey) -> impl FnOnce(&str) -> Result<Option<Vec<u8>>, Fault> + 'a {
    move |prefix: &str| {
        let Some(dir) = at.parent() else { return Ok(None) };
        let Ok(list) = std::fs::read_dir(dir) else { return Ok(None) };
        for e in list.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(word) = name.strip_prefix(&format!("{RECORD}.")) else { continue };
            let env_rel = format!("{prefix}{word}");
            let Some(doc) = crate::local::home_doc(&env_rel).filter(|_| !crate::local::is_staged(&name)) else { continue };
            let raw = std::fs::read(e.path()).map_err(|x| Fault::known(Known::LocalSeal, format!("{env_rel} · {x}")))?;
            return crate::local::open_with(key, &crate::local::expect_at(&e.path(), doc)?, &raw, &env_rel).map(Some);
        }
        Ok(None)
    }
}

pub fn record_dir(addr: &str, b: Box_, id: &str) -> Result<PathBuf, Fault> {
    Ok(box_dir(addr, b)?.join(record_name(b, id)?))
}

pub fn record_path(addr: &str, b: Box_, id: &str, kind: Kind) -> Result<PathBuf, Fault> {
    Ok(record_dir(addr, b, id)?.join(format!("{RECORD}.{}", kind.on_disk())))
}

pub fn single_path(addr: &str, d: Doc) -> Result<PathBuf, Fault> {
    Ok(store_dir(addr)?.join(single_of(d).unwrap_or_default()))
}

pub fn global_path() -> Result<PathBuf, Fault> {
    Ok(crate::home::machine_dir()?.join(GLOBAL_FILE))
}

pub fn store_fault(f: Fault) -> miknah_store::fault::Fault {
    use miknah_store::fault::Fault as S;
    let said = format!("{}: {}", f.said(), f.tail());
    match f.which() {
        Some(Known::Locked) => S::NoKey(said),
        Some(Known::LocalSeal) => S::Sealed(said),
        Some(Known::NoIdentity | Known::SeatUnseated) => S::Missing(said),
        Some(Known::HomeUnreachable) => S::Home(f.tail().to_string()),
        _ => S::Io(said),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_is_known_by_any_key_of_its_seats() {
        use crate::identity::{Keys, Registry, Row, NO_BACKUP_AT, NO_CREATED, NO_LABEL};
        use miknah_seal::identities::Office;
        let a = |b: u8| crate::key::Address([b; 20]);
        let office = |current: u8, next: Option<u8>, former: &[u8]| Some(Office { generation: 1 + former.len() as u64, current: [current; 20], next: next.map(|n| [n; 20]), former: former.iter().map(|f| [*f; 20]).collect() });
        let row = |root: u8, grantee: u8, author_office: Option<Office>, grantee_office: Option<Office>| Row {
            id: a(root).hex(),
            keys: Keys::Both { author: a(root), grantee: a(grantee) },
            author_office,
            grantee_office,
            author_home: format!("/h/{root}/author"),
            grantee_home: format!("/h/{root}/grantee"),
            backed_words: true,
            backed_file: false,
            backup_at: NO_BACKUP_AT.to_string(),
            label: NO_LABEL.to_string(),
            created: NO_CREATED.to_string(),
            network: None,
            unread_network: None,
            last_seat: None,
        };
        let reg = Registry { current: None, rows: vec![row(1, 5, office(3, Some(4), &[2]), office(6, None, &[])), row(9, 10, None, None)], left: Vec::new() };
        let seat = |b: u8| row_of_key(&reg, a(b)).map(|(r, s)| (r.id, s));
        for (key, want) in [(1, Role::Author), (2, Role::Author), (3, Role::Author), (4, Role::Author), (5, Role::Grantee), (6, Role::Grantee)] {
            assert_eq!(seat(key), Some((a(1).hex(), want)), "key {key}");
        }
        assert_eq!(seat(9), Some((a(9).hex(), Role::Author)), "a row of its own by its root");
        assert_eq!(seat(10), Some((a(9).hex(), Role::Grantee)));
        assert_eq!(seat(7), None, "a key of no row");
    }

    #[test]
    fn a_records_place_says_its_kind() {
        let part = record::part_file("pack.json", "0123456789abcdef", "contract");
        assert_eq!(home_doc("packs/abc/record.contract"), Some(Doc::Contract));
        assert_eq!(home_doc(&format!("packs/abc/{part}")), Some(Doc::Contract));
        assert_eq!(home_doc("contracts/abc/record.tx"), Some(Doc::TxReceipt), "victim: one whose sent transactions are left out of every backup");
        for (rel, why) in [
            ("contracts/abc/record.contract", "a kind in another kind's place"),
            ("packs/abc/pack.json.contract", "a part without its tag"),
            ("shelf/abc/record.contract", "a place that is none"),
            ("packs/abc/record.tmp", "a word that is none"),
            ("queue.json", "a file of no kind"),
        ] {
            assert_eq!(home_doc(rel), None, "{why}");
        }
        assert_eq!(machine_doc(GLOBAL_FILE), Some(Doc::GlobalSettings));
    }

    #[test]
    fn every_kind_the_seal_knows_has_its_one_place() {
        for k in Kind::ALL {
            assert_eq!((word_of(k.doc()), home_doc(&format!("{}/x/{RECORD}.{}", k.home().dir(), k.on_disk()))), (Some(k.on_disk()), Some(k.doc())), "{k:?}");
        }
        for (n, d) in singles() {
            assert_eq!((home_doc(n), word_of(d)), (Some(d), None), "{n}");
        }
        for d in Doc::ALL {
            let places = [word_of(d).is_some(), single_of(d).is_some(), d.in_machine() || matches!(d, Doc::Settings | Doc::HomeLabel)];
            assert_eq!(places.iter().filter(|p| **p).count(), 1, "victim: one whose newest kind of data is dropped by a restore because no table lists it: {d:?}");
            assert!(!retired(d.tag()), "{d:?} is in use");
        }
    }
}

pub(crate) fn logical_of(f: &crate::local::Found, bytes: &[u8], key: &crate::keybox::LocalKey) -> Result<String, Fault> {
    match crate::records::logical_under(&f.rel, crate::records::envelope_on_disk(&f.at, key))? {
        Some(l) => Ok(l),
        None => crate::local::logical_rel(f.doc, &f.rel, bytes),
    }
}

pub(crate) fn held_name(whose: &crate::local::Whose, logical: &str) -> String {
    let home = match whose {
        crate::local::Whose::Machine => "machine".to_string(),
        crate::local::Whose::Loose => "loose".to_string(),
        crate::local::Whose::Kept { n } => format!("kept-{n}"),
        crate::local::Whose::Seat { id, seat } | crate::local::Whose::Left { id, seat } => format!("{id}-{}", seat.as_str()),
    };
    format!("{home}|{logical}")
}
