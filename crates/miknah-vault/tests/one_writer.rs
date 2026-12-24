mod common;
use common::*;

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Stdio};

struct Held(Child);

impl Held {
    fn by(w: &Path, machine: &str, data: &str, name: &str) -> Held {
        let mut c = mks(&w.join(machine), &["hold", "--data", data, "--writer", name, "--now", "900"]).stdin(Stdio::piped()).stderr(Stdio::piped()).stdout(Stdio::null()).spawn().expect("mks starts");
        let mut line = String::new();
        BufReader::new(c.stderr.take().expect("its words")).read_line(&mut line).expect("a line");
        assert!(line.contains("\"held\":true"), "{line}");
        Held(c)
    }

    fn let_go(mut self) {
        drop(self.0.stdin.take());
        assert!(self.0.wait().expect("ended").success());
    }
}

fn put<'a>(data: &'a str, name: &'a str, now: &'a str) -> Vec<&'a str> {
    vec!["settings-put", "--data", data, "--passcode", PIN, "--writer", name, "--now", now, "--language", "zh"]
}

fn founded(tag: &str) -> (std::path::PathBuf, String) {
    let w = scratch(tag);
    let data = w.join("data").display().to_string();
    let words = secret_file(&w.join("words"), PHRASE);
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &["vault-init", "--data", &data, "--seat", "serving", "--now", "900", "--passcode", PIN, "--phrase-file", &words]));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains(SERVING), "{said}");
    (w, data)
}

#[test]
fn while_one_process_writes_another_reads_but_does_not_write_and_is_told_who() {
    let (w, data) = founded("writer-two");
    let held = Held::by(&w, "machine-a", &data, "窗口");
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &put(&data, "second", "901")));
    assert_eq!(code, 4, "{said}");
    assert!(said.contains("\"E_STORE_LOCKED\"") && said.contains("窗口"), "victim: one refused and not told which window to close: {said}");
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &["vault-accounts", "--data", &data, "--seat", "serving", "--now", "901", "--passcode", PIN]));
    assert_eq!(code, 0, "victim: one who cannot even look while the window is open: {said}");
    held.let_go();
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &put(&data, "second", "902")));
    assert_eq!(code, 0, "{said}");
}

#[test]
fn a_mark_of_another_machine_refuses_the_write_by_its_name_until_it_is_taken_over() {
    let (w, data) = founded("writer-machine");
    let (code, said) = asked(&mut mks(&w.join("machine-b"), &put(&data, "elsewhere", "901")));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("\"E_STORE_OTHER_MACHINE\""), "victim: one whose synced folder two machines write at once: {said}");
    let (code, stand) = asked(&mut mks(&w.join("machine-b"), &["home-stand", "--data", &data, "--seat", "serving", "--now", "901"]));
    assert_eq!(code, 0, "{stand}");
    let (code, _) = asked(&mut mks(&w.join("machine-b"), &["take-over", "--data", &data, "--passcode", PIN]));
    assert_eq!(code, 0);
    let (code, said) = asked(&mut mks(&w.join("machine-b"), &put(&data, "elsewhere", "902")));
    assert_eq!(code, 0, "{said}");
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &put(&data, "first", "903")));
    assert_eq!(code, 1, "and now the first is the other one: {said}");
}

#[test]
fn a_mark_that_does_not_read_is_left_as_it_is_and_refuses_the_write() {
    let (w, data) = founded("writer-broken");
    let mark = Path::new(&data).join(".writer-mark");
    assert!(mark.is_file());
    std::fs::write(&mark, b"{\"half\":").expect("broken");
    let (code, said) = asked(&mut mks(&w.join("machine-a"), &put(&data, "first", "901")));
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("\"E_STORE_OTHER_MACHINE\"") && said.contains("读不懂"), "{said}");
    assert_eq!(std::fs::read(&mark).expect("still there"), b"{\"half\":", "victim: one whose other machine's mark was wiped by a run that could not read it");
}
