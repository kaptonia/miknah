use std::path::Path;

use miknah_link::action::{bind_release, bind_settle, release, settle};
use miknah_link::compose::{pack_bytes, payload_bytes, receipt_bytes, release_bytes, settle_bytes, Site};
use miknah_link::pack::pack;
use miknah_link::payload::payload;
use miknah_link::receipt::receipt;
use miknah_link::token::Token;
use miknah_terms::derive::{Action, Party};
use miknah_terms::token::Token as Terms;
use miknah_terms::u256::U256;

const SERVING: &str = "0x73545eacb4691f7fe918945b4320d95ef0e347f6";
const PAYING: &str = "0xa119d81b0b593715bc834179dd4ab2fd651de602";

fn file(name: &str) -> Vec<u8> {
    std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance/link-corpus").join(name)).expect(name)
}

#[test]
fn each_document_written_from_its_parts_is_the_corpus_file_byte_for_byte() {
    for (p, r) in [("payload/bind_ok_p.json", "receipt/bind_ok_r.json"), ("payload/bind_ok_both_by_call_p.json", "receipt/bind_ok_both_by_call_r.json"), ("payload/bind_ok_pick2_p.json", "receipt/bind_ok_pick2_r.json")] {
        let read = payload(&file(p)).expect(p);
        let again = payload_bytes(&read.document, read.sig.as_deref(), &read.enclosures).expect(p);
        assert_eq!(again, file(p), "{p}; victim: one whose offer the other side's program refuses");
        let taken = receipt(&file(r)).expect(r);
        assert_eq!(receipt_bytes(&read, &taken.paying_key, &taken.paying_fund, taken.pick, &taken.sig).expect(r), file(r));
        let whole = pack(&pack_bytes(&read, &taken).expect("a pack")).expect("read back");
        assert_eq!((whole.bound.contract_id, whole.payload.document), (miknah_link::receipt::bind_receipt(&read, &taken).expect("bound").contract_id, read.document));
    }
    let k = pack(&file("pack/pack_ok.json")).expect("a pack");
    assert_eq!(pack_bytes(&k.payload, &k.receipt).expect("a pack"), file("pack/pack_ok.json"));
    let at = Site::of_pack(&k);
    for (name, key) in [("settle/bsettle_ok_serving.json", SERVING), ("settle/bsettle_ok_paying.json", PAYING), ("settle/bsettle_ok_ends.json", PAYING)] {
        let s = settle(&file(name)).expect(name);
        assert_eq!(settle_bytes(&at, s.by, s.claim, &s.amount, s.expiry, &s.sig, key).expect(name), file(name));
    }
    for (name, key) in [("release/brelease_ok_serving.json", SERVING), ("release/brelease_ok_by_call.json", PAYING)] {
        let r = release(&file(name)).expect(name);
        assert_eq!(release_bytes(&at, r.by, &r.sig, key).expect(name), file(name));
    }
}

#[test]
fn nothing_is_written_that_the_law_would_refuse_when_read() {
    let p = payload(&file("payload/bind_ok_p.json")).expect("an offer");
    let mut short = p.enclosures.clone();
    let last = short.pop().expect("an enclosure");
    assert_eq!(payload_bytes(&p.document, p.sig.as_deref(), &short).expect_err("one file short").token, Token::LinkEnclosures);
    let mut changed = last;
    changed.push(b' ');
    short.push(changed);
    let f = payload_bytes(&p.document, p.sig.as_deref(), &short).expect_err("one byte more in the last file");
    assert_eq!((f.token, f.index), (Token::LinkEnclosure, Some(short.len() - 1)), "victim: one shown an annex the terms do not name");
    assert_eq!(payload_bytes(&p.document, None, &p.enclosures).expect_err("an offer with no slot").token, Token::LinkStage);
    let f = payload_bytes(b"no terms", None, &[]).expect_err("no document");
    assert_eq!((f.token, f.inner.map(|i| i.token)), (Token::LinkDoc, Some(Token::Terms(Terms::TermsBlock))));
    let taken = receipt(&file("receipt/bind_ok_r.json")).expect("a receipt");
    let count = p.terms.candidates.len() as u64;
    assert_eq!(receipt_bytes(&p, &taken.paying_key, &taken.paying_fund, count, &taken.sig).expect_err("a candidate that is not there").token, Token::Terms(Terms::ContractPick));
    let at = Site::of_pack(&pack(&file("pack/pack_ok.json")).expect("a pack"));
    let s = settle(&file("settle/bsettle_ok_serving.json")).expect("a settlement");
    assert_eq!(settle_bytes(&at, s.by, s.claim, &U256::ONE, s.expiry, &s.sig, SERVING).expect_err("another amount than was signed").token, Token::Terms(Terms::SigSigner));
    assert_eq!(release_bytes(&at, Party::Serving, &s.sig, SERVING).expect_err("the signature of another action").token, Token::Terms(Terms::SigSigner));
}

#[test]
fn a_pack_hands_on_the_contract_its_actions_are_signed_under() {
    let k = pack(&file("pack/pack_ok.json")).expect("a pack");
    let s = settle(&file("settle/bsettle_ok_serving.json")).expect("a settlement");
    let digest = k.contract().action_digest(&Action::Settle { claim: s.claim, amount: s.amount, expiry: s.expiry }).expect("in range");
    assert_eq!(bind_settle(&k, &s, SERVING).expect("bound").digest, digest);
    let mut elsewhere = release(&file("release/brelease_ok_serving.json")).expect("a release");
    elsewhere.chain_id += 1;
    assert_eq!(bind_release(&k, &elsewhere, SERVING).expect_err("another chain").token, Token::BindInstance, "victim: one who releases the wrong contract");
}
