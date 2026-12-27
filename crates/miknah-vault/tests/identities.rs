mod common;
use common::*;

use miknah_literals::json::Out;
use miknah_store::vault::Seat;
use miknah_vault::accounts::Words;
use miknah_vault::acts::{Asked, Desk, Rows};
use miknah_vault::testing::PAYING;

const OTHER_WORDS: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";
const OTHER_SERVING: &str = "0x6b3bd1e9725f730f13cb0ceedeba43bc80b51e2a";
const OTHER_PAYING: &str = "0x6fda8d00e2950142ef22624d801868f8170c15f0";

fn cell(r: &Rows, k: &str) -> String {
    match r.iter().find(|(n, _)| *n == k) {
        Some((_, Out::S(s))) => s.clone(),
        other => panic!("{k}: {other:?} in {r:?}"),
    }
}

#[test]
fn identities_are_added_named_switched_made_primary_and_removed_and_each_seat_has_its_own_key() {
    let (data, s) = home("identities");
    drop(s);
    let desk = |seat| Desk { data: data.clone(), seat, writer: "w".into(), now: NOW, lent: false };
    let (d, p) = (desk(Seat::Serving), desk(Seat::Paying));
    let a = |label| Asked { label, chain: None, testing: None };
    let name = |r: Result<Rows, miknah_vault::vfault::Fault>| r.err().map(|e| e.name());

    assert_eq!(cell(&d.derive(None, Some("paying"), PIN).expect("derived"), "address"), PAYING);
    assert_eq!(cell(&d.derive(None, None, PIN).expect("derived"), "path"), "m/44'/60'/4'/0/0");
    let added = d.import_words(OTHER_WORDS, &a(Some("第二个")), PIN).expect("added");
    assert_eq!(cell(&added, "address"), OTHER_SERVING, "the address another wallet of the same rows gives");
    assert!(d.import_words(OTHER_WORDS, &a(Some("又一次")), PIN).is_err(), "the same words are one identity");
    assert_eq!(cell(&p.switch(OTHER_PAYING, PIN).expect("the paying key came with it"), "current"), OTHER_PAYING);
    assert!(d.switch(OTHER_PAYING, PIN).is_err(), "a paying key does not sit in the serving seat");

    let made = d.new_key(&paper(), &a(Some("第三个")), PIN).expect("made");
    let third = cell(&made, "address");
    assert_eq!(words_in(&cell(&made, "file")).split(' ').count(), 12);
    assert_eq!(name(d.rename(Some(&third), "第二个", PIN)), Some("IDENTITY_NAME_TAKEN"));
    d.rename(Some(&third), "工作室", PIN).expect("renamed");
    assert_eq!(name(d.remove(SERVING, PIN)), Some("PRIMARY_DELETE"), "victim: one who deletes the identity whose words open the vault");
    assert_eq!(name(d.primary(Some(SERVING), PIN)), Some("PRIMARY_ALREADY"));

    assert_eq!(cell(&d.primary(Some(OTHER_SERVING), PIN).expect("made primary"), "address"), OTHER_SERVING);
    assert!(d.recover(PHRASE, PIN2, PIN2).is_err(), "the words of an identity no longer primary do not open the vault");
    d.recover(OTHER_WORDS, PIN2, PIN2).expect("the primary's words do");
    let now = d.remove(SERVING, PIN2).expect("no longer primary, and its words were given by its owner");
    assert_ne!(cell(&now, "current"), SERVING);
    assert!(d.who(Some(SERVING)).is_err(), "gone from the list");

    let fresh = d.reset(Words::Fresh(&paper()), &a(Some("新的")), PIN2).expect("a new primary");
    assert!(d.recover(OTHER_WORDS, PIN, PIN).is_err());
    d.recover(&words_in(&cell(&fresh, "file")), PIN, PIN).expect("the new primary's words");
    assert_eq!(name(d.restore()), Some("E_VAULT_PARTY_KEY"), "a bare private key has no way in");
}
