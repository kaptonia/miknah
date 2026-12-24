mod common;
use common::*;

use miknah_seal::envelope::Doc;
use miknah_store::consents::Consent;
use miknah_store::floor;
use miknah_store::record::Kind;
use miknah_store::settings::Flow;
use miknah_vault::{store, whole};

const FILE_PW: &str = "carried-file-4417-pw";
const T: &str = "every_kind_of_record_and_single_file_comes_back_from_a_backup_into_an_empty_folder_and_through_a_new_primary";
const CUTS: &str = "a_restore_cut_before_its_commit_changes_nothing_and_after_it_is_finished_at_the_next_unlock";
const COMPANY: &str = "0x00000000000000000000000000000000000000c0";

fn digest(n: u64) -> String {
    format!("0x{n:064x}")
}

fn body(k: Kind) -> Vec<u8> {
    format!("the part of {} · 正文", k.word()).into_bytes()
}

fn id(k: Kind) -> String {
    format!("{:064x}", 1 + Kind::ALL.iter().position(|x| *x == k).expect("listed"))
}

fn write_all(data: &str) {
    let s = store::open_write(data, "w", NOW).expect("writes");
    for k in Kind::ALL {
        s.put(SERVING, k, &id(k), &[("note".into(), format!("字 {}", k.word()))], &[("body".into(), body(k)), ("second".into(), b"2".to_vec())], NOW).unwrap_or_else(|e| panic!("{}: {e:?}", k.word()));
    }
    s.put_candidates(SERVING, &[("token".into(), COMPANY.into(), "名".into(), NOW)], NOW).expect("candidates");
    store::change_consents(data, SERVING, |c| { c.put(Consent { chain: 10, digest: digest(1), at: NOW, own: true, document: None, acknowledged: false }); Ok(()) }).expect("consents");
    store::change_floors(data, SERVING, |f| { f.put(floor::Row { chain: 10, block: 77, node: "https://node.example".into(), at: NOW }); Ok(()) }).expect("floors");
    store::change_global(data, |g| { g.past_cases = true; Ok(()) }).expect("global");
    store::change_identity(data, SERVING, |t| {
        t.move_company(10, COMPANY);
        t.serving_fund = COMPANY.into();
        t.flows.push(Flow { id: "f".into(), kind: "eth-deposit".into(), from: 1, to: 10, ..Default::default() });
    }).expect("identity settings");
    miknah_vault::reading::put(data, SERVING, b"read off the chain").expect("the last reading");
}

fn read_all(data: &str) {
    let s = store::open_read(data).expect("reads");
    for k in Kind::ALL {
        let r = s.get(SERVING, k.home(), &id(k)).unwrap_or_else(|e| panic!("victim: one whose {} is gone after a restore: {e:?}", k.word()));
        assert_eq!((r.kind, r.fields.as_slice()), (k, &[("note".to_string(), format!("字 {}", k.word()))][..]));
        assert_eq!(s.part(SERVING, k.home(), &id(k), "body").expect("its part"), body(k));
        assert_eq!(s.part(SERVING, k.home(), &id(k), "second").expect("its second part"), b"2");
        assert!(s.list(SERVING, k.home()).expect("listed").iter().any(|x| x.kind == k), "{}", k.word());
    }
    assert_eq!(s.candidates(SERVING).expect("candidates").len(), 1);
    assert!(store::read_consents(data, SERVING).expect("consents").find(10, &digest(1)).is_some());
    assert_eq!(store::read_floors(data, SERVING).expect("floors").rows.iter().map(|r| r.block).collect::<Vec<_>>(), [77]);
    assert!(store::read_global(data).expect("global").past_cases);
    let t = store::read_identity(data, SERVING).expect("identity settings");
    assert_eq!((t.company_at(10), t.serving_fund.as_str(), t.flows.len()), (Some(COMPANY), COMPANY, 1));
}

#[test]
fn every_kind_of_record_and_single_file_comes_back_from_a_backup_into_an_empty_folder_and_through_a_new_primary() {
    if let Some((step, w)) = step() {
        match step.as_str() {
            "write" => {
                let (data, s) = first(&w.join("a"));
                write_all(&data);
                read_all(&data);
                let got = whole::export(&s, &w.display().to_string(), FILE_PW, FILE_PW, NOW).expect("exported");
                std::fs::rename(&got.path, w.join("all.bak")).expect("renamed");
            }
            "over a dead one" => {
                let to = w.join("b");
                let data = settle(&to);
                for _ in 0..5 {
                    assert!(miknah_vault::session::Session::locked(&data).unlock("24682468").is_err());
                }
                assert!(miknah_vault::session::Session::locked(&data).unlock(PIN2).is_err(), "locked for good");
                whole::restore(&data, &w.join("all.bak").display().to_string(), FILE_PW, PIN).expect("victim: one whose vault is locked and whose backup is refused for it");
                read_all(&opened(&to, PIN).0);
            }
            _ => {
                let to = w.join("b");
                whole::restore(&settle(&to), &w.join("all.bak").display().to_string(), FILE_PW, PIN2).expect("restored into nothing");
                let (data, mut s) = opened(&to, PIN2);
                read_all(&data);
                assert_eq!(miknah_vault::reading::get(&data, SERVING), None, "what was read off the chain is not in a backup; it is read again");
                miknah_vault::reading::put(&data, SERVING, b"read again").expect("the last reading");
                miknah_vault::accounts::new_primary(&mut s, miknah_store::vault::Seat::Serving, "新主钥", true, miknah_vault::accounts::Words::Fresh(&paper()), PIN2, NOW).expect("a new primary");
                drop(s);
                let _s = restart(&data, PIN2);
                read_all(&data);
                assert_eq!(miknah_vault::reading::get(&data, SERVING).as_deref(), Some(&b"read again"[..]));
            }
        }
        return;
    }
    let w = scratch("carried");
    does(T, "write", &w);
    does(T, "restore", &w);
    does(T, "over a dead one", &w);
}

#[test]
fn every_document_kind_has_its_place_in_a_home_or_is_named_as_having_none() {
    let kept: Vec<Doc> = Kind::ALL.iter().map(|k| k.doc()).chain(miknah_vault::records::singles().map(|(_, d)| d)).collect();
    for d in Doc::ALL {
        let elsewhere = matches!(d, Doc::Registry | Doc::Checked | Doc::Settings | Doc::Machine | Doc::Plan | Doc::HomeLabel | Doc::BackupIndex | Doc::GlobalSettings | Doc::MachineSealed);
        assert_eq!(kept.contains(&d), !elsewhere, "{}", d.tag());
    }
}

#[test]
fn a_restore_cut_before_its_commit_changes_nothing_and_after_it_is_finished_at_the_next_unlock() {
    use miknah_vault::local::{set_cut, Cut};
    if let Some((step, w)) = step() {
        let to = w.join("b");
        let file = w.join("all.bak").display().to_string();
        match step.as_str() {
            "write" => {
                let (data, s) = first(&w.join("a"));
                write_all(&data);
                let got = whole::export(&s, &w.display().to_string(), FILE_PW, FILE_PW, NOW).expect("exported");
                std::fs::rename(&got.path, w.join("all.bak")).expect("renamed");
            }
            "before" | "after" => {
                assert!(set_cut(if step == "before" { Cut::BeforeCommit } else { Cut::AfterCommit }));
                let e = whole::restore(&settle(&to), &file, FILE_PW, PIN2).err().expect("cut");
                assert_eq!(miknah_vault::vault::exists(&to.display().to_string()), step == "after", "{e:?}");
            }
            _ => {
                if step == "again" {
                    whole::restore(&settle(&to), &file, FILE_PW, PIN2).expect("victim: one whose second try is refused because the first was cut");
                }
                let (data, _s) = opened(&to, PIN2);
                read_all(&data);
            }
        }
        return;
    }
    let w = scratch("restore-cut");
    does(CUTS, "write", &w);
    does(CUTS, "before", &w);
    does(CUTS, "again", &w);
    std::fs::remove_dir_all(w.join("b")).expect("cleared");
    does(CUTS, "after", &w);
    does(CUTS, "open", &w);
}
