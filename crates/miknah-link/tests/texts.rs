use miknah_link::b64::spelled;
use miknah_link::payload::payload;
use miknah_link::token::Token;
use miknah_link::transport::{decode, encode, Kind, PREFIXES};

#[test]
fn a_text_with_trailing_bits_padding_or_a_space_is_refused_each_by_its_name() {
    for (body, why) in [
        ("AR", Token::TextTail),
        ("AQJ", Token::TextTail),
        ("AQ==", Token::TextAlphabet),
        ("AQI=", Token::TextAlphabet),
        ("AQ ID", Token::TextAlphabet),
        ("AQID ", Token::TextAlphabet),
        ("AQID\n", Token::TextAlphabet),
        ("AQ+/", Token::TextAlphabet),
        ("A", Token::TextLength),
        ("AQIDB", Token::TextLength),
        ("A B C", Token::TextAlphabet),
        ("文", Token::TextAlphabet),
    ] {
        assert_eq!(spelled(body.as_bytes()), Err(why), "{body:?}; victim: two parties who paste one text and read two");
        for (prefix, _) in PREFIXES {
            assert_eq!(decode(format!("{prefix}{body}").as_bytes()).expect_err(body).token, why, "{prefix}{body}");
        }
    }
    assert_eq!(spelled(&[0xff, 0xfe]), Err(Token::TextAlphabet));
    assert_eq!(spelled(b""), Ok(Vec::new()), "no characters spell no bytes");
}

#[test]
fn every_byte_string_comes_back_out_of_its_text_under_each_prefix() {
    for n in 0..70usize {
        let bytes: Vec<u8> = (0..n).map(|i| (i * 37 + n * 101) as u8).collect();
        for (prefix, kind) in PREFIXES {
            let c = decode(encode(prefix, &bytes).as_bytes()).expect("its own text");
            assert_eq!((c.prefix, c.kind, c.bytes), (prefix, kind, bytes.clone()));
        }
    }
    assert_eq!(PREFIXES.map(|(_, k)| k), [Kind::Receipt, Kind::Settle, Kind::Settle, Kind::Release, Kind::Release]);
    for text in ["Miknah-receipt:AQ", " miknah-receipt:AQ", "miknah://contract?AQ", "miknah-pack:AQ", ""] {
        assert_eq!(decode(text.as_bytes()).expect_err(text).token, Token::TextPrefix, "{text:?}");
    }
}

#[test]
fn an_enclosure_with_trailing_bits_padding_or_a_space_refuses_the_whole_file() {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/link-corpus/payload/bind_ok_p.json");
    let text = String::from_utf8(std::fs::read(at).expect("the corpus")).expect("text");
    let listed = text.split_once("\"enclosures\":[").and_then(|(_, r)| r.split_once(']')).expect("enclosures").0;
    let one = listed.split(',').map(|e| e.trim_matches('"')).find(|e| e.len() % 4 != 0).expect("a file whose last character has bits no byte takes");
    let changed = |with: String| payload(text.replacen(one, &with, 1).as_bytes()).expect_err("changed").token;
    let (body, last) = one.split_at(one.len() - 1);
    let next = |c: &str| char::from(c.as_bytes()[0] + 1).to_string();
    assert_eq!(changed(format!("{body}{}", next(last))), Token::LinkEnclosures);
    assert_eq!(changed(format!("{one}=")), Token::LinkEnclosures);
    assert_eq!(changed(format!("{} {}", &one[..8], &one[8..])), Token::LinkEnclosures);
    let (a, rest) = one.split_at(1);
    assert_eq!(changed(format!("{}{rest}", if a == "A" { "B" } else { "A" })), Token::LinkEnclosure, "another file, spelled well");
}
