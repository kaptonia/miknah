use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

const SERVING: &str = "0x96640976bd987571a1a77229c0ea7f008fb94943";
const PAYING: &str = "0x15869dcb29cd94f2c6d11f5d24bbe484a388798c";

fn corpus(name: &str) -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/amendment-corpus").join(name).into_os_string()
}

fn run(args: &[OsString]) -> (Option<i32>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_mka")).args(args).output().expect("mka starts");
    (out.status.code(), out.stdout)
}

fn chain(name: &str, links: usize, serving: &str) -> Vec<OsString> {
    let each = (1..=links).flat_map(|k| [corpus(&format!("chains/{name}/{k}.json")), serving.into(), PAYING.into()]);
    ["chain".into(), corpus(&format!("packs/{name}.json"))].into_iter().chain(each).collect()
}

#[test]
fn the_command_answers_a_chain_row_by_row_and_a_refusal_names_its_link() {
    let (code, out) = run(&chain("three_links", 3, SERVING));
    let text = String::from_utf8(out).expect("text");
    assert_eq!((code, text.matches("\"seq\":").count()), (Some(0), 4), "{text}");
    assert!(text.ends_with(r#""verdict":"CHAIN_BOUND"}"#), "{text}");
    assert_eq!(run(&chain("open_then_link", 2, SERVING)), (Some(0), br#"{"index":0,"ok":false,"token":"CHAIN_OPEN"}"#.to_vec()));
    let other = run(&chain("one_link", 1, PAYING));
    assert_eq!(other, (Some(0), br#"{"index":0,"inner":{"token":"E_SIG_SIGNER"},"ok":false,"side":"serving","token":"CHAIN_SIG"}"#.to_vec()), "victim: one shown the other side's key as his own consent");
}

#[test]
fn what_cannot_be_read_or_is_not_a_command_exits_two_and_says_nothing() {
    let mut short = chain("one_link", 1, SERVING);
    short.pop();
    for args in [
        vec![],
        vec!["chain".into()],
        short,
        chain("one_link", 1, &SERVING.to_uppercase()),
        chain("one_link", 2, SERVING),
        vec!["check".into(), OsString::from(env!("CARGO_MANIFEST_DIR"))],
        vec!["encode".into(), corpus("envelopes/env_ok.json")],
    ] {
        assert_eq!(run(&args), (Some(2), Vec::new()), "{args:?}");
    }
}
