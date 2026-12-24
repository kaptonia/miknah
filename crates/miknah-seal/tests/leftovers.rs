use std::time::Duration;

#[test]
fn what_the_carried_tests_left_in_an_earlier_run_is_cleared() {
    let heads = ["miknah-seal-credential-", "miknah-seal-writer-"];
    let old = |e: &std::fs::DirEntry| e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|d| d > Duration::from_secs(3_600)));
    let left = || {
        let all = std::fs::read_dir(std::env::temp_dir()).expect("the scratch root").flatten();
        all.filter(|e| heads.iter().any(|h| e.file_name().to_string_lossy().starts_with(h)) && old(e)).map(|e| e.path()).collect::<Vec<_>>()
    };
    left().iter().for_each(|p| drop(std::fs::remove_dir_all(p)));
    assert!(left().is_empty());
}
