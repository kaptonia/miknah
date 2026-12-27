use miknah_terms::compose::BadCell;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bad {
    pub cell: String,
    pub token: Option<String>,
    pub kind: Option<usize>,
    pub rung: Option<usize>,
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flaw {
    Fee,
    Period,
    Deposit,
    Bond,
    Notice,
    Claims,
    SameType,
    Parties,
    Ladder,
    NoJudge,
    FirstRung,
    EmptyRung,
    Side,
    Candidates,
    AnnexName,
    SameAnnex,
    Annexes,
}

impl Flaw {
    pub const ALL: [(&'static str, Flaw); 18] = [
        ("E_TERMS_FEE", Flaw::Fee),
        ("E_TERMS_PERIOD", Flaw::Period),
        ("E_TERMS_DEPOSIT", Flaw::Deposit),
        ("E_TERMS_BOND", Flaw::Bond),
        ("E_TERMS_NOTICE", Flaw::Notice),
        ("E_TERMS_CLAIMS", Flaw::Claims),
        ("E_TERMS_DUP_CLASS", Flaw::SameType),
        ("E_CONTRACT_PAYING", Flaw::Parties),
        ("E_TERMS_PAYING", Flaw::Parties),
        ("E_CLAIM_LADDER", Flaw::Ladder),
        ("E_CLAIM_NOJUDGE", Flaw::NoJudge),
        ("E_LADDER_FIRST", Flaw::FirstRung),
        ("E_LADDER_EMPTY", Flaw::EmptyRung),
        ("E_RUNG_SIDE", Flaw::Side),
        ("E_TERMS_CANDIDATES", Flaw::Candidates),
        ("E_ANNEX_NAME", Flaw::AnnexName),
        ("E_TERMS_DUP_ANNEX", Flaw::SameAnnex),
        ("E_TERMS_ANNEXES", Flaw::Annexes),
    ];
}

impl Bad {
    pub fn flaw(&self) -> Option<Flaw> {
        let token = self.token.as_deref()?;
        Flaw::ALL.iter().find(|(t, _)| *t == token).map(|(_, f)| *f)
    }
}

fn step(word: &str) -> Option<(&str, Option<usize>)> {
    let (name, at) = match word.split_once('(') {
        Some((n, rest)) => (n, rest.strip_suffix(')').and_then(|i| i.parse().ok())),
        None => (word, None),
    };
    (name.starts_with("E_") && name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')).then_some((name, at))
}

impl From<BadCell> for Bad {
    fn from(b: BadCell) -> Bad {
        let steps: Vec<(&str, Option<usize>)> = b.why.split(' ').map_while(step).collect();
        let of_type = steps.first().filter(|(n, _)| n.starts_with("E_CLAIM"));
        Bad {
            token: steps.last().map(|(n, _)| (*n).to_string()),
            kind: of_type.and_then(|(_, at)| *at),
            rung: of_type.and_then(|_| steps.get(1)).and_then(|(_, at)| *at),
            cell: b.cell,
            why: b.why,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use miknah_terms::compose::{self, Cells};

    fn asked(edit: impl FnOnce(&mut Cells)) -> Bad {
        let mut c = compose::blank(1, Some("0x1111111111111111111111111111111111111111"), &compose::ZH);
        edit(&mut c);
        compose::settled(c).err().expect("refused").into()
    }

    #[test]
    fn a_refusal_names_the_cell_and_for_a_claim_its_type_and_rung() {
        let b = asked(|c| compose::put(c, "inAdvance", "true").expect("a flag"));
        assert_eq!((b.cell.as_str(), b.token.as_deref(), b.kind), ("bond", Some("E_TERMS_BOND"), None));
        let ladder = |side: u64, unpaid: u64| format!(r#"[{{"claimWindow":1,"claimant":0,"ladder":[{R},{A}],"noJudgeRung":0}},{{"claimWindow":1,"claimant":{side},"ladder":[{R},{B}],"noJudgeRung":0}}]"#, R = rung(0, 0), A = rung(1, 0), B = rung(unpaid, 0));
        let b = asked(|c| compose::put(c, "claimTypes", &ladder(0, 0)).expect("a list"));
        assert_eq!((b.cell.as_str(), b.token.as_deref(), b.kind, b.rung), ("claimTypes", Some("E_LADDER_EMPTY"), Some(1), Some(1)), "victim: one of sixteen types and nothing says which: {}", b.why);
        let b = asked(|c| compose::put(c, "claimTypes", &ladder(1, 5)).expect("a list"));
        assert_eq!((b.token.as_deref(), b.kind, b.rung), (Some("E_RUNG_SIDE"), Some(1), Some(1)));
        let b = asked(|c| compose::put(c, "body", &format!("一\n{}\n二", miknah_literals::literals::TERMS_FENCE_OPEN)).expect("prose"));
        assert_eq!((b.cell.as_str(), b.token), ("body", None));
    }

    fn rung(unpaid: u64, periods: u64) -> String {
        format!(r#"{{"escrowBps":0,"feeBearer":0,"fixed":"0","noticeBps":0,"periods":{periods},"prepaidBps":0,"unpaidBps":{unpaid}}}"#)
    }
}
