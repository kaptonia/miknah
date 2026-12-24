#![forbid(unsafe_code)]

use miknah_chain::fate::{self, Fate};
use miknah_chain::floor::{self, Floor};
use miknah_chain::logs::{self, Deployed, LogAsk};
use miknah_chain::multi::{self, Ask};
use miknah_chain::nodes::net_of;
use miknah_chain::said::Revert;
use miknah_chain::seam::Upto;
use miknah_chain::send::{self, Again, Deed, Fees, Outcome, PlainSigner, Seal};
use miknah_chain::trace::{self, Traced};
use miknah_chain::{act, block, deploy, proof, txs, view, ChainSettings, Fault, Home, Net, NetSettings, R};
use miknah_literals::json::{write, In, Out};
use miknah_literals::misuse::Misuse;
use std::process::ExitCode;
use std::time::Duration;

const EXIT_MISUSE: u8 = 2;
const NAME: &str = "mkc";
const LOCAL: u64 = 31_337;

type Members = Vec<(&'static str, Out)>;

struct Hand([u8; 32]);

impl Hand {
    fn of(role: &str) -> Hand {
        Hand(miknah::cryptox::keccak256(format!("miknah-local-chain/{role}").as_bytes()))
    }
}

impl PlainSigner for Hand {
    fn from(&self) -> Option<[u8; 20]> {
        miknah::cryptox::address_of_privkey(&self.0)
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
    net: Net,
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect();
    let Some(args) = args else { return misuse(&Misuse::not_text()) };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry(NAME, miknah_chain::mark::FEATURE, args.first().map_or("", String::as_str));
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
    s.parse().map_err(|_| Fault::Usage(format!("要一个非负整数:{s:?}")))
}

fn fixed<const N: usize>(s: &str) -> R<[u8; N]> {
    miknah::hexfmt::decode(s).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Usage(format!("要 0x 加 {} 位十六进制:{s:?}", N * 2)))
}

fn bytes(s: &str) -> R<Vec<u8>> {
    miknah::hexfmt::decode(s).ok_or_else(|| Fault::Usage(format!("要 0x 加偶数位十六进制:{s:?}")))
}

fn world(words: &[&str]) -> R<World> {
    let mut row = ChainSettings { chain: LOCAL, floors: Some(deploy::Floors::default()), ..ChainSettings::default() };
    let (mut machine, mut floors) = (std::env::temp_dir(), Vec::new());
    for pair in words.chunks(2) {
        let [name, value] = pair else { return Err(Fault::Usage(format!("{} 要一个值", pair[0]))) };
        match *name {
            "--node" => row.nodes.push(value.to_string()),
            "--index" => row.indexes.push(value.to_string()),
            "--machine" => machine = value.into(),
            "--floor" => floors.push(Floor { chain: LOCAL, block: number(value)?, at: floor::now_secs() }),
            other => return Err(Fault::Usage(format!("没有这一项:{other}"))),
        }
    }
    Ok(World { home: Home::new(machine, None, floors), net: net_of(&NetSettings { chains: vec![row], proxy: None }, LOCAL)? })
}

fn blocks(rows: &[In]) -> Out {
    let at = |r: &In| r.get("blockNumber").and_then(In::as_str).and_then(|b| miknah_chain::seam::read_quantity(b).ok());
    Out::A(rows.iter().map(|r| at(r).map_or(Out::Null, Out::N)).collect())
}

fn way(rows: &R<Vec<In>>) -> Out {
    rows.as_ref().map_or_else(|f| text(f.name()), |rows| blocks(rows))
}

fn of_fate(f: Option<Fate>) -> Members {
    let word = |w: &str| ("fate", text(w));
    match f {
        None => vec![word("unsettled")],
        Some(Fate::Void) => vec![word("void")],
        Some(Fate::Unused { nonce }) => vec![word("unused"), ("nonce", Out::N(nonce))],
        Some(Fate::Held { tx }) => vec![word("held"), ("tx", text(tx))],
        Some(Fate::Included { tx, block }) => vec![word("included"), ("tx", text(tx)), ("block", Out::N(block))],
        Some(Fate::Reverted { tx, block }) => vec![word("reverted"), ("tx", text(tx)), ("block", Out::N(block))],
    }
}

fn deed(to: &str, data: &str, pushes: &str) -> R<Deed> {
    Ok(Deed { to: fixed(to)?, value: 0, data: bytes(data)?, again: Again::Same, pushes: number(pushes)?, route: false })
}

fn sends(w: &World, role: &str, to: &str, data: &str) -> R<Members> {
    let (who, a) = (Hand::of(role), deed(to, data, "0")?);
    let from = who.from().ok_or_else(|| Fault::Usage("这一名给不出地址".into()))?;
    let p = send::price(&w.net, &from, &a, view::height(&w.net)?.0)?;
    Ok(match send::send(&w.home, &w.net, &who, &a, &p, Duration::from_secs(60), &|_| Ok(()), &|_| Ok(()))? {
        Outcome::Landed { tx, block, status } => vec![("tx", text(tx)), ("block", Out::N(block)), ("status", Out::N(status))],
        Outcome::LandedUnnoted { tx, why } | Outcome::Unsent { tx, why } => vec![("tx", text(tx)), ("why", text(why.detail()))],
        Outcome::Out { tx } => vec![("tx", text(tx)), ("why", text("out"))],
    })
}

fn run(words: &[&str]) -> Option<R<Members>> {
    let cut = words.iter().position(|w| w.starts_with("--")).unwrap_or(words.len());
    let (verb, opts) = words.split_at(cut);
    match verb {
        ["address", role] => Some(Ok(vec![("address", text(Hand::of(role).from().map(|a| miknah::hexfmt::encode(&a)).unwrap_or_default()))])),
        ["hash", said] => Some(Ok(vec![("hash", text(miknah::hexfmt::encode(&miknah::cryptox::keccak256(said.as_bytes()))))])),
        [] => None,
        _ => match world(opts) {
            Ok(w) => act::entry(&w.home, std::slice::from_ref(&w.net), || asked(&w, verb)).transpose(),
            Err(f) => Some(Err(f)),
        },
    }
}

fn asked(w: &World, verb: &[&str]) -> R<Option<Members>> {
    let net = &w.net;
    Ok(Some(match verb {
        ["height"] => {
            let (block, r) = view::height(net)?;
            [vec![("block", Out::N(block))], r.rows()].concat()
        }
        ["code", who, at] => vec![("bytes", Out::N(view::code(net, who, number(at)?)?.0.len() as u64))],
        ["preview", from, to, data, at] => match view::preview(net, from, to, data, number(at)?)? {
            Ok(b) => vec![("answers", text(miknah::hexfmt::encode(&b)))],
            Err(Revert::Named { name, arg }) => vec![("refused", text(name)), ("arg", arg.map_or(Out::Null, |n| Out::N(u64::from(n))))],
            Err(other) => vec![("refused", text(format!("{other:?}")))],
        },
        ["batch", at, to, data @ ..] => {
            let asks = data.iter().map(|d| Ok(Ask { to: to.to_string(), data: bytes(d)? })).collect::<R<Vec<_>>>()?;
            let got = multi::read(net, &asks, number(at)?)?;
            let one = |a: &Result<Vec<u8>, Vec<u8>>| Out::O(vec![("ok", Out::B(a.is_ok())), ("data", text(miknah::hexfmt::encode(a.as_ref().unwrap_or_else(|e| e))))]);
            vec![("answers", Out::A(got.value.iter().map(one).collect())), ("agreement", text(got.agreement.word()))]
        }
        ["instances", addrs @ ..] => {
            let addrs: Vec<String> = addrs.iter().map(|a| a.to_string()).collect();
            let (rows, r) = logs::logs_asked(net, &LogAsk::instances(&addrs, Deployed::Look, 0, Upto::Latest))?;
            vec![("blocks", blocks(&rows)), ("left", Out::N(r.left.len() as u64))]
        }
        ["consented", key, to] => {
            let two = logs::consented_both(&w.home, net, &[key.to_string()], number(to)?);
            vec![("index", way(&two.index)), ("nodes", way(&two.nodes)), ("through", Out::N(two.nodes_through)), ("whole", Out::B(two.both_whole(number(to)?)))]
        }
        ["receipt", tx] => match txs::receipt(net, tx)? {
            Some(r) => vec![("block", Out::N(r.block)), ("status", Out::N(r.status)), ("logs", Out::N(r.logs.len() as u64)), ("agreement", text(r.agreement.word()))],
            None => vec![("block", Out::Null)],
        },
        ["trace", tx, to, selector] => match trace::find(net, tx, to, selector)?.0 {
            Traced::Found { call, .. } => vec![("traced", text("found")), ("from", text(call.from))],
            Traced::NotFound { .. } => vec![("traced", text("not-found"))],
            Traced::Untraced => vec![("traced", text("untraced"))],
        },
        ["transactions", at] => vec![("count", Out::N(block::block_transactions_whole(net, &hash_at(net, at)?)?.len() as u64))],
        ["receipts", at] => vec![("count", Out::N(block::block_receipts_proven(net, &hash_at(net, at)?)?.len() as u64))],
        ["proof", who, slot, at] => vec![("nodes", Out::N(proof::storage_proof(net, who, slot, number(at)?)?.0.get("accountProof").and_then(In::as_arr).map_or(0, <[In]>::len) as u64))],
        ["fate", who, nonce, tx] => of_fate(fate::settle_fate(net, &fixed(who)?, &[(number(nonce)?, fixed(tx)?)])?),
        ["price", role, to, data, pushes, at] => {
            let from = Hand::of(role).from().ok_or_else(|| Fault::Usage("这一名给不出地址".into()))?;
            let p = send::price(net, &from, &deed(to, data, pushes)?, number(at)?)?;
            vec![("estimated", Out::N(p.estimated)), ("limit", Out::N(p.limit)), ("data", text(p.fees.data.to_string()))]
        }
        ["send", role, to, data] => sends(w, role, to, data)?,
        _ => return Ok(None),
    }))
}

fn hash_at(net: &Net, at: &str) -> R<String> {
    let (b, _) = block::block_by_number(net, number(at)?)?;
    b.get("hash").and_then(In::as_str).map(str::to_string).ok_or_else(|| Fault::Unread(format!("第 {at} 块还没有")))
}
