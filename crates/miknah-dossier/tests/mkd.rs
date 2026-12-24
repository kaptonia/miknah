use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

fn corpus(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/dossier-corpus").join(name)
}

fn run(args: &[OsString]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_mkd")).args(args).output().expect("mkd starts");
    (out.status.code(), String::from_utf8(out.stdout).expect("text"))
}

fn check(dir: &Path) -> (Option<i32>, String) {
    run(&["check".into(), dir.into()])
}

struct Copied(PathBuf);

impl Copied {
    fn of(name: &str, tag: &str) -> Copied {
        let to = std::env::temp_dir().join(format!("miknah-mkd-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&to);
        std::fs::create_dir_all(&to).expect("a folder");
        for e in std::fs::read_dir(corpus(name)).expect("the corpus") {
            let e = e.expect("an entry");
            std::fs::copy(e.path(), to.join(e.file_name())).expect("a copy");
        }
        Copied(to)
    }

    fn append(&self, name: &str) {
        let at = self.0.join(name);
        let mut b = std::fs::read(&at).expect(name);
        b.push(b' ');
        std::fs::write(&at, b).expect(name);
    }
}

impl Drop for Copied {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_dossier_is_answered_whole_and_one_byte_changed_names_its_file() {
    let d = Copied::of("dossiers/ok", "byte");
    let (code, out) = check(&d.0);
    assert_eq!(code, Some(0));
    assert!(out.starts_with("{\"amendments\":") && out.contains("\"ok\":true") && out.ends_with('}'), "{out}");
    d.append("payload.json");
    assert_eq!(check(&d.0), (Some(0), r#"{"key":"payload","ok":false,"token":"E_FILE_HASH"}"#.into()), "victim: a judge who rules on an offer nobody signed");
}

#[test]
fn a_file_past_the_bound_or_no_folder_exits_two_and_says_nothing() {
    let d = Copied::of("dossiers/ok", "big");
    std::fs::File::create(d.0.join("payload.json")).and_then(|f| f.set_len(16 * 1024 * 1024 + 1)).expect("a file past the bound");
    assert_eq!(check(&d.0), (Some(2), String::new()), "victim: one whose machine reads a file as large as a stranger likes");
    for args in [vec![], vec!["check".into()], vec!["check".into(), corpus("no-such").into()], vec!["check".into(), corpus("manifest.json").into()], vec!["index".into(), corpus("dossiers/ok").into()]] {
        assert_eq!(run(&args), (Some(2), String::new()), "{args:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_file_this_unprivileged_reader_may_not_open_exits_two_unless_a_token_stands_before_it() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |at: &Path, bits: u32| std::fs::set_permissions(at, std::fs::Permissions::from_mode(bits)).expect("its mode");
    let d = Copied::of("dossiers/ok", "mode");
    let index = std::fs::read_to_string(d.0.join("dossier.json")).expect("an index");
    let name = index.split("\"texts\":[").nth(1).and_then(|r| r.split("\"name\":\"").nth(1)).and_then(|r| r.split('"').next()).expect("a text").to_string();
    let text = d.0.join(name);
    mode(&text, 0o000);
    assert!(std::fs::read(&text).is_err(), "this reader holds no privilege that passes the mode");
    assert_eq!(check(&d.0), (Some(2), String::new()), "victim: one told his dossier is wrong where his disk refused it");
    d.append("payload.json");
    assert_eq!(check(&d.0), (Some(0), r#"{"key":"payload","ok":false,"token":"E_FILE_HASH"}"#.into()), "a token named before the refusal stands");
    mode(&text, 0o600);

    let d = Copied::of("dossiers/ok", "search");
    mode(&d.0, 0o600);
    let said = check(&d.0);
    mode(&d.0, 0o700);
    assert_eq!(said, (Some(2), String::new()), "a folder that lists and will not be searched");
}
