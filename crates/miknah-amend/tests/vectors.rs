use std::path::Path;

use miknah_amend::chain::{register, Figures, Ground, Head};
use miknah_amend::doc::{Amendment, Form, Item};
use miknah_galeed::canon::read_open;
use miknah_galeed::hash::hex_encode;
use miknah_galeed::Value;
use miknah_terms::derive::hash32;
use miknah_terms::num::Signed;
use miknah_terms::quote::Quote;
use miknah_terms::u256::U256;

const ZERO: &str = "0x0000000000000000000000000000000000000000";

fn vectors(name: &str) -> Value {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-standard/test/vectors").join(name);
    read_open(&std::fs::read(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))).expect("JSON")
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    v.get(key).unwrap_or_else(|| panic!("no {key}"))
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    get(v, key).as_str().unwrap_or_else(|| panic!("{key} is no text"))
}

fn n(v: &Value, key: &str) -> u64 {
    match get(v, key) {
        Value::Int(x) => *x,
        other => other.as_str().and_then(|x| x.parse().ok()).unwrap_or_else(|| panic!("{key}: {other:?}")),
    }
}

fn big(v: &Value, key: &str) -> U256 {
    U256::from_dec(s(v, key)).expect("a dec256")
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    get(v, key).as_arr().unwrap_or_else(|| panic!("{key} is no list"))
}

fn amendment(v: &Value, chain_id: u64, instance: &str) -> Amendment {
    let items = list(v, "items").iter().map(|i| Item {
        amount: Signed::from_dec(s(i, "amount")).expect("an sdec256"),
        form: match n(i, "form") {
            0 => Form::Once { at: n(i, "at") },
            1 => Form::Base,
            _ => Form::Own { period: n(i, "period") },
        },
        title: None,
    });
    Amendment {
        hash: hash32(s(v, "amendmentHash")),
        chain_id,
        instance: instance.to_string(),
        prev: hash32(s(v, "prev")),
        seq: n(v, "seq"),
        items: items.collect(),
        deposit_periods: n(v, "depositPeriods"),
        deposit_extra: Signed::from_dec(s(v, "depositExtra")).expect("an sdec256"),
        bond: big(v, "bond"),
        notice: n(v, "notice"),
        refs_add: Vec::new(),
        refs_remove: Vec::new(),
        note: None,
    }
}

#[test]
fn an_amendments_digest_is_the_one_the_contract_answers() {
    let file = vectors("terms-eip712.json");
    let all = list(&file, "vectors");
    assert_eq!(all.len(), 11);
    for v in all {
        let want = get(v, "amendment");
        let a = amendment(want, n(v, "chainId"), s(v, "instance"));
        assert_eq!(hex_encode(&a.digest()), s(want, "amendDigest"), "{}; victim: one whose signature the contract refuses", s(v, "doc"));
    }
}

fn eight(f: &Figures) -> [(&'static str, String); 8] {
    let net = |x: Option<miknah_amend::wide::Wide>| x.expect("a direct quote").to_dec();
    [
        ("counted", f.counted.to_dec()),
        ("deposit", f.escrow.deposit.to_dec()),
        ("dueOf", f.escrow.due_of.to_dec()),
        ("dues", f.dues.to_dec()),
        ("lf", f.escrow.lf.expect("a direct quote").to_dec()),
        ("payingNet", net(f.paying_net)),
        ("reserve", f.escrow.reserve.to_dec()),
        ("servingNet", net(f.serving_net)),
    ]
}

#[test]
fn the_two_hundred_and_forty_chains_are_taken_refused_and_priced_as_the_contract_does() {
    let file = vectors("chains.json");
    let all = list(&file, "chains");
    let (mut bound, mut refused) = (0, 0);
    for c in all {
        let doc = s(c, "doc");
        let quote = Quote {
            token: ZERO.into(),
            premium_bps: n(c, "premiumBps"),
            fee_unit: ZERO.into(),
            feed_token: ZERO.into(),
            feed_unit: ZERO.into(),
            max_stale: 0,
            fee_fixed: big(c, "feeFixed"),
            fee_bps: n(c, "feeBps"),
            fee_min: big(c, "feeMin"),
            fee_max: big(c, "feeMax"),
            amount_cap: big(c, "cap"),
            ruling_window: 0,
            offer_window: 0,
            auto_accept: false,
            bytes: Vec::new(),
        };
        let ground = Ground { quote: &quote, period: n(c, "period"), in_advance: *get(c, "inAdvance") == Value::Bool(true), serving_row_by: n(c, "servingRowBy") };
        let mut head = Head {
            seq: 0,
            hash: hash32(s(c, "termsHash")),
            dues: big(c, "fee"),
            own: Vec::new(),
            refs: 0,
            paying_total: Some(big(c, "payingTotal")),
            serving_total: Some(big(c, "servingTotal")),
        };
        let mut figures = Vec::new();
        let mut verdict = ("CHAIN_BOUND".to_string(), 0);
        for (i, l) in list(c, "links").iter().enumerate() {
            match register(&ground, &head, &amendment(l, 1, ZERO)) {
                Ok((after, f)) => {
                    head = after;
                    figures.push(f);
                }
                Err(t) => {
                    verdict = (t.name().to_string(), i as u64);
                    break;
                }
            }
        }
        assert_eq!((verdict.0.as_str(), verdict.1), (s(c, "verdict"), n(c, "index")), "{doc}; victim: one who signs an amendment the contract refuses to register");
        if verdict.0 != "CHAIN_BOUND" {
            refused += 1;
            continue;
        }
        bound += 1;
        for (k, (f, row)) in figures.iter().zip(&list(c, "rows")[1..]).enumerate() {
            for (key, got) in eight(f) {
                assert_eq!(got, s(row, key), "{doc} link {k} {key}; victim: one shown another sum than the contract moves");
            }
        }
        assert_eq!(figures.len() + 1, list(c, "rows").len(), "{doc}: one row for the head and one for each link");
    }
    let links: usize = all.iter().map(|c| list(c, "links").len()).sum();
    assert_eq!((all.len(), links, bound, refused), (240, 500, 98, 142));
}
