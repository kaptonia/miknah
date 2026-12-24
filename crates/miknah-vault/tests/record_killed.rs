mod common;
use common::*;

use miknah_literals::durable::{temp_name, KILL_AT_VAR};
use miknah_store::record::Kind;
use miknah_vault::{store, whole};

const T: &str = "a_record_of_several_parts_killed_at_any_step_is_the_old_one_whole_or_the_new_one_whole";
const FILE_PW: &str = "killed-file-5520-pw";
const OLD: &str = "old";
const NEW: &str = "new";
const FRESH: &str = "k-fresh";

fn parts(tag: &str) -> Vec<(String, Vec<u8>)> {
    ["body", "other", "third"].iter().map(|n| (n.to_string(), format!("{tag} {n} ").repeat(700).into_bytes())).collect()
}

fn put(data: &str, id: &str, tag: &str) {
    let s = store::open_write(data, "w", NOW).expect("writes");
    s.put(SERVING, Kind::Contract, id, &[("which".into(), tag.into())], &parts(tag), NOW).expect("the record");
}

fn read(data: &str, id: &str) -> Option<String> {
    let s = store::open_read(data).expect("reads");
    let b = Kind::Contract.home();
    let r = match s.get(SERVING, b, id) {
        Err(miknah_store::fault::Fault::Missing(_)) => return None,
        r => r.expect("a record that is there reads"),
    };
    let tag = r.fields[0].1.clone();
    for (n, bytes) in parts(&tag) {
        assert!(s.part(SERVING, b, id, &n).expect("each part reads") == bytes, "victim: one whose contract shows the new head over an old part ({tag} {n})");
    }
    Some(tag)
}

fn die_at(point: &str) {
    // SAFETY: the child process runs this one test and has started no other thread that reads the environment.
    unsafe { std::env::set_var(KILL_AT_VAR, point) };
}

#[test]
fn a_record_of_several_parts_killed_at_any_step_is_the_old_one_whole_or_the_new_one_whole() {
    if let Some((step, w)) = step() {
        let to = w.join("d");
        match step.split_once(' ') {
            None if step == "lay" => {
                let (data, _s) = first(&to);
                put(&data, ID, OLD);
            }
            None => {
                let (data, mut s) = opened(&to, PIN);
                store::write_gate(&data).expect("the next writer");
                let left = store::clear_unnamed(&data).expect("cleared");
                let boxed = miknah_vault::records::box_dir(SERVING, Kind::Contract.home()).expect("the box");
                for r in std::fs::read_dir(&boxed).expect("listed").flatten() {
                    assert!(std::fs::read_dir(r.path()).expect("a record").flatten().all(|f| !miknah_literals::durable::is_temp(&f.file_name().to_string_lossy())), "a half-written file stays for good");
                }
                let (old, fresh) = (read(&data, ID).expect("victim: one whose saved contract is gone"), read(&data, FRESH));
                println!("SEEN {old} {} {left}", fresh.as_deref().unwrap_or("none"));
                assert_eq!(store::clear_unnamed(&data).expect("cleared"), 0, "nothing is left the second time");
                whole::export(&s, &w.display().to_string(), FILE_PW, FILE_PW, NOW).expect("victim: one whose machine can no longer be backed up after a power cut");
                miknah_vault::accounts::new_primary(&mut s, miknah_store::vault::Seat::Serving, "新主钥", true, miknah_vault::accounts::Words::Fresh(&paper()), PIN, NOW).expect("nor given a new primary key");
                drop(s);
                let _s = restart(&data, PIN);
                assert_eq!((read(&data, ID), read(&data, FRESH)), (Some(old), fresh));
            }
            Some((id, point)) => {
                let (data, _s) = opened(&to, PIN);
                store::write_gate(&data).expect("the writer");
                let dir = miknah_vault::records::record_dir(SERVING, Kind::Contract.home(), id).expect("its folder");
                std::fs::create_dir_all(&dir).expect("its folder");
                std::fs::write(dir.join(temp_name("").expect("a name")), b"half of a par").expect("what a write cut in the middle leaves");
                die_at(point);
                put(&data, id, NEW);
            }
        }
        return;
    }
    for id in [ID, FRESH] {
        for point in ["record:part", "record:parts", "record:head"] {
            let w = scratch(&format!("killed-{}", point.replace(':', "-")));
            does(T, "lay", &w);
            dies(T, &format!("{id} {point}"), &w, point);
            let out = child(T, "read", &w).output().expect("the child starts");
            let said = String::from_utf8_lossy(&out.stdout).into_owned();
            assert!(out.status.success(), "{id} {point}: {said}{}", String::from_utf8_lossy(&out.stderr));
            let seen: Vec<&str> = said.lines().find_map(|l| l.split_once("SEEN ")).expect("said").1.split(' ').collect();
            let changed = point == "record:head";
            let want = if id == ID { [if changed { NEW } else { OLD }, "none"] } else { [OLD, if changed { NEW } else { "none" }] };
            assert_eq!(&seen[..2], &want, "{id} {point}");
            assert_eq!(seen[2] != "0", id == ID || point != "record:head", "{id} {point}: parts no head names are cleared by the next writer");
        }
    }
}
