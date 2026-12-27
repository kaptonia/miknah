use miknah_terms::doc::ClaimType;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warn {
    LowerUnpaid { kind: usize, low: usize, high: usize },
    DefaultRung { kind: usize, rung: u64 },
    NoClaimWindow { kind: usize },
    NoBond,
    NoResponse,
    NoFollowUp,
}

impl Warn {
    pub const fn word(self) -> &'static str {
        match self {
            Warn::LowerUnpaid { .. } => "lowerUnpaid",
            Warn::DefaultRung { .. } => "defaultRung",
            Warn::NoClaimWindow { .. } => "noClaimWindow",
            Warn::NoBond => "noBond",
            Warn::NoResponse => "noResponse",
            Warn::NoFollowUp => "noFollowUp",
        }
    }
}

pub fn of(types: &[ClaimType], bond_is_zero: bool, response: u64, follow_up: u64) -> Vec<Warn> {
    let mut out = Vec::new();
    for (kind, c) in types.iter().enumerate() {
        if let Some(low) = c.ladder.iter().position(|g| g.unpaid_bps > 0)
            && let Some(high) = c.ladder.iter().enumerate().skip(low + 1).find(|(_, g)| g.unpaid_bps == 0).map(|(r, _)| r)
        {
            out.push(Warn::LowerUnpaid { kind, low, high });
        }
        if c.no_judge_rung > 0 {
            out.push(Warn::DefaultRung { kind, rung: c.no_judge_rung });
        }
        if c.claim_window == 0 {
            out.push(Warn::NoClaimWindow { kind });
        }
    }
    if bond_is_zero && types.iter().any(|c| c.claimant == 1) {
        out.push(Warn::NoBond);
    }
    out.extend((response == 0).then_some(Warn::NoResponse));
    out.extend((follow_up == 0).then_some(Warn::NoFollowUp));
    out
}

pub fn timed_by_claimant(types: &[ClaimType]) -> bool {
    types.iter().any(|c| c.ladder.iter().any(|g| g.unpaid_bps > 0 || g.prepaid_bps > 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_terms::compose;

    #[test]
    fn what_the_law_takes_and_few_mean_is_said_once_for_each() {
        let types = |v: &str| {
            let mut c = compose::blank(1, None, &compose::ZH);
            compose::put(&mut c, "claimTypes", v).expect("a list");
            compose::claim_types(&c).expect("types")
        };
        let rung = |unpaid: u64, periods: u64| format!(r#"{{"escrowBps":0,"feeBearer":0,"fixed":"0","noticeBps":0,"periods":{periods},"prepaidBps":0,"unpaidBps":{unpaid}}}"#);
        let one = |side: u64, window: u64, dflt: u64, rungs: &[String]| format!(r#"[{{"claimWindow":{window},"claimant":{side},"ladder":[{}],"noJudgeRung":{dflt}}}]"#, rungs.join(","));
        let odd = types(&one(0, 0, 1, &[rung(0, 0), rung(9, 0), rung(0, 1)]));
        assert_eq!(of(&odd, true, 0, 0), [Warn::LowerUnpaid { kind: 0, low: 1, high: 2 }, Warn::DefaultRung { kind: 0, rung: 1 }, Warn::NoClaimWindow { kind: 0 }, Warn::NoResponse, Warn::NoFollowUp]);
        let paying = types(&one(1, 9, 0, &[rung(0, 0), rung(0, 1)]));
        assert_eq!(of(&paying, true, 1, 1), [Warn::NoBond], "victim: a payer who may sue and can never be paid");
        assert!(of(&paying, false, 1, 1).is_empty() && !timed_by_claimant(&paying) && timed_by_claimant(&odd));
    }
}
