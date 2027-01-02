use zikaron_anchor::endpoints::{distinct_places, every, until_enough};
use zikaron_anchor::said::says_rate_limited;
use zikaron_anchor::{patience, rpc};
use zikaron_core::json::Value;

use miknah_literals::json::In;

use crate::form::{hash32, in_of_wire, list, row, text};
use crate::nodes::Net;
use crate::said::{Fault, R};
use crate::view::{off_the_book, Agreement};

pub const WORD_CALL_TRACER: &str = "callTracer";
pub const WORD_PARITY: &str = "parity";
pub const WORD_NONE: &str = "none";

const M_DEBUG_TRACE: &str = "debug_traceTransaction";
const M_TRACE_TX: &str = "trace_transaction";
const INTERNAL: &str = "-32603";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub from: String,
    pub input: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Traced {
    Found { call: Call, agreement: Agreement, endpoints: usize },
    NotFound { agreement: Agreement, endpoints: usize },
    Untraced,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Support {
    pub endpoint: String,
    pub word: String,
    pub source: &'static str,
}

fn will_not_trace(t: &rpc::Trouble) -> bool {
    match t {
        rpc::Trouble::Node(why) => !says_rate_limited(t) && !why.contains(INTERNAL),
        _ => rpc::status_of(t).is_some_and(|s| (400..500).contains(&s) && s != 429),
    }
}

fn traced_by(ep: &mut dyn rpc::Endpoint, tx: &str) -> Result<Option<(&'static str, In)>, String> {
    let tracer = row(vec![("tracer", text(WORD_CALL_TRACER))]);
    let ways: [(&'static str, &'static str, Value); 2] = [(WORD_CALL_TRACER, M_DEBUG_TRACE, list(vec![text(tx), tracer])), (WORD_PARITY, M_TRACE_TX, list(vec![text(tx)]))];
    let mut failed: Option<String> = None;
    for (word, method, params) in ways {
        match patience::ask(ep, method, &params).map(|w| in_of_wire(&w)) {
            Ok(v) if traces(word, &v) => return Ok(Some((word, v))),
            Ok(_) => {}
            Err(t) if will_not_trace(&t) => {}
            Err(t) => failed = Some(format!("{method} {t:?}")),
        }
    }
    failed.map_or(Ok(None), Err)
}

pub fn find(net: &Net, tx: &str, to: &str, selector: &str) -> R<(Traced, Vec<Support>)> {
    let (told, rows) = asked(net, tx, to, selector, |calls| calls.into_iter().take(1).collect())?;
    let out = match told {
        None => Traced::Untraced,
        Some((calls, agreement, endpoints)) => match calls.into_iter().next() {
            Some(call) => Traced::Found { call, agreement, endpoints },
            None => Traced::NotFound { agreement, endpoints },
        },
    };
    Ok((out, rows))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Every {
    pub calls: Vec<Call>,
    pub agreement: Agreement,
    pub endpoints: usize,
}

pub fn every_call(net: &Net, tx: &str, to: &str, selector: &str) -> R<(Option<Every>, Vec<Support>)> {
    let (told, rows) = asked(net, tx, to, selector, |calls| calls)?;
    Ok((told.map(|(calls, agreement, endpoints)| Every { calls, agreement, endpoints }), rows))
}

type Told<X> = Option<(Vec<X>, Agreement, usize)>;

fn wanted(to: &str, selector: &str) -> R<(String, String)> {
    let sel = selector.to_ascii_lowercase();
    if sel.len() != 10 || !sel.starts_with("0x") || !sel[2..].bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Fault::Usage(format!("选择子要是 0x 加八位十六进制,给的是 {selector:?}")));
    }
    crate::seam::need_address(to)?;
    Ok((to.to_ascii_lowercase(), sel))
}

fn asked(net: &Net, tx: &str, to: &str, selector: &str, keep: fn(Vec<Call>) -> Vec<Call>) -> R<(Told<Call>, Vec<Support>)> {
    let (to, sel) = wanted(to, selector)?;
    told_by_each(net, tx, |word, v| keep(if word == WORD_CALL_TRACER { in_tree(v, &to, &sel) } else { in_flat(v, &to, &sel) }))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stepped {
    pub which: usize,
    pub call: Call,
    pub under: Vec<usize>,
}

pub fn in_order(net: &Net, tx: &str, wants: &[(&str, &str)]) -> R<(Option<Vec<Stepped>>, Vec<Support>)> {
    let wants = wants.iter().map(|(to, sel)| wanted(to, sel)).collect::<R<Vec<_>>>()?;
    let (told, rows) = told_by_each(net, tx, |word, v| if word == WORD_CALL_TRACER { tree_order(v, &wants) } else { flat_order(v, &wants) })?;
    Ok((told.map(|(steps, ..)| steps), rows))
}

fn which(wants: &[(String, String)], to: &str, input: &str) -> Option<usize> {
    wants.iter().position(|(t, s)| hit(to, input, t, s))
}

fn tree_order(v: &In, wants: &[(String, String)]) -> Vec<Stepped> {
    fn walk(v: &In, wants: &[(String, String)], under: &[usize], out: &mut Vec<Stepped>) {
        if v.get("error").is_some() {
            return;
        }
        let (t, i) = (low(v.get("to")), low(v.get("input")));
        let mut under = under.to_vec();
        if let Some(w) = which(wants, &t, &i) {
            out.push(Stepped { which: w, call: Call { from: low(v.get("from")), input: i }, under: under.clone() });
            under.push(out.len() - 1);
        }
        for c in v.get("calls").and_then(In::as_arr).unwrap_or(&[]) {
            walk(c, wants, &under, out);
        }
    }
    let mut out = Vec::new();
    walk(v, wants, &[], &mut out);
    out
}

fn flat_order(v: &In, wants: &[(String, String)]) -> Vec<Stepped> {
    let rows = v.as_arr().unwrap_or(&[]);
    let failed: Vec<Vec<i64>> = rows.iter().filter(|r| r.get("error").is_some()).map(place).collect();
    let mut frames: Vec<(Vec<i64>, usize, Call)> = Vec::new();
    for r in rows {
        let Some(act) = r.get("action") else { break };
        let (t, i, me) = (low(act.get("to")), low(act.get("input")), place(r));
        if let Some(w) = which(wants, &t, &i).filter(|_| !failed.iter().any(|f| me.starts_with(f))) {
            frames.push((me, w, Call { from: low(act.get("from")), input: i }));
        }
    }
    frames.sort_by(|a, b| a.0.cmp(&b.0));
    let above = |n: usize| (0..n).filter(|m| frames[n].0.starts_with(&frames[*m].0)).collect();
    (0..frames.len()).map(|n| Stepped { which: frames[n].1, call: frames[n].2.clone(), under: above(n) }).collect()
}

fn place(r: &In) -> Vec<i64> {
    r.get("traceAddress").and_then(In::as_arr).map(|a| a.iter().filter_map(|x| if let In::Int(n) = x { Some(*n) } else { None }).collect()).unwrap_or_default()
}

fn told_by_each<X: Clone + PartialEq>(net: &Net, tx: &str, read: impl Fn(&str, &In) -> Vec<X>) -> R<(Told<X>, Vec<Support>)> {
    crate::seam();
    off_the_book(M_DEBUG_TRACE)?;
    hash32(tx)?;
    let nodes = net.opened()?;
    let urls: Vec<String> = nodes.iter().map(|(u, _)| u.clone()).collect();
    let hash = tx.to_ascii_lowercase();
    let got = until_enough(nodes, move |(_, mut ep)| traced_by(ep.as_mut(), &hash), || Err("没等到".to_string()), every, |g| matches!(g, Ok(Some(_))));
    let mut rows = Vec::new();
    let mut failed: Option<String> = None;
    let mut told: Vec<(String, Vec<X>)> = Vec::new();
    for (url, g) in urls.iter().zip(got) {
        let word = match g.unwrap_or_else(|| Err("没等到".into())) {
            Ok(Some((word, v))) => {
                told.push((url.clone(), read(word, &v)));
                word
            }
            Ok(None) => WORD_NONE,
            Err(why) => {
                failed = Some(format!("{} {why}", crate::deploy::said(url)));
                WORD_NONE
            }
        };
        rows.push(Support { endpoint: crate::deploy::said(url), word: word.to_string(), source: "probed" });
    }
    let Some((_, first)) = told.first() else {
        return match failed {
            Some(why) => Err(Fault::Unread(why)),
            None => Ok((None, rows)),
        };
    };
    if let Some((other, _)) = told.iter().find(|(_, c)| c != first) {
        return Err(Fault::Disagree(format!("{tx} 的追踪各台不一致:{}、{}", crate::deploy::said(&told[0].0), crate::deploy::said(other))));
    }
    let endpoints = distinct_places(told.iter().map(|(u, _)| u.as_str()));
    Ok((Some((first.clone(), Agreement::of(endpoints), endpoints)), rows))
}

fn traces(word: &str, v: &In) -> bool {
    match word {
        WORD_CALL_TRACER => ["type", "calls", "to"].iter().any(|m| v.get(m).is_some()),
        _ => v.as_arr().is_some(),
    }
}

fn low(v: Option<&In>) -> String {
    v.and_then(In::as_str).unwrap_or("").to_ascii_lowercase()
}

fn hit(to: &str, input: &str, want_to: &str, sel: &str) -> bool {
    to == want_to && input.starts_with(sel)
}

fn in_tree(v: &In, to: &str, sel: &str) -> Vec<Call> {
    let mut out = Vec::new();
    walk(v, to, sel, &mut out);
    out
}

fn walk(v: &In, to: &str, sel: &str, out: &mut Vec<Call>) {
    if v.get("error").is_some() {
        return;
    }
    let (t, i) = (low(v.get("to")), low(v.get("input")));
    if hit(&t, &i, to, sel) {
        out.push(Call { from: low(v.get("from")), input: i });
    }
    for c in v.get("calls").and_then(In::as_arr).unwrap_or(&[]) {
        walk(c, to, sel, out);
    }
}

fn in_flat(v: &In, to: &str, sel: &str) -> Vec<Call> {
    let rows = v.as_arr().unwrap_or(&[]);
    let failed: Vec<Vec<i64>> = rows.iter().filter(|r| r.get("error").is_some()).map(place).collect();
    let mut out = Vec::new();
    for r in rows {
        let Some(act) = r.get("action") else { break };
        let (t, i) = if r.get("type").and_then(In::as_str) == Some("create") {
            (low(r.get("result").and_then(|x| x.get("address"))), low(act.get("init")))
        } else {
            (low(act.get("to")), low(act.get("input")))
        };
        let me = place(r);
        if hit(&t, &i, to, sel) && !failed.iter().any(|f| me.starts_with(f)) {
            out.push(Call { from: low(act.get("from")), input: i });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(s: &str) -> In {
        miknah_literals::json::read(s.as_bytes()).unwrap_or(In::Null)
    }

    #[test]
    fn a_parity_create_frame_is_found_by_its_address_and_init() {
        let v = rows(r#"[{"action":{"from":"0xaa","input":"0x01","to":"0xdd"},"traceAddress":[],"type":"call"},{"action":{"from":"0xdd","init":"0x3d602d80"},"result":{"address":"0xee"},"traceAddress":[0],"type":"create"}]"#);
        assert_eq!(in_flat(&v, "0xee", "0x3d602d80").into_iter().map(|x| x.from).collect::<Vec<_>>(), ["0xdd"]);
    }

    #[test]
    fn calls_wanted_together_come_in_the_order_they_began_and_say_which_they_sit_under() {
        let wants = [("0xaa".to_string(), "0x11111111".to_string()), ("0xbb".to_string(), "0x22222222".to_string())];
        let tree = rows(r#"{"from":"0xe0","to":"0xc0","input":"0x","type":"CALL","calls":[{"from":"0xc0","to":"0xbb","input":"0x22222222","type":"CALL"},{"from":"0xc0","to":"0xaa","input":"0x11111111","type":"CALL","calls":[{"from":"0xaa","to":"0xbb","input":"0x22222222","type":"CALL"}]}]}"#);
        let flat = rows(r#"[{"action":{"from":"0xe0","to":"0xc0","input":"0x"},"traceAddress":[],"type":"call"},{"action":{"from":"0xaa","to":"0xbb","input":"0x22222222"},"traceAddress":[1,0],"type":"call"},{"action":{"from":"0xc0","to":"0xbb","input":"0x22222222"},"traceAddress":[0],"type":"call"},{"action":{"from":"0xc0","to":"0xaa","input":"0x11111111"},"traceAddress":[1],"type":"call"}]"#);
        let want = vec![(1, vec![]), (0, vec![]), (1, vec![1])];
        for got in [tree_order(&tree, &wants), flat_order(&flat, &wants)] {
            assert_eq!(got.into_iter().map(|s| (s.which, s.under)).collect::<Vec<_>>(), want, "victim: one whose amendment is said to be signed by a key that took over only after it");
        }
    }

    #[test]
    fn a_call_that_failed_or_sits_under_one_that_failed_is_not_the_one_that_happened() {
        let tree = |outer: &str, inner: &str| rows(&format!(r#"{{"from":"0xe0","to":"0xc0","input":"0x","type":"CALL"{outer},"calls":[{{"from":"0xc0","to":"0xaa","input":"0x1111111100","type":"CALL"{inner}}}]}}"#));
        let failed = r#","error":"execution reverted""#;
        assert_eq!(in_tree(&tree("", ""), "0xaa", "0x11111111").len(), 1);
        assert_eq!(in_tree(&tree(failed, ""), "0xaa", "0x11111111"), []);
        assert_eq!(in_tree(&tree("", failed), "0xaa", "0x11111111"), [], "victim: one shown a contract an undone call never made");
        let flat = rows(r#"[{"action":{"from":"0xdd","init":"0x3d602d80"},"error":"Reverted","traceAddress":[],"type":"create"}]"#);
        assert_eq!(in_flat(&flat, "0xee", "0x3d602d80"), []);
    }

    #[test]
    fn two_calls_of_one_kind_come_in_the_order_they_ran_and_both_forms_agree() {
        let tree = rows(r#"{"from":"0xe0","to":"0xc0","input":"0x","type":"CALL","calls":[{"from":"0xc0","to":"0xaa","input":"0x1111111101","type":"CALL","calls":[{"from":"0xaa","to":"0xbb","input":"0x1111111101","type":"DELEGATECALL"}]},{"from":"0xc0","to":"0xaa","input":"0x1111111102","type":"CALL","error":"execution reverted"},{"from":"0xc1","to":"0xaa","input":"0x1111111103","type":"CALL"}]}"#);
        let flat = rows(r#"[{"action":{"from":"0xe0","input":"0x","to":"0xc0"},"traceAddress":[],"type":"call"},{"action":{"from":"0xc0","input":"0x1111111101","to":"0xaa"},"traceAddress":[0],"type":"call"},{"action":{"from":"0xc0","input":"0x1111111102","to":"0xaa"},"error":"Reverted","traceAddress":[1],"type":"call"},{"action":{"from":"0xc1","input":"0x1111111103","to":"0xaa"},"traceAddress":[2],"type":"call"}]"#);
        let want = [("0xc0", "0x1111111101"), ("0xc1", "0x1111111103")].map(|(f, i)| Call { from: f.into(), input: i.into() });
        assert_eq!(in_tree(&tree, "0xaa", "0x11111111"), want, "victim: one shown only the first of two amendments a company registered in one transaction");
        assert_eq!(in_flat(&flat, "0xaa", "0x11111111"), want);
    }

    #[test]
    fn a_node_that_answers_and_will_not_trace_is_told_from_one_that_did_not_answer() {
        let node = |s: &str| rpc::Trouble::Node(s.to_string());
        for said in [
            r#"{"code":-32601,"message":"rpc method is not whitelisted"}"#,
            r#"{"code":-32611,"message":"rejected due to request filter settings"}"#,
            r#"{"code":4444,"message":"pruned history unavailable"}"#,
        ] {
            assert!(will_not_trace(&node(said)), "{said}: victim: one told to try again later when no node of his will ever trace");
        }
        for said in [r#"{"code":-32005,"message":"rate limit exceeded"}"#, r#"{"code":-32603,"message":"internal error"}"#] {
            assert!(!will_not_trace(&node(said)), "{said}");
        }
        let status = |code| rpc::Trouble::Transport(rpc::Broke::Status { node: "n".into(), code });
        assert_eq!([406, 429, 503].map(|c| will_not_trace(&status(c))), [true, false, false]);
    }
}
