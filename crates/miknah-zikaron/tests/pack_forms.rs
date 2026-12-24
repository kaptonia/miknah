use miknah_zikaron::{index, pack, seam};
use std::path::Path;

fn fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name).display().to_string()
}

fn row(path: &str, sealed: bool) -> index::Kit {
    index::Kit { id: "0x760a".into(), created: 1, root: "0x00".into(), contents: vec![], note_md: String::new(), path: path.into(), link: String::new(), sealed }
}

fn items(path: &str) -> Vec<String> {
    pack::items(&row(path, false), seam::MEDIA_DEFAULT).expect("the kit reads").iter().map(|f| format!("{} {} {} {}", f.name(), f.sha256(), f.bytes(), f.media_type())).collect()
}

#[test]
fn a_package_in_one_file_gives_the_same_items_as_the_folder() {
    let one = items(&fixture("zikaron-0.1.4-kit.zkit"));
    let folder = items(&fixture("zikaron-0.1.4-kit"));
    assert_eq!(one, folder, "one file and folder: the same items");
    assert_eq!(one.len(), 6, "manifest, two entries, three files: {one:#?}");
    assert!(one.iter().all(|i| i.starts_with(seam::kit_prefix())), "{one:#?}");
    assert!(one.iter().any(|i| i.starts_with(&format!("{}files/notes/delivery.txt ", seam::kit_prefix()))), "the nested original by its path in the kit");
}

#[test]
fn a_row_sealed_to_one_key_is_refused_by_name() {
    let e = pack::items(&row(&fixture("zikaron-0.1.4-kit.zkit"), true), seam::MEDIA_DEFAULT).expect_err("sealed refused");
    assert_eq!(e.name(), "E_ZK_PACK");
    assert!(e.detail().contains(seam::F_ONE_TIME) && e.detail().contains("只有收件人打得开"), "{}", e.detail());
}

#[test]
fn a_file_that_is_not_one_package_is_refused_and_leaves_nothing() {
    let w = std::env::temp_dir().join(format!("miknah-zk-forms-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&w);
    std::fs::create_dir_all(&w).expect("scratch");
    let raw = std::fs::read(fixture("zikaron-0.1.4-kit.zkit")).expect("the fixture");
    let cut = w.join("cut.zkit");
    std::fs::write(&cut, &raw[..raw.len() / 2]).expect("cut");
    let climbs = w.join("climbs.zkit");
    let outside = format!("miknah-zk-outside-{}", std::process::id());
    std::fs::write(&climbs, format!("zikaron-kit-file/1\nmanifest.json\n2\n{{}}\n../../{outside}\n1\nx\n")).expect("climbs");
    let other = w.join("other.bin");
    std::fs::write(&other, b"PK\x03\x04 not a package").expect("other");
    for (p, code) in [(&cut, "E_FILE_TRUNCATED"), (&climbs, "E_FILE_PATH")] {
        let e = pack::items(&row(&p.display().to_string(), false), seam::MEDIA_DEFAULT).expect_err("refused");
        assert_eq!(e.name(), "E_ZK_PACK");
        assert!(e.detail().contains(code), "{code}: {}", e.detail());
    }
    assert!(!std::env::temp_dir().join(&outside).exists(), "nothing written outside");
    assert_eq!(pack::items(&row(&other.display().to_string(), false), seam::MEDIA_DEFAULT).expect_err("not a folder").name(), "E_ZK_PACK");
    let _ = std::fs::remove_dir_all(&w);
}

#[test]
fn the_folder_one_file_is_opened_into_is_the_persons_alone_and_goes_with_it() {
    let t = pack::tree(&fixture("zikaron-0.1.4-kit.zkit")).expect("opened");
    let room = t.root().parent().expect("a folder of its own").to_path_buf();
    assert!(room.file_name().is_some_and(|n| n.to_string_lossy().starts_with(pack::UNPACK_HEAD)));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&room).expect("there").permissions().mode() & 0o777, 0o700, "victim: one whose private kit any other user of the machine reads while it is being listed");
    }
    drop(t);
    assert!(!room.exists(), "nothing of the kit is left in the temporary folder");
}
