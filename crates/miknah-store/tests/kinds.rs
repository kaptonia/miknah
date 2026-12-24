use miknah_store::record::{self, Kind, Part, Record};
use miknah_store::seam::{Box_, NameKind};
use miknah_store::{annex, consents, floor, parts, seam};

const TABLE: [(Kind, &str, &str, Box_); 14] = [
    (Kind::Template, "template", "template", Box_::Templates),
    (Kind::Annex, "annex", "annex", Box_::Annexes),
    (Kind::Draft, "draft", "draft", Box_::Templates),
    (Kind::Offer, "offer", "offer", Box_::Templates),
    (Kind::OfferReceived, "offer-received", "received", Box_::Templates),
    (Kind::Contract, "contract", "contract", Box_::Packs),
    (Kind::Label, "label", "label", Box_::Contracts),
    (Kind::Amendment, "amendment", "amendment", Box_::Contracts),
    (Kind::Claim, "claim", "claim", Box_::Contracts),
    (Kind::Proposal, "proposal", "proposal", Box_::Contracts),
    (Kind::TxReceipt, "tx-receipt", "tx", Box_::Contracts),
    (Kind::NoticeRead, "notice-read", "read", Box_::Contracts),
    (Kind::CasePost, "case-post", "post", Box_::Cases),
    (Kind::EvidenceOutbox, "evidence-outbox", "outbox", Box_::Contracts),
];

#[test]
fn the_fourteen_records_each_have_their_word_and_place() {
    assert_eq!(Kind::ALL, TABLE.map(|(k, ..)| k));
    for (kind, word, on_disk, home) in TABLE {
        assert_eq!((kind.word(), kind.on_disk(), kind.home()), (word, on_disk, home));
        assert_eq!(Kind::from_word(word), Some(kind));
    }
    assert_eq!(Kind::need("order").unwrap_err().name(), "E_STORE_KIND", "a word outside the set is refused, never taken for a near one");
}

#[test]
fn the_seven_name_kinds_are_told_by_name() {
    let table = [
        (NameKind::Identity, "miknah/name/identity"),
        (NameKind::Box(Box_::Templates), "miknah/name/templates"),
        (NameKind::Box(Box_::Annexes), "miknah/name/annexes"),
        (NameKind::Box(Box_::Contracts), "miknah/name/contracts"),
        (NameKind::Box(Box_::Cases), "miknah/name/cases"),
        (NameKind::Box(Box_::Packs), "miknah/name/packs"),
        (NameKind::Staging, "miknah/name/staging"),
    ];
    for (kind, tag) in table {
        assert_eq!(kind.tag(), tag);
        assert_eq!(NameKind::of_tag(tag), Some(kind));
    }
}

#[test]
fn a_record_written_is_the_record_read_and_a_strange_kind_is_refused() {
    let r = Record {
        id: seam::contract_id(10, "0x00000000000000000000000000000000000000C1").unwrap(),
        kind: Kind::Contract,
        created: 1,
        updated: 2,
        writer: "w".into(),
        fields: vec![("名".into(), "软件维护".into())],
        salt: "ab".repeat(16),
        parts: vec![Part::of(parts::PACK, b"the pack!")],
    };
    assert_eq!(r.id, "10-00000000000000000000000000000000000000c1", "one contract, one record, whichever way its address was typed");
    assert_eq!(Record::open(&r.seal()).unwrap(), r);
    let strange = String::from_utf8(r.seal()).unwrap().replace("\"kind\":\"contract\"", "\"kind\":\"contracts\"");
    assert_eq!(Record::open(strange.as_bytes()).unwrap_err().name(), "E_STORE_KIND");
    let n = std::num::NonZeroU32::MIN;
    assert_eq!((parts::evidence_list(n), parts::evidence_item(n, 0)), ("evidence-1.json".into(), "evidence-1-0".into()));
}

#[test]
fn one_attachment_is_one_record_named_by_its_bytes() {
    let (a, b) = (annex::record(b"abc", &"0".repeat(32), 1, "w"), annex::record(b"abc", &"1".repeat(32), 9, "another"));
    assert_eq!(a.id, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(a.id, b.id, "the same file added twice is kept once");
    let back = Record::open(&a.seal()).unwrap();
    assert_eq!(back.parts, vec![Part::of("bytes", b"abc")]);
    let (on_disk, elsewhere) = (back.file_of(&back.parts[0]), b.file_of(&b.parts[0]));
    assert_eq!(record::part_of_file(&on_disk), Some(("bytes", "annex")));
    assert!(on_disk != elsewhere && !on_disk.contains(&a.id[..16]), "victim: one whose disk tells a holder of the same file that it is here: {on_disk}");
    annex::same(&a.id, b"abc").unwrap();
    assert_eq!(annex::same(&a.id, b"abd").unwrap_err().name(), "E_STORE_FORM", "victim: one who sends on an attachment altered on disk");
}

#[test]
fn a_consent_is_told_by_its_chain_and_digest() {
    let digest = format!("0x{}", "ab".repeat(32));
    let row = |chain, own| consents::Consent { chain, digest: digest.clone(), at: 5, own, document: Some((Kind::Offer, "o-1".into())), acknowledged: false };
    let mut c = consents::Consents::default();
    c.put(row(1, true));
    c.put(row(10, false));
    c.put(row(1, true));
    let back = consents::Consents::open(&c.seal()).unwrap();
    assert_eq!(back.rows.len(), 2);
    assert!(back.find(1, &digest).unwrap().own && !back.find(10, &digest).unwrap().own, "victim: one whose key was used on another chain and is told the consent there was their own");
    assert!(back.find(8453, &digest).is_none());
    let bad = String::from_utf8(c.seal()).unwrap().replace(&digest, "0xab");
    assert_eq!(consents::Consents::open(bad.as_bytes()).unwrap_err().name(), "E_STORE_FORM");
}

#[test]
fn a_read_floor_is_one_line_a_chain_and_the_newer_takes_its_place() {
    let row = |chain, block, at| floor::Row { chain, block, node: "http://127.0.0.1:1".into(), at };
    let mut f = floor::Floors::default();
    f.put(row(1, 51, 100));
    f.put(row(10, 7, 100));
    f.put(row(1, 60, 200));
    let back = floor::Floors::open(&f.seal()).unwrap();
    assert_eq!(back.rows, vec![row(1, 60, 200), row(10, 7, 100)]);
}
