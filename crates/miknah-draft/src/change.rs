use miknah_amend::compose::Sheet;
use miknah_galeed::Value;

use crate::form::{amount, amount_text, scaled, ILL};

const DAY: u64 = 86_400;
pub const EVERY_DAYS: &str = "7";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum How {
    Once,
    #[default]
    Each,
    Own,
}

impl How {
    pub const ALL: [How; 3] = [How::Once, How::Each, How::Own];

    const fn number(self) -> u64 {
        match self {
            How::Once => 0,
            How::Each => 1,
            How::Own => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub how: How,
    pub amount: String,
    pub every: String,
    pub later: String,
    pub title: String,
}

impl Item {
    pub fn new(how: How) -> Item {
        Item { how, amount: String::new(), every: EVERY_DAYS.into(), later: "0".into(), title: String::new() }
    }

    fn blank(&self) -> bool {
        self.amount.trim().is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub items: Vec<Item>,
    pub periods: String,
    pub extra: String,
    pub bond: String,
    pub notice: String,
    pub note: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Amount(usize),
    Negative(usize),
    Every(usize),
    Later(usize),
    Periods,
    Extra,
    Bond,
    Notice,
}

fn count(text: &str) -> Option<u64> {
    let t = text.trim();
    if t.is_empty() { Some(0) } else { t.parse::<u32>().ok().map(u64::from) }
}

impl Change {
    pub fn of(now: &Sheet, decimals: Option<u8>) -> Change {
        Change { items: vec![Item::new(How::Each)], periods: now.deposit_periods.to_string(), extra: amount_text(&now.deposit_extra, decimals), bond: amount_text(&now.bond, decimals), notice: now.notice.to_string(), note: String::new() }
    }

    pub fn over(self, base: &Change, fresh: &Change) -> Change {
        let of = |typed: String, was: &str, now: &str| if typed == was { now.to_string() } else { typed };
        Change {
            periods: of(self.periods, &base.periods, &fresh.periods),
            extra: of(self.extra, &base.extra, &fresh.extra),
            bond: of(self.bond, &base.bond, &fresh.bond),
            notice: of(self.notice, &base.notice, &fresh.notice),
            ..self
        }
    }

    fn item(&self, i: usize, decimals: Option<u8>, now: u64) -> Result<Value, Cell> {
        let x = &self.items[i];
        let raw = amount(&x.amount, decimals);
        if raw == ILL || raw == "0" {
            return Err(Cell::Amount(i));
        }
        let mut row = vec![("amount", Value::Str(raw.clone())), ("form", Value::Int(x.how.number()))];
        match x.how {
            How::Own if raw.starts_with('-') => return Err(Cell::Negative(i)),
            How::Own => row.push(("period", Value::Int(scaled(&x.every, DAY).filter(|n| (1..=u64::from(u32::MAX)).contains(n)).ok_or(Cell::Every(i))?))),
            How::Once => {
                let later = scaled(&x.later, DAY).ok_or(Cell::Later(i))?;
                let at = if later == 0 { Some(0) } else { now.checked_add(later).filter(|t| *t <= miknah_store::doc::INT_MAX) };
                row.push(("at", Value::Int(at.ok_or(Cell::Later(i))?)));
            }
            How::Each => {}
        }
        let title = x.title.trim();
        if !title.is_empty() {
            row.push(("title_md", Value::Str(title.to_string())));
        }
        Ok(Value::Obj(row.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
    }

    pub fn sheet(&self, decimals: Option<u8>, now: u64) -> Result<Sheet, Cell> {
        let filled = (0..self.items.len()).filter(|i| !self.items[*i].blank());
        let items = filled.map(|i| self.item(i, decimals, now)).collect::<Result<Vec<_>, _>>()?;
        let money = |text: &str, cell: Cell| Some(amount(text, decimals)).filter(|raw| raw != ILL).ok_or(cell);
        let bond = money(&self.bond, Cell::Bond).and_then(|b| if b.starts_with('-') { Err(Cell::Bond) } else { Ok(b) })?;
        let mut s = Sheet::standing(count(&self.periods).ok_or(Cell::Periods)?, money(&self.extra, Cell::Extra)?, bond, count(&self.notice).filter(|n| *n > 0).ok_or(Cell::Notice)?);
        s.items = Value::Arr(items);
        s.note = Some(self.note.trim_end().to_string()).filter(|n| !n.is_empty());
        Ok(s)
    }
}

pub fn cells(s: &Sheet) -> Vec<String> {
    let items = miknah_galeed::canon::canonical(&s.items).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_else(|| "[]".into());
    let mut out = vec![format!("items={items}"), format!("depositPeriods={}", s.deposit_periods), format!("depositExtra={}", s.deposit_extra), format!("bond={}", s.bond), format!("notice={}", s.notice)];
    out.push(format!("note={}", s.note.as_deref().unwrap_or_default()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_nobody_touched_follows_the_contract_and_one_he_typed_stays() {
        let of = |bond: &str, notice: &str| Change { items: vec![Item::new(How::Each)], periods: "3".into(), extra: "0".into(), bond: bond.into(), notice: notice.into(), note: String::new() };
        let (was, now) = (of("0", "1"), of("70", "2"));
        let typed = Change { note: "多一套环境".into(), notice: "3".into(), ..was.clone() };
        let got = typed.over(&was, &now);
        assert_eq!((got.bond.as_str(), got.notice.as_str(), got.note.as_str()), ("70", "3", "多一套环境"), "victim: one who adds an item and takes back the bond the last amendment raised");
    }

    fn now() -> Sheet {
        Sheet::standing(3, "-2500000".into(), "50000000".into(), 1)
    }

    fn filled(how: How, amount: &str) -> Change {
        let mut c = Change::of(&now(), Some(6));
        c.items[0] = Item { amount: amount.into(), title: "培训".into(), later: "2".into(), ..Item::new(how) };
        c
    }

    fn said(c: &Change) -> Result<String, Cell> {
        c.sheet(Some(6), 1_000).map(|s| cells(&s)[0].clone())
    }

    #[test]
    fn a_form_opens_on_what_stands_and_says_the_same_back_until_a_cell_is_touched() {
        let c = Change::of(&now(), Some(6));
        assert_eq!((c.periods.as_str(), c.extra.as_str(), c.bond.as_str(), c.notice.as_str()), ("3", "-2.5", "50", "1"));
        assert_eq!(c.sheet(Some(6), 1_000).map(|s| cells(&s)), Ok(vec!["items=[]".into(), "depositPeriods=3".into(), "depositExtra=-2500000".into(), "bond=50000000".into(), "notice=1".into(), "note=".into()]), "victim: one who changes the fee and finds his bond changed too");
    }

    #[test]
    fn each_kind_of_item_carries_its_own_time_and_no_other() {
        assert_eq!(said(&filled(How::Once, "-5")).as_deref(), Ok(r#"items=[{"amount":"-5000000","at":173800,"form":0,"title_md":"培训"}]"#));
        assert_eq!(said(&filled(How::Each, "1.5")).as_deref(), Ok(r#"items=[{"amount":"1500000","form":1,"title_md":"培训"}]"#));
        assert_eq!(said(&filled(How::Own, "3")).as_deref(), Ok(r#"items=[{"amount":"3000000","form":2,"period":604800,"title_md":"培训"}]"#));
        let mut at_once = filled(How::Once, "5");
        at_once.items[0].later = String::new();
        assert!(said(&at_once).is_ok_and(|s| s.contains(r#""at":0"#)), "paid when it is registered");
    }

    #[test]
    fn a_cell_that_cannot_be_read_is_pointed_at() {
        assert_eq!(said(&filled(How::Own, "-1")), Err(Cell::Negative(0)));
        for bad in ["0", "abc", "1.2345678", "-"] {
            assert_eq!(said(&filled(How::Each, bad)), Err(Cell::Amount(0)), "{bad}");
        }
        let with = |f: fn(&mut Change)| {
            let mut c = filled(How::Own, "1");
            f(&mut c);
            c.sheet(Some(6), 1_000).map(|_| ())
        };
        assert_eq!(with(|c| c.items[0].every = "0".into()), Err(Cell::Every(0)));
        assert_eq!(with(|c| c.items[0].every = "49711".into()), Err(Cell::Every(0)), "longer than a period can be");
        assert_eq!(with(|c| (c.items[0].how, c.items[0].later) = (How::Once, "x".into())), Err(Cell::Later(0)));
        assert_eq!([with(|c| c.periods = "4294967296".into()), with(|c| c.extra = "x".into()), with(|c| c.bond = "-1".into()), with(|c| c.notice = "0".into())], [Err(Cell::Periods), Err(Cell::Extra), Err(Cell::Bond), Err(Cell::Notice)]);
        assert_eq!(filled(How::Each, "1").sheet(None, 1_000).err(), Some(Cell::Amount(0)), "a coin whose places are not known is not guessed at");
    }
}
