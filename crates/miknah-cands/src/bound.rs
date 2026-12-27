use miknah_roster::adapter::{self, Doc, JudgeDoc, Logs};
use miknah_scan::fast::{self, Fast};
use miknah_scan::ledger::Untested;

use crate::fault::Absent;
use crate::judge;
use crate::registry::{self, Read};
use crate::table::Side;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub text: String,
    pub version: Option<u64>,
    pub published: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bound {
    Held(Version),
    Missing,
    Discarded,
    Unread(String),
}

pub fn on(net: &miknah_chain::Net, kin: &[miknah_chain::Net], side: Side, address: &str, word: &str) -> Bound {
    crate::mark::mark(crate::mark::FEATURE);
    let address = address.to_ascii_lowercase();
    let read = || -> Result<Bound, Absent> {
        let (at, now) = crate::view::head(net)?;
        let logs = registry::logs_of(net, at, std::slice::from_ref(&address))?;
        let w = Read { net, kin, at, now };
        Ok(match side {
            Side::Judge => of_judge(&w, &logs, &address, word),
            Side::Guild => of_guild(&w, &logs, &address, word),
        })
    };
    read().unwrap_or_else(|a| Bound::Unread(format!("{}:{}", a.name(), a.detail())))
}

fn of_judge(w: &Read<'_>, logs: &Logs, address: &str, word: &str) -> Bound {
    let latest = judge::handed_or_latest(logs, &adapter::resolve_judge(logs, address)).ok().map(|(_, d)| *d);
    let named = announced(logs, word);
    let published = named.as_ref().and_then(|(block, _)| registry::stamp(w.net, *block));
    let first = named.map(|(_, d)| d).filter(|d| latest.as_ref().is_none_or(|l| (&l.root, &l.basis) != (&d.root, &d.basis)));
    let mut said = Bound::Missing;
    for doc in latest.iter().chain(&first) {
        match in_ledger(w, doc, word, published) {
            Bound::Missing => {}
            unread @ Bound::Unread(_) => said = unread,
            answered => return answered,
        }
    }
    said
}

fn announced(logs: &Logs, word: &str) -> Option<(u64, JudgeDoc)> {
    logs.publications.iter().rev().find_map(|p| match adapter::decode(p) {
        Ok(Doc::Judge(d)) if d.entry_id.eq_ignore_ascii_case(word) => Some((p.block_number, d.clone())),
        _ => None,
    })
}

fn in_ledger(w: &Read<'_>, doc: &JudgeDoc, word: &str, published: Option<u64>) -> Bound {
    let read = judge::read_ledger(w, &doc.root, &doc.basis, &|u: &Untested| u.hash.eq_ignore_ascii_case(word));
    read.map_or_else(Bound::Unread, |f| answered(&f, word, published))
}

fn answered(read: &Fast, word: &str, published: Option<u64>) -> Bound {
    let l = read.ledger();
    let chains = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
    if let Some(fast::Undecided::Unproved(h) | fast::Undecided::Stopped(h)) = read.undecided() {
        return Bound::Unread(h.join(","));
    }
    match l.entry(word).filter(|e| judge::is_amanah(&e.value)).and_then(|e| judge::covenant_in(&e.value)) {
        Some((version, text)) => Bound::Held(Version { text, version, published }),
        None if l.discarded_entry(word).is_some() => Bound::Discarded,
        None if !l.unread.is_empty() || !l.unadded.is_empty() => Bound::Unread(chains(&[&l.unread[..], &l.unadded[..]].concat())),
        None => Bound::Missing,
    }
}

fn of_guild(w: &Read<'_>, logs: &Logs, guild: &str, word: &str) -> Bound {
    let covenants = || adapter::pubs(logs, guild).into_iter().rev().filter_map(|p| match adapter::decode(p) {
        Ok(Doc::Covenant(c)) if c.chain_id == w.net.chain() && c.guild.eq_ignore_ascii_case(guild) => Some((p.block_number, c.clone())),
        _ => None,
    });
    let same = |a: &str| a.trim_start_matches("0x").eq_ignore_ascii_case(word.trim_start_matches("0x"));
    let found = covenants().find(|(_, c)| same(&c.sha256));
    found.map_or(Bound::Missing, |(block, c)| Bound::Held(Version { text: c.text_md, version: Some(c.version), published: registry::stamp(w.net, block) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_scan::ledger::{Discarded, Held, Ledger};

    fn holding(entry: Option<&str>, discarded: Option<&str>, unread: Vec<u64>) -> Ledger {
        let text = format!(r##"{{"body":{{"text_md":"# 第一版","version":1}},"entryType":"{}"}}"##, miknah_galeed::body::AMANAH);
        let value = miknah_galeed::canon::accept(text.as_bytes()).expect("a canonical entry");
        let of = |id: &str| Held { entry_id: id.into(), bytes: text.clone().into_bytes(), value: value.clone(), block: 1, tx: String::new() };
        Ledger {
            root: String::new(),
            basis: miknah_galeed::Value::Null,
            narrow: vec![],
            records: vec![],
            not_anchors: vec![],
            unchecked: vec![],
            emitters: vec![],
            report: None,
            entries: entry.into_iter().map(of).collect(),
            lineage: Default::default(),
            discarded: discarded.into_iter().map(|id| Discarded { entry_id: id.into(), tx: String::new(), block: 1, sender: String::new() }).collect(),
            untested: vec![],
            unadded: vec![],
            unread,
            unproved: vec![],
        }
    }

    #[test]
    fn a_version_is_there_or_thrown_out_or_absent_and_absent_is_never_said_of_a_ledger_not_read_whole() {
        let of = |l: Ledger| answered(&Fast::Read(l), "0xAA", Some(7));
        assert_eq!(of(holding(Some("0xaa"), None, vec![])), Bound::Held(Version { text: "# 第一版".into(), version: Some(1), published: Some(7) }));
        assert_eq!(of(holding(Some("0xbb"), Some("0xaa"), vec![5])), Bound::Discarded);
        assert_eq!(of(holding(Some("0xbb"), None, vec![])), Bound::Missing);
        assert_eq!(of(holding(Some("0xbb"), None, vec![5])), Bound::Unread("5".into()), "victim: one told his judge never wrote the covenant when a chain was down");
        let stopped = Fast::Undecided(holding(None, None, vec![]), fast::Undecided::Stopped(vec!["0xcc".into()]));
        assert_eq!(answered(&stopped, "0xaa", None), Bound::Unread("0xcc".into()));
    }
}
