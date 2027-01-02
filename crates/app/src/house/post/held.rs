use std::sync::Mutex;

use miknah::json::{canon_bytes, parse, Value};
use miknah_casepost::host::{Shelf, Store};
use miknah_claims::host::Kept;

use crate::house::term::Of;

const RECORD: &str = "words-going";
const PART: &str = "words";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub of: Of,
    pub line: String,
    pub text: String,
    pub hidden: bool,
}

static GOING: Mutex<Vec<(String, Outgoing)>> = Mutex::new(Vec::new());

fn going_now() -> std::sync::MutexGuard<'static, Vec<(String, Outgoing)>> {
    GOING.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Going(String, Outgoing);

impl Going {
    pub fn on(me: &str, o: &Outgoing) -> Going {
        going_now().push((me.to_string(), o.clone()));
        Going(me.to_string(), o.clone())
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        let mut all = going_now();
        if let Some(i) = all.iter().position(|(m, o)| *m == self.0 && *o == self.1) {
            all.remove(i);
        }
    }
}

fn going(me: &str, o: &Outgoing) -> bool {
    going_now().iter().any(|(m, x)| m == me && x == o)
}

fn home(data: &str, now: u64) -> Kept<'_> {
    Kept { data, writer: crate::house::WRITER, now }
}

fn all(h: &Kept<'_>, me: &str) -> Vec<Outgoing> {
    let Ok(Some(b)) = h.part(me, Shelf::Post, RECORD, PART) else { return Vec::new() };
    let row = |v: &Value| {
        let s = |k: &str| v.member(k).and_then(Value::as_str).map(str::to_string);
        Some(Outgoing { of: Of::new(s("chain")?.parse().ok()?, &s("contract")?), line: s("line")?, text: s("text")?, hidden: matches!(v.member("hidden"), Some(Value::Bool(true))) })
    };
    parse(&b).ok().and_then(|v| v.as_arr().map(|a| a.iter().filter_map(row).collect())).unwrap_or_default()
}

fn change(data: &str, me: &str, now: u64, f: impl FnOnce(&mut Vec<Outgoing>)) -> Result<(), miknah_casepost::host::Said> {
    let _g = miknah_casepost::post::guard();
    let h = home(data, now);
    let was = all(&h, me);
    let mut words = was.clone();
    f(&mut words);
    if words == was {
        return Ok(());
    }
    if words.is_empty() {
        return h.delete(me, Shelf::Post, RECORD);
    }
    let s = |v: &str| Value::Str(v.to_string());
    let rows = words.iter().map(|o| Value::Obj(vec![("chain".into(), s(&o.of.chain.to_string())), ("contract".into(), s(&o.of.contract)), ("line".into(), s(&o.line)), ("text".into(), s(&o.text)), ("hidden".into(), Value::Bool(o.hidden))])).collect();
    h.put(me, Shelf::Post, RECORD, &[], &[(PART.to_string(), canon_bytes(&Value::Arr(rows)))])
}

pub fn hold(data: &str, me: &str, now: u64, o: &Outgoing) -> Result<(), miknah_casepost::host::Said> {
    if o.text.trim().is_empty() {
        return Ok(());
    }
    change(data, me, now, |all| all.push(o.clone()))
}

pub fn let_go(data: &str, me: &str, now: u64, o: &Outgoing) {
    if o.text.trim().is_empty() {
        return;
    }
    let _ = change(data, me, now, |all| {
        if let Some(i) = all.iter().position(|x| x == o) {
            all.remove(i);
        }
    });
}

pub fn left(data: &str, me: &str, of: &Of, line: &str) -> Vec<Outgoing> {
    let mine: Vec<Outgoing> = all(&home(data, 0), me).into_iter().filter(|o| o.of == *of && o.line == line && !going(me, o)).collect();
    if mine.is_empty() {
        return Vec::new();
    }
    let _ = change(data, me, crate::house::now_secs(), |all| all.retain(|x| !mine.contains(x)));
    let of_kind = |hidden: bool| mine.iter().filter(|o| o.hidden == hidden).map(|o| o.text.as_str()).collect::<Vec<_>>().join("\n");
    [true, false].map(|hidden| Outgoing { of: of.clone(), line: line.to_string(), text: of_kind(hidden), hidden }).into_iter().filter(|o| !o.text.is_empty()).collect()
}
