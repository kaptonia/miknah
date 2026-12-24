use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

fn corpus(name: &str) -> OsString {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/terms-corpus/docs").join(name).into_os_string()
}

fn run(args: &[OsString]) -> (Option<i32>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_mkt")).args(args).output().expect("mkt starts");
    (out.status.code(), out.stdout)
}

#[test]
fn the_command_writes_one_answer_with_no_line_end_and_a_refusal_is_an_answer() {
    let (code, out) = run(&["check".into(), corpus("ok_base.md")]);
    assert_eq!(code, Some(0));
    assert!(out.starts_with(b"{\"annexes\":") && out.ends_with(b"}"), "{}", String::from_utf8_lossy(&out));
    let (code, out) = run(&["check".into(), corpus("order_nonce_expiry.md")]);
    assert_eq!((code, out), (Some(0), br#"{"ok":false,"token":"E_TERMS_NONCE"}"#.to_vec()));
}

#[test]
fn what_cannot_be_read_or_is_not_a_command_exits_two_and_says_nothing() {
    let here = OsString::from(env!("CARGO_MANIFEST_DIR"));
    for args in [vec![], vec!["check".into()], vec!["check".into(), here], vec!["check".into(), corpus("no-such.md")], vec!["periodic".into(), "1".into(), "0".into(), "1".into()], vec!["Check".into(), corpus("ok_base.md")]] {
        assert_eq!(run(&args), (Some(2), Vec::new()), "{args:?}");
    }
    let big = std::env::temp_dir().join(format!("miknah-mkt-big-{}", std::process::id()));
    std::fs::File::create(&big).and_then(|f| f.set_len(16 * 1024 * 1024 + 1)).expect("a file past the bound");
    let said = run(&["check".into(), big.clone().into_os_string()]);
    let _ = std::fs::remove_file(&big);
    assert_eq!(said, (Some(2), Vec::new()));
}

#[cfg(unix)]
#[test]
fn a_slot_that_is_no_text_is_the_laws_to_refuse() {
    use std::os::unix::ffi::OsStringExt;
    let slot = OsString::from_vec(vec![0xff, 0xfe]);
    assert_eq!(run(&["verify-offer".into(), corpus("ok_base.md"), slot]), (Some(0), br#"{"ok":false,"token":"E_SIG_FORM"}"#.to_vec()));
}
