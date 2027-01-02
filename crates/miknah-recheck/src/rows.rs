use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_scan::scan::{self, Moment};
use miknah_standard::order::Deal;
use miknah_standard::sol::{self, Fun};

use crate::fault::R;
use crate::read::{self, Tx};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub kind: &'static str,
    pub tx: String,
    pub block: u64,
    pub timestamp: u64,
}

const DEPLOY: &str = "deploy";

const CALLED: [Fun; 19] = [
    sol::CONSENT, sol::ACCEPT_FUNDING, sol::INIT, sol::REDRAW, sol::COMMIT, sol::ADVANCE, sol::SWEEP, sol::PAY, sol::CREDIT, sol::REGISTER, sol::CLAIM_ONCE, sol::FILE_CLAIM, sol::RESPOND_PAY, sol::CONTEST,
    sol::FOLLOW_UP, sol::SETTLE, sol::ADVANCE_CLAIM, sol::TERMINATE, sol::RELEASE,
];

pub fn deploy_floor(net: &Net) -> u64 {
    net.standard_from().max(1)
}

pub fn instance_start(net: &Net, kept: Option<u64>) -> u64 {
    kept.unwrap_or_else(|| deploy_floor(net))
}

pub fn carries_creation(d: &Deal, input: &[u8]) -> bool {
    let call = miknah_standard::call::deploy(&d.id);
    input.windows(call.len()).any(|w| w == call.as_slice())
}

fn has(evs: &[&Moment], name: &str) -> bool {
    evs.iter().any(|m| m.log.name == name)
}

fn told_by_events(evs: &[&Moment]) -> Vec<&'static str> {
    let flag = |name: &str, i: usize| evs.iter().filter(|m| m.log.name == name).find_map(|m| m.log.at(i).ok()?.boolean().ok());
    let number = |name: &str, i: usize| evs.iter().filter(|m| m.log.name == name).find_map(|m| m.log.at(i).ok()?.small().ok());
    let mut out = Vec::new();
    if has(evs, "Consented") {
        out.push("consent");
    }
    if has(evs, "FundBound") {
        out.push("acceptFunding");
    }
    if has(evs, "Opened") {
        out.push("init");
        return out;
    }
    if has(evs, "PeriodPaid") {
        out.push(if flag("PeriodPaid", 3) == Some(true) { "credit" } else { "pay" });
    }
    for (name, kind) in [("Registered", "register"), ("OnceCredited", "claimOnce"), ("ClaimFiled", "fileClaim"), ("ClaimContested", "contest"), ("ClaimFollowedUp", "followUp"), ("Noticed", "terminate"), ("Committed", "commit")] {
        if has(evs, name) {
            out.push(kind);
        }
    }
    let ruled = number("ClaimEnded", 1);
    match (has(evs, "Anchored"), ruled) {
        (true, Some(3)) => out.push("rule"),
        (true, _) => out.push("resign"),
        (false, _) if has(evs, "Closed") && matches!(number("Closed", 0), Some(0 | 1)) => out.push("release"),
        (false, _) if has(evs, "JudgeLeft") || has(evs, "Closed") => out.push("advance"),
        (false, Some(1)) => out.push("respondPay"),
        (false, Some(4)) => out.push("settle"),
        (false, Some(2 | 5)) => out.push("advanceClaim"),
        (false, Some(_)) if !has(evs, "ClaimContested") && !has(evs, "ClaimFollowedUp") => out.push("advanceClaim"),
        _ if has(evs, "Activated") && !evs.iter().any(|m| m.log.name == "Seated" || m.log.name == "ClaimFiled") => out.push("accept"),
        _ if !has(evs, "ClaimFiled") && (has(evs, "Seated") || has(evs, "NoJudge") || has(evs, "DrawArmed")) => out.push("redraw"),
        _ => {}
    }
    if out.is_empty() && has(evs, "Swept") {
        out.push("sweep");
    }
    out
}

fn of_the_judge(evs: &[&Moment]) -> Option<&'static str> {
    let only = |names: &[&str]| !evs.is_empty() && evs.iter().all(|m| names.contains(&m.log.name));
    if only(&["Swept"]) {
        Some("withdraw")
    } else if has(evs, "Seated") && !has(evs, "Anchored") && !has(evs, "JudgeLeft") {
        Some("accept")
    } else {
        None
    }
}

fn kinds(d: &Deal, tx: &Tx, evs: &[&Moment]) -> Vec<&'static str> {
    let own = tx.to.eq_ignore_ascii_case(&d.instance) || tx.to.eq_ignore_ascii_case(k7::LOGIC);
    if let Some(f) = CALLED.iter().find(|f| own && tx.input.starts_with(&f.selector())) {
        return vec![f.name];
    }
    if own && let Some(kind) = of_the_judge(evs) {
        return vec![kind];
    }
    let mut out = told_by_events(evs);
    if carries_creation(d, &tx.input) {
        out.insert(0, DEPLOY);
    }
    out
}

pub fn kinds_of(net: &Net, d: &Deal, tx: &str, moments: &[Moment]) -> R<Vec<&'static str>> {
    let whole = read::tx(net, tx)?;
    let evs: Vec<&Moment> = moments.iter().filter(|m| m.tx.eq_ignore_ascii_case(tx)).collect();
    Ok(kinds(d, &whole, &evs))
}

pub fn rows_of(net: &Net, d: &Deal, moments: &[Moment]) -> R<Vec<Row>> {
    crate::mark::mark(crate::mark::FEATURE);
    let mut hashes: Vec<String> = Vec::new();
    for h in moments.iter().map(|m| m.tx.to_ascii_lowercase()) {
        if !hashes.contains(&h) {
            hashes.push(h);
        }
    }
    miknah_chain::txs::ahead_transactions(net, &hashes);
    let mut out = Vec::new();
    for h in &hashes {
        let tx = read::tx(net, h)?;
        let evs: Vec<&Moment> = moments.iter().filter(|m| m.tx.eq_ignore_ascii_case(h)).collect();
        let named = kinds(d, &tx, &evs);
        if named.is_empty() {
            continue;
        }
        let timestamp = scan::block_stamp(net, tx.block)?;
        out.extend(named.into_iter().map(|kind| Row { kind, tx: tx.hash.clone(), block: tx.block, timestamp }));
    }
    out.sort_by_key(|r| r.block);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_standard::abi::Val;
    use miknah_standard::event::Log;

    fn moment(name: &'static str, args: Vec<Val>) -> Moment {
        Moment { block: 1, tx_index: None, log_index: 0, tx: "0x01".into(), emitter: String::new(), log: Log { name, args }, paper: None }
    }

    #[test]
    fn a_transaction_that_came_through_another_contract_is_named_by_what_it_emitted() {
        let of = |names: &[(&'static str, Vec<Val>)]| {
            let all: Vec<Moment> = names.iter().map(|(n, a)| moment(n, a.clone())).collect();
            told_by_events(&all.iter().collect::<Vec<_>>())
        };
        let n = Val::u64;
        let paid = |credit: bool| ("PeriodPaid", vec![n(0), n(1), n(0), Val::Bool(credit)]);
        let ended = |outcome: u64| ("ClaimEnded", vec![n(0), n(outcome), n(1), n(0)]);
        assert_eq!(of(&[("Opened", vec![]), ("Seated", vec![]), ("Activated", vec![])]), ["init"]);
        assert_eq!((of(&[paid(false)]), of(&[paid(true), ("Swept", vec![])])), (vec!["pay"], vec!["credit"]));
        assert_eq!([1, 2, 4, 5, 6].map(|o| of(&[ended(o)])[0]), ["respondPay", "advanceClaim", "settle", "advanceClaim", "advanceClaim"]);
        assert_eq!(of(&[("Anchored", vec![]), ended(3)]), ["rule"]);
        assert_eq!(of(&[("Anchored", vec![]), ("JudgeLeft", vec![]), ("DrawArmed", vec![])]), ["resign"]);
        assert_eq!((of(&[("Closed", vec![n(0)])]), of(&[("Closed", vec![n(1)])]), of(&[("Closed", vec![n(2)])])), (vec!["release"], vec!["release"], vec!["advance"]));
        assert_eq!((of(&[("Activated", vec![])]), of(&[("Seated", vec![]), ("Activated", vec![])]), of(&[("DrawArmed", vec![])])), (vec!["accept"], vec!["redraw"], vec!["redraw"]));
        assert_eq!((of(&[("Swept", vec![])]), of(&[("Consented", vec![])])), (vec!["sweep"], vec!["consent"]));
        let his = |names: &[&'static str]| {
            let all: Vec<Moment> = names.iter().map(|n| moment(n, vec![])).collect();
            of_the_judge(&all.iter().collect::<Vec<_>>())
        };
        assert_eq!([his(&["Seated"]), his(&["Seated", "StandbySettled"]), his(&["Swept"]), his(&["Anchored", "JudgeLeft"]), his(&["Anchored", "ClaimEnded"])], [Some("accept"), Some("accept"), Some("withdraw"), None, None], "victim: a judge who reads in the dossier that he was drawn again where he took the case");
    }

    #[test]
    fn every_kind_written_is_one_the_register_lists() {
        for f in CALLED {
            assert!(miknah_literals::literals::TRANSACTION_KINDS.contains(&f.name), "{}", f.name);
        }
    }
}
