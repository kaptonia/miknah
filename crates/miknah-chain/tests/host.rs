use miknah_chain::{act, attest, cow, view, ChainSettings, Home, NetSettings};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::{Arc, Mutex};

fn door() -> (String, Arc<Mutex<Vec<String>>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let heads = Arc::new(Mutex::new(Vec::new()));
    let kept = heads.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut head, mut len) = (String::new(), 0);
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = n.trim().parse().unwrap_or(0);
                }
                head += &line;
            }
            let mut body = vec![0; len];
            let _ = r.read_exact(&mut body);
            kept.lock().unwrap().push(head);
            let mut s = s;
            let _ = s.write_all(b"HTTP/1.1 500 no\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (url, heads)
}

#[test]
fn every_request_carries_this_products_name_from_the_first() {
    miknah_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let agents = |heads: &Arc<Mutex<Vec<String>>>| -> Vec<String> { heads.lock().unwrap().iter().flat_map(|h| h.lines().filter_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("user-agent")).map(|(_, v)| v.trim().to_string())).collect::<Vec<_>>()).collect() };
    let (url, heads) = door();
    let _ = attest::fetch(&url, 0, "0x01");
    assert_eq!(agents(&heads), ["MIKNAH"], "victim: one whose requests reach a service under another product's name, before any node is opened");
    let (url, heads) = door();
    let ask = cow::QuoteAsk { sell_token: "a".into(), buy_token: "b".into(), from: "c".into(), sell_amount: "1".into(), app_data: "{}".into(), app_data_hash: "0x".into(), valid_to: 1 };
    let _ = cow::quote(&url, "mainnet", &ask);
    let _ = cow::cancel(&url, "mainnet", "0x01", "0x02");
    assert_eq!(agents(&heads), ["MIKNAH", "MIKNAH"]);
    let (url, heads) = door();
    let row = ChainSettings { chain: 31_337, nodes: vec![url], ..ChainSettings::default() };
    let net = miknah_chain::nodes::net_of(&NetSettings { chains: vec![row], proxy: None }, 31_337).unwrap();
    let _act = act::open(&Home::new(std::env::temp_dir(), None, vec![]), std::slice::from_ref(&net));
    assert!(view::height(&net).is_err());
    let seen = agents(&heads);
    assert!(!seen.is_empty() && seen.iter().all(|a| a == "MIKNAH"), "{seen:?}");
    assert!(!miknah_net::host_is(miknah_net::Host::default()), "the registration is made once and stays");
}

#[test]
fn what_the_snapshot_writes_to_disk_is_what_the_register_says() {
    assert_eq!(miknah_chain::settled::FORM, miknah_literals::literals::ZIKARON_SETTLED_FORM);
    assert_eq!(zikaron_send::sent::DIR, miknah_literals::literals::ZIKARON_SENT_DIR);
    assert_eq!(zikaron_send::sent::SEAL_INFO, miknah_literals::literals::ZIKARON_SENT_INFO);
}
