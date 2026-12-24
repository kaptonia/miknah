#![forbid(unsafe_code)]

use miknah_amend::doc::{Amendment, Form, Item};
use miknah_chain::nodes::net_of;
use miknah_chain::send::{self, Again, Deed, Fees, Outcome, PlainSigner, Seal};
use miknah_chain::{act, deploy, view, ChainSettings, Home, Net, NetSettings};
use miknah_literals::constants as k7;
use miknah_literals::json::{write, Out};
use miknah_literals::misuse::Misuse;
use miknah_scan::consents::{watch, Verdict};
use miknah_scan::fault::{Fault, R};
use miknah_scan::scan::{self, Discovery, Opened, Path};
use miknah_standard::gate::Act;
use miknah_standard::order::{addr_of, bytes_of, hex_of, Deal, Init};
use miknah_store::consents::Consents;
use miknah_terms::derive::{keccak, Party};
use miknah_terms::num::Signed;
use miknah_terms::sig::sign_secp256k1;
use std::process::ExitCode;
use std::time::Duration;

const EXIT_MISUSE: u8 = 2;
const NAME: &str = "mkr";
const LOCAL: u64 = 31_337;

type Members = Vec<(&'static str, Out)>;

struct Hand([u8; 32]);

impl Hand {
    fn of(role: &str) -> Hand {
        Hand(keccak(format!("miknah-local-chain/{role}").as_bytes()))
    }

    fn address(&self) -> String {
        self.from().map(|a| hex_of(&a)).unwrap_or_default()
    }

    fn sign(&self, digest: &[u8; 32]) -> R<Vec<u8>> {
        let (slot, _) = sign_secp256k1(&self.0, digest).ok_or_else(|| Fault::Form("这一名签不出".into()))?;
        Ok(bytes_of("签名", &slot)?)
    }
}

impl PlainSigner for Hand {
    fn from(&self) -> Option<[u8; 20]> {
        sign_secp256k1(&self.0, &[1; 32]).and_then(|(_, address)| addr_of("地址", &address).ok())
    }
    fn sign_plain(&self, chain: u64, to: [u8; 20], value: u128, data: &[u8], fees: Fees, nonce: u64) -> Result<(Vec<u8>, [u8; 32]), miknah_chain::rpc::Trouble> {
        send::sign_plain(&self.0, chain, to, value, data, fees, nonce)
    }
    fn seal_at(&self, dir: &std::path::Path) -> Option<Seal> {
        Some(Seal::of(&self.0, dir))
    }
}

struct World {
    home: Home,
    nets: Vec<Net>,
    deal: Option<Deal>,
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect();
    let Some(args) = args else { return misuse(&Misuse::not_text()) };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry(NAME, miknah_scan::mark::FEATURE, args.first().map_or("", String::as_str));
    miknah_chain::patience::set_waits(Some(Duration::ZERO));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match run(&words) {
        None => return misuse(&Misuse::verb(words.first().copied())),
        Some(Ok(mut m)) => {
            m.push(("ok", Out::B(true)));
            Out::O(m)
        }
        Some(Err(f)) => Out::O(vec![("detail", text(f.detail())), ("ok", Out::B(false)), ("token", text(f.name()))]),
    };
    println!("{}", String::from_utf8_lossy(&write(&said)));
    ExitCode::SUCCESS
}

fn misuse(m: &Misuse) -> ExitCode {
    m.say(NAME);
    ExitCode::from(EXIT_MISUSE)
}

fn text(s: impl Into<String>) -> Out {
    Out::S(s.into())
}

fn number(s: &str) -> R<u64> {
    s.parse().map_err(|_| Fault::Form(format!("要一个非负整数:{s:?}")))
}

fn world(words: &[&str]) -> R<World> {
    let own = |chain| ChainSettings { chain, floors: Some(deploy::Floors::default()), ..ChainSettings::default() };
    let (mut rows, mut machine, mut deal) = (vec![own(LOCAL)], std::env::temp_dir(), None);
    for pair in words.chunks(2) {
        let [name, value] = pair else { return Err(Fault::Form(format!("{} 要一个值", pair[0]))) };
        match *name {
            "--node" => rows[0].nodes.push(value.to_string()),
            "--index" => rows[0].indexes.push(value.to_string()),
            "--beside" => rows.push(ChainSettings { nodes: vec![value.to_string()], ..own(LOCAL + 1) }),
            "--machine" => machine = value.into(),
            "--terms" => deal = Some(of_file(value)?),
            other => return Err(Fault::Form(format!("没有这一项:{other}"))),
        }
    }
    rows.retain(|r| !r.nodes.is_empty());
    let settings = NetSettings { chains: rows, proxy: None };
    let nets = settings.chains.iter().map(|c| net_of(&settings, c.chain)).collect::<Result<_, _>>()?;
    Ok(World { home: Home::new(machine, None, vec![]), nets, deal })
}

fn of_file(path: &str) -> R<Deal> {
    let body = std::fs::read(path).map_err(|e| Fault::Form(format!("{path}: {e}")))?;
    let t = miknah_terms::doc::terms(&body).map_err(|f| Fault::Form(format!("{path}: {f:?}")))?;
    let paying = Hand::of("paying").address();
    let c = miknah_terms::derive::contract(&t, &paying, &paying, 0).map_err(|f| Fault::Form(format!("{f:?}")))?;
    Ok(Deal::of_contract(&c)?)
}

fn activation(d: &Deal) -> R<Vec<u8>> {
    let (serving, paying) = (Hand::of("serving").sign(&d.offer_digest())?, Hand::of("paying").sign(&d.contract_digest())?);
    let init = Init { terms: d.terms.clone(), quote: d.quote.bytes.clone(), serving, paying, members: vec![], amanah_hashes: vec![] };
    Ok(Act::Init(Box::new(init)).data(d)?)
}

fn amendments(d: &Deal) -> R<Vec<Vec<u8>>> {
    let mut prev = d.offer().terms_hash;
    let mut out = Vec::new();
    for seq in 1..=2u8 {
        let amount = Signed::from_dec("1000000").ok_or_else(|| Fault::Form("数目".into()))?;
        let a = Amendment {
            hash: [0x40 + seq; 32],
            chain_id: d.chain,
            instance: d.instance.clone(),
            prev,
            seq: u64::from(seq),
            items: vec![Item { amount, form: Form::Base, title: None }],
            deposit_periods: 3,
            deposit_extra: Signed::ZERO,
            bond: d.offer().bond,
            notice: u64::from(seq),
            refs_add: vec![],
            refs_remove: vec![],
            note: None,
        };
        prev = a.hash;
        let (serving, paying) = (Hand::of("serving").sign(&a.digest())?, Hand::of("paying").sign(&a.digest())?);
        out.push(Act::Register { amendment: Box::new(a), serving, paying }.data(d)?);
    }
    Ok(out)
}

fn sends(w: &World, role: &str, to: &str, data: Vec<u8>) -> R<Members> {
    let (net, who) = (&w.nets[0], Hand::of(role));
    let a = Deed { to: addr_of("收件", to)?, value: 0, data, again: Again::Another, pushes: 0, route: false };
    let p = send::price(net, &addr_of("地址", &who.address())?, &a, view::height(net)?.0)?;
    Ok(match send::send(&w.home, net, &who, &a, &p, Duration::from_secs(60), &|_| Ok(()), &|_| Ok(()))? {
        Outcome::Landed { tx, block, status } => vec![("tx", text(tx)), ("block", Out::N(block)), ("status", Out::N(status))],
        Outcome::LandedUnnoted { tx, .. } | Outcome::Unsent { tx, .. } | Outcome::Out { tx } => vec![("tx", text(tx)), ("status", Out::Null)],
    })
}

fn run(words: &[&str]) -> Option<R<Members>> {
    let cut = words.iter().position(|w| w.starts_with("--")).unwrap_or(words.len());
    let (verb, opts) = words.split_at(cut);
    if verb.is_empty() {
        return None;
    }
    match world(opts) {
        Ok(w) if w.nets.is_empty() => offline(&w, verb).transpose(),
        Ok(w) => act::entry(&w.home, &w.nets, || Ok(asked(&w, verb).transpose())).unwrap_or_else(|f: miknah_chain::Fault| Some(Err(f.into()))),
        Err(f) => Some(Err(f)),
    }
}

fn found(d: &Discovery) -> Members {
    let of = |v: Vec<u64>| Out::A(v.into_iter().map(Out::N).collect());
    vec![
        ("contracts", Out::A(d.contracts.iter().map(|(_, o)| text(&o.instance)).collect())),
        ("foreign", Out::N(d.foreign)),
        ("notFound", of(d.not_found.clone())),
        ("nothing", Out::B(d.nothing())),
        ("unscanned", of(d.unscanned.iter().map(|(c, _)| *c).collect())),
    ]
}

fn opened(net: &Net, instance: &str, block: &str) -> R<(Opened, u64)> {
    let at = view::height(net)?.0;
    Ok((scan::opened_at(&scan::own_events(net, instance, number(block)?, at)?, instance)?, at))
}

fn offline(w: &World, verb: &[&str]) -> R<Option<Members>> {
    Ok(Some(match verb {
        ["selector", sig] => vec![("selector", text(hex_of(&keccak(sig.as_bytes())[..4])))],
        [what @ ("deal" | "deploy-data" | "init-data" | "register-data")] => {
            let Some(d) = &w.deal else { return Ok(None) };
            match *what {
                "deal" => vec![("instance", text(&d.instance)), ("id", text(hex_of(&d.id))), ("deployer", text(k7::PUBLIC_DEPLOYER))],
                "deploy-data" => vec![("data", text(hex_of(&Act::Deploy.data(d)?)))],
                "init-data" => vec![("data", text(hex_of(&activation(d)?)))],
                _ => vec![("data", Out::A(amendments(d)?.iter().map(|b| text(hex_of(b))).collect()))],
            }
        }
        _ => return Ok(None),
    }))
}

fn asked(w: &World, verb: &[&str]) -> R<Option<Members>> {
    let net = &w.nets[0];
    Ok(Some(match verb {
        ["send", role, to, data] => sends(w, role, to, bytes_of("数据", data)?)?,
        ["discover", party, key] => {
            let party = if *party == "serving" { Party::Serving } else { Party::Paying };
            found(&scan::discover(&w.home, &w.nets, party, &[key.to_string()], &[]))
        }
        ["rebuild", instance, block] => {
            let (o, at) = opened(net, instance, block)?;
            let r = scan::rebuild(net, &o, at)?;
            let path = if r.path == Path::Outer { "outer" } else { "inner" };
            let broken = r.broken.as_ref().map_or(Out::Null, |(n, f)| Out::O(vec![("at", Out::N(*n)), ("token", text(f.name()))]));
            let id = text(hex_of(&r.deal.id));
            vec![("id", id), ("fee", text(r.deal.offer().fee.to_dec())), ("path", text(path)), ("links", Out::N(r.links.len() as u64)), ("broken", broken)]
        }
        ["accepted", instance, block, input] => {
            let (deal, _) = scan::accepted(net.chain(), &opened(net, instance, block)?.0, &bytes_of("数据", input)?)?;
            vec![("fee", text(deal.offer().fee.to_dec()))]
        }
        ["consents", key, to] => {
            let seen = watch(&w.home, net, &[key.to_string()], &Consents::default(), &[], net.standard_from(), number(to)?)?;
            let word = match seen.verdict {
                Verdict::Strange => "strange",
                Verdict::Clear => "clear",
                Verdict::Unsettled { .. } => "unsettled",
            };
            vec![("verdict", text(word)), ("rows", Out::N(seen.rows.len() as u64))]
        }
        _ => return Ok(None),
    }))
}
