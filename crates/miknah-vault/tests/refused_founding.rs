mod common;
use common::*;

use miknah_store::vault::Seat;
use miknah_vault::accounts::Words;
use miknah_vault::acts::{Asked, Desk};
use miknah_vault::paper::Paper;

#[test]
fn a_founding_refused_for_any_reason_leaves_no_folder_no_lock_and_no_words() {
    let w = scratch("refused");
    miknah_store::writer::machine_at(Some(w.join("machine")));
    miknah_vault::kdf::set_light(None);
    std::fs::create_dir_all(w.join("out")).expect("a folder");
    std::fs::write(w.join("out/taken.txt"), b"mine").expect("a file in the way");
    let data = w.join("data");
    let desk = Desk { data: data.display().to_string(), seat: Seat::Serving, writer: "w".into(), now: NOW, lent: false };
    let asked = |chain, testing| Asked { label: None, chain, testing };
    let paper = |at: &str| Paper::at(&w.join("out").join(at).display().to_string());
    let new = paper("words.txt").expect("a free name");
    let gone = Paper::at(&w.join("nowhere/words.txt").display().to_string());
    assert!(gone.is_err() && Paper::at("words.txt").is_err() && paper("taken.txt").is_err(), "a place the words cannot be written to is said before anything is made");

    let given = Words::Given(PHRASE);
    let wrong_word = Words::Given("test test test test test test test test test test test test");
    let short = Words::Given("test test");
    let cases: Vec<(&str, Option<Words<'_>>, Asked<'_>, &str)> = vec![
        ("a passcode of the wrong shape", Some(given), asked(None, None), "1234"),
        ("a passcode that is a run", Some(Words::Fresh(&new)), asked(None, None), "12345678"),
        ("words that do not check", Some(wrong_word), asked(None, None), PIN),
        ("too few words", Some(short), asked(None, None), PIN),
        ("no words and no place for new ones", None, asked(None, None), PIN),
        ("a chain no one added", Some(given), asked(Some(424_242), None), PIN),
        ("a wallet chain", Some(given), asked(Some(56), None), PIN),
        ("a live chain in test mode", Some(Words::Fresh(&new)), asked(Some(1), Some(true)), PIN),
    ];
    for (why, words, a, pin) in cases {
        let e = desk.init(words, &a, pin).err().unwrap_or_else(|| panic!("{why}: made"));
        assert!(!data.exists(), "{why} ({}): victim: one who starts again and finds half a vault in the way", e.name());
        assert!(!w.join("machine").exists(), "{why} ({}): a lock or a mark was left", e.name());
        let out: Vec<_> = std::fs::read_dir(w.join("out")).expect("listed").flatten().map(|e| e.file_name()).collect();
        assert_eq!(out, ["taken.txt"], "{why} ({}): twelve words of no vault were left behind", e.name());
    }
    assert_eq!(std::fs::read(w.join("out/taken.txt")).expect("there"), b"mine");
    let made = desk.init(Some(Words::Fresh(&new)), &asked(None, None), PIN).expect("a founding with nothing wrong");
    assert!(made.iter().any(|(k, _)| *k == "file") && data.exists());
    let again = desk.init(Some(given), &asked(None, None), PIN).err().expect("a second founding is refused");
    assert_eq!(again.name(), "E_VAULT_EXISTS");
}
