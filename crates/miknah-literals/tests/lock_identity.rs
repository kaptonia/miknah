
use miknah_literals::constants as k;
use miknah_literals::json::{self, In};

fn lock() -> In {
    let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../BASE-LOCK.json");
    let b = std::fs::read(&at).unwrap_or_else(|e| panic!("读不出 {}:{e}", at.display()));
    json::read(&b).unwrap_or_else(|e| panic!("{} 不是 JSON:{e}", at.display()))
}

fn pairs() -> [(&'static str, &'static str); 15] {
    [
        ("logicInitcodeHash", k::LOGIC_INITCODE_HASH),
        ("logic", k::STANDARD_TABLE.logic),
        ("proxyCodeHash", k::STANDARD_TABLE.proxy_code_hash),
        ("verifierInitcodeHash", k::VERIFIER_INITCODE_HASH),
        ("verifier", k::VERIFIER),
        ("verifierCodeHash", k::VERIFIER_CODE_HASH),
        ("panelInitcodeHash", k::PANEL_INITCODE_HASH),
        ("panel", k::PANEL),
        ("panelCodeHash", k::PANEL_CODE_HASH),
        ("termInitcodeHash", k::TERM_INITCODE_HASH),
        ("term", k::TERM),
        ("termCodeHash", k::TERM_CODE_HASH),
        ("benchInitcodeHash", k::BENCH_INITCODE_HASH),
        ("bench", k::BENCH),
        ("benchCodeHash", k::BENCH_CODE_HASH),
    ]
}

#[test]
fn the_fifteen_constants_are_the_lock_s_fifteen_values() {
    let lock = lock();
    let sec = lock.get("standard").expect("锁里没有 standard 节");
    for (key, constant) in pairs() {
        let want = sec.get(key).and_then(In::as_str).unwrap_or_else(|| panic!("锁的 standard 节没有 {key}"));
        assert_eq!(constant, want, "constants 里的 {key} 与锁不等");
    }
}

#[test]
fn the_lock_s_standard_section_has_exactly_these_fifteen_keys() {
    let lock = lock();
    let In::Obj(m) = lock.get("standard").expect("锁里没有 standard 节") else { panic!("standard 节不是对象") };
    let mut got: Vec<&str> = m.iter().map(|(key, _)| key.as_str()).collect();
    let mut want: Vec<&str> = pairs().iter().map(|(key, _)| *key).collect();
    got.sort_unstable();
    want.sort_unstable();
    assert_eq!(got, want);
}

#[test]
fn the_company_and_the_familys_contracts_are_the_lock_s() {
    let lock = lock();
    let of = |section: &str, key: &str| lock.get(section).and_then(|s| s.get(key)).and_then(In::as_str).unwrap_or_else(|| panic!("the lock has {section}.{key}")).to_string();
    let id = k::CHELEK_IDENTITY;
    for (key, constant) in [("proxyCodeHash", id.proxy_code_hash), ("walletCodeHash", id.wallet_code_hash), ("ledgerCodeHash", id.ledger_code_hash)] {
        assert_eq!(constant, of("chelekStandard", key), "victim: a company whose wallet is taken for another's: {key}");
    }
    for (key, constant) in [("codeHash", k::REGISTRY_CODE_HASH), ("bookCodeHash", k::BOOK_CODE_HASH), ("routerCodeHash", k::ROUTER_CODE_HASH)] {
        assert_eq!(constant, of("galeedContracts", key), "{key}");
    }
}
