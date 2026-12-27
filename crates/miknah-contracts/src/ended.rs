use std::collections::BTreeMap;

use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_standard::chain::Live;
use miknah_standard::state::Word;

pub const FILE: &str = "ended-contracts.json";

pub const FORM: &str = "miknah.ended-contracts/1";

const SETTLED_SECS: u64 = 768;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct End {
    pub voided: bool,
    pub contract_id: String,
    pub serving: String,
    pub paying: String,
    pub dues: String,
}

impl End {
    pub fn word(&self) -> Word {
        if self.voided { Word::Voided } else { Word::Released }
    }
}

pub type Record = BTreeMap<(u64, String), End>;

pub fn of(l: &Live, contract_id: &str, closed_at: Option<u64>) -> Option<End> {
    let owes = !l.escrow.once_held.is_zero() || !l.escrow.unpaid.is_zero();
    let deep = closed_at.is_some_and(|t| l.now.timestamp >= t.saturating_add(SETTLED_SECS));
    let over = l.status.phase == 3 && deep && (!owes);
    over.then(|| End { voided: l.status.terminal == 2, contract_id: contract_id.to_string(), serving: l.serving.clone(), paying: l.paying.clone(), dues: l.head.dues.to_dec() })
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
            word("paying", &e.paying),
            word("serving", &e.serving),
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
            Some(((*chain, s("instance")?), End { voided: *voided, contract_id: s("contractId")?, serving: s("serving")?, paying: s("paying")?, dues: s("dues")? }))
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
        let e = |voided| End { voided, contract_id: "0x01".into(), serving: "0x02".into(), paying: "0x03".into(), dues: "5".into() };
        let all = Record::from([((1, "0xaa".to_string()), e(true)), ((10, "0xaa".to_string()), e(false))]);
        assert_eq!(read(&write(&all).expect("written")), all, "the same address on two chains is two contracts");
        assert_eq!((e(true).word(), e(false).word()), (Word::Voided, Word::Released));
        assert!(read(b"{\"form\":\"other/1\"}").is_empty());
    }
}
