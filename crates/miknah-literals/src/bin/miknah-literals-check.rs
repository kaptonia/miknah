#![forbid(unsafe_code)]

use std::process::ExitCode;

use miknah_literals as k7;
use miknah_literals::misuse::{self, Misuse};
use miknah_literals::json::Out;

const EXIT_OK: u8 = 0;
const EXIT_COLLISION: u8 = 1;
const EXIT_MISUSE: u8 = 2;

fn argv() -> Option<Vec<String>> {
    std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect()
}

fn main() -> ExitCode {
    if let Some(a) = argv() {
        misuse::keep_arguments(&a);
    }
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(m) => {
            m.say("miknah-literals-check");
            ExitCode::from(EXIT_MISUSE)
        }
    }
}

mod register {
    use miknah_literals::schema::{Arg, Verb, T_INT, T_PATH, T_STR};

    pub const ALL: &[Verb] = &[
        Verb::plain("", &[Arg::need("--galeed", T_PATH), Arg::need("--zikaron", T_PATH), Arg::need("--eravon", T_PATH)]),
        Verb::plain("release", &[]),
        Verb::plain("amount", &[Arg::need("--text", T_STR), Arg::need("--decimals", T_INT)]),
        Verb::plain("error", &[Arg::need("--selector", T_STR)]),
        Verb::plain("schema", &[]),
    ];
}

fn run() -> Result<u8, Misuse> {
    let first = argv().and_then(|a| a.into_iter().next()).unwrap_or_default();
    k7::trace::entry("miknah-literals-check", k7::trace::Feature::K7, &first);
    if argv().map(|a| a == ["schema"]).unwrap_or(false) {
        let mut rows = k7::schema::out_rows(k7::schema::register(
            &k7::schema::version("miknah-literals-check"),
            register::ALL,
            &[],
        ));
        rows.push(("ok", Out::B(true)));
        print(&Out::O(rows));
        return Ok(EXIT_OK);
    }
    if first == "release" && argv().is_some_and(|a| a.len() == 1) {
        return Ok(release());
    }
    if first == "amount" {
        return amount(&argv().unwrap_or_default()[1..]);
    }
    if first == "error" {
        return error(&argv().unwrap_or_default()[1..]);
    }
    let paths = args()?;

    k7::preflight().map_err(|code| Misuse::args(coded(code, "本二进制的自检没过", "this binary's self-check failed")))?;

    let mut families = vec![k7::own_family()];
    for (path, family) in paths.iter().zip(OTHERS) {
        families.push(read_family(path, family)?);
    }

    let (collisions, shared) = k7::shared::split(k7::FAMILY, k7::check::distinct(&families));
    let ok = collisions.is_empty();

    print(&Out::O(vec![
        ("v", Out::S(k7::ANSWER_VERSION.to_string())),
        ("ok", Out::B(ok)),
        (
            "families",
            Out::A(
                families
                    .iter()
                    .map(|f| {
                        Out::O(vec![
                            ("name", Out::S(f.name.clone())),
                            ("source", Out::S(f.source.clone())),
                            ("count", Out::N(f.literals.len() as u64)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "collisions",
            Out::A(
                collisions
                    .iter()
                    .map(|c| {
                        Out::O(vec![
                            ("literal", Out::S(c.literal.clone())),
                            (
                                "families",
                                Out::A(c.families.iter().map(|n| Out::S(n.clone())).collect()),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "shared",
            Out::A(
                shared
                    .iter()
                    .map(|(c, w)| {
                        Out::O(vec![
                            ("literal", Out::S(c.literal.clone())),
                            ("families", Out::A(c.families.iter().map(|n| Out::S(n.clone())).collect())),
                            ("why", Out::S(w.name().to_string())),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "literals",
            Out::O(vec![
                (
                    "documents",
                    Out::A(
                        k7::literals::DOCUMENT_VERSIONS
                            .iter()
                            .map(|d| Out::S((*d).to_string()))
                            .collect(),
                    ),
                ),
                (
                    "standard",
                    Out::O(vec![
                        ("logic", Out::S(k7::constants::STANDARD_TABLE.logic.to_string())),
                        (
                            "proxyCodeHash",
                            Out::S(k7::constants::STANDARD_TABLE.proxy_code_hash.to_string()),
                        ),
                    ]),
                ),
            ]),
        ),
        ("company", company()?),
        ("network", network()),
        (
            "constants",
            Out::O(vec![
                (
                    "standard",
                    Out::O(vec![
                        ("bench", Out::S(k7::constants::BENCH.to_string())),
                        ("benchCodeHash", Out::S(k7::constants::BENCH_CODE_HASH.to_string())),
                        ("benchInitcodeHash", Out::S(k7::constants::BENCH_INITCODE_HASH.to_string())),
                        ("logic", Out::S(k7::constants::LOGIC.to_string())),
                        ("logicInitcodeHash", Out::S(k7::constants::LOGIC_INITCODE_HASH.to_string())),
                        ("panel", Out::S(k7::constants::PANEL.to_string())),
                        ("panelCodeHash", Out::S(k7::constants::PANEL_CODE_HASH.to_string())),
                        ("panelInitcodeHash", Out::S(k7::constants::PANEL_INITCODE_HASH.to_string())),
                        ("proxyCodeHash", Out::S(k7::constants::PROXY_CODE_HASH.to_string())),
                        ("term", Out::S(k7::constants::TERM.to_string())),
                        ("termCodeHash", Out::S(k7::constants::TERM_CODE_HASH.to_string())),
                        ("termInitcodeHash", Out::S(k7::constants::TERM_INITCODE_HASH.to_string())),
                        ("verifier", Out::S(k7::constants::VERIFIER.to_string())),
                        ("verifierCodeHash", Out::S(k7::constants::VERIFIER_CODE_HASH.to_string())),
                        ("verifierInitcodeHash", Out::S(k7::constants::VERIFIER_INITCODE_HASH.to_string())),
                    ]),
                ),
                (
                "unfilled",
                unfilled(&k7::constants::unfilled_slots()),
                ),
                ("units", Out::O(vec![("nativeDecimals", Out::N(k7::constants::NATIVE_DECIMALS as u64))])),
            ]),
        ),
    ]));

    Ok(if ok { EXIT_OK } else { EXIT_COLLISION })
}

fn network() -> Out {
    let n = k7::constants::default_network();
    let list = |v: &[&str]| Out::A(v.iter().map(|x| Out::S((*x).to_string())).collect());
    Out::O(vec![
        ("chainId", Out::N(n.chain_id)),
        ("factory", list(n.factory)),
        ("name", Out::S(n.name.to_string())),
        ("registries", list(&n.registries.get().copied().unwrap_or(&[]).iter().map(|r| r.address).collect::<Vec<_>>())),
        ("sample", list(k7::constants::endpoint_table_factory_sample().get().copied().unwrap_or(&[]))),
    ])
}

fn company() -> Result<Out, Misuse> {
    use k7::constants::{abi_signatures, CHELEK_ABI, CHELEK_IDENTITY};
    let sigs = |abi: &str, sorted: bool| -> Result<Out, Misuse> {
        let mut rows = abi_signatures(abi).map_err(|_| Misuse::args(misuse::said("CHELEK 的 ABI 读不成签名", "the CHELEK ABI does not read as signatures")))?;
        if sorted {
            rows.sort();
        }
        Ok(Out::A(rows.into_iter().map(Out::S).collect()))
    };
    let id = CHELEK_IDENTITY;
    Ok(Out::O(vec![
        (
            "abi",
            Out::O(vec![
                ("ledger", sigs(CHELEK_ABI.ledger, true)?),
                ("views", sigs(CHELEK_ABI.company_views, false)?),
                ("wallet", sigs(CHELEK_ABI.wallet, true)?),
            ]),
        ),
        (
            "defaults",
            Out::O(vec![
                ("companyMode", Out::B(k7::constants::COMPANY_MODE_DEFAULT_ON)),
                ("timeCheck", Out::B(k7::constants::TIME_CHECK_DEFAULT_ON)),
            ]),
        ),
        (
            "identity",
            Out::O(vec![
                ("ledgerCodeHash", Out::S(id.ledger_code_hash.to_string())),
                ("proxyCodeHash", Out::S(id.proxy_code_hash.to_string())),
                ("walletCodeHash", Out::S(id.wallet_code_hash.to_string())),
            ]),
        ),
        ("sourceCommit", Out::S(k7::constants::CHELEK_SOURCE_COMMIT.to_string())),
    ]))
}

const OTHERS: [&str; 3] = ["galeed", "zikaron", "eravon"];

fn args() -> Result<[String; 3], Misuse> {
    const FLAGS: [&str; 3] = ["--galeed", "--zikaron", "--eravon"];
    let mut given: [Option<String>; 3] = [None, None, None];
    let mut it = argv().ok_or_else(Misuse::not_text)?.into_iter();
    while let Some(a) = it.next() {
        let Some(i) = FLAGS.iter().position(|f| *f == a) else { return Err(Misuse::unknown_arg("", &a)) };
        if given[i].is_some() {
            return Err(Misuse::repeated(FLAGS[i]));
        }
        given[i] = Some(it.next().ok_or_else(|| Misuse::no_value(FLAGS[i]))?);
    }
    let [galeed, zikaron, eravon] = given;
    Ok([galeed.ok_or_else(|| Misuse::missing(FLAGS[0]))?, zikaron.ok_or_else(|| Misuse::missing(FLAGS[1]))?, eravon.ok_or_else(|| Misuse::missing(FLAGS[2]))?])
}

fn unfilled(slots: &[k7::constants::UnfilledSlot]) -> Out {
    Out::A(slots.iter().map(|s| Out::O(vec![("name", Out::S(s.name.clone())), ("bornIn", Out::S(s.born_in.to_string())), ("why", Out::S(s.why.to_string()))])).collect())
}

fn release() -> u8 {
    let open = k7::constants::unfilled_slots();
    let refused = k7::preflight().and_then(|()| k7::constants::release_check(&open)).err();
    let mut rows = vec![("v", Out::S(k7::ANSWER_VERSION.to_string())), ("ok", Out::B(refused.is_none())), ("unfilled", unfilled(&open))];
    if let Some(token) = refused {
        rows.push(("token", Out::S(token.to_string())));
    }
    print(&Out::O(rows));
    if refused.is_none() { EXIT_OK } else { EXIT_COLLISION }
}

fn error(rest: &[String]) -> Result<u8, Misuse> {
    let pairs = k7::schema::read_pairs(rest)?;
    k7::schema::form_gate(register::ALL, "error", &pairs)?;
    let given = pairs.iter().find(|(k, _)| k == "--selector").map(|(_, v)| v.clone()).ok_or_else(|| Misuse::missing("--selector"))?;
    let selector = miknah::hexfmt::decode(&given).and_then(|b| <[u8; 4]>::try_from(b).ok()).ok_or_else(|| Misuse::bad("--selector", &given, misuse::said("要是 0x 加 8 位十六进制", "0x and eight hexadecimal digits")))?;
    let said = k7::contract::sig_of(&selector);
    print(&Out::O(vec![("ok", Out::B(said.is_some())), ("signature", said.map_or(Out::Null, |s| Out::S(s.to_string())))]));
    Ok(if said.is_some() { EXIT_OK } else { EXIT_COLLISION })
}

fn amount(rest: &[String]) -> Result<u8, Misuse> {
    let pairs = k7::schema::read_pairs(rest)?;
    k7::schema::form_gate(register::ALL, "amount", &pairs)?;
    let of = |name: &'static str| pairs.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()).ok_or_else(|| Misuse::missing(name));
    let text = of("--text")?;
    let given = of("--decimals")?;
    let decimals = given
        .parse::<u8>()
        .ok()
        .filter(|d| *d <= k7::units::DECIMALS_MAX && d.to_string() == given)
        .ok_or_else(|| Misuse::bad("--decimals", &given, misuse::said("要是 0 至 77 的整数", "an integer from 0 to 77")))?;
    match k7::units::units_of(&text, decimals) {
        Ok(raw) => {
            let full = k7::units::units_text(&raw, decimals, true);
            print(&Out::O(vec![("ok", Out::B(true)), ("raw", Out::S(raw.clone())), ("full", Out::S(full.clone())), ("plain", Out::S(k7::units::units_text(&raw, decimals, false))), ("short", Out::S(k7::units::units_short(&full)))]));
            Ok(EXIT_OK)
        }
        Err(token) => {
            print(&Out::O(vec![("ok", Out::B(false)), ("token", Out::S(token.to_string()))]));
            Ok(EXIT_COLLISION)
        }
    }
}

fn coded(code: &'static str, zh: &str, en: &str) -> misuse::Said {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    misuse::said(leak(format!("{zh}({code})")), leak(format!("{en} ({code})")))
}

const FILE_BOUND: u64 = 16 * 1024 * 1024;

fn read_family(path: &str, family: &'static str) -> Result<k7::foreign::Family, Misuse> {
    let meta = std::fs::metadata(path).map_err(|_| Misuse::unreadable(path, misuse::UNREADABLE))?;
    if !meta.is_file() || meta.len() > FILE_BOUND {
        return Err(Misuse::unreadable(path, misuse::TOO_BIG));
    }
    let bytes = std::fs::read(path).map_err(|_| Misuse::unreadable(path, misuse::UNREADABLE))?;
    let text = String::from_utf8(bytes).map_err(|_| Misuse::unreadable(path, misuse::said("不是 UTF-8 文本", "not UTF-8 text")))?;
    k7::foreign::literals_of(&text, family, path).map_err(|code| Misuse::unreadable(path, coded(code, "这份登记簿里取不到这一家的字面", "this registry yields no literals of that family")))
}

fn print(v: &Out) {
    use std::io::Write;
    let bytes = k7::json::write(v);
    let out = std::io::stdout();
    let mut h = out.lock();
    if h.write_all(&bytes).is_err() || h.flush().is_err() {
        std::process::exit(EXIT_MISUSE as i32);
    }
}
