use miknah_literals::durable::{KILL_AT_VAR, KILL_POINTS};
use miknah_store::layout::{self, EntryName};
use miknah_store::{atomic, LedgerDir};
use std::path::{Path, PathBuf};
use std::process::Command;

const CHILD_AT: &str = "KILLED_CHILD_AT";
const LEDGER_AT: &str = "KILLED_LEDGER_AT";

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("miknah-store-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    d
}

fn old() -> Vec<u8> {
    b"the old one, whole ".repeat(4_000)
}

fn new() -> Vec<u8> {
    b"the new one, whole ".repeat(9_000)
}

fn child(test: &str, vars: &[(&str, &str)]) -> bool {
    let mut c = Command::new(std::env::current_exe().expect("this test"));
    c.args(["--exact", test, "--nocapture"]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    vars.iter().for_each(|(k, v)| {
        c.env(k, v);
    });
    c.status().expect("the child starts").success()
}

fn names(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d).expect("listed").map(|e| e.expect("e").file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

#[test]
fn a_write_killed_at_any_step_leaves_a_whole_file() {
    if let Ok(at) = std::env::var(CHILD_AT) {
        atomic::write_atomic(&at, &new()).expect("written");
        return;
    }
    for point in KILL_POINTS {
        let d = scratch(&format!("killed-{point}"));
        let at = d.join("record.contract");
        std::fs::write(&at, old()).expect("the old one");
        let lived = child("a_write_killed_at_any_step_leaves_a_whole_file", &[(CHILD_AT, &at.to_string_lossy()), (KILL_AT_VAR, point)]);
        assert!(!lived, "{point}: the child died there");
        let swapped = matches!(point, "renamed" | "landed");
        let now = std::fs::read(&at).expect("a file is there");
        assert!(now == if swapped { new() } else { old() }, "{point}: victim: one whose contract file is cut in half by a power cut ({} bytes)", now.len());
        let left = names(&d).len() - 1;
        assert_eq!(left, usize::from(!swapped), "{point}: what the dead writer left is one temporary");
        assert_eq!(atomic::sweep(&d.to_string_lossy()).expect("swept"), left);
        atomic::write_atomic(&at.to_string_lossy(), &new()).expect("the next writer writes");
        assert!(std::fs::read(&at).expect("read") == new() && names(&d) == ["record.contract"]);
        let _ = std::fs::remove_dir_all(&d);
    }
}

fn entry() -> EntryName {
    EntryName::parse(&"ab".repeat(32)).expect("a name")
}

#[test]
fn an_entry_killed_between_its_three_steps_is_whole_or_absent() {
    if let Ok(v) = std::env::var(LEDGER_AT) {
        let (step, at) = v.split_once('|').expect("step and place");
        let l = LedgerDir::open(at).expect("the folder");
        let bytes = new();
        let staged = l.stage(&entry(), &bytes).expect("staged");
        if step == "staged" {
            std::process::abort();
        }
        let linked = staged.link().expect("linked");
        if step == "linked" {
            std::process::abort();
        }
        linked.seal().expect("sealed");
        std::process::abort();
    }
    for (step, there) in [("staged", false), ("linked", true), ("sealed", true)] {
        let d = scratch(&format!("ledger-{step}"));
        assert!(!child("an_entry_killed_between_its_three_steps_is_whole_or_absent", &[(LEDGER_AT, &format!("{step}|{}", d.display()))]));
        let l = LedgerDir::open(&d).expect("the folder");
        let pile = l.pile().expect("read again").items;
        assert!(pile == if there { vec![new()] } else { vec![] }, "{step}");
        l.sweep().expect("swept");
        l.append(&entry(), &new()).expect("written again");
        assert_eq!(names(&d), [layout::entry_file_name(&entry())], "{step}: one entry, nothing left beside it");
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn a_sealed_layer_write_that_fails_leaves_the_old_file_whole() {
    let d = scratch("seal-land");
    let put = |b: &[u8]| miknah_seal::land::put_at(&d, "settings.json", b);
    put(&old()).expect("written");
    let from = d.join("settings.json");
    std::fs::set_permissions(&d, perms(0o500)).expect("closed");
    let shut = put(&new());
    std::fs::set_permissions(&d, perms(0o700)).expect("opened");
    assert!(cfg!(windows) || shut.is_err(), "no temporary can be made there");
    assert!(cfg!(windows) || std::fs::read(&from).expect("read") == old());
    std::fs::create_dir_all(d.join("busy")).expect("a folder in the way");
    assert!(miknah_seal::land::put_at(&d, "busy", &new()).is_err(), "the rename is refused");
    assert_eq!(names(&d), ["busy", "settings.json"], "no temporary stays after a refused rename");
    miknah_os::pretend_sync_fails_at(Some(d.clone()));
    let late = put(&new());
    miknah_os::pretend_sync_fails_at(None);
    assert!(late.is_err(), "a folder that did not sync is no landing");
    assert!(std::fs::read(&from).expect("read") == new(), "the file itself is whole");
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
fn perms(mode: u32) -> std::fs::Permissions {
    std::os::unix::fs::PermissionsExt::from_mode(mode)
}

#[cfg(windows)]
fn perms(_mode: u32) -> std::fs::Permissions {
    std::fs::metadata(std::env::temp_dir()).expect("a folder").permissions()
}
