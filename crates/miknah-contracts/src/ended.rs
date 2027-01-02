use std::collections::BTreeMap;
use std::sync::Arc;

use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_scan::scan::Moment;
use miknah_standard::abi::Val;
use miknah_standard::chain::Live;
use miknah_standard::order::amount;
use miknah_standard::state::Word;
use miknah_terms::u256::U256;

use crate::record::{Line, Records};

pub const FILE: &str = "ended-contracts.json";

pub const FORM: &str = "miknah.ended-contracts/1";

const SETTLED_SECS: u64 = 768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ruled {
    pub claim: u64,
    pub rung: u64,
    pub executed: U256,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    pub lines: Vec<Line>,
    pub paid: Vec<(u64, U256)>,
    pub ruled: Vec<Ruled>,
}

const RULED: u64 = 3;

impl Past {
    pub fn of(records: &Records, events: &[Moment], at: impl Fn(u64) -> Option<u64>) -> Past {
        let named = |name: &'static str| events.iter().filter(move |m| m.log.name == name).filter_map(|m| Some((at(m.block)?, &m.log.args)));
        let paid = named("PeriodPaid").filter_map(|(t, a)| Some((t, amount(a.get(1)?).ok()?))).collect();
        let small = |a: &[Val], i: usize| a.get(i).and_then(|v| v.small().ok());
        let ruled = named("ClaimEnded").filter(|(_, a)| small(a, 1) == Some(RULED)).filter_map(|(t, a)| Some(Ruled { claim: small(a, 0)?, rung: small(a, 2)?, executed: amount(a.get(3)?).ok()?, at: t })).collect();
        Past { lines: records.lines.clone(), paid, ruled }
    }

    fn kept(&self) -> Value {
        let dec = |x: &U256| Value::Str(x.to_dec());
        let list = |v: Vec<Value>| Value::Arr(v);
        Value::Obj(vec![
            ("lines".to_string(), list(self.lines.iter().map(Line::kept).collect())),
            ("paid".to_string(), list(self.paid.iter().map(|(t, a)| list(vec![Value::Int(*t), dec(a)])).collect())),
            ("ruled".to_string(), list(self.ruled.iter().map(|r| list(vec![Value::Int(r.claim), Value::Int(r.rung), Value::Int(r.at), dec(&r.executed)])).collect())),
        ])
    }

    fn of_kept(v: &Value) -> Option<Past> {
        let list = |k: &str| v.get(k)?.as_arr();
        let int = |v: &Value| if let Value::Int(n) = v { Some(*n) } else { None };
        let sum = |v: &Value| U256::from_dec(v.as_str()?);
        let paid = |r: &Value| if let [t, a] = r.as_arr()?.as_slice() { Some((int(t)?, sum(a)?)) } else { None };
        let ruled = |r: &Value| if let [claim, rung, at, executed] = r.as_arr()?.as_slice() { Some(Ruled { claim: int(claim)?, rung: int(rung)?, at: int(at)?, executed: sum(executed)? }) } else { None };
        Some(Past { lines: list("lines")?.iter().map(Line::of_kept).collect::<Option<_>>()?, paid: list("paid")?.iter().map(paid).collect::<Option<_>>()?, ruled: list("ruled")?.iter().map(ruled).collect::<Option<_>>()? })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub voided: bool,
    pub contract_id: String,
    pub terms_hash: String,
    pub serving: String,
    pub paying: String,
    pub dues: String,
    pub past: Arc<Past>,
}

impl End {
    pub fn word(&self) -> Word {
        if self.voided { Word::Voided } else { Word::Released }
    }
}

pub type Record = BTreeMap<(u64, String), End>;

pub fn of(l: &Live, contract_id: &str, terms_hash: &str, closed_at: Option<u64>, past: &Arc<Past>) -> Option<End> {
    let owes = !l.escrow.once_held.is_zero() || !l.escrow.unpaid.is_zero();
    let deep = closed_at.is_some_and(|t| l.now.timestamp >= t.saturating_add(SETTLED_SECS));
    let over = l.status.phase == 3 && deep && (!owes);
    over.then(|| End { voided: l.status.terminal == 2, contract_id: contract_id.to_string(), terms_hash: terms_hash.to_string(), serving: l.serving.clone(), paying: l.paying.clone(), dues: l.head.dues.to_dec(), past: past.clone() })
}

pub fn known() -> Record {
    miknah_scan::judged::kept(FILE).map(|b| read(&b)).unwrap_or_default()
}

pub fn add(new: Record) {
    if new.is_empty() {
        return;
    }
    miknah_scan::judged::keep(FILE, |now| {
        let mut all = now.map(|b| read(&b)).unwrap_or_default();
        let had = all.len();
        all.extend(new);
        (all.len() > had).then(|| write(&all)).flatten()
    });
}

fn write(all: &Record) -> Option<Vec<u8>> {
    let word = |k: &str, v: &str| (k.to_string(), Value::Str(v.to_string()));
    let rows = all.iter().map(|((chain, instance), e)| {
        Value::Obj(vec![
            ("chainId".to_string(), Value::Int(*chain)),
            word("contractId", &e.contract_id),
            word("dues", &e.dues),
            word("instance", instance),
            ("past".to_string(), e.past.kept()),
            word("paying", &e.paying),
            word("serving", &e.serving),
            word("termsHash", &e.terms_hash),
            ("voided".to_string(), Value::Bool(e.voided)),
        ])
    });
    k1::canon::canonical(&Value::Obj(vec![("contracts".to_string(), Value::Arr(rows.collect())), ("form".to_string(), Value::Str(FORM.to_string()))])).ok()
}

fn read(bytes: &[u8]) -> Record {
    let mut out = Record::new();
    let Ok(v) = k1::canon::read(bytes) else { return out };
    if v.get("form").and_then(Value::as_str) != Some(FORM) {
        return out;
    }
    for row in v.get("contracts").and_then(Value::as_arr).map(Vec::as_slice).unwrap_or(&[]) {
        let s = |k: &str| row.get(k).and_then(Value::as_str).map(str::to_string);
        let got = (|| {
            let Some(Value::Int(chain)) = row.get("chainId") else { return None };
            let Some(Value::Bool(voided)) = row.get("voided") else { return None };
            Some(((*chain, s("instance")?), End { voided: *voided, contract_id: s("contractId")?, terms_hash: s("termsHash")?, serving: s("serving")?, paying: s("paying")?, dues: s("dues")?, past: Arc::new(Past::of_kept(row.get("past")?)?) }))
        })();
        out.extend(got);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ended_contract_is_written_and_read_back_and_another_form_is_nothing() {
        let e = |voided| End { voided, contract_id: "0x01".into(), terms_hash: "0x08".into(), serving: "0x02".into(), paying: "0x03".into(), dues: "5".into(), past: Arc::new(Past { lines: vec![Line { tx: Some("0x04".into()), block: Some(6), at: Some(7), name: crate::record::Name::Released { no_judge: false }, also: Vec::new() }], paid: vec![(5, U256::from_u64(9))], ruled: vec![Ruled { claim: 0, rung: 2, executed: U256::from_u64(4), at: 6 }] }) };
        let all = Record::from([((1, "0xaa".to_string()), e(true)), ((10, "0xaa".to_string()), e(false))]);
        assert_eq!(read(&write(&all).expect("written")), all, "the same address on two chains is two contracts");
        assert_eq!((e(true).word(), e(false).word()), (Word::Voided, Word::Released));
        assert!(read(b"{\"form\":\"other/1\"}").is_empty());
    }
}
