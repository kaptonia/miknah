mod common;
use common::*;

use miknah_store::record::Kind;
use miknah_vault::{accounts, rooms, store};
use std::io::{BufRead, BufReader, Read};
use std::process::Stdio;

const T: &str = "nothing_is_read_to_be_changed_before_this_run_is_the_writer";

#[test]
fn nothing_is_read_to_be_changed_before_this_run_is_the_writer() {
    if let Some((_, w)) = step() {
        let _s = store::open_write(&settle(&w.join("data")), "窗口", NOW).expect("the writer");
        println!("\nHELD");
        let _ = std::io::stdin().read_to_string(&mut String::new());
        return;
    }
    let (data, s) = home("gate-first");
    let around = std::path::Path::new(&data).parent().expect("the folder it lies in").to_path_buf();
    let st = store::open_write(&data, "a", NOW).expect("writes");
    miknah_store::writer::let_go(&data);
    let mut other = child(T, "hold", &around).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("the child starts");
    let mut said = BufReader::new(other.stdout.take().expect("its words"));
    let mut line = String::new();
    while line != "HELD\n" {
        line.clear();
        assert_ne!(said.read_line(&mut line).expect("a line"), 0, "the other run was the writer");
    }

    let mut read = false;
    let turned = store::identity_turn(&data, SERVING, |d, a| { read = true; store::read_identity(d, a) }, |_| (true, Ok(()))).err().map(|e| e.name());
    let words = around.join("next-words");
    let paper = miknah_vault::paper::Paper::at(&words.display().to_string()).expect("a free name");
    let (fresh, moved) = (around.join("fresh"), around.join("moved"));
    let refused = [
        ("the settings of an identity", turned),
        ("the candidates", st.put_candidates(SERVING, &[], NOW).err().map(|e| e.name())),
        ("a deletion", st.delete(SERVING, Kind::Template, ID).err().map(|e| e.name())),
        ("laying an identity", st.init_identity(SERVING, NOW).err().map(|e| e.name())),
        ("the first settings", st.init(&Default::default()).err().map(|e| e.name())),
        ("a home's birth", store::home_born_of(&data, SERVING, miknah_vault::roles::Role::Author).err().map(|e| e.name())),
        ("clearing", store::clear_unnamed(&data).err().map(|e| e.name())),
        ("the next words", accounts::next_words(&s, SERVING, &paper).err().map(|e| e.name())),
        ("a change of folder", rooms::change(&s, SERVING, &fresh.display().to_string()).err().map(|e| e.name())),
        ("a move", rooms::migrate(&s, SERVING, &moved.display().to_string()).err().map(|e| e.name())),
    ];
    drop(other.stdin.take());
    let _ = other.wait();
    for (what, name) in refused {
        assert_eq!(name, Some("E_STORE_LOCKED"), "{what}");
    }
    assert!(!read, "victim: one whose change made between this run's reading and its writing is written over");
    assert!(!words.exists() && !fresh.exists() && !moved.exists(), "victim: one left with twelve words that open nothing");
    reads_back(&data);
}
