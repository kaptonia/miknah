use miknah_chain::Net;
use miknah_galeed::Value;
use miknah_roster::adapter::{self, JudgeDoc, JudgeReading, Logs};
use miknah_scan::fast::{self, Fast};
use miknah_scan::ledger::{Ledger, Untested};

use crate::fault::Absent;
use crate::quote;
use crate::registry::{self, Read};

const TRACK_GUILD: &str = "guild";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undecided {
    Unadded(Vec<u64>),
    Unread(Vec<u64>),
    Unproved(usize),
    Stopped(usize),
    Absent,
}

impl Undecided {
    pub const fn word(&self) -> &'static str {
        match self {
            Undecided::Unadded(_) => "unadded",
            Undecided::Unread(_) => "unread",
            Undecided::Unproved(_) => "unproved",
            Undecided::Stopped(_) => "stopped",
            Undecided::Absent => "absent",
        }
    }

    pub fn unread(&self) -> Option<String> {
        let chains = |v: &[u64]| v.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
        let of = match self {
            Undecided::Unadded(v) | Undecided::Unread(v) => chains(v),
            Undecided::Unproved(n) | Undecided::Stopped(n) => n.to_string(),
            Undecided::Absent => return None,
        };
        Some(format!("{}:{of}", self.word()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerState {
    pub in_lineage: bool,
    pub amanah_found: bool,
    pub amanah_discarded: bool,
    pub guild_track: bool,
    pub broken: bool,
    pub undecided: Option<Undecided>,
    pub unadded: Vec<u64>,
    pub unread: Vec<u64>,
}

impl LedgerState {
    pub fn of(f: &Fast, judge: &str, want: &str) -> LedgerState {
        let l = f.ledger();
        let lineage = l.lineage.iter().any(|k| k.eq_ignore_ascii_case(judge));
        let amanah = l.entry(want).is_some_and(|e| is_amanah(&e.value));
        let guild = amanah && l.entry(want).is_some_and(|e| guild_track(&e.value));
        let discarded = !amanah && l.discarded_entry(want).is_some();
        let short = !lineage || (!amanah && !discarded);
        let undecided = match f.undecided() {
            Some(fast::Undecided::Unproved(h)) => Some(Undecided::Unproved(h.len())),
            Some(fast::Undecided::Stopped(h)) => Some(Undecided::Stopped(h.len())),
            None if short && !l.unadded.is_empty() => Some(Undecided::Unadded(l.unadded.clone())),
            None if short && !l.unread.is_empty() => Some(Undecided::Unread(l.unread.clone())),
            None if lineage && !amanah && !discarded => Some(Undecided::Absent),
            None => None,
        };
        let broken = f.undecided().is_none() && l.broken();
        LedgerState { in_lineage: lineage, amanah_found: amanah && !guild, amanah_discarded: discarded, guild_track: guild, broken, undecided, unadded: l.unadded.clone(), unread: l.unread.clone() }
    }

    pub fn law(&self) -> Result<(), Unread> {
        if self.broken {
            return Err(Unread::Broken);
        }
        if matches!(self.undecided, Some(Undecided::Unproved(_) | Undecided::Stopped(_))) {
            return Err(Unread::Undecided);
        }
        if !self.in_lineage {
            return Err(if self.undecided.is_some() { Unread::Undecided } else { Unread::Stranger });
        }
        if self.guild_track {
            return Err(Unread::GuildTrack);
        }
        if !self.amanah_found {
            return Err(if self.amanah_discarded { Unread::Discarded } else { Unread::Undecided });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    Ledger(String),
    Stranger,
    Undecided,
    Broken,
    Discarded,
    GuildTrack,
}

impl Unread {
    pub const fn name(&self) -> &'static str {
        match self {
            Unread::Ledger(_) => "ledger",
            Unread::Stranger => "stranger",
            Unread::Undecided => "undecided",
            Unread::Broken => "broken",
            Unread::Discarded => "discarded",
            Unread::GuildTrack => "guildTrack",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub at: Option<u64>,
    pub kind: &'static str,
    pub instance: String,
    pub tx: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub block: u64,
    pub to: String,
}

pub fn attempts_of(id: &adapter::Identity) -> Vec<Attempt> {
    id.attempts.iter().map(|a| Attempt { block: a.block_number, to: a.to.clone() }).collect()
}

pub fn beyond(raw: &Value, keys: &[String]) -> Vec<(String, String)> {
    let said = |v: &Value| miknah_galeed::canon::canonical(v).map_or_else(|t| t.name().to_string(), |b| String::from_utf8_lossy(&b).into_owned());
    keys.iter().filter_map(|k| raw.get(k).map(|v| (k.clone(), said(v)))).collect()
}

#[derive(Clone, Debug)]
pub struct JudgeView {
    pub listed: String,
    pub address: String,
    pub trail: Vec<String>,
    pub attempts: Vec<Attempt>,
    pub published: Option<u64>,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub beyond: Vec<(String, String)>,
    pub amanah: String,
    pub root: String,
    pub basis: Value,
    pub version: Option<u64>,
    pub text: Option<String>,
    pub accepting: bool,
    pub ledger: Result<LedgerState, String>,
    pub quotes: Vec<quote::Row>,
    pub records: Result<Vec<Record>, String>,
}

impl JudgeView {
    pub fn law(&self) -> Result<(), Unread> {
        self.ledger.as_ref().map_err(|e| Unread::Ledger(e.clone()))?.law()
    }

    pub fn unread(&self) -> Option<String> {
        match self.law() {
            Err(Unread::Ledger(why)) => Some(why),
            Err(Unread::Undecided) => self.ledger.as_ref().ok()?.undecided.as_ref()?.unread(),
            _ => None,
        }
    }
}

fn latest(j: JudgeReading) -> Result<(u64, Box<JudgeDoc>), Absent> {
    match j {
        JudgeReading::None => Err(Absent::NoDocument),
        JudgeReading::Unread(t) => Err(Absent::Malformed(t.to_string())),
        JudgeReading::Mismatch => Err(Absent::Unverified(j.name().to_string())),
        JudgeReading::Judge { block_number, document, .. } => Ok((block_number, document)),
    }
}

pub(crate) fn handed_or_latest(logs: &Logs, r: &adapter::ResolvedJudge) -> Result<(u64, Box<JudgeDoc>), Absent> {
    match latest(r.judge.clone()) {
        Err(Absent::NoDocument) if !r.trail.is_empty() => {
            let block = logs.accessions.iter().filter(|x| x.emitter.eq_ignore_ascii_case(&r.final_addr)).map(|x| x.block_number).max().unwrap_or(0);
            Err(Absent::Succeeded { to: r.final_addr.clone(), block })
        }
        other => other,
    }
}

pub(crate) fn is_amanah(v: &Value) -> bool {
    v.get("entryType").and_then(Value::as_str) == Some(miknah_galeed::body::AMANAH)
}

fn version_of(body: &Value) -> Option<u64> {
    match body.get("version") {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    }
}

fn text_of(body: &Value) -> Option<String> {
    body.get("text_md").and_then(Value::as_str).map(str::to_string)
}

pub(crate) fn covenant_in(v: &Value) -> Option<(Option<u64>, String)> {
    let body = v.get("body")?;
    Some((version_of(body), text_of(body)?))
}

fn guild_track(v: &Value) -> bool {
    v.get("body").and_then(|b| b.get("track")).and_then(|t| t.get("kind")).and_then(Value::as_str) == Some(TRACK_GUILD)
}

pub fn open(w: &Read<'_>, logs: &Logs, addr: &str) -> Result<JudgeView, Absent> {
    crate::mark::mark(crate::mark::FEATURE);
    let addr = addr.to_ascii_lowercase();
    let r = adapter::resolve_judge(logs, &addr);
    let (block, doc) = handed_or_latest(logs, &r)?;
    let want = doc.entry_id.clone();
    let read = read_ledger(w, &doc.root, &doc.basis, &|u: &Untested| u.hash.eq_ignore_ascii_case(&want));
    let decided = read.as_ref().ok().filter(|f| f.undecided().is_none()).map(Fast::ledger);
    let body = decided.and_then(|l| l.entry(&want)).filter(|e| is_amanah(&e.value) && !guild_track(&e.value)).and_then(|e| e.value.get("body"));
    let version = body.and_then(version_of);
    let text = body.and_then(text_of);
    let quotes = quote::rows(body.and_then(|b| b.get("quotes")), w.net.chain(), w.net.block_ms());
    Ok(JudgeView {
        address: r.final_addr.clone(),
        trail: r.trail.clone(),
        attempts: attempts_of(&adapter::resolve_identity(logs, &addr)),
        published: registry::stamp(w.net, block),
        name: doc.name.clone(),
        home: doc.home.clone(),
        note_md: doc.note_md.clone(),
        beyond: beyond(&doc.raw, &doc.unknown_fields),
        amanah: want.clone(),
        root: doc.root.clone(),
        basis: doc.basis.clone(),
        version,
        text,
        accepting: r.active,
        ledger: read.as_ref().map(|f| LedgerState::of(f, &doc.judge, &want)).map_err(Clone::clone),
        quotes,
        records: read.as_ref().map(|f| records_of(w, f.ledger())).map_err(Clone::clone),
        listed: addr,
    })
}

pub(crate) type Wants<'a> = &'a dyn Fn(&Untested) -> bool;

pub(crate) fn read_ledger(w: &Read<'_>, root: &str, basis: &Value, wants: Wants<'_>) -> Result<Fast, String> {
    let ev = miknah_scan::evidence::OnChain { net: w.net };
    fast::read(w.net, w.kin, &ev, w.at, root, basis, wants).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

pub fn document(net: &Net, at: u64, addr: &str) -> Result<Box<JudgeDoc>, Absent> {
    let addr = addr.to_ascii_lowercase();
    let logs = registry::logs_of(net, at, std::slice::from_ref(&addr))?;
    handed_or_latest(&logs, &adapter::resolve_judge(&logs, &addr)).map(|(_, doc)| doc)
}

pub fn whole(net: &Net, kin: &[Net], at: u64, root: &str, basis: &Value) -> Result<Ledger, String> {
    let ev = miknah_scan::evidence::OnChain { net };
    miknah_scan::ledger::read_over(net, kin, &ev, at, root, basis, None).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

pub const RULING: &str = "ruling";
pub const RESIGNATION: &str = "resignation";

struct Row {
    seq: u64,
    record: Record,
    chain: u64,
    block: u64,
}

fn record_rows(l: &Ledger) -> Vec<Row> {
    let kind = |v: &Value| match v.get("entryType").and_then(Value::as_str) {
        Some(t) if t == miknah_galeed::body::JUDGMENT => Some(RULING),
        Some(t) if t == miknah_galeed::body::RESIGNATION => Some(RESIGNATION),
        _ => None,
    };
    let seq = |v: &Value| match v.get("seq") {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    let in_line = |v: &Value| v.get("judge").and_then(Value::as_str).is_some_and(|j| l.lineage.iter().any(|k| k.eq_ignore_ascii_case(j)));
    let mut rows: Vec<Row> = Vec::new();
    let carried = l.records.iter().filter_map(|r| r.entry.as_ref().map(|b| (b.clone(), r.chain_id, r.block_number, r.tx.clone(), Some(r.block_timestamp), l.emitter_of(&r.tx).unwrap_or_default().to_string())));
    let left = l.untested.iter().filter_map(|u| u.bytes.as_ref().map(|b| (b.clone(), u.chain_id, u.block_number, u.tx.clone(), None, u.emitter.clone())));
    for (b, chain, block, tx, at, instance) in carried.chain(left) {
        let Ok(e) = miknah_galeed::entry::accept(&b) else { continue };
        let Some(kind) = kind(&e.value) else { continue };
        if !in_line(&e.value) || rows.iter().any(|r| r.record.tx.eq_ignore_ascii_case(&tx)) {
            continue;
        }
        rows.push(Row { seq: seq(&e.value), record: Record { at, kind, instance, tx }, chain, block });
    }
    rows.sort_by(|a, b| (a.seq, a.block).cmp(&(b.seq, b.block)));
    rows
}

fn records_of(w: &Read<'_>, l: &Ledger) -> Vec<Record> {
    let mut rows = record_rows(l);
    let nets = || std::iter::once(w.net).chain(w.kin);
    for net in nets() {
        let of = |r: &Row| r.record.at.is_none() && r.chain == Net::chain(net);
        let blocks: Vec<u64> = rows.iter().filter(|r| of(r)).map(|r| r.block).collect();
        miknah_scan::scan::ahead_stamps(net, &blocks);
        for r in rows.iter_mut().filter(|r| r.record.at.is_none() && r.chain == Net::chain(net)) {
            r.record.at = registry::stamp(net, r.block);
        }
    }
    rows.into_iter().map(|r| r.record).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(in_lineage: bool, amanah_found: bool) -> LedgerState {
        let undecided = (in_lineage && !amanah_found).then_some(Undecided::Absent);
        LedgerState { in_lineage, amanah_found, amanah_discarded: false, guild_track: false, broken: false, undecided, unadded: vec![], unread: vec![] }
    }

    fn ledger_holding(judge: &str, entry: &str, body: &str) -> Fast {
        let text = format!(r#"{{"body":{body},"entryType":"{}"}}"#, miknah_galeed::body::AMANAH);
        let value = miknah_galeed::canon::accept(text.as_bytes()).expect("a canonical entry");
        let held = miknah_scan::ledger::Held { entry_id: entry.to_string(), bytes: text.into_bytes(), value, block: 1, tx: String::new() };
        Fast::Read(Ledger {
            root: String::new(),
            basis: Value::Null,
            narrow: vec![],
            records: vec![],
            not_anchors: vec![],
            unchecked: vec![],
            emitters: vec![],
            report: None,
            entries: vec![held],
            lineage: std::iter::once(judge.to_string()).collect(),
            discarded: vec![],
            untested: vec![],
            unadded: vec![],
            unread: vec![],
            unproved: vec![],
        })
    }

    #[test]
    fn a_judge_handed_on_to_a_key_with_no_document_reads_succeeded() {
        use miknah_galeed::book::{Accession, Declaration};
        let (old, new) = (format!("0x{}", "a1".repeat(20)), format!("0x{}", "c2".repeat(20)));
        let doc = format!(r#"{{"amanah":{{"entry_id":"0x{}"}},"issued":1790000000,"judge":"{old}","kind":"galeed.judge/1","ledger":{{"basis":{{"chains":[]}},"root":"{old}"}},"name":"乙","seal":[1,2]}}"#, "11".repeat(32));
        let logs = Logs {
            publications: vec![adapter::Publication::of(&old, 10, 0, doc.as_bytes())],
            statuses: vec![],
            declarations: vec![Declaration { emitter: old.clone(), block_number: 20, log_index: 0, to: new.clone() }],
            accessions: vec![Accession { emitter: new.clone(), block_number: 21, log_index: 0, holder: old.clone(), root: old.clone() }],
        };
        let read = |l: &Logs| handed_or_latest(l, &adapter::resolve_judge(l, &old)).map(|_| ());
        assert_eq!(read(&logs), Err(Absent::Succeeded { to: new.clone(), block: 21 }));
        assert_eq!(read(&Logs { accessions: vec![], ..logs.clone() }), Ok(()), "declared only: its own document");
        assert_eq!(read(&Logs::default()), Err(Absent::NoDocument));
        let torn = Logs { publications: vec![adapter::Publication::of(&old, 10, 0, doc.replace("issued", "Issued").as_bytes())], ..Logs::default() };
        assert!(matches!(read(&torn), Err(Absent::Malformed(_))), "a document with a fault in it is not an absent one");
    }

    #[test]
    fn a_covenant_that_says_it_is_a_guild_copy_is_no_personal_one() {
        let (judge, entry) = ("0x00000000000000000000000000000000000000d1", "0xaa");
        let of = |body: &str| LedgerState::of(&ledger_holding(judge, entry, body), judge, entry).law();
        assert_eq!(of(r#"{"quotes":[],"text_md":"rules","version":1}"#), Ok(()), "victim: a judge with a personal covenant who is suddenly refused");
        assert_eq!(of(r#"{"quotes":[],"text_md":"rules","track":{"kind":"personal"},"version":1}"#), Ok(()), "only a track that says guild is a guild copy");
        assert_eq!(of(r#"{"quotes":[],"text_md":"rules","track":{"kind":"guild","pointer":"galeed:guild:1:0x01"},"version":1}"#), Err(Unread::GuildTrack), "victim: one who signs a judge who sits only on a guild's track into terms");
    }

    #[test]
    fn why_a_covenant_cannot_be_offered_is_told_apart() {
        assert_eq!(state(true, true).law(), Ok(()));
        assert_eq!(state(false, true).law(), Err(Unread::Stranger));
        assert_eq!(state(true, false).law(), Err(Unread::Undecided), "the entry not found is undecided, never absent");
        let unadded = LedgerState { undecided: Some(Undecided::Unadded(vec![10])), unadded: vec![10], ..state(false, false) };
        assert_eq!(unadded.law(), Err(Unread::Undecided), "a key the unadded chain may hand on to is not a stranger");
        assert_eq!(LedgerState { broken: true, ..state(true, true) }.law(), Err(Unread::Broken));
        assert_eq!(LedgerState { amanah_discarded: true, undecided: None, ..state(true, false) }.law(), Err(Unread::Discarded));
    }
}
