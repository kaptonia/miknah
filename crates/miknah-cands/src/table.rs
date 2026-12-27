use miknah_store::record::Candidate;

use crate::fault::{Fault, R};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Judge,
    Guild,
}

impl Side {
    pub const fn word(self) -> &'static str {
        match self {
            Side::Judge => "judge",
            Side::Guild => "guild",
        }
    }
    pub fn of(s: &str) -> Option<Side> {
        match s {
            "judge" => Some(Side::Judge),
            "guild" => Some(Side::Guild),
            _ => None,
        }
    }
}

pub fn target(side: Side, chains: &[u64], input: &str) -> R<String> {
    let input = input.trim();
    match side {
        Side::Judge => judge_address(input),
        Side::Guild => guild_address(chains, input),
    }
}

fn judge_address(a: &str) -> R<String> {
    let ok = a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|c| c.is_ascii_hexdigit());
    if !ok {
        return Err(Fault::Address(a.to_string()));
    }
    Ok(a.to_ascii_lowercase())
}

fn guild_address(chains: &[u64], p: &str) -> R<String> {
    let (chain, addr) = miknah_roster::adapter::pointer(p).ok_or_else(|| Fault::Pointer(p.to_string()))?;
    if !chains.contains(&chain) {
        return Err(Fault::Chain(chain));
    }
    Ok(addr.to_string())
}


pub fn pointer_of(chain: u64, addr: &str) -> String {
    miknah_roster::adapter::pointer_string(chain, addr)
}

pub fn pointer_hint(chain: u64) -> String {
    format!("{}…", pointer_of(chain, "0x"))
}

pub fn need_label(l: &str) -> R<String> {
    let t = l.trim();
    if t.is_empty() {
        return Err(Fault::Label);
    }
    Ok(t.to_string())
}


#[derive(Clone, Debug)]
pub struct Row {
    pub row: Candidate,
    pub flaw: Option<String>,
}

fn held(s: &miknah_vault::store::Store, me: &str) -> R<Vec<Candidate>> {
    match s.candidates_seen(me) {
        Err(miknah_store::fault::Fault::Missing(_)) => Ok(Vec::new()),
        got => Ok(got?),
    }
}

pub fn read(data: &str, me: &str) -> R<Vec<Row>> {
    let s = miknah_vault::store::open_read(data)?;
    let rows = held(&s, me)?;
    Ok(rows.iter().map(|r| Row { row: r.clone(), flaw: flaw(r, &rows) }).collect())
}

pub fn find(data: &str, me: &str, address: &str) -> R<Row> {
    let address = address.trim().to_ascii_lowercase();
    read(data, me)?.into_iter().find(|r| r.row.address == address).ok_or(Fault::Missing(address))
}

fn flaw(r: &Candidate, all: &[Candidate]) -> Option<String> {
    let mut why = Vec::new();
    if Side::of(&r.kind).is_none() {
        why.push(format!("kind {:?}", r.kind));
    }
    if need_label(&r.label).is_err() {
        why.push("label".to_string());
    }
    if all.iter().filter(|o| o.address == r.address).count() > 1 {
        why.push("address".to_string());
    }
    (!why.is_empty()).then(|| why.join(", "))
}

#[allow(clippy::too_many_arguments)]
pub fn add(data: &str, writer: &str, now: u64, me: &str, chains: &[u64], side: Side, input: &str, label: &str) -> R<Candidate> {
    crate::mark::mark(crate::mark::FEATURE);
    let address = target(side, chains, input)?;
    let chain = miknah_roster::adapter::pointer(input.trim()).map(|(c, _)| c);
    let label = need_label(label)?;
    let s = miknah_vault::store::open_write(data, writer, now)?;
    let mut rows = held(&s, me)?;
    if let Some(bad) = rows.iter().find(|r| Side::of(&r.kind).is_none()) {
        return Err(Fault::Kind(bad.kind.clone()));
    }
    if rows.iter().any(|r| r.address == address) {
        return Err(Fault::Exists(address));
    }
    let row = Candidate { kind: side.word().to_string(), address, label, added_at: now, seen: String::new(), from: None, chain };
    miknah_vault::store::candidates_fit(rows.len() + 1)?;
    rows.push(row.clone());
    s.put_candidates_seen(me, &rows, now)?;
    Ok(row)
}

pub fn rename(data: &str, writer: &str, now: u64, me: &str, address: &str, label: &str) -> R<()> {
    let label = need_label(label)?;
    edit(data, writer, now, me, address, |r| r.label = label.clone())
}

pub fn remove(data: &str, writer: &str, now: u64, me: &str, address: &str) -> R<()> {
    let s = miknah_vault::store::open_write(data, writer, now)?;
    let mut rows = held(&s, me)?;
    let before = rows.len();
    rows.retain(|r| r.address != address);
    if rows.len() == before {
        return Err(Fault::Missing(address.to_string()));
    }
    s.put_candidates_seen(me, &rows, now)?;
    Ok(())
}

fn edit(data: &str, writer: &str, now: u64, me: &str, address: &str, f: impl Fn(&mut Candidate)) -> R<()> {
    let s = miknah_vault::store::open_write(data, writer, now)?;
    let mut rows = held(&s, me)?;
    let r = rows.iter_mut().find(|r| r.address == address).ok_or_else(|| Fault::Missing(address.to_string()))?;
    f(r);
    s.put_candidates_seen(me, &rows, now)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judge_by_address_guild_by_pointer_and_label_required() {
        let chain = 1;
        assert_eq!(target(Side::Judge, &[chain], "0xABCDEF0123456789abcdef0123456789ABCDEF01").unwrap(), "0xabcdef0123456789abcdef0123456789abcdef01");
        let p = format!("galeed:guild:{chain}:0x00000000000000000000000000000000000000aa");
        let p = p.as_str();
        assert_eq!(target(Side::Guild, &[chain], p).unwrap(), "0x00000000000000000000000000000000000000aa");
        for (side, given) in [(Side::Judge, "0xABCDEF0123456789abcdef0123456789ABCDEF01"), (Side::Guild, p)] {
            for pasted in [format!("{given} "), format!(" {given}\n"), format!("\u{a0}{given}\t")] {
                assert_eq!(target(side, &[chain], &pasted), target(side, &[chain], given), "victim: one who pasted a right address with a space and is told it is wrong");
            }
        }
        assert_eq!(target(Side::Guild, &[chain], "0x00000000000000000000000000000000000000aa").unwrap_err().name(), "E_CANDS_POINTER");
        assert_eq!(target(Side::Guild, &[chain], "galeed:guild:5:0x00000000000000000000000000000000000000aa").unwrap_err().name(), "E_CANDS_CHAIN");
        assert_eq!(need_label("  ").unwrap_err().name(), "E_CANDS_LABEL");
        assert_eq!(pointer_of(chain, "0x00000000000000000000000000000000000000aa"), p);
        assert_eq!(target(Side::Guild, &[11_155_111], p).unwrap_err().name(), "E_CANDS_CHAIN", "a pointer on a chain the home has not added");
        assert_eq!(target(Side::Guild, &[11_155_111, chain], p).unwrap(), "0x00000000000000000000000000000000000000aa", "a guild on any chain the home has added");
    }

    #[test]
    fn the_pointer_hint_follows_the_network() {
        for chain in [1, 11_155_111] {
            assert_eq!(pointer_hint(chain), format!("galeed:guild:{chain}:0x…"));
        }
    }
}
