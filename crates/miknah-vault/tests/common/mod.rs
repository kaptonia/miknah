#![allow(dead_code)]

use miknah_store::record::Kind;
use miknah_store::seam::Box_;
use miknah_store::vault::Seat;
use miknah_vault::session::Session;

pub const PIN: &str = "48261537";
pub const PIN2: &str = "71639482";
#[allow(unused_imports)]
pub use miknah_vault::testing::{paper, words_in, PHRASE, SERVING};
pub const NOW: u64 = 900;
pub const ID: &str = "k0";
pub const BODY: &[u8] = b"draft body bytes";

struct Cleared(std::path::PathBuf);

impl Drop for Cleared {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        miknah_vault::testing::clear();
    }
}

thread_local! {
    static CLEARED: std::cell::RefCell<Vec<Cleared>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("miknah-vault-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    CLEARED.with(|c| c.borrow_mut().push(Cleared(d.clone())));
    d
}

pub fn home(tag: &str) -> (String, Session) {
    let d = scratch(tag).join("data");
    std::fs::create_dir_all(&d).expect("the machine directory");
    let data = d.display().to_string();
    miknah_store::writer::machine_at(Some(d.with_extension("machine")));
    miknah_vault::kdf::set_light(None);
    miknah_vault::records::bind(&data).expect("the run binds its machine directory");
    miknah_vault::onboard::land(&data, miknah_vault::onboard::Mode::First, Seat::Serving, "主钥", false, miknah_vault::onboard::Source::Words(PHRASE), PIN, None, None, NOW).expect("a first run");
    let mut s = Session::locked(&data);
    s.unlock(PIN).expect("unlocks");
    let st = miknah_vault::store::open_write(&data, "j", NOW).expect("writes");
    st.put(SERVING, Kind::Template, ID, &[("name".to_string(), "海报".to_string())], &[("body".to_string(), BODY.to_vec())], NOW).expect("the record");
    drop(st);
    (data, s)
}

pub fn new_identity(s: &Session) -> String {
    let addr = miknah_vault::accounts::new_words_as(s, Seat::Serving, "新主钥", true, &paper(), NOW).expect("a new key").address;
    miknah_vault::records::seat_of(&addr).expect("filed").0.id
}

pub fn restart(data: &str, pin: &str) -> Session {
    miknah_vault::gate::lock();
    miknah_store::writer::let_go(data);
    miknah_vault::tokens::forget(data);
    miknah_vault::local::forget_labels();
    let mut s = Session::locked(data);
    s.unlock(pin).expect("unlocks after the restart");
    s
}

pub fn reads_back(data: &str) {
    let st = miknah_vault::store::open_read(data).expect("reads");
    let rec = st.get(SERVING, Box_::Templates, ID).expect("the record reads back");
    assert_eq!(rec.fields, vec![("name".to_string(), "海报".to_string())]);
    assert_eq!(st.part(SERVING, Box_::Templates, ID, "body").expect("its part reads back"), BODY);
    let all = st.list(SERVING, Box_::Templates).expect("the box lists");
    assert_eq!(all.len(), 1, "listed exactly once: {:?}", all.iter().map(|r| r.id.clone()).collect::<Vec<_>>());
}

pub fn record_dir(data: &str) -> (std::path::PathBuf, Vec<String>) {
    let _ = data;
    let dir = miknah_vault::records::record_dir(SERVING, Box_::Templates, ID).expect("its directory");
    let boxed = dir.parent().expect("its box").to_path_buf();
    let mut names: Vec<String> = std::fs::read_dir(&boxed).expect("the box").flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    names.sort();
    (dir, names)
}

pub const AT: &str = "MIKNAH_TEST_AT";
pub const STEP: &str = "MIKNAH_TEST_STEP";

pub fn step() -> Option<(String, std::path::PathBuf)> {
    Some((std::env::var(STEP).ok()?, std::path::PathBuf::from(std::env::var(AT).ok()?)))
}

pub fn child(test: &str, step: &str, at: &std::path::Path) -> std::process::Command {
    let mut c = std::process::Command::new(std::env::current_exe().expect("this test"));
    c.args(["--exact", test, "--nocapture"]).env(STEP, step).env(AT, at);
    c
}

pub fn does(test: &str, step: &str, at: &std::path::Path) {
    let out = child(test, step, at).output().expect("the child starts");
    assert!(out.status.success(), "{step}: {}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
}

pub fn dies(test: &str, step: &str, at: &std::path::Path, why: &str) {
    let out = child(test, step, at).output().expect("the child starts");
    assert!(!out.status.success(), "{step}: the child was to stop at {why}");
}

struct Wiped;

impl Drop for Wiped {
    fn drop(&mut self) {
        miknah_vault::testing::clear();
    }
}

thread_local! {
    static WIPED: std::cell::RefCell<Option<Wiped>> = const { std::cell::RefCell::new(None) };
}

pub fn settle(data: &std::path::Path) -> String {
    WIPED.with(|w| {
        w.borrow_mut().get_or_insert(Wiped);
    });
    miknah_store::writer::machine_at(Some(data.with_extension("machine")));
    miknah_vault::kdf::set_light(None);
    data.display().to_string()
}

pub fn opened(data: &std::path::Path, pin: &str) -> (String, Session) {
    let data = settle(data);
    let mut s = Session::locked(&data);
    s.unlock(pin).expect("unlocks");
    (data, s)
}

pub fn first(data: &std::path::Path) -> (String, Session) {
    let at = settle(data);
    miknah_vault::onboard::first(&at, miknah_vault::onboard::First { seat: Seat::Serving, label: "主钥", words: miknah_vault::accounts::Words::Given(PHRASE), passcode: PIN, chain: None, testing: false }, NOW).expect("a first run");
    opened(data, PIN)
}

pub fn secret_file(at: &std::path::Path, text: &str) -> String {
    use std::io::Write;
    let mut o = miknah_os::Options::new();
    o.write(true).create(true).truncate(true);
    miknah_os::owner_only(&mut o).open(at).and_then(|mut f| f.write_all(text.as_bytes())).expect("a file of one's own");
    at.display().to_string()
}

pub fn mks(machine: &std::path::Path, args: &[&str]) -> std::process::Command {
    std::fs::create_dir_all(machine).expect("a folder");
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_mks"));
    c.args(args).env(miknah_os::HOME_VAR, machine).env_remove(miknah_os::DATA_VAR).stdin(std::process::Stdio::null());
    c
}

pub fn asked(c: &mut std::process::Command) -> (i32, String) {
    let out = c.output().expect("mks starts");
    (out.status.code().expect("a code"), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}
