mod common;

use miknah_os::machine::{default_dir, of, Layer, APP_DIR, POINTER};
use miknah_os::machine_default as default_for;
use miknah_vault::home::{pointer_dir, settle_machine, write_machine_pointer};

#[test]
fn the_default_place_keeps_no_pointer_and_another_place_keeps_one() {
    let u = common::scratch("mp").join("u");
    std::fs::create_dir_all(&u).expect("user home");
    assert!(miknah_vault::places::set(miknah_vault::places::Places { key_account: miknah_vault::places::ACCOUNT.to_string(), machine_dir: None, user_home: Some(u.clone()) }));
    let ptr = pointer_dir(&u).join(POINTER);

    let s = settle_machine().expect("settled");
    assert_eq!(s.machine, default_dir(&pointer_dir(&u)));
    assert!(!ptr.exists(), "no pointer for the default place");
    assert_eq!(of(&pointer_dir(&u)).expect("read"), (default_dir(&pointer_dir(&u)), Layer::Default));

    std::fs::create_dir_all(pointer_dir(&u)).expect("pointer dir");
    std::fs::write(&ptr, format!("{}\n", default_dir(&pointer_dir(&u)).display())).expect("an old pointer");
    assert!(write_machine_pointer(&default_dir(&pointer_dir(&u))).expect("written"), "the old pointer was there to take away");
    assert!(!ptr.exists(), "and is gone");
    assert!(!write_machine_pointer(&default_dir(&pointer_dir(&u))).expect("written"), "nothing to take away a second time");

    let copy = u.parent().expect("parent").join("copy");
    std::fs::create_dir_all(default_dir(&pointer_dir(&copy))).expect("the copy");
    assert_eq!(of(&pointer_dir(&copy)).expect("read").0, default_dir(&pointer_dir(&copy)));

    let away = u.parent().expect("parent").join("away");
    std::fs::create_dir_all(&away).expect("away");
    assert!(write_machine_pointer(&away).expect("written"));
    assert!(ptr.is_file(), "a pointer for a place elsewhere");
    assert_eq!(of(&pointer_dir(&u)).expect("read"), (away, Layer::Pointer));
}

#[test]
fn the_machine_folder_is_inside_the_data_folder_whether_or_not_one_is_named() {
    let folder = pointer_dir(&std::env::temp_dir().join("someone"));
    assert_eq!((default_for(&folder, false), default_dir(&folder)), (folder.join(APP_DIR), folder.join(APP_DIR)), "no data folder named");
    let named = std::env::temp_dir().join("elsewhere");
    assert_eq!(default_for(&named, true), named.join(APP_DIR), "a data folder named: the same on every system");
}
