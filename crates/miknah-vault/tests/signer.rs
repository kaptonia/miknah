mod common;
use common::*;

use miknah_chain::send::PlainSigner;
use miknah_store::vault::Seat;
use miknah_terms::sig::{verify, Answer};
use miknah_vault::accounts;
use miknah_vault::sign::{Purpose, Signer};
use miknah_vault::testing::PAYING;

#[test]
fn a_paper_is_signed_by_the_key_in_office_of_its_own_seat_and_by_no_other() {
    let (data, s) = home("signer");
    let digest = [0x5au8; 32];
    for (seat, address, role) in [(Seat::Serving, SERVING, "miknah-serving"), (Seat::Paying, PAYING, "miknah-paying")] {
        let sig = Signer::of(&s, seat, address, Purpose::Agree).expect("its own key").agree(&digest).expect("signed");
        assert_eq!(verify(&digest, &sig, address), Ok(Answer::Signed), "the other side's reading of the paper takes the signature for {address}");
        let c = Signer::of(&s, seat, address, Purpose::Consent).expect("its own key").consent(PAYING).expect("signed");
        assert!(c.holds() && c.role == role, "{}", c.role);
        let send = Signer::of(&s, seat, address, Purpose::Send).expect("its own key");
        assert_eq!(send.from().map(|a| miknah_vault::keys::Address(a).hex()).as_deref(), Some(address));
    }
    let refused = |r: Result<Signer, miknah_vault::vfault::Fault>| r.err().map(|e| e.name());
    assert_eq!(refused(Signer::of(&s, Seat::Serving, PAYING, Purpose::Agree)), Some("E_VAULT_NO_IDENTITY"), "victim: one whose paying key signs the terms as the provider");
    assert!(Signer::of(&s, Seat::Serving, "0x00000000000000000000000000000000000000a1", Purpose::Agree).is_err());
    let agree = Signer::of(&s, Seat::Serving, SERVING, Purpose::Agree).expect("its own key");
    assert_eq!(agree.consent(PAYING).err().map(|e| e.name()), Some("E_VAULT_PARTY_KEY"), "a key taken out for one use is not used for another");
    assert!(agree.from().is_none() && agree.seal_at(std::path::Path::new(&data)).is_none(), "nor to send");

    let (next, _) = accounts::next_words(&s, SERVING, &paper()).expect("a next key");
    assert!(Signer::of(&s, Seat::Serving, &next, Purpose::Agree).is_err(), "not in office yet");
    assert!(miknah_vault::kept::expanded(&s, &next, "casepost/1 key").is_err(), "nor does it open letters yet");
    let opened = Signer::post(&s, SERVING).and_then(|x| x.expanded("casepost/1 key")).expect("in office");
    accounts::hand_over(&data, SERVING).expect("handed over");
    assert_eq!(refused(Signer::of(&s, Seat::Serving, SERVING, Purpose::Agree)), Some("E_VAULT_NO_IDENTITY"), "victim: one whose key was given up and still signs contracts");
    let sig = Signer::of(&s, Seat::Serving, &next, Purpose::Agree).expect("the key in office").agree(&digest).expect("signed");
    assert_eq!(verify(&digest, &sig, &next), Ok(Answer::Signed));
    assert_eq!(refused(Signer::post(&s, SERVING)), Some("E_VAULT_NO_IDENTITY"), "a key given up signs no messaging address either");
    assert_eq!(miknah_vault::kept::expanded(&s, SERVING, "casepost/1 key").expect("still on this machine"), opened, "victim: one who changed his key and cannot open what was sealed to the one before");
    let post = Signer::post(&s, &next).expect("the key in office");
    let (one, other) = (post.expanded("casepost/1 key").expect("expanded"), post.expanded("another use").expect("expanded"));
    assert!(one != other && one != post.expanded("casepost/2 key").expect("expanded"), "victim: one whose key for messages opens something else");
    assert_eq!(miknah_vault::kept::expanded(&s, &next, "casepost/1 key").expect("kept while open"), one);
    assert_eq!(post.agree(&digest).err().map(|e| e.name()), Some("E_VAULT_PARTY_KEY"), "taken out for messages, it signs no contract");
    let said = post.text("casepost/1 binding").expect("signed");
    let hash = miknah::cryptox::keccak256(b"\x19Ethereum Signed Message:\n18casepost/1 binding");
    assert_eq!(verify(&hash, &miknah::hexfmt::encode(&said), &next), Ok(Answer::Signed), "a wallet reads the same signature");
    miknah_vault::gate::lock();
    assert!(miknah_vault::kept::expanded(&s, &next, "casepost/1 key").is_err(), "victim: one whose locked machine still opens letters");
    let shut = miknah_vault::session::Session::locked(&data);
    assert_eq!(refused(Signer::of(&shut, Seat::Serving, &next, Purpose::Agree)), Some("E_VAULT_LOCKED"));
}
