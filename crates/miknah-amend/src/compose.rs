use miknah_galeed as k1;
use miknah_galeed::Value;
use miknah_literals::literals as lit;
use miknah_terms::form;

use crate::doc::{amendment, Amendment};
use crate::envelope::{envelope, Envelope};
use crate::token::{Fault, Token};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub items: Value,
    pub deposit_periods: u64,
    pub deposit_extra: String,
    pub bond: String,
    pub notice: u64,
    pub refs_add: Value,
    pub refs_remove: Value,
    pub note: Option<String>,
}

pub const CELLS: [&str; 6] = ["bond", "depositExtra", "depositPeriods", "items", "notice", "refs"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BadCell(pub String);

impl Sheet {
    pub fn standing(deposit_periods: u64, deposit_extra: String, bond: String, notice: u64) -> Sheet {
        let none = || Value::Arr(Vec::new());
        Sheet { items: none(), deposit_periods, deposit_extra, bond, notice, refs_add: none(), refs_remove: none(), note: None }
    }

    fn lay(&mut self, cell: &str, v: &Value) -> Result<(), BadCell> {
        let bad = || BadCell(cell.to_string());
        let dec = |v: &Value| match v {
            Value::Str(s) => Ok(s.clone()),
            Value::Int(n) => Ok(n.to_string()),
            _ => Err(bad()),
        };
        match cell {
            "items" => self.items = form::as_arr(v).map(|_| v.clone()).ok_or_else(bad)?,
            "depositPeriods" => self.deposit_periods = form::as_int(v).ok_or_else(bad)?,
            "notice" => self.notice = form::as_int(v).ok_or_else(bad)?,
            "depositExtra" => self.deposit_extra = dec(v)?,
            "bond" => self.bond = dec(v)?,
            "refs" => {
                let of = |k: &str| form::as_obj(v).and_then(|m| m.iter().find(|(n, _)| n == k)).map_or_else(|| Value::Arr(Vec::new()), |(_, v)| v.clone());
                form::as_obj(v).filter(|m| m.iter().all(|(k, _)| k == "add" || k == "remove")).ok_or_else(bad)?;
                (self.refs_add, self.refs_remove) = (of("add"), of("remove"));
            }
            _ => return Err(bad()),
        }
        Ok(())
    }

    pub fn put(&mut self, cell: &str, said: &str) -> Result<(), BadCell> {
        let bad = || BadCell(cell.to_string());
        let v = match cell {
            "items" | "refs" => k1::canon::read(said.as_bytes()).map_err(|_| bad())?,
            "depositPeriods" | "notice" => Value::Int(form::int_spelling(said).ok_or_else(bad)?),
            _ => Value::Str(said.to_string()),
        };
        self.lay(cell, &v)
    }

    pub fn read(&mut self, v: &Value) -> Result<(), BadCell> {
        for (k, x) in form::as_obj(v).ok_or_else(|| BadCell("change".into()))? {
            if k == "note" {
                self.note = Some(form::as_str(x).ok_or_else(|| BadCell(k.clone()))?.to_string());
            } else {
                self.lay(k, x)?;
            }
        }
        Ok(())
    }
}

fn bytes(rows: Vec<(&str, Value)>) -> Result<Vec<u8>, Fault> {
    k1::canon::canonical(&Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())).map_err(|t| Fault::new(Token::from(miknah_terms::token::Token::Canon(t))))
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

pub fn document(chain: u64, instance: &str, prev: &[u8; 32], seq: u64, s: &Sheet) -> Result<(Vec<u8>, Amendment), Fault> {
    let numbers = bytes(vec![
        ("bond", text(&s.bond)),
        ("chainId", Value::Int(chain)),
        ("depositExtra", text(&s.deposit_extra)),
        ("depositPeriods", Value::Int(s.deposit_periods)),
        ("instance", text(instance)),
        ("items", s.items.clone()),
        ("notice", Value::Int(s.notice)),
        ("prev", Value::Str(k1::hash::hex_encode(prev))),
        ("refsAdd", s.refs_add.clone()),
        ("refsRemove", s.refs_remove.clone()),
        ("seq", Value::Int(seq)),
        ("v", text(lit::DOC_AMENDMENT)),
    ])?;
    let mut out = s.note.as_deref().unwrap_or_default().trim_end().to_string().into_bytes();
    if !out.is_empty() {
        out.extend_from_slice(b"\n\n");
    }
    for part in [lit::AMENDMENT_FENCE_OPEN.as_bytes(), b"\n", &numbers, b"\n", lit::TERMS_FENCE_CLOSE.as_bytes(), b"\n"] {
        out.extend_from_slice(part);
    }
    let read = amendment(&out)?;
    if read.seq != seq || read.prev != *prev {
        return Err(Fault::new(Token::AmendFences));
    }
    Ok((out, read))
}

pub fn envelope_bytes(document: &[u8], serving_sig: Option<&str>, paying_sig: Option<&str>) -> Result<(Vec<u8>, Envelope), Fault> {
    let a = amendment(document)?;
    let mut rows = vec![
        ("amendment", Value::Obj(vec![("hash".into(), Value::Str(k1::hash::hex_encode(&a.hash))), ("inline_md".into(), Value::Str(String::from_utf8_lossy(document).into_owned()))])),
        ("chainId", Value::Int(a.chain_id)),
        ("instance", text(&a.instance)),
        ("v", text(lit::DOC_ENVELOPE)),
    ];
    rows.extend(serving_sig.map(|s| ("servingSig", text(s))));
    rows.extend(paying_sig.map(|s| ("payingSig", text(s))));
    let b = bytes(rows)?;
    let read = envelope(&b)?;
    Ok((b, read))
}

pub fn note_of(document: &[u8]) -> String {
    miknah_terms::doc::prose_of(document, lit::AMENDMENT_FENCE_OPEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "0x3333333333333333333333333333333333333333";

    #[test]
    fn a_change_written_here_is_read_by_the_law_with_its_note_and_its_place_in_the_line() {
        let mut s = Sheet::standing(3, "0".into(), "50".into(), 1);
        s.put("items", r#"[{"amount":"20","form":1,"title_md":"多一台"}]"#).expect("items");
        s.put("bond", "60").expect("bond");
        s.note = Some("自下一期起多维护一台。".into());
        let (doc, a) = document(11, AT, &[7; 32], 2, &s).expect("written");
        assert_eq!((a.chain_id, a.instance.as_str(), a.prev, a.seq, a.items.len(), a.bond.to_dec().as_str()), (11, AT, [7; 32], 2, 1, "60"));
        assert_eq!(note_of(&doc), "自下一期起多维护一台。");
        let more = [doc.as_slice(), "\n另加一笔。\n".as_bytes()].concat();
        assert!(amendment(&more).is_ok() && note_of(&more) == "自下一期起多维护一台。\n\n另加一笔。", "victim: one who signs what stood after the numbers without being shown it");
        let (b, e) = envelope_bytes(&doc, None, None).expect("an envelope no one has signed");
        assert!(!e.is_complete() && e.document == doc && envelope(&b).is_ok());
    }

    #[test]
    fn a_cell_that_is_not_one_of_the_six_is_named_and_a_note_cannot_carry_a_second_block() {
        let mut s = Sheet::standing(3, "0".into(), "50".into(), 1);
        assert_eq!(s.put("fee", "1"), Err(BadCell("fee".into())));
        assert_eq!(s.put("notice", "x"), Err(BadCell("notice".into())));
        s.note = Some(format!("a\n{}\n{{}}\n```", lit::AMENDMENT_FENCE_OPEN));
        assert_eq!(document(11, AT, &[7; 32], 1, &s).map_err(|f| f.token), Err(Token::AmendFences));
    }
}
