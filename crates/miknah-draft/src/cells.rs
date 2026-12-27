use miknah_galeed::Value;
use miknah_literals::constants::FILE_MAX_BYTES;
use miknah_terms::compose::{self, Cells};
use miknah_terms::derive::Party;
use miknah_terms::form;

use crate::bad::Bad;

pub fn int(cells: &Cells, name: &str) -> u64 {
    compose::cell(cells, name).and_then(form::as_int).unwrap_or(0)
}

pub fn first_token(chain: u64) -> Option<String> {
    miknah_literals::constants::network_of(chain).and_then(|n| n.tokens.first().map(|t| t.address.to_ascii_lowercase()))
}

pub fn blank(chain: u64, token: Option<&str>, says: &compose::Says) -> Cells {
    crate::mark::mark(crate::mark::FEATURE);
    let c = compose::blank(chain, token, says);
    c
}

pub fn onto(cells: &mut Cells, chain: u64, token: Option<String>) {
    let moved = int(cells, "chainId") != chain;
    if moved && compose::cell(cells, "chainId").is_some() {
        cells.retain(|(k, _)| k != "token");
        cells.extend(token.map(|t| ("token".to_string(), Value::Str(t))));
        compose::lay(cells, "candidates", Value::Arr(Vec::new()));
    }
    compose::lay(cells, "chainId", Value::Int(chain));
}

pub fn payer(cells: &Cells) -> Option<(&str, &str)> {
    let key = compose::text_in(cells, "payingKey")?;
    Some((key, compose::text_in(cells, "payingFund").unwrap_or(key)))
}

pub fn settled(cells: Cells) -> Result<Cells, Bad> {
    if compose::text_in(&cells, "body").is_some_and(|b| b.len() as u64 > FILE_MAX_BYTES) {
        return Err(Bad { cell: "body".into(), token: None, kind: None, rung: None, why: format!("至多 {FILE_MAX_BYTES} 字节") });
    }
    crate::annex::checked(&cells)?;
    Ok(compose::settled(cells)?)
}

pub fn moved_coin(cells: &mut Cells, was: Option<&str>) {
    let now = compose::text_in(cells, "token").map(str::to_string);
    if was.is_some() && now.as_deref().map(str::to_ascii_lowercase) != was.map(str::to_ascii_lowercase) {
        compose::lay(cells, "candidates", Value::Arr(Vec::new()));
    }
}

pub fn put(cells: &mut Cells, name: &str, said: &str) -> Result<(), Bad> {
    Ok(compose::put(cells, name, said)?)
}

pub fn missing(cells: &Cells, seat: Party) -> Vec<&'static str> {
    compose::missing(cells, seat)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0x1111111111111111111111111111111111111111";

    #[test]
    fn another_chain_or_coin_empties_the_candidates_whose_quotes_were_for_the_old_one() {
        let held = || {
            let mut c = compose::blank(1, Some(A), &compose::ZH);
            compose::lay(&mut c, "candidates", Value::Arr(vec![Value::Null]));
            c
        };
        let n = |c: &Cells| compose::cell(c, "candidates").and_then(form::as_arr).map_or(0, <[_]>::len);
        let mut c = held();
        onto(&mut c, 1, None);
        assert_eq!((n(&c), compose::text_in(&c, "token")), (1, Some(A)), "the same chain changes nothing");
        onto(&mut c, 10, Some("0x22".into()));
        assert_eq!((n(&c), compose::text_in(&c, "token"), int(&c, "chainId")), (0, Some("0x22"), 10));
        let mut c = held();
        put(&mut c, "token", &A.replace('1', "3")).expect("an address");
        moved_coin(&mut c, Some(A));
        assert_eq!(n(&c), 0, "victim: one whose offer the law refuses because a judge's quote is in the coin he left");
        let mut c = held();
        moved_coin(&mut c, Some(&A.to_uppercase().replace("0X", "0x")));
        assert_eq!(n(&c), 1);
    }

    #[test]
    fn a_text_too_long_to_travel_is_refused_where_it_is_typed() {
        let mut c = compose::blank(1, Some(A), &compose::ZH);
        compose::lay(&mut c, "body", Value::Str("x".repeat(FILE_MAX_BYTES as usize + 1)));
        assert_eq!(settled(c).err().map(|b| b.cell).as_deref(), Some("body"));
    }
}
