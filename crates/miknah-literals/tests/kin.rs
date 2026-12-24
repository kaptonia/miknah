use miknah_literals::json::{self, In};
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn registers(eravon: &Path) -> [String; 6] {
    let at = |p: PathBuf| p.display().to_string();
    [
        "--galeed".into(),
        at(repo().join("vendor/galeed-crates/FAMILY-LITERALS.md")),
        "--zikaron".into(),
        at(repo().join("tools/family/registers/zikaron.json")),
        "--eravon".into(),
        at(eravon.to_path_buf()),
    ]
}

fn run(args: &[String]) -> (Option<i32>, Vec<u8>) {
    let out = Command::new(env!("CARGO_BIN_EXE_miknah-literals-check")).args(args).output().expect("the check starts");
    (out.status.code(), out.stdout)
}

fn words(v: &In, key: &str) -> Vec<String> {
    v.get(key).and_then(In::as_arr).expect("a list").iter().filter_map(|c| c.get("literal").and_then(In::as_str).map(str::to_string)).collect()
}

#[test]
fn no_word_of_this_family_is_another_familys_but_the_listed_ones() {
    for name in ["eravon.json", "eravon-app.json"] {
        let (code, out) = run(&registers(&repo().join("tools/family/registers").join(name)));
        let v = json::read(&out).unwrap_or_else(|e| panic!("{name}: {e}: {}", String::from_utf8_lossy(&out)));
        assert_eq!(words(&v, "collisions"), Vec::<String>::new(), "{name}: victim: one whose file or signature two products of the family both take for theirs");
        assert_eq!(code, Some(0), "{name}");
        let counted: Vec<bool> = v.get("families").and_then(In::as_arr).expect("families").iter().map(|f| matches!(f.get("count"), Some(In::Int(n)) if *n > 0)).collect();
        assert_eq!(counted, vec![true; 4], "all four registers were read");
        if name == "eravon.json" {
            let shared = words(&v, "shared");
            assert!(shared.contains(&"settle".to_string()) && shared.contains(&"0x1901".to_string()), "{shared:?}");
        }
    }
}

#[test]
fn one_word_taken_from_this_family_turns_the_check_red_and_is_named() {
    let register = std::fs::read_to_string(repo().join("tools/family/registers/eravon.json")).expect("the register");
    let taken = register.replacen("eravon.link/1\"", "miknah.link/1\"", 1);
    assert_ne!(taken, register);
    let dir = std::env::temp_dir().join(format!("miknah-literals-kin-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    let at = dir.join("eravon.json");
    std::fs::write(&at, taken).expect("written");
    let (code, out) = run(&registers(&at));
    let _ = std::fs::remove_dir_all(&dir);
    let v = json::read(&out).expect("an answer");
    assert_eq!((code, words(&v, "collisions")), (Some(1), vec!["miknah.link/1".to_string()]));
}

#[test]
fn a_register_not_given_is_misuse_and_says_nothing() {
    let all = registers(&repo().join("tools/family/registers/eravon.json"));
    for (left, flag) in [(0, "--galeed"), (2, "--zikaron"), (4, "--eravon")] {
        let mut some = all.to_vec();
        some.drain(left..left + 2);
        assert_eq!(run(&some), (Some(2), Vec::new()), "{flag} left out");
    }
}

#[test]
fn the_release_check_stops_while_a_first_block_is_open_and_lists_each() {
    let (code, out) = run(&["release".to_string()]);
    let v = json::read(&out).expect("an answer");
    let open: Vec<String> = v.get("unfilled").and_then(In::as_arr).expect("unfilled").iter().filter_map(|s| s.get("name").and_then(In::as_str).map(str::to_string)).collect();
    let want: Vec<String> = miknah_literals::constants::unfilled_slots().into_iter().map(|s| s.name).collect();
    assert_eq!(open, want);
    if want.is_empty() {
        assert_eq!(code, Some(0));
    } else {
        assert_eq!((code, v.get("token").and_then(In::as_str)), (Some(1), Some("E_CONSTANTS_UNFILLED")), "victim: one given a release that cannot read a chain it offers");
    }
}
