mod common;
use common::*;

use miknah_vault::machine;

#[test]
fn the_machines_settings_follow_the_disk_and_are_let_go_with_the_lock() {
    let (data, _s) = home("machine-kept");
    let put = |k: &str| machine::update(|m| m.rest_keys.0 = vec![("https://api.example.org".to_string(), k.to_string())]).expect("written");
    let keys = || machine::rest_keys_now().into_iter().map(|(_, k)| k).collect::<Vec<_>>();
    assert_eq!(keys(), Vec::<String>::new());
    put("one");
    assert_eq!((keys(), keys()), (vec!["one".to_string()], vec!["one".to_string()]));
    put("two");
    assert_eq!(keys(), ["two"], "victim: one who replaced a service key and whose reads go on with the old one");
    miknah_vault::gate::lock();
    assert_eq!(keys(), Vec::<String>::new(), "victim: one who locked the app and whose service key still answers from memory");
    let _s = restart(&data, PIN);
    assert_eq!(keys(), ["two"]);
}
