use miknah_seal::envelope::{self as env, Doc, Expect, Ident, Owner};

fn d() -> [u8; 32] {
    std::array::from_fn(|i| i as u8)
}

fn nonce() -> [u8; env::NONCE] {
    std::array::from_fn(|i| 0x40 + i as u8)
}

const HOME: &str = "0123456789abcdef0123456789abcdef";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    parts.iter().for_each(|p| h.update(p));
    h.finalize().to_vec()
}

fn written_apart(tag: &str, owner: &str, logical: &str, plain: &[u8]) -> (Vec<u8>, Vec<u8>) {
    use chacha20poly1305::aead::{Aead, KeyInit, Payload};
    use hmac::Mac;
    let mut place_key = [0u8; 32];
    hkdf::Hkdf::<sha2::Sha256>::new(None, &d()).expand(b"miknah-local/place-key", &mut place_key).expect("32 bytes");
    let mut mac = <hmac::Hmac<sha2::Sha256> as hmac::Mac>::new_from_slice(&place_key).expect("a key");
    mac.update(&[b"miknah-local/place\0", logical.as_bytes()].concat());
    let digest = [&sha256(&[b"miknah-local/owner\0", owner.as_bytes()])[..8], &mac.finalize().into_bytes()[..8]].concat();
    let head = [b"miknah-local/2\n\x02", &[tag.len() as u8][..], tag.as_bytes(), &[0, 1], &digest, &nonce()].concat();
    let framed: Vec<u8> = [owner, logical].iter().flat_map(|s| [&(s.len() as u16).to_be_bytes()[..], s.as_bytes()].concat()).chain(plain.iter().copied()).collect();
    let sealed = chacha20poly1305::XChaCha20Poly1305::new(&d().into()).encrypt(&nonce().into(), Payload { msg: &framed, aad: &head }).expect("sealed");
    (digest, [head, sealed].concat())
}

struct Vector {
    id: Ident,
    tag: &'static str,
    owner: &'static str,
    plain: &'static [u8],
}

fn vectors() -> Vec<Vector> {
    let home = || Owner::Home(HOME.into());
    vec![
        Vector { id: Ident { owner: Owner::Machine, doc: Doc::GlobalSettings, logical: "settings.json".into() }, tag: "miknah/local/global-settings", owner: "machine", plain: br#"{"language":"zh"}"# },
        Vector { id: Ident { owner: home(), doc: Doc::Candidates, logical: "candidates.json".into() }, tag: "miknah/local/candidates", owner: "home:0123456789abcdef0123456789abcdef", plain: br#"{"entries":[]}"# },
        Vector { id: Ident { owner: home(), doc: Doc::Template, logical: "templates/p1/record.template".into() }, tag: "miknah/local/template", owner: "home:0123456789abcdef0123456789abcdef", plain: br#"{"id":"p1"}"# },
    ]
}

#[test]
fn the_vectors_are_the_envelopes_this_version_writes_and_reads() {
    for Vector { id, tag, owner, plain } in vectors() {
        let (digest, envelope) = written_apart(tag, owner, &id.logical, plain);
        let got = env::envelope(&d(), &id, &nonce(), plain).expect("sealed");
        assert_eq!(hex(&id.digest_keyed(&d())), hex(&digest), "{tag}");
        assert_eq!(hex(&got), hex(&envelope), "{tag}");
        let ex = Expect { owner: Some(id.owner.clone()), doc: id.doc, rel: None };
        assert_eq!(env::unseal(&d(), &ex, &got, "t", None).expect("opens"), plain);
    }
}

fn why(bytes: &[u8], ex: &Expect, key: &[u8; 32]) -> String {
    let t = env::unseal(key, ex, bytes, "t", None).expect_err("refused");
    t.tail.split(' ').next().unwrap_or_default().to_string()
}

fn global() -> (Ident, Vec<u8>, Expect) {
    let id = Ident { owner: Owner::Machine, doc: Doc::GlobalSettings, logical: "settings.json".into() };
    let bytes = env::envelope(&d(), &id, &nonce(), br#"{"language":"zh"}"#).expect("sealed");
    let ex = Expect { owner: Some(Owner::Machine), doc: Doc::GlobalSettings, rel: None };
    (id, bytes, ex)
}

#[test]
fn an_earlier_envelope_is_refused_whole_as_not_sealed() {
    let (_, bytes, ex) = global();
    let mut first = env::MAGIC.to_vec();
    first.extend_from_slice(&bytes[env::MAGIC_V2.len()..]);
    assert_eq!(why(&first, &ex, &d()), "not-sealed");
    let mut unkeyed = bytes.clone();
    unkeyed[env::MAGIC_V2.len()] = 1;
    assert_eq!(why(&unkeyed, &ex, &d()), "not-sealed");
    assert_eq!(why(br#"{"language":"zh"}"#, &ex, &d()), "not-sealed");
    let mut later = bytes;
    later[env::MAGIC_V2.len()] = env::ALG_KEYED + 1;
    assert_eq!(why(&later, &ex, &d()), "newer-version");
}

#[test]
fn each_way_a_file_does_not_read_has_its_reason() {
    let (_, bytes, ex) = global();
    assert_eq!(why(&bytes[..env::MAGIC_V2.len() + 5], &ex, &d()), "truncated", "the head cut short");
    assert_eq!(why(&bytes, &Expect { doc: Doc::Candidates, ..ex.clone() }, &d()), "other-kind");
    let home = Expect { owner: Some(Owner::Home(HOME.into())), ..ex.clone() };
    assert_eq!(why(&bytes, &home, &d()), "swapped");
    let other: [u8; 32] = std::array::from_fn(|i| 0x80 + i as u8);
    assert_eq!(why(&bytes, &ex, &other), "unopenable", "another key does not open it");
    let mut altered = bytes.clone();
    let last = altered.len() - 1;
    altered[last] ^= 1;
    assert_eq!(why(&altered, &ex, &d()), "unopenable");
}
