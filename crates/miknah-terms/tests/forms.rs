use miknah_literals::constants as k;
use miknah_literals::literals as lit;
use miknah_terms::derive::proxy_code_hash;
use miknah_terms::doc::{block_of, hexbytes};
use miknah_terms::quote;
use miknah_terms::token::Token;

fn word(x: u64) -> String {
    format!("{x:064x}")
}

fn quote_with(at: usize, w: &str) -> Vec<u8> {
    let mut words: Vec<String> = (0..quote::WORDS).map(|i| if i == 0 { word(0xa1) } else { word(0) }).collect();
    words[at] = w.to_string();
    hexbytes(&format!("0x{}", words.concat())).expect("hex")
}

#[test]
fn the_decoder_reads_the_fields_of_the_registered_quote_type_in_their_order() {
    let named: Vec<(&str, &str)> = lit::QUOTE_TYPE.trim_matches(['(', ')']).split(',').map(|f| f.split_once(' ').expect("a type and a name")).collect();
    assert_eq!(named.iter().map(|(_, n)| *n).collect::<Vec<_>>(), quote::FIELDS, "victim: one shown a judge's ruling window as his fee cap");
    let past = |ty: &str| match ty {
        "address" => Some(format!("{}01{}", "0".repeat(22), "0".repeat(40))),
        "uint16" => Some(word(10_001)),
        "uint32" => Some(word(1 << 32)),
        "bool" => Some(word(2)),
        _ => None,
    };
    let last = |ty: &str| match ty {
        "address" => format!("{}{}", "0".repeat(24), "f".repeat(40)),
        "uint16" => word(10_000),
        "uint32" => word((1 << 32) - 1),
        "bool" => word(1),
        _ => "f".repeat(64),
    };
    for (i, (ty, name)) in named.iter().enumerate() {
        let feed = matches!(i, 3 | 4);
        match quote::decode(&quote_with(i, &last(ty))) {
            Ok(_) => assert!(!feed, "{name}: a feed with no unit is refused"),
            Err(f) => assert_eq!((feed, f.token), (true, Token::QuoteFeed), "{name}"),
        }
        match past(ty) {
            Some(w) => {
                let f = quote::decode(&quote_with(i, &w)).expect_err(name);
                assert_eq!((f.token, f.field), (Token::QuoteField, Some(i)), "{name}: one past its last value");
            }
            None => assert_eq!(*ty, "uint256", "{name}: the only type every word of which is a value"),
        }
    }
    for n in [0, 447, 449, 480] {
        assert_eq!(quote::decode(&vec![0; n]).expect_err("length").token, Token::QuoteLen, "{n} bytes; 480 is the length of another product's quote");
    }
}

#[test]
fn an_instance_of_this_products_logic_has_the_standards_proxy_code_hash() {
    assert_eq!(miknah_galeed::hash::hex_encode(&proxy_code_hash(&k::STANDARD_TABLE.logic.to_ascii_lowercase())), k::STANDARD_TABLE.proxy_code_hash);
}

#[test]
fn a_fence_with_a_carriage_return_is_text_and_a_second_fence_is_refused() {
    let doc = |lines: &[&str]| lines.join("\n").into_bytes();
    let (open, close) = (lit::TERMS_FENCE_OPEN, lit::TERMS_FENCE_CLOSE);
    assert_eq!(block_of(&doc(&["prose", open, "a", "b", close, "tail"]), open).expect("a block"), b"a\nb".to_vec());
    assert_eq!(block_of(&doc(&[open, close]), open).expect("an empty block"), Vec::<u8>::new());
    let returned = format!("{open}\r");
    assert_eq!(block_of(&doc(&[&returned, "a", close]), open).expect_err("no fence").token, Token::TermsBlock);
    assert_eq!(block_of(&doc(&[open, "a", close, open]), open).expect_err("two").token, Token::TermsFences);
    assert_eq!(block_of(&doc(&[close, open, "a", &format!("{close} ")]), open).expect_err("open").token, Token::TermsUnclosed);
    assert_eq!(block_of(&[0xff, b'\n'], open).expect_err("bytes").token, Token::TermsUtf8);
}
