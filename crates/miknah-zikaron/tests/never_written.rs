use miknah_zikaron::{origins, pack, seam, survey};
use std::path::{Path, PathBuf};

const SUBJECT: &[u8] = br#"{"chainId":10,"codeHash":"0x8d0090e4b9a1513a6921862989c06c616ad7936e6f9bf06ae67e4fca4d5a623d","contract":"0x00000000000000000000000000000000000000b2","id":"0x1111111111111111111111111111111111111111111111111111111111111111","kind":"evm"}"#;

fn subject() -> miknah_galeed::Value {
    miknah_galeed::canon::read_open(SUBJECT).expect("a subject")
}

struct Room(PathBuf);

impl Drop for Room {
    fn drop(&mut self) {
        open_again(&self.0);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn room(tag: &str) -> Room {
    let d = std::env::temp_dir().join(format!("miknah-zk-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    Room(d)
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for e in std::fs::read_dir(from).expect("the fixture").flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() { copy(&a, &b) } else { std::fs::write(&b, std::fs::read(&a).expect("read")).expect("written") }
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    out.push(dir.to_path_buf());
    let mut inside: Vec<PathBuf> = std::fs::read_dir(dir).expect("listed").flatten().map(|e| e.path()).collect();
    inside.sort();
    for p in inside {
        if p.is_dir() { walk(&p, out) } else { out.push(p) }
    }
}

type Seen = Vec<(PathBuf, std::time::SystemTime, Vec<u8>)>;

fn seen(dir: &Path) -> Seen {
    let mut all = Vec::new();
    walk(dir, &mut all);
    all.into_iter()
        .map(|p| {
            let at = std::fs::metadata(&p).expect("there").modified().expect("a time");
            let bytes = if p.is_dir() { Vec::new() } else { std::fs::read(&p).expect("read") };
            (p, at, bytes)
        })
        .collect()
}

#[cfg(unix)]
fn close(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut all = Vec::new();
    walk(dir, &mut all);
    for p in all.iter().rev() {
        let mode = if p.is_dir() { 0o555 } else { 0o444 };
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).expect("closed to writing");
    }
}

fn open_again(dir: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o755));
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                open_again(&e.path());
            }
        }
    }
    let _ = dir;
}

fn machine(base: &Path) -> (PathBuf, PathBuf) {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let m = PathBuf::from(seam::default_dir(&base.to_string_lossy()));
    let kits = m.join("kits");
    copy(&fixtures.join("zikaron-0.1.4-kit"), &kits.join("whole"));
    std::fs::write(kits.join("one.zkit"), std::fs::read(fixtures.join("zikaron-0.1.4-kit.zkit")).expect("the fixture")).expect("one file");
    let row = |id: &str, at: &Path| serde(id, &at.to_string_lossy());
    std::fs::write(kits.join("index.json"), format!("{{\"form\":\"{}\",\"kits\":[{},{}]}}", seam::form(), row("whole", &kits.join("whole")), row("one", &kits.join("one.zkit")))).expect("index");
    (m, kits)
}

fn serde(id: &str, at: &str) -> String {
    let at = at.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{{\"id\":\"{id}\",\"created\":1,\"root\":\"0x00\",\"contents\":[],\"note_md\":\"\",\"link\":\"\",\"path\":\"{at}\"}}")
}

#[test]
fn reading_a_machines_kits_leaves_every_byte_time_and_name_as_it_was() {
    let r = room("untouched");
    let (m, _) = machine(&r.0);
    #[cfg(unix)]
    close(&m);
    let before = seen(&m);
    let s = survey(&r.0.to_string_lossy(), None).expect("connected");
    assert_eq!(s.kits.len(), 2);
    for k in &s.kits {
        let got = pack::gathered(Some(k), None, seam::MEDIA_DEFAULT).expect("a folder closed to writing still reads");
        assert_eq!(got.from_kit, 6);
        let (_, sheet, _) = pack::manifest(subject(), "0x00000000000000000000000000000000000000a1", got.files, None).expect("a manifest");
        assert_eq!(origins::held(&got.origins, &sheet).expect("every original found").files().len(), 6);
    }
    assert_eq!(seen(&m), before, "victim: one whose ZIKARON folder is changed by a product that only reads it");
}

#[test]
fn nothing_in_this_crate_can_write_outside_the_folder_it_opens_a_kit_into() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut all = Vec::new();
    walk(&src, &mut all);
    let banned = ["fs::write", "File::create", "OpenOptions", "remove_file", "fs::rename", "set_permissions", "create_dir_all", "atomic::write", "hard_link", "fs::copy", "Command::new"];
    for p in all.iter().filter(|p| p.is_file()) {
        let text = std::fs::read_to_string(p).expect("source");
        let shipped = text.split("#[cfg(test)]").next().unwrap_or_default();
        for b in banned {
            assert!(!shipped.contains(b), "{}: {b}", p.display());
        }
        let deletes = shipped.matches("remove_dir_all").count();
        assert_eq!(deletes, usize::from(p.ends_with("pack.rs")), "{}: only the folder a kit was opened into is removed", p.display());
    }
}

#[test]
fn a_kit_is_listed_whole_and_a_loose_file_renamed_in_the_manifest_is_found_again_by_its_own_name() {
    let r = room("names");
    let (_, kits) = machine(&r.0);
    std::fs::write(kits.join("whole/files/twin.txt"), b"the same words").expect("a twin");
    std::fs::write(kits.join("whole/files/twin-2.txt"), b"the same words").expect("a twin");
    let loose = r.0.join("loose");
    std::fs::create_dir_all(&loose).expect("a folder");
    std::fs::write(loose.join("manifest.json"), b"{\"of\":\"somebody else\"}").expect("a name the dossier keeps");
    std::fs::write(loose.join("photo.png"), b"p").expect("written");
    std::fs::write(loose.join("photo-again.png"), b"p").expect("written");
    let s = survey(&r.0.to_string_lossy(), None).expect("connected");
    let kit = s.kits.iter().find(|k| k.id == "whole").expect("the folder kit");
    let got = pack::gathered(Some(kit), Some(&loose), seam::MEDIA_DEFAULT).expect("gathered");
    assert_eq!((got.from_kit, got.files.len()), (8, 10), "victim: a judge whose kit no longer adds up because two equal files in it were folded into one");
    assert_eq!(got.already.len(), 1, "the same loose file twice is said, not listed twice");
    assert_eq!(got.origins.was_of("manifest-2.json"), Some("manifest.json"));
    let (_, sheet, _) = pack::manifest(subject(), "0x00000000000000000000000000000000000000a1", got.files, None).expect("a manifest");
    let kept = miknah_literals::json::write(&got.origins.face());
    let back = origins::Origins::read(&miknah_literals::json::read(&kept).expect("json")).expect("reads back");
    assert_eq!(back, got.origins, "what was kept says where each original is");
    let held = origins::held(&back, &sheet).expect("victim: one whose dossier cannot be sent because a renamed file is looked for by its new name");
    assert_eq!(held.files().iter().find(|f| f.0 == "manifest-2.json").map(|f| f.2.as_slice()), Some(&b"{\"of\":\"somebody else\"}"[..]));
    std::fs::write(loose.join("photo-again.png"), b"q").expect("changed");
    std::fs::write(loose.join("photo.png"), b"q").expect("changed");
    assert_eq!(origins::held(&back, &sheet).expect_err("changed").0, origins::CHANGED);
    assert_eq!(origins::held(&back, b"not a manifest").expect_err("no manifest").0, origins::UNLISTED);
}

#[cfg(unix)]
#[test]
fn a_kit_with_a_link_in_it_is_refused_and_a_loose_link_is_named() {
    let r = room("links");
    let (_, kits) = machine(&r.0);
    std::fs::write(r.0.join("private.txt"), b"mine").expect("a private file");
    std::os::unix::fs::symlink(r.0.join("private.txt"), kits.join("whole/files/link.txt")).expect("a link");
    let s = survey(&r.0.to_string_lossy(), None).expect("connected");
    let kit = s.kits.iter().find(|k| k.id == "whole").expect("the folder kit");
    let e = pack::gathered(Some(kit), None, seam::MEDIA_DEFAULT).expect_err("a kit that is not whole");
    assert_eq!(e.name(), "E_ZK_PACK");
    assert!(e.detail().contains("files/link.txt"), "{}", e.detail());
    let loose = r.0.join("loose");
    std::fs::create_dir_all(&loose).expect("a folder");
    std::fs::write(loose.join("a.txt"), b"a").expect("written");
    std::os::unix::fs::symlink(r.0.join("private.txt"), loose.join("link.txt")).expect("a link");
    let got = pack::gathered(None, Some(&loose), seam::MEDIA_DEFAULT).expect("gathered");
    assert_eq!((got.files.len(), got.links), (1, vec!["link.txt".to_string()]));
}
