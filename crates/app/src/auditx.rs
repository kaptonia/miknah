use crate::chainx::Endpoint;
use crate::fault::Fault;
use miknah::json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facts {
    Bare,
}

pub struct Agreed {
    pub fragment: Value,
    pub unanswered: Vec<String>,
    pub unproven: Vec<miknah_send::Why>,
    pub asked: usize,
    pub single_source: bool,
}

pub enum Scan {
    Basis(Agreed),
    NoLabel { report: Value, unanswered: Vec<String>, asked: usize },
}

fn own(v: &miknah_chain::json::Value) -> Value {
    miknah::json::parse(&miknah_chain::json::canon_bytes(v)).unwrap_or(Value::Null)
}

pub fn scan_agreed_bytes_picked(eps: &[Endpoint], basis_bytes: &[u8], facts: Facts, pick: &miknah_chain::scan::Pick) -> Result<Scan, Fault> {
    crate::chainx::speak();
    let got = match facts {
        Facts::Bare => miknah_send::agree::scan_picked(eps, basis_bytes, &miknah_send::Bare, pick),
    }?;
    let said = |w: &[miknah_send::Why]| w.iter().map(crate::chainx::said_of).collect::<Vec<String>>();
    Ok(match got {
        miknah_send::agree::Scan::Basis(a) => Scan::Basis(Agreed { fragment: own(&a.fragment), unanswered: said(&a.unanswered), unproven: a.unproven, asked: a.asked, single_source: a.single_source }),
        miknah_send::agree::Scan::NoLabel { report, unanswered, asked } => Scan::NoLabel { report: own(&report), unanswered: said(&unanswered), asked },
    })
}
