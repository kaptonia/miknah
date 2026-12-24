use miknah_seal::envelope::Doc;
use miknah_seal::names::{Logical, NameKey};

const HOUSE: [(Doc, &str); 20] = [
    (Doc::GlobalSettings, "miknah/local/global-settings"),
    (Doc::IdentitySettings, "miknah/local/identity-settings"),
    (Doc::Template, "miknah/local/template"),
    (Doc::Annex, "miknah/local/annex"),
    (Doc::Draft, "miknah/local/draft"),
    (Doc::Offer, "miknah/local/offer"),
    (Doc::OfferReceived, "miknah/local/offer-received"),
    (Doc::Contract, "miknah/local/contract"),
    (Doc::Label, "miknah/local/label"),
    (Doc::Amendment, "miknah/local/amendment"),
    (Doc::Claim, "miknah/local/claim"),
    (Doc::Consent, "miknah/local/consent"),
    (Doc::Proposal, "miknah/local/proposal"),
    (Doc::ReadFloor, "miknah/local/read-floor"),
    (Doc::TxReceipt, "miknah/local/tx-receipt"),
    (Doc::NoticeRead, "miknah/local/notice-read"),
    (Doc::Candidates, "miknah/local/candidates"),
    (Doc::Reading, "miknah/local/reading"),
    (Doc::CasePost, "miknah/local/case-post"),
    (Doc::EvidenceOutbox, "miknah/local/evidence-outbox"),
];

const CARRIED: [(Doc, &str); 8] = [
    (Doc::Registry, "registry"),
    (Doc::Checked, "checked"),
    (Doc::Settings, "settings"),
    (Doc::Machine, "machine"),
    (Doc::MachineSealed, "machine-sealed"),
    (Doc::Plan, "plan"),
    (Doc::HomeLabel, "home-label"),
    (Doc::BackupIndex, "backup-index"),
];

#[test]
fn each_kind_is_sealed_under_its_own_name() {
    for (doc, tag) in HOUSE.into_iter().chain(CARRIED) {
        assert_eq!(doc.tag(), tag, "victim: one whose contract is sealed under the name of an attachment and cannot be read once the name is put right");
        assert_eq!(Doc::from_tag(tag), Some(doc));
        assert_eq!(doc.version(), 1);
    }
    assert_eq!(Doc::ALL.len(), HOUSE.len() + CARRIED.len());
    assert_eq!(HOUSE.map(|(_, t)| t), miknah_literals::literals::LOCAL_DATA_KINDS);
}

fn named_apart(tag: &str, id: &str) -> String {
    use hmac::Mac;
    let mut m = <hmac::Hmac<sha2::Sha256> as hmac::Mac>::new_from_slice(&[7; 32]).expect("a key");
    m.update(&[tag.as_bytes(), b"\0", id.as_bytes()].concat());
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn each_folder_name_is_drawn_from_its_own_kind_and_shows_no_id() {
    let id = "10-00000000000000000000000000000000000000c1";
    let drawn = [
        ("miknah/name/templates", Logical::Templates(id)),
        ("miknah/name/annexes", Logical::Annexes(id)),
        ("miknah/name/contracts", Logical::Contracts(id)),
        ("miknah/name/cases", Logical::Cases(id)),
        ("miknah/name/packs", Logical::Packs(id)),
        ("miknah/name/staging", Logical::Staging(id)),
    ];
    let key = NameKey::new([7; 32]);
    for (tag, logical) in drawn {
        assert_eq!(key.name(logical), named_apart(tag, id), "{tag}");
        assert!(!key.name(logical).contains(&id[id.len() - 8..]), "{tag}");
    }
}
