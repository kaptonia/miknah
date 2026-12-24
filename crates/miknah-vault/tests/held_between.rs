mod common;
use common::*;

use miknah_literals::durable::HOLD_AT_VAR;
use miknah_store::vault::Seat;
use miknah_vault::chains::Ground;
use miknah_vault::{accounts, onboard, restore, session::Session, store, vault};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Stdio};

const T: &str = "between_its_reading_and_its_writing_a_change_lets_nobody_else_write";
const FILE_PW: &str = "held-file-5520-pw";

fn key(s: &Session) -> String {
    accounts::who(s.data(), Seat::Serving).expect("the seat's key")
}

fn founded(data: &str, w: &Path, out: &str) -> Result<String, String> {
    let paper = miknah_vault::paper::Paper::at(&w.join(out).display().to_string()).expect("a free name");
    let f = onboard::First { seat: Seat::Serving, label: "主钥", words: accounts::Words::Fresh(&paper), passcode: PIN, chain: None, testing: false };
    onboard::first(data, f, NOW).map(|(l, _)| l.address).map_err(|e| e.name().to_string())
}

fn runs(step: &str, w: &Path) {
    let to = w.join("d");
    match step {
        "lay" => drop(first(&to)),
        "adopt" => {
            let (data, s) = opened(&to, PIN);
            let who = key(&s);
            store::change_register(&data, |reg| {
                reg.current = None;
                Ok(())
            })
            .expect("no account chosen");
            accounts::adopt(&data, Seat::Serving, &who).expect("chosen");
            assert_eq!(accounts::active(&data, Seat::Serving).expect("read").as_deref(), Some(who.as_str()));
        }
        "hand-over" => {
            let (data, s) = opened(&to, PIN);
            let (next, _) = accounts::next_words(&s, &key(&s), &miknah_vault::paper::Paper::at(&w.join("next").display().to_string()).expect("free")).expect("the next words");
            accounts::hand_over_but(&data, &key(&s), &[]).expect("handed over");
            assert_eq!(key(&s), next);
        }
        "export" => {
            let (data, s) = opened(&to, PIN);
            let at = restore::export_to(&s, PIN, &key(&s), FILE_PW, FILE_PW, &w.join("keys").display().to_string()).expect("written");
            assert!(Path::new(&at).is_file() && miknah_vault::records::seat_of(&key(&s)).expect("filed").0.backed_file, "{data}");
        }
        "found-row" => {
            let (data, s) = opened(&to, PIN);
            onboard::found_row(&data, &key(&s), Ground::Factory, true, None).expect("laid");
            assert!(onboard::testing_of(&data, &key(&s)));
        }
        "founding" => {
            let data = settle(&w.join("two"));
            let a = founded(&data, w, "first-words").expect("the first of the two founds it");
            let words = std::fs::read_to_string(w.join("first-words")).expect("its words");
            let (_, s) = opened(&w.join("two"), PIN);
            let again = restore::phrase_to(&s, PIN, &a, &miknah_vault::paper::Paper::at(&w.join("again").display().to_string()).expect("free")).expect("its phrase");
            assert_eq!(std::fs::read_to_string(again).expect("written"), words, "victim: one whose store opens with other words than the paper he kept");
        }
        "second" => println!("\nSECOND {:?}", founded(&settle(&w.join("two")), w, "second-words")),
        other => panic!("{other}"),
    }
}

fn held(step: &str, w: &Path) -> (Child, BufReader<std::process::ChildStdout>) {
    let mut c = child(T, step, w).env(HOLD_AT_VAR, step).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit()).spawn().expect("the child starts");
    let mut said = BufReader::new(c.stdout.take().expect("its words"));
    let mut line = String::new();
    while line != "HELD\n" {
        line.clear();
        assert_ne!(said.read_line(&mut line).expect("a line"), 0, "{step}: it never stood there");
    }
    (c, said)
}

fn goes_on(step: &str, (mut c, mut said): (Child, BufReader<std::process::ChildStdout>)) {
    let mut to = c.stdin.take().expect("its ear");
    for _ in 0..16 {
        if to.write_all(b"\n").is_err() {
            break;
        }
    }
    drop(to);
    let _ = std::io::copy(&mut said, &mut std::io::sink());
    assert!(c.wait().expect("ended").success(), "{step}: it finished what it began");
}

#[test]
fn between_its_reading_and_its_writing_a_change_lets_nobody_else_write() {
    if let Some((step, w)) = step() {
        runs(&step, &w);
        return;
    }
    let w = scratch("held-between");
    does(T, "lay", &w);
    for step in ["adopt", "hand-over", "export", "found-row"] {
        let (data, s) = opened(&w.join("d"), PIN);
        drop(s);
        miknah_store::writer::let_go(&data);
        let it = held(step, &w);
        let other = store::open_write(&data, "b", NOW).err().map(|e| e.name());
        goes_on(step, it);
        assert_eq!(other, Some("E_STORE_LOCKED"), "{step}: victim: one whose change made between this run's reading and its writing is written over");
        store::open_write(&data, "b", NOW).expect("and then the other writes");
        miknah_store::writer::let_go(&data);
    }
    std::fs::create_dir_all(w.join("two")).expect("a folder");
    let it = held("founding", &w);
    let out = child(T, "second", &w).output().expect("the child starts");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    goes_on("founding", it);
    assert!(text.contains("SECOND Err("), "two founded one store: {text}{}", String::from_utf8_lossy(&out.stderr));
    assert!(!w.join("second-words").exists(), "victim: one left holding twelve words that open nothing");
    assert!(vault::exists(&settle(&w.join("two"))));
}
