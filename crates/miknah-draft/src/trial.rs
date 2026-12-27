use miknah_terms::compose::{self, Cells, Parties};
use miknah_terms::doc::{terms, Terms};
use miknah_terms::fee::{escrow, Escrow};
use miknah_terms::token::Fault;

fn made_up(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

pub fn terms_of(cells: &Cells) -> Option<Terms> {
    let p = Parties::open(&made_up(0x22), &made_up(0x22), &made_up(0x22));
    let types = compose::claim_types(cells).ok()?;
    let hashes: Vec<String> = (0..types.len()).map(|i| format!("0x{:064x}", i + 1)).collect();
    terms(&compose::document(cells, &p, &hashes, true, 0, 1).ok()?).ok()
}

pub fn escrows(cells: &Cells) -> Vec<(String, Result<Escrow, Fault>)> {
    let Some(t) = terms_of(cells) else { return Vec::new() };
    (0..t.candidates.len()).map(|i| (t.candidates[i].who.address().to_string(), escrow(&t, i as u64))).collect()
}

pub fn draft_deposit(cells: &Cells) -> Option<(String, String)> {
    use miknah_terms::num::{product, Signed};
    use miknah_terms::u256::U256;
    let text = |k: &str| compose::text_in(cells, k);
    let part = product(&U256::from_dec(text("fee")?)?, crate::cells::int(cells, "depositPeriods"))?;
    let deposit = Signed::from_dec(text("depositExtra").unwrap_or("0"))?.added_to(&part)?;
    Some((deposit.to_dec(), text("bond").unwrap_or("0").to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sheet_with_no_candidate_still_says_the_deposit_and_the_bond() {
        let mut c = compose::blank(1, Some("0x1111111111111111111111111111111111111111"), &compose::ZH);
        assert_eq!(draft_deposit(&c), None, "no fee, no figure");
        for (k, v) in [("fee", "100"), ("depositExtra", "-20"), ("bond", "7")] {
            compose::put(&mut c, k, v).expect(k);
        }
        assert_eq!(draft_deposit(&c), Some(("280".into(), "7".into())));
        assert!(escrows(&c).is_empty());
    }
}
