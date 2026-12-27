use miknah_galeed::Value;
use miknah_literals::units::{units_of, units_text};
use miknah_terms::compose::{self, Cells};
use miknah_terms::doc::ClaimType;
use miknah_terms::form as shape;

use crate::annex;
use crate::bad::Bad;
use crate::cells;

const DAY: u64 = 86_400;
pub const SPANS: [u64; 3] = [7, 14, 30];
pub const CUSTOM: usize = SPANS.len();

pub(crate) const ILL: &str = "?";

pub(crate) fn scaled(text: &str, one: u64) -> Option<u64> {
    let t = text.trim();
    if t.is_empty() {
        return Some(0);
    }
    let raw: u128 = units_of(t, 6).ok()?.parse().ok()?;
    let whole = raw.checked_mul(u128::from(one))?;
    whole.is_multiple_of(1_000_000).then(|| u64::try_from(whole / 1_000_000).ok()).flatten()
}

fn shown(n: u64, one: u64) -> String {
    let micro = u128::from(n) * 1_000_000 / u128::from(one);
    if micro * u128::from(one) == u128::from(n) * 1_000_000 { units_text(&micro.to_string(), 6, false) } else { format!("{}", n / one) }
}

fn secs(days: &str) -> String {
    scaled(days, DAY).map_or_else(|| ILL.to_string(), |n| n.to_string())
}

fn whole(text: &str) -> String {
    let t = text.trim();
    if t.is_empty() { "0".into() } else { t.to_string() }
}

pub(crate) fn amount(text: &str, decimals: Option<u8>) -> String {
    let t = text.trim();
    let (sign, digits) = t.strip_prefix('-').map_or(("", t), |d| ("-", d));
    if digits.is_empty() {
        return if sign.is_empty() { "0".into() } else { ILL.into() };
    }
    match decimals.map(|d| units_of(digits, d)) {
        Some(Ok(raw)) if raw == "0" => raw,
        Some(Ok(raw)) => format!("{sign}{raw}"),
        _ => ILL.into(),
    }
}

pub(crate) fn amount_text(raw: &str, decimals: Option<u8>) -> String {
    let (sign, digits) = raw.strip_prefix('-').map_or(("", raw), |d| ("-", d));
    format!("{sign}{}", decimals.map_or_else(|| digits.to_string(), |d| units_text(digits, d, false)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annex {
    pub name: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub title: String,
    pub chain: u64,
    pub token: String,
    pub fee: String,
    pub body: String,
    pub named: bool,
    pub paying_key: String,
    pub paying_fund: String,
    pub serving_key: String,
    pub span: usize,
    pub custom: String,
    pub in_advance: bool,
    pub due: String,
    pub notice: String,
    pub deposit_periods: String,
    pub deposit_own: bool,
    pub deposit_extra: String,
    pub bond: String,
    pub row_by: u64,
    pub respond: String,
    pub follow: String,
    pub annexes: Vec<Annex>,
}

pub fn deposit_wanted(days: &str) -> Option<String> {
    let secs = scaled(days, DAY).filter(|n| *n > 0)?;
    let months: u64 = if secs >= 30 * DAY { 90 } else { 30 };
    Some((months * DAY).div_ceil(secs).max(1).to_string())
}

fn text(c: &Cells, k: &str) -> String {
    compose::text_in(c, k).unwrap_or_default().to_string()
}

impl Form {
    pub fn of(c: &Cells, decimals: Option<u8>) -> Form {
        let period = cells::int(c, "period");
        let span = SPANS.iter().position(|d| d * DAY == period).unwrap_or(CUSTOM);
        let money = |k: &str| compose::text_in(c, k).map(|raw| amount_text(raw, decimals)).unwrap_or_default();
        let (key, fund) = (text(c, "payingKey"), text(c, "payingFund"));
        let mut f = Form {
            title: text(c, "title"),
            chain: cells::int(c, "chainId"),
            token: text(c, "token"),
            fee: money("fee"),
            body: text(c, "body"),
            named: !key.is_empty(),
            paying_fund: if fund.eq_ignore_ascii_case(&key) { String::new() } else { fund },
            paying_key: key,
            serving_key: text(c, "servingKey"),
            span,
            custom: shown(period, DAY),
            in_advance: compose::cell(c, "inAdvance").and_then(shape::as_bool).unwrap_or(false),
            due: shown(cells::int(c, "dueOffset"), DAY),
            notice: cells::int(c, "notice").to_string(),
            deposit_periods: cells::int(c, "depositPeriods").to_string(),
            deposit_own: false,
            deposit_extra: money("depositExtra"),
            bond: money("bond"),
            row_by: cells::int(c, "servingRowBy"),
            respond: shown(cells::int(c, "responseWindow"), DAY),
            follow: shown(cells::int(c, "followUpWindow"), DAY),
            annexes: annex::rows(c).into_iter().map(|(name, sha256)| Annex { name, sha256 }).collect(),
        };
        f.deposit_own = deposit_wanted(&f.days()).is_none_or(|w| w != f.deposit_periods);
        f
    }

    pub fn days(&self) -> String {
        SPANS.get(self.span).map_or_else(|| self.custom.trim().to_string(), u64::to_string)
    }

    pub fn follow_period(&mut self) {
        if let Some(w) = deposit_wanted(&self.days()).filter(|_| !self.deposit_own) {
            self.deposit_periods = w;
        }
    }

    fn said(&self, decimals: Option<u8>) -> Vec<(&'static str, String)> {
        let payer = |a: &str| if self.named { a.trim().to_ascii_lowercase() } else { String::new() };
        let key = payer(&self.paying_key);
        let fee = if self.fee.trim().is_empty() { String::new() } else { amount(&self.fee, decimals) };
        vec![
            ("title", self.title.trim().to_string()),
            ("fee", fee),
            ("body", self.body.replace("\r\n", "\n")),
            ("payingFund", if key.is_empty() { String::new() } else { payer(&self.paying_fund) }),
            ("payingKey", key),
            ("servingKey", self.serving_key.trim().to_ascii_lowercase()),
            ("period", secs(&self.days())),
            ("inAdvance", self.in_advance.to_string()),
            ("dueOffset", secs(&self.due)),
            ("notice", whole(&self.notice)),
            ("depositPeriods", whole(&self.deposit_periods)),
            ("depositExtra", amount(&self.deposit_extra, decimals)),
            ("bond", amount(&self.bond, decimals)),
            ("servingRowBy", self.row_by.to_string()),
            ("responseWindow", secs(&self.respond)),
            ("followUpWindow", secs(&self.follow)),
            ("annexes", self.annex_text()),
        ]
    }

    fn annex_text(&self) -> String {
        let row = |a: &Annex| Value::Obj(vec![("name_md".into(), Value::Str(a.name.clone())), ("sha256".into(), Value::Str(a.sha256.clone()))]);
        let all = Value::Arr(self.annexes.iter().map(row).collect());
        miknah_galeed::canon::canonical(&all).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    }

    pub fn changes(&self, held: &Cells, decimals: Option<u8>) -> Vec<(&'static str, String)> {
        let was = Form::of(held, decimals).said(decimals);
        self.said(decimals).into_iter().zip(was).filter(|(now, was)| now.1 != was.1).map(|(now, _)| now).collect()
    }

    pub fn edited(&self, held: &Cells, decimals: Option<u8>) -> Result<Cells, Bad> {
        let mut c = held.clone();
        for (k, v) in self.changes(held, decimals) {
            cells::put(&mut c, k, &v)?;
        }
        cells::settled(c)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RungForm {
    pub note: String,
    pub unpaid: String,
    pub notice: String,
    pub periods: String,
    pub escrow: String,
    pub prepaid: String,
    pub fixed: String,
    pub bearer: u64,
}

impl RungForm {
    pub fn new() -> RungForm {
        let zero = || "0".to_string();
        RungForm { note: String::new(), unpaid: zero(), notice: zero(), periods: zero(), escrow: zero(), prepaid: zero(), fixed: zero(), bearer: 1 }
    }
}

impl Default for RungForm {
    fn default() -> Self {
        RungForm::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeForm {
    pub title: String,
    pub claimant: u64,
    pub days: String,
    pub dflt: usize,
    pub ladder: Vec<RungForm>,
}

fn bps(text: &str) -> Option<u64> {
    scaled(text, 100)
}

impl TypeForm {
    pub fn new(claimant: u64, not_upheld: &str) -> TypeForm {
        TypeForm { title: String::new(), claimant, days: "30".into(), dflt: 0, ladder: vec![RungForm { note: not_upheld.into(), bearer: 0, ..RungForm::new() }, RungForm::new()] }
    }

    pub fn of(t: &ClaimType, decimals: Option<u8>) -> TypeForm {
        let rung = |g: &miknah_terms::doc::Rung| RungForm {
            note: g.note.clone().unwrap_or_default(),
            unpaid: shown(g.unpaid_bps, 100),
            notice: shown(g.notice_bps, 100),
            periods: g.periods.to_string(),
            escrow: shown(g.escrow_bps, 100),
            prepaid: shown(g.prepaid_bps, 100),
            fixed: amount_text(&g.fixed.to_dec(), decimals),
            bearer: g.fee_bearer,
        };
        TypeForm { title: t.title.clone().unwrap_or_default(), claimant: t.claimant, days: shown(t.claim_window, DAY), dflt: usize::try_from(t.no_judge_rung).unwrap_or(0), ladder: t.ladder.iter().map(rung).collect() }
    }

    pub fn drop_rung(&mut self, r: usize) {
        if r == 0 || r >= self.ladder.len() || self.ladder.len() <= 2 {
            return;
        }
        self.ladder.remove(r);
        self.dflt = match self.dflt.cmp(&r) {
            std::cmp::Ordering::Less => self.dflt,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => self.dflt - 1,
        };
    }

    pub fn value(&self, in_advance: bool, decimals: Option<u8>) -> Value {
        let int = |n: Option<u64>| n.map_or(Value::Null, Value::Int);
        let count = |t: &str| whole(t).parse::<u64>().ok();
        let (serving, prepays) = (self.claimant == 0, self.claimant == 1 && in_advance);
        let only = |on: bool, t: &str| if on { int(bps(t)) } else { Value::Int(0) };
        let rung = |(r, g): (usize, &RungForm)| {
            let first = r == 0;
            let part = |v: Value| if first { Value::Int(0) } else { v };
            Value::Obj(vec![
                ("escrowBps".into(), part(int(bps(&g.escrow)))),
                ("feeBearer".into(), Value::Int(g.bearer)),
                ("fixed".into(), Value::Str(if first { "0".into() } else { amount(&g.fixed, decimals) })),
                ("note_md".into(), Value::Str(g.note.clone())),
                ("noticeBps".into(), part(only(serving, &g.notice))),
                ("periods".into(), part(int(count(&g.periods)))),
                ("prepaidBps".into(), part(only(prepays, &g.prepaid))),
                ("unpaidBps".into(), part(only(serving, &g.unpaid))),
            ])
        };
        Value::Obj(vec![
            ("claimWindow".into(), int(scaled(&self.days, DAY))),
            ("claimant".into(), Value::Int(self.claimant)),
            ("ladder".into(), Value::Arr(self.ladder.iter().enumerate().map(rung).collect())),
            ("noJudgeRung".into(), Value::Int(self.dflt as u64)),
            ("title_md".into(), Value::Str(self.title.trim().to_string())),
        ])
    }
}

pub fn types_in(c: &Cells) -> Vec<Value> {
    compose::cell(c, "claimTypes").and_then(shape::as_arr).unwrap_or(&[]).to_vec()
}

fn types_text(types: Vec<Value>) -> String {
    miknah_galeed::canon::canonical(&Value::Arr(types)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

pub fn with_type(c: &Cells, at: Option<usize>, one: Value) -> String {
    let mut types = types_in(c);
    match at.and_then(|i| types.get_mut(i)) {
        Some(x) => *x = one,
        None => types.push(one),
    }
    types_text(types)
}

pub fn without_type(c: &Cells, at: usize) -> Option<String> {
    let mut types = types_in(c);
    if types.len() <= 1 || at >= types.len() {
        return None;
    }
    types.remove(at);
    Some(types_text(types))
}

pub fn same_type(c: &Cells, but: Option<usize>, one: &Value) -> bool {
    types_in(c).iter().enumerate().any(|(i, v)| Some(i) != but && v == one)
}

pub fn cleared_sides(c: &mut Cells) -> Vec<usize> {
    let in_advance = compose::cell(c, "inAdvance").and_then(shape::as_bool).unwrap_or(false);
    let mut types = types_in(c);
    let mut touched = Vec::new();
    for (i, t) in types.iter_mut().enumerate() {
        let claimant = t.get("claimant").and_then(shape::as_int).unwrap_or(0);
        let Value::Obj(m) = t else { continue };
        let Some((_, Value::Arr(ladder))) = m.iter_mut().find(|(k, _)| k == "ladder") else { continue };
        for rung in ladder {
            let Value::Obj(g) = rung else { continue };
            for (k, v) in g.iter_mut() {
                let barred = match k.as_str() {
                    "unpaidBps" | "noticeBps" => claimant != 0,
                    "prepaidBps" => !(claimant == 1 && in_advance),
                    _ => false,
                };
                if barred && *v != Value::Int(0) {
                    *v = Value::Int(0);
                    if !touched.contains(&i) {
                        touched.push(i);
                    }
                }
            }
        }
    }
    if !touched.is_empty() {
        compose::lay(c, "claimTypes", Value::Arr(types));
    }
    touched
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0x1111111111111111111111111111111111111111";

    fn blank() -> Cells {
        compose::blank(1, Some(TOKEN), &compose::ZH)
    }

    #[test]
    fn a_sheet_read_into_cells_people_type_in_and_back_changes_nothing() {
        let mut c = blank();
        for (k, v) in [("fee", "100500000"), ("title", "软件维护"), ("body", "每月巡检"), ("depositExtra", "-1000000"), ("dueOffset", "43200"), ("period", "864000"), ("bond", "0")] {
            compose::put(&mut c, k, v).expect(k);
        }
        let f = Form::of(&c, Some(6));
        assert_eq!((f.fee.as_str(), f.deposit_extra.as_str(), f.due.as_str(), f.span, f.custom.as_str()), ("100.5", "-1", "0.5", CUSTOM, "10"));
        assert!(f.changes(&c, Some(6)).is_empty(), "victim: one who opens a sheet and finds it changed by being looked at");
        let mut odd = c.clone();
        compose::put(&mut odd, "dueOffset", "100000").expect("a whole number");
        let f = Form::of(&odd, Some(6));
        assert!(f.changes(&odd, Some(6)).is_empty(), "a span that is no round number of days is left as it stands: {:?}", f.changes(&odd, Some(6)));
    }

    #[test]
    fn only_the_cells_typed_in_are_written_and_a_value_that_does_not_read_is_named() {
        let c = blank();
        let mut f = Form::of(&c, Some(6));
        (f.fee, f.due, f.named, f.paying_key) = ("12.5".into(), "3".into(), true, TOKEN.replace('1', "A").replace("0x", "0x"));
        let got = f.changes(&c, Some(6));
        assert_eq!(got.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ["fee", "payingKey", "dueOffset"]);
        let e = f.edited(&c, Some(6)).expect("holds");
        assert_eq!((compose::text_in(&e, "fee"), cells::int(&e, "dueOffset")), (Some("12500000"), 259_200));
        for (edit, cell) in [((|f: &mut Form| f.fee = "abc".into()) as fn(&mut Form), "fee"), (|f| f.fee = "0.0000001".into(), "fee"), (|f| f.due = "-1".into(), "dueOffset"), (|f| f.notice = "x".into(), "notice"), (|f| f.in_advance = true, "bond"), (|f| f.paying_key = "0x12".into(), "payingKey")] {
            let mut bad = f.clone();
            edit(&mut bad);
            assert_eq!(bad.edited(&c, Some(6)).err().map(|b| b.cell).as_deref(), Some(cell));
        }
        f.fee = String::new();
        assert!(f.edited(&c, Some(6)).is_ok_and(|e| compose::text_in(&e, "fee").is_none()), "a cell left empty is missing, not wrong");
    }

    #[test]
    fn the_deposit_follows_the_period_until_it_is_set_by_hand() {
        assert_eq!(["7", "14", "30", "90", "45", ""].map(deposit_wanted), [Some("5".into()), Some("3".into()), Some("3".into()), Some("1".into()), Some("2".into()), None]);
        let mut f = Form::of(&blank(), Some(6));
        assert!(!f.deposit_own);
        f.span = 0;
        f.follow_period();
        assert_eq!(f.deposit_periods, "5");
        (f.deposit_own, f.deposit_periods, f.span) = (true, "9".into(), 1);
        f.follow_period();
        assert_eq!(f.deposit_periods, "9", "victim: one whose own deposit is overwritten when he changes the period");
    }

    #[test]
    fn a_type_goes_into_its_form_and_back_and_a_part_its_side_cannot_claim_is_left_out() {
        let c = blank();
        let types = compose::claim_types(&c).expect("types");
        for (i, t) in types.iter().enumerate() {
            assert_eq!(TypeForm::of(t, Some(6)).value(false, Some(6)), types_in(&c)[i], "type {i}");
        }
        let mut f = TypeForm::of(&types[0], Some(6));
        f.claimant = 1;
        f.ladder[1].periods = "1".into();
        f.ladder[2].periods = "1".into();
        f.ladder[1].prepaid = "50".into();
        let of = |v: &Value, r: usize, k: &str| v.get("ladder").and_then(shape::as_arr).and_then(|l| l[r].get(k)).and_then(shape::as_int);
        let v = f.value(false, Some(6));
        assert_eq!((of(&v, 1, "unpaidBps"), of(&v, 1, "prepaidBps")), (Some(0), Some(0)));
        assert_eq!(of(&f.value(true, Some(6)), 1, "prepaidBps"), Some(5_000));
        let mut c = c;
        let more = with_type(&c, None, v.clone());
        compose::put(&mut c, "claimTypes", &more).expect("a list");
        assert!(types_in(&c).len() == 3 && same_type(&c, None, &v) && !same_type(&c, Some(2), &v));
        assert!(without_type(&c, 2).is_some() && without_type(&c, 9).is_none());
        f.dflt = 2;
        f.drop_rung(2);
        assert_eq!((f.ladder.len(), f.dflt), (2, 0), "the default rung taken away falls back to rung 0");
        f.drop_rung(1);
        assert_eq!(f.ladder.len(), 2, "two rungs are the least the law takes");
        for (dflt, gone, left) in [(2, 1, 1), (1, 2, 1), (1, 1, 0), (3, 3, 0), (3, 1, 2)] {
            let mut f = TypeForm::new(1, "");
            f.ladder = (0..4).map(|i| RungForm { note: i.to_string(), ..f.ladder[1].clone() }).collect();
            f.dflt = dflt;
            f.drop_rung(gone);
            assert_eq!(f.dflt, left, "victim: one bound, when the judge is gone, to a heavier rung than the one chosen: {dflt} {gone}");
            assert!(left == 0 || f.ladder[left].note == dflt.to_string());
        }
    }

    #[test]
    fn a_term_no_longer_paid_ahead_drops_the_prepaid_part_and_says_where() {
        let mut c = blank();
        let mut f = TypeForm::new(1, "");
        f.ladder[1].prepaid = "100".into();
        let more = with_type(&c, None, f.value(true, None));
        compose::put(&mut c, "claimTypes", &more).expect("a list");
        compose::put(&mut c, "inAdvance", "true").expect("a flag");
        assert!(cleared_sides(&mut c).is_empty());
        compose::put(&mut c, "inAdvance", "false").expect("a flag");
        assert_eq!(cleared_sides(&mut c), [2]);
        assert!(cleared_sides(&mut c).is_empty());
    }
}
