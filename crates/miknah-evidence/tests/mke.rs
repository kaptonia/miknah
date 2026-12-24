use std::path::{Path, PathBuf};
use std::process::Command;

const PARTY: &str = "0x00000000000000000000000000000000000000a1";
const SUBJECT: &str = r#"{"chainId":10,"codeHash":"0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d","contract":"0x00000000000000000000000000000000000000b2","id":"0x1111111111111111111111111111111111111111111111111111111111111111","kind":"evm"}"#;

struct Folder(PathBuf);

impl Folder {
    fn of(tag: &str, files: &[(&str, &str)]) -> Folder {
        let at = std::env::temp_dir().join(format!("miknah-mke-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        std::fs::create_dir_all(at.join("in")).expect("a folder");
        std::fs::write(at.join("subject.json"), SUBJECT).expect("a subject");
        for (name, body) in files {
            std::fs::write(at.join("in").join(name), body).expect(name);
        }
        Folder(at)
    }

    fn listing(&self) -> (Option<i32>, String) {
        mke(&["listing", &path(&self.0.join("in")), &path(&self.0.join("subject.json")), PARTY, "text/plain"])
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn path(p: &Path) -> String {
    p.display().to_string()
}

fn mke(args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_mke")).args(args).output().expect("mke starts");
    (out.status.code(), String::from_utf8(out.stdout).expect("text"))
}

fn cell<'a>(said: &'a str, key: &str) -> &'a str {
    said.split(&format!("\"{key}\":\"")).nth(1).and_then(|r| r.split('"').next()).unwrap_or_else(|| panic!("no {key}: {said}"))
}

#[test]
fn one_group_of_files_makes_one_manifest_whatever_order_they_were_written_in() {
    let files = [("manifest.json", "{}"), ("photo.png", "one"), ("b.txt", "same"), ("a.txt", "same")];
    let mut turned = files;
    turned.reverse();
    let (first, second) = (Folder::of("first", &files), Folder::of("second", &turned));
    let (code, said) = first.listing();
    assert_eq!((code, &said), (Some(0), &second.listing().1), "victim: a party whose second listing does not match the hash on the chain");
    assert!(said.contains(r#""already":[{"name":"a.txt","was":"b.txt"}],"files":[{"name":"a.txt","was":"a.txt"},{"name":"manifest-2.json","was":"manifest.json"},{"name":"photo.png","was":"photo.png"}]"#), "{said}");
    let sheet = miknah_galeed::hexform::decode_form(cell(&said, "sheet"));
    let at = first.0.join("sheet.json");
    std::fs::write(&at, &sheet).expect("the manifest");
    assert_eq!(mke(&["check", &path(&at)]), (Some(0), format!("{{\"manifest\":\"{}\",\"ok\":true}}", cell(&said, "manifest"))));
    let text = String::from_utf8(sheet).expect("text");
    assert!(text.contains(r#""bytes":4,"mediaType":"text/plain","name":"a.txt","sha256":"0x0967115f2813a3541eaef77de9d9d5773f1c0c04314b0bbfe4ff3b3b1c55b5d5""#), "{text}");
    std::fs::write(&at, text.replacen("\"bytes\":4", "\"bytes\":\"4\"", 1)).expect("changed");
    assert_eq!(mke(&["check", &path(&at)]), (Some(0), r#"{"index":0,"ok":false,"token":"E_FILE_BYTES"}"#.into()));
}

#[test]
fn a_name_the_manifest_cannot_carry_refuses_the_folder_and_says_nothing_of_a_manifest() {
    for name in ["聊天记录.txt", "day 1.txt"] {
        assert_eq!(Folder::of("name", &[(name, "x")]).listing(), (Some(2), String::new()), "{name}");
    }
    assert_eq!(mke(&["recipient-check", "age1qyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqszqgpqyqs3290gq"]), (Some(0), r#"{"ok":false,"token":"E_RECIPIENT"}"#.into()), "a key that X25519 alone keeps");
}

fn entry(k: &galeed::cryptox::Privkey, seq: u64, prev: Option<&str>, kind: &str, body: serde_json::Value) -> Vec<u8> {
    use galeed::{hexform, json};
    let mut m = serde_json::json!({ "body": body, "entryType": kind, "judge": hexform::encode(&k.address()), "prev": prev, "seq": seq, "spec": galeed::LAW });
    let bytes = |m: &serde_json::Value| json::canonical(&json::parse(m.to_string().as_bytes()).expect("json")).expect("canonical");
    let signed = galeed::sign::sign_as(k, &bytes(&m), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
    m["sig"] = hexform::encode(&signed.sig).into();
    bytes(&m)
}

fn judges_entries(recipient: &str) -> String {
    use galeed::cryptox::{sha256, Privkey};
    use galeed::hexform::encode;
    use serde_json::json;
    let k = Privkey::from_bytes(&sha256(b"miknah-mke-test/judge")).expect("a key");
    let judge = encode(&k.address());
    let id = |b: &[u8]| encode(&sha256(b));
    let first = entry(&k, 0, None, "genesis", json!({ "statement_md": "" }));
    let bound = entry(&k, 1, Some(&id(&first)), "keybinding", json!({ "effective": 1, "recipient": recipient }));
    let row = |n: u64, b: &[u8]| json!({ "chainId": 1, "blockNumber": n, "blockTimestamp": n, "tx": format!("0x{n:064x}"), "sender": judge, "hash": id(b), "verdict": "counted", "entry": encode(b) });
    json!({ "root": judge, "anchors": [row(1, &first), row(2, &bound)], "basis": { "chains": [{ "chainId": 1, "fromBlock": 0, "toBlock": 100, "registries": [], "senders": [judge] }] } }).to_string()
}

#[test]
fn a_file_is_sealed_to_the_key_the_judge_published_and_only_that_key_opens_it() {
    let own = galeed::cryptox::AgeIdentity::generate();
    let f = Folder::of("seal", &[("report.txt", "plain findings")]);
    let (audit, plain, out) = (f.0.join("audit.json"), path(&f.0.join("in/report.txt")), f.0.join("sealed.age"));
    std::fs::write(&audit, judges_entries(&own.recipient())).expect("the judge's entries");
    let (code, said) = mke(&["seal", &path(&audit), &plain, "report.txt", "text/plain", &path(&out)]);
    assert_eq!((code, cell(&said, "recipient")), (Some(0), own.recipient().as_str()), "{said}");
    let sealed = std::fs::read(&out).expect("written");
    assert_eq!(cell(&said, "sha256"), galeed::hexform::encode(&galeed::cryptox::sha256(&sealed)));
    assert!(!sealed.windows(14).any(|w| w == b"plain findings"), "victim: one whose evidence goes out unsealed");
    assert_eq!(galeed::cryptox::age_decrypt(&own, &sealed).as_deref(), Some(&b"plain findings"[..]));
    assert_eq!(mke(&["seal", &path(&audit), &plain, "report.txt", "text/plain", &path(&out)]).0, Some(2), "nothing is written over");
    std::fs::write(&audit, judges_entries("age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p")).expect("an older key");
    let (code, said) = mke(&["seal", &path(&audit), &plain, "report.txt", "text/plain", &path(&f.0.join("none"))]);
    assert_eq!((code, cell(&said, "token")), (Some(0), "E_RECIPIENT"), "{said}");
    assert!(!f.0.join("none").exists());
}
