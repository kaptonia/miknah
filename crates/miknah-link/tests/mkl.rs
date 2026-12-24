use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

const KEY: &str = "0x73545eacb4691f7fe918945b4320d95ef0e347f6";

fn corpus(name: &str) -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/link-corpus").join(name).into_os_string()
}

fn run(args: &[OsString]) -> (Option<i32>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_mkl")).args(args).output().expect("mkl starts");
    (out.status.code(), out.stdout)
}

#[test]
fn the_command_writes_one_answer_with_no_line_end_and_a_refusal_is_an_answer() {
    let (code, out) = run(&["pack".into(), corpus("pack/pack_ok.json")]);
    assert_eq!(code, Some(0));
    assert!(out.starts_with(b"{\"contractDigest\":") && out.ends_with(b"}"), "{}", String::from_utf8_lossy(&out));
    assert_eq!(run(&["receipt".into(), corpus("pack/pack_ok.json")]), (Some(0), br#"{"ok":false,"token":"E_RECEIPT_MISSING"}"#.to_vec()));
}

#[test]
fn what_cannot_be_read_or_is_not_a_command_exits_two_and_says_nothing() {
    let pack = || corpus("pack/pack_ok.json");
    for args in [
        vec![],
        vec!["pack".into()],
        vec!["pack".into(), OsString::from(env!("CARGO_MANIFEST_DIR"))],
        vec!["pack".into(), corpus("no-such.json")],
        vec!["Pack".into(), pack()],
        vec!["bind-settle".into(), pack(), corpus("no-such.json"), KEY.into()],
        vec!["bind-settle".into(), pack(), corpus("settle/bsettle_ok_serving.json"), KEY.to_uppercase().into()],
        vec!["encode".into(), "miknah://contract?".into(), pack()],
    ] {
        assert_eq!(run(&args), (Some(2), Vec::new()), "{args:?}");
    }
    let big = std::env::temp_dir().join(format!("miknah-mkl-test-big-{}", std::process::id()));
    std::fs::File::create(&big).and_then(|f| f.set_len(16 * 1024 * 1024 + 1)).expect("a file past the bound");
    let said = run(&["payload".into(), big.clone().into_os_string()]);
    let _ = std::fs::remove_file(&big);
    assert_eq!(said, (Some(2), Vec::new()));
}
