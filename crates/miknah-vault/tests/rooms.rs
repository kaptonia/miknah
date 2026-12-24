mod common;
use common::*;

use miknah_store::record::Kind;
use miknah_vault::fault::Known;
use miknah_vault::testing::PAYING;
use miknah_vault::{rooms, store};

#[test]
fn a_seats_folder_is_moved_whole_changed_to_a_new_one_and_never_to_anothers() {
    let (data, s) = home("rooms");
    let around = std::path::Path::new(&data).parent().expect("around").to_path_buf();
    let to = |n: &str| around.join(n).display().to_string();
    let first = store::home_at(&data, SERVING).expect("read").expect("its folder");
    let m = rooms::measure(&s, SERVING).expect("measured");
    assert!(m.bytes > 0 && m.records >= 1 && m.items >= 1, "{m:?}");

    let moved = rooms::migrate(&s, SERVING, &to("moved")).expect("moved");
    assert_eq!(store::home_at(&data, SERVING).expect("read"), Some(moved.clone()), "the seat points at the new folder");
    let dir = miknah_vault::records::record_dir(SERVING, Kind::Template.home(), ID).expect("its folder");
    assert!(dir.starts_with(&moved) && dir.is_dir(), "{}", dir.display());
    reads_back(&data);

    let others = store::home_at(&data, PAYING).expect("read").expect("the other seat's");
    for (at, why) in [(others.display().to_string(), "another seat's folder"), (to("data"), "the machine's own folder")] {
        assert!(rooms::change(&s, SERVING, &at).is_err(), "{why}: victim: one whose two seats write over each other");
        assert!(rooms::migrate(&s, SERVING, &at).is_err(), "{why}");
        assert_eq!(store::home_at(&data, SERVING).expect("read"), Some(moved.clone()), "{why}: refused and left where it was");
    }
    std::fs::create_dir_all(to("full")).expect("a folder");
    std::fs::write(around.join("full/photo.jpg"), b"mine").expect("a file of one's own");
    let e = rooms::change(&s, SERVING, &to("full")).err().expect("a folder with other things in it");
    assert!([Known::NotAHome, Known::Occupied].map(Known::as_str).contains(&e.name()), "{e:?}");
    assert_eq!(rooms::change(&s, SERVING, "relative/place").err().map(|e| e.name()), Some(Known::PathRelative.as_str()));

    let c = rooms::change(&s, SERVING, &to("fresh")).expect("a new folder");
    assert!(c.fresh);
    let st = store::open_read(&data).expect("reads");
    assert!(st.list(SERVING, Kind::Template.home()).expect("listed").is_empty(), "a new folder starts empty");
    let back = rooms::change(&s, SERVING, &moved.display().to_string()).expect("back to one's own");
    assert!(!back.fresh);
    reads_back(&data);
    let _s = restart(&data, PIN);
    reads_back(&data);
    assert_ne!(first, moved);
}
