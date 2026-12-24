use crate::vfault::R;
use crate::session::{Session, need_open};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keys {
    pub owners: Vec<String>,
    pub mine: Vec<String>,
    pub keys: Vec<String>,
}

pub fn one(s: &Session, me: &str, chain: u64) -> R<Keys> {
    need_open(s)?;
    built(s, me, chain, vec![me.to_ascii_lowercase()], former_of(s, me, true)?)
}

pub fn every(s: &Session, me: &str, chain: u64) -> R<Keys> {
    need_open(s)?;
    let owners = owners_of(s, me)?;
    built(s, me, chain, owners, former_of(s, me, false)?)
}

pub fn root_of(s: &Session, me: &str) -> String {
    let root = crate::records::bind(s.data())
        .ok()
        .and_then(|_| crate::register::read().ok().flatten())
        .and_then(|reg| crate::key::Address::parse(me).and_then(|a| crate::records::row_of_key(&reg, a)))
        .and_then(|(row, seat)| row.address(seat))
        .map(|a| a.hex());
    root.unwrap_or_else(|| me.to_ascii_lowercase())
}

pub fn others(s: &Session, me: &str) -> R<Vec<String>> {
    Ok(owners_of(s, me)?.into_iter().filter(|o| !o.eq_ignore_ascii_case(me)).collect())
}

fn built(s: &Session, me: &str, chain: u64, owners: Vec<String>, former: Vec<String>) -> R<Keys> {
    let mut mine = owners.clone();
    mine.extend(former);
    let mine = dedup(mine);
    let mut keys = mine.clone();
    keys.extend(crate::store::parties_of(s.data(), me, chain)?.into_iter().nth(1));
    Ok(Keys { owners, mine, keys: dedup(keys) })
}

fn former_of(s: &Session, me: &str, alone: bool) -> R<Vec<String>> {
    crate::records::bind(s.data())?;
    let (mine, seat) = crate::records::seat_of(me)?;
    let rows = if alone { vec![mine] } else { crate::register::read()?.unwrap_or_default().rows };
    let mut out = Vec::new();
    for row in &rows {
        let (Some(root), Some(o)) = (row.address(seat), row.office(seat)) else { continue };
        if root.0 != o.current {
            out.push(root.hex());
        }
        out.extend(o.former.iter().map(|f| crate::key::Address(*f).hex()));
    }
    Ok(out)
}

fn owners_of(s: &Session, me: &str) -> R<Vec<String>> {
    let seat = crate::vault::seat_of(crate::records::seat_of(me)?.1);
    let mut owners = vec![me.to_ascii_lowercase()];
    owners.extend(s.vault()?.identities.iter().filter(|i| i.seat == seat).map(|i| i.address.to_ascii_lowercase()));
    Ok(dedup(owners))
}

fn dedup(keys: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in keys {
        let k = k.to_ascii_lowercase();
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}
