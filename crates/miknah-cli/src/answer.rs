use miknah_literals::json::Out;

use crate::fault::{Fault, Rows};

pub const E_SOME_UNDONE: &str = "E_SOME_UNDONE";

pub fn ok(mut members: Rows) -> Out {
    members.push(("ok", Out::B(true)));
    Out::O(members)
}

pub fn s(x: impl Into<String>) -> Out {
    Out::S(x.into())
}

pub fn strs<S: AsRef<str>>(xs: impl IntoIterator<Item = S>) -> Out {
    Out::A(xs.into_iter().map(|x| Out::S(x.as_ref().to_string())).collect())
}

pub fn maybe(x: Option<String>) -> Out {
    x.map_or(Out::Null, Out::S)
}

pub fn count(n: usize) -> Out {
    Out::N(n as u64)
}

pub const TROUBLE: &str = "trouble";

pub fn with_trouble(mut rows: Rows, more: Vec<String>) -> Rows {
    let mut all = Vec::new();
    rows.retain_mut(|(k, v)| match v {
        Out::A(had) if *k == TROUBLE => {
            all.append(had);
            false
        }
        _ => true,
    });
    all.extend(more.into_iter().map(Out::S));
    rows.push((TROUBLE, Out::A(all)));
    rows
}

pub fn refuse(e: &Fault) -> Out {
    refused(e.name(), e.detail(), e.extra())
}

fn refused(token: &str, detail: String, members: Rows) -> Out {
    let mut m: Rows = members.into_iter().filter(|(k, _)| !matches!(*k, "detail" | "ok" | "reason" | "token")).collect();
    m.push(("detail", Out::S(detail)));
    m.push(("ok", Out::B(false)));
    m.push(("token", Out::S(token.to_string())));
    Out::O(m)
}

pub fn undone(undone: &[(String, Fault)], members: Rows) -> Out {
    let one = undone.first().filter(|(_, f)| undone.iter().all(|(_, x)| x.token() == f.token()));
    let each = |sep: &str| undone.iter().map(|(what, f)| format!("{what}:{}", if one.is_some() { f.detail() } else { f.token().to_string() })).collect::<Vec<_>>().join(sep);
    let stop = match (undone, one) {
        ([(_, only)], _) => only.clone(),
        (_, Some((_, f))) => match f {
            Fault::Down { layer, token, index, .. } => Fault::Down { layer, token: token.clone(), why: each(", "), index: *index },
            other => Fault::Named { name: other.name(), why: each(", ") },
        },
        _ => Fault::down("desk", E_SOME_UNDONE, each(", ")),
    };
    refuse(&stop.with(members))
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_literals::json::write;
    use miknah_literals::schema::exit_of;

    fn said(v: &Out) -> String {
        String::from_utf8(write(v)).expect("utf-8")
    }

    #[test]
    fn several_done_for_one_reason_answer_that_reason_and_for_several_answer_that_some_were_not() {
        let same = [("1".to_string(), Fault::down("A1", "E_PAY_NOT_BEGUN", "a")), ("2".to_string(), Fault::down("A1", "E_PAY_NOT_BEGUN", "b"))];
        let v = undone(&same, vec![("txs", Out::A(Vec::new()))]);
        assert!(said(&v).contains("\"downToken\":\"E_PAY_NOT_BEGUN\"") && exit_of(&v) == 1);
        let mixed = [("1".to_string(), Fault::down("A1", "E_PAY_NOT_BEGUN", "a")), ("2".to_string(), Fault::down("A2", "E_CHAIN_UNREAD", "b"))];
        let v = undone(&mixed, vec![("txs", Out::A(vec![Out::O(vec![("tx", s("0x1"))])]))]);
        assert!(said(&v).contains("\"downToken\":\"E_SOME_UNDONE\"") && said(&v).contains("2:E_CHAIN_UNREAD"));
        assert_eq!(exit_of(&v), 3, "some landed: victim, a script that reads a flat refusal and pays them all again");
    }
}
