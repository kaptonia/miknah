use miknah_literals::json::{In, Out};
use zikaron_core::json::Value;

pub fn value_of(o: &Out) -> Value {
    match o {
        Out::S(s) => Value::Str(s.clone()),
        Out::N(n) => Value::Int(*n),
        Out::B(b) => Value::Bool(*b),
        Out::A(a) => Value::Arr(a.iter().map(value_of).collect()),
        Out::O(m) => Value::Obj(m.iter().map(|(k, v)| ((*k).to_string(), value_of(v))).collect()),
        Out::Null => Value::Null,
    }
}

pub fn core_value(v: &miknah::json::Value) -> Value {
    use miknah::json::Value as V;
    match v {
        V::Null => Value::Null,
        V::Bool(b) => Value::Bool(*b),
        V::Int(n) => Value::Int(*n),
        V::Str(s) => Value::Str(s.clone()),
        V::Arr(a) => Value::Arr(a.iter().map(core_value).collect()),
        V::Obj(m) => Value::Obj(m.iter().map(|(k, x)| (k.clone(), core_value(x))).collect()),
    }
}

pub fn core_from(v: &Value) -> miknah::json::Value {
    use miknah::json::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Bool(*b),
        Value::Int(n) => V::Int(*n),
        Value::Str(s) => V::Str(s.clone()),
        Value::Arr(a) => V::Arr(a.iter().map(core_from).collect()),
        Value::Obj(m) => V::Obj(m.iter().map(|(k, x)| (k.clone(), core_from(x))).collect()),
    }
}

pub fn in_of(v: &Value) -> In {
    match v {
        Value::Null => In::Null,
        Value::Bool(b) => In::Bool(*b),
        Value::Int(n) => i64::try_from(*n).map_or_else(|_| In::Str(n.to_string()), In::Int),
        Value::Str(s) => In::Str(s.clone()),
        Value::Arr(a) => In::Arr(a.iter().map(in_of).collect()),
        Value::Obj(m) => In::Obj(m.iter().map(|(k, x)| (k.clone(), in_of(x))).collect()),
    }
}

pub fn core_of(v: &In) -> Option<Value> {
    Some(match v {
        In::Null => Value::Null,
        In::Bool(b) => Value::Bool(*b),
        In::Int(n) => Value::Int(u64::try_from(*n).ok()?),
        In::Str(s) => Value::Str(s.clone()),
        In::Arr(a) => Value::Arr(a.iter().map(core_of).collect::<Option<_>>()?),
        In::Obj(m) => Value::Obj(m.iter().map(|(k, x)| Some((k.clone(), core_of(x)?))).collect::<Option<_>>()?),
    })
}

pub fn in_of_wire(w: &crate::wire::W) -> In {
    use crate::wire::Body;
    match &w.body {
        Body::Null => In::Null,
        Body::Bool(b) => In::Bool(*b),
        Body::Num(n) => n.parse().map_or_else(|_| In::Str(n.clone()), In::Int),
        Body::Str(s) => In::Str(s.clone()),
        Body::Arr(a) => In::Arr(a.iter().map(in_of_wire).collect()),
        Body::Obj(m) => In::Obj(m.iter().map(|(k, x)| (k.clone(), in_of_wire(x))).collect()),
    }
}

pub fn text(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

pub fn list(items: Vec<Value>) -> Value {
    Value::Arr(items)
}

pub fn row(cells: Vec<(&str, Value)>) -> Value {
    Value::Obj(cells.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

pub fn topic(hash: &[u8]) -> String {
    miknah::hexfmt::encode(hash).to_ascii_lowercase()
}

pub fn address(a: &str) -> crate::R<[u8; 20]> {
    crate::seam::need_address(a)?;
    miknah::hexfmt::decode(a).and_then(|b| b.try_into().ok()).ok_or_else(|| crate::Fault::Usage(format!("地址读不成:{a:?}")))
}

pub fn hash32(h: &str) -> crate::R<[u8; 32]> {
    miknah::hexfmt::decode(h).and_then(|b| b.try_into().ok()).ok_or_else(|| crate::Fault::Usage(format!("要 0x 加六十四位十六进制:{h:?}")))
}
