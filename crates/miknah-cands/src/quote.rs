use miknah_galeed::Value;
use miknah_roster::adapter::{quote_key, quote_spelling, QuoteItem, QuoteKey};
use miknah_roster::pool::{pace, standard_code_hash};
use miknah_terms::quote::Quote;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub token: String,
    pub spelling: String,
    pub quote: Result<Quote, String>,
    pub paced: bool,
}

fn ours(k: &QuoteKey, chain: u64) -> bool {
    k.chain == chain && matches!(&k.item, QuoteItem::Standard(h) if h == standard_code_hash()) && k.token.is_some()
}

pub fn rows(quotes: Option<&Value>, chain: u64, block_ms: u64) -> Vec<Row> {
    let Some(Value::Obj(members)) = quotes else { return Vec::new() };
    let mut out = Vec::new();
    for (key, v) in members {
        let Ok(k) = quote_key(key) else { continue };
        if !ours(&k, chain) {
            continue;
        }
        let token = k.token.clone().unwrap_or_default().to_ascii_lowercase();
        let spelling = v.as_str().unwrap_or_default().to_string();
        let quote = decode(&spelling, &token);
        let paced = quote.as_ref().is_ok_and(|q| pace(Some(block_ms), q.offer_window).is_ok());
        out.push(Row { chain, token, spelling, quote, paced });
    }
    out.sort_by(|a, b| a.token.cmp(&b.token));
    out
}

pub fn decode(spelling: &str, token: &str) -> Result<Quote, String> {
    if !quote_spelling(spelling) {
        return Err("E_QUOTE_FORM".to_string());
    }
    let bytes = miknah_galeed::hexform::decode_digits(&spelling.as_bytes()[2..]).ok_or_else(|| "E_QUOTE_FORM".to_string())?;
    let q = miknah_terms::quote::decode(&bytes).map_err(|f| match f.field {
        Some(i) => format!("{} {i}", f.token.name()),
        None => f.token.name().to_string(),
    })?;
    if !q.token.eq_ignore_ascii_case(token) {
        return Err(miknah_terms::token::Token::CandidateToken.name().to_string());
    }
    Ok(q)
}

impl Row {
    pub fn usable(&self) -> bool {
        self.quote.is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0x4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e";

    fn spelled(offer_window: u32) -> String {
        let mut b = vec![0u8; miknah_terms::quote::LEN];
        b[12..32].fill(0x4e);
        b[12 * 32 + 28..12 * 32 + 32].copy_from_slice(&offer_window.to_be_bytes());
        miknah_galeed::hash::hex_encode(&b)
    }

    #[test]
    fn a_quote_is_read_only_in_its_lowercase_spelling_and_for_the_coin_it_is_filed_under() {
        assert!(decode(&spelled(9), TOKEN).is_ok());
        for bad in [spelled(9).to_ascii_uppercase(), spelled(9)[2..].to_string(), String::new()] {
            assert_eq!(decode(&bad, TOKEN), Err("E_QUOTE_FORM".into()));
        }
        assert_eq!(decode(&spelled(9), &TOKEN.replace("4e", "4f")), Err("E_CANDIDATE_TOKEN".into()), "victim: one who picks a judge by a quote written for another coin and whose offer the law then refuses");
        assert_eq!(decode("0x00", TOKEN), Err("E_QUOTE_LEN".into()));
    }

    #[test]
    fn a_quote_is_listed_under_this_chain_and_this_standard_alone_and_its_window_is_measured_in_the_chains_blocks() {
        let of = |chain: u64, hash: &str, w: u32| (format!("{chain}:{hash}:{TOKEN}"), Value::Str(spelled(w)));
        let ours = standard_code_hash();
        let other = format!("0x{}", "ab".repeat(32));
        let v = Value::Obj(vec![of(1, ours, 3_072), of(10, ours, 3_072), of(1, &other, 3_072)]);
        let got = rows(Some(&v), 1, 12_000);
        assert_eq!((got.len(), got[0].paced), (1, true), "256 blocks of 12 seconds are 3,072 seconds");
        assert!(!rows(Some(&v), 1, 12_001)[0].paced, "victim: one whose guild cannot be drawn from before its window ends");
        assert!(rows(None, 1, 12_000).is_empty());
    }
}
