#![forbid(unsafe_code)]

use miknah_chain::act;
use miknah_chain::nodes::net_of;
use miknah_chain::send::{self, Again, Deed, Fees, Outcome, PlainSigner, Seal};
use miknah_chain::{deploy, view, ChainSettings, Home, Net, NetSettings};
use miknah_literals::json::{write, Out};
use miknah_literals::misuse::Misuse;
use miknah_standard::chain::{live, Asked, Claim, Live, Standing};
use miknah_standard::consent::act_digest;
use miknah_standard::fault::{Fault, Refusal, R};
use miknah_standard::gate::{Act, Filing};
use miknah_standard::order::{addr_of, b32_of, bytes_of, hex_of, Deal, Init};
use miknah_standard::run::{self, Done, Rehearsal, Seen, Sender};
use miknah_standard::{gas, ladder, precheck, present, sol, state};
use miknah_terms::derive::{Action, Party};
use miknah_terms::u256::U256;
use std::process::ExitCode;
use std::time::Duration;

const EXIT_MISUSE: u8 = 2;
const NAME: &str = "mkp";
const LOCAL: u64 = 31_337;
const OPEN_UNTIL: u64 = 1_900_000_000;

type Members = Vec<(&'static str, Out)>;

struct Hand([u8; 32]);

impl Hand {
    fn of(role: &str) -> Hand {
        Hand(miknah_terms::derive::keccak(format!("miknah-local-chain/{role}").as_bytes()))
    }

    fn address(&self) -> String {
        self.from().map(|a| hex_of(&a)).unwrap_or_default()
    }

    fn sign(&self, digest: &[u8; 32]) -> R<Vec<u8>> {
        let s = miknah_terms::sig::sign_secp256k1(&self.0, digest).ok_or_else(|| Fault::Form("这一名签不出".into()))?;
        bytes_of("签名", &s.0)
    }
}

impl PlainSigner for Hand {
    fn from(&self) -> Option<[u8; 20]> {
        miknah_terms::sig::sign_secp256k1(&self.0, &[1; 32]).and_then(|(_, address)| addr_of("地址", &address).ok())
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
    deal: Option<Deal>,
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect();
    let Some(args) = args else { return misuse(&Misuse::not_text()) };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry(NAME, miknah_standard::mark::FEATURE, args.first().map_or("", String::as_str));
    miknah_chain::patience::set_waits(Some(Duration::ZERO));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match run(&words) {
        None => return misuse(&Misuse::verb(words.first().copied())),
        Some(Ok(mut m)) => {
            m.push(("ok", Out::B(true)));
            Out::O(m)
        }
        Some(Err(f)) => {
            let refused = f.refusal().map_or(Out::Null, |r| text(r.said()));
            Out::O(vec![("detail", text(f.detail())), ("ok", Out::B(false)), ("refused", refused), ("token", text(f.name()))])
        }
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

fn whole(s: &str) -> R<U256> {
    U256::from_dec(s).ok_or_else(|| Fault::Form(format!("要一个十进制数额:{s:?}")))
}

fn read(path: &str) -> R<Vec<u8>> {
    std::fs::read(path).map_err(|e| Fault::Form(format!("{path}: {e}")))
}

fn world(words: &[&str]) -> R<World> {
    let mut row = ChainSettings { chain: LOCAL, floors: Some(deploy::Floors::default()), ..ChainSettings::default() };
    let (mut machine, mut deal) = (std::env::temp_dir(), None);
    for pair in words.chunks(2) {
        let [name, value] = pair else { return Err(Fault::Form(format!("{} 要一个值", pair[0]))) };
        match *name {
            "--node" => row.nodes.push(value.to_string()),
            "--machine" => machine = value.into(),
            "--terms" => deal = Some(of_file(value)?),
            other => return Err(Fault::Form(format!("没有这一项:{other}"))),
        }
    }
    Ok(World { home: Home::new(machine, None, vec![]), net: net_of(&NetSettings { chains: vec![row], proxy: None }, LOCAL)?, deal })
}

fn of_file(path: &str) -> R<Deal> {
    let t = miknah_terms::doc::terms(&read(path)?).map_err(|f| Fault::Form(format!("{path}: {f:?}")))?;
    let paying = Hand::of("paying").address();
    Deal::of_contract(&miknah_terms::derive::contract(&t, &paying, &paying, 0).map_err(|f| Fault::Form(format!("{f:?}")))?)
}

fn init(d: &Deal, serving: &str, paying: &str) -> R<Act> {
    let (serving, paying) = (Hand::of(serving).sign(&d.offer_digest())?, Hand::of(paying).sign(&d.contract_digest())?);
    Ok(Act::Init(Box::new(Init { terms: d.terms.clone(), quote: d.quote.bytes.clone(), serving, paying, members: vec![], amanah_hashes: vec![] })))
}

fn act_of(d: &Deal, words: &[&str]) -> R<Act> {
    Ok(match words {
        ["consent"] => Act::Consent { party: Hand::of("serving").address(), digest: d.offer_digest() },
        ["deploy"] => Act::Deploy,
        ["init"] => init(d, "serving", "paying")?,
        ["init", serving, paying] => init(d, serving, paying)?,
        ["pay", n] => Act::Pay { period: number(n)? },
        ["file", all @ ..] => Act::FileClaim {
            filings: all
                .chunks(2)
                .map(|x| match x {
                    [t, r] => Ok(Filing { claim_type: number(t)?, rung: number(r)?, sig: vec![] }),
                    _ => Err(Fault::Form("类型与阶要成对".into())),
                })
                .collect::<R<_>>()?,
        },
        ["contest", n] => Act::Contest { claim: number(n)?, sig: vec![] },
        ["follow", n] => Act::FollowUp { claim: number(n)?, sig: vec![] },
        ["advance", n] => Act::Advance { seat: number(n)? },
        ["settle", n, amount] => {
            let (claim, amount) = (number(n)?, whole(amount)?);
            let digest = act_digest(d, &Action::Settle { claim, amount, expiry: OPEN_UNTIL });
            Act::Settle { claim, amount, expiry: OPEN_UNTIL, serving: Hand::of("serving").sign(&digest)?, paying: Hand::of("paying").sign(&digest)? }
        }
        ["advance-claim", n] => Act::AdvanceClaim { claim: number(n)? },
        ["terminate"] => Act::Terminate { by: Party::Serving, sig: vec![] },
        ["release"] => Act::Release { serving: vec![], paying: vec![] },
        ["commit", h] => Act::Commit { manifest: b32_of("清单的摘要", h)? },
        _ => return Err(Fault::Form(format!("没有这一样动作:{words:?}"))),
    })
}

fn events(seen: &[Seen]) -> (&'static str, Out) {
    let figures = |s: &Seen| s.log.args.iter().filter_map(|v| v.word().ok()).map(|w| text(U256::from_be(&w).to_dec())).collect();
    ("events", Out::A(seen.iter().map(|s| Out::O(vec![("name", text(s.log.name)), ("words", Out::A(figures(s)))])).collect()))
}

fn told(d: Done) -> Members {
    let word = |w: &str| ("done", text(w));
    match d {
        Done::Idle { says } => vec![word("idle"), ("says", text(says))],
        Done::Landed { tx, block, gas_used, seen, unread } => [vec![word("landed"), ("tx", text(tx)), ("block", Out::N(block)), ("gas", gas_used.map_or(Out::Null, Out::N)), events(&seen)], unread.map(|w| ("unread", text(w))).into_iter().collect()].concat(),
        Done::Quiet { tx, block, says } => vec![word("quiet"), ("tx", text(tx)), ("block", Out::N(block)), ("says", text(says))],
        Done::Reverted { tx, block } => vec![word("reverted"), ("tx", text(tx)), ("block", Out::N(block))],
        Done::Out { tx } => vec![word("out"), ("tx", text(tx))],
        Done::Unsent { tx, why } | Done::Unnoted { tx, why } => vec![word("unknown"), ("tx", text(tx)), ("why", text(why))],
    }
}

fn sends(w: &World, role: &str, to: &str, data: &str) -> R<Members> {
    let who = Hand::of(role);
    let a = Deed { to: addr_of("收件", to)?, value: 0, data: bytes_of("数据", data)?, again: Again::Another, pushes: 0, route: false };
    let p = send::price(&w.net, &addr_of("地址", &who.address())?, &a, view::height(&w.net)?.0)?;
    Ok(match send::send(&w.home, &w.net, &who, &a, &p, Duration::from_secs(60), &|_| Ok(()), &|_| Ok(()))? {
        Outcome::Landed { tx, block, status } => vec![("tx", text(tx)), ("block", Out::N(block)), ("status", Out::N(status))],
        Outcome::LandedUnnoted { tx, .. } | Outcome::Unsent { tx, .. } | Outcome::Out { tx } => vec![("tx", text(tx)), ("status", Out::Null)],
    })
}

const ON_A_CHAIN: [&str; 12] = ["send", "standing", "instance", "data", "do", "check", "told", "rehearse", "state", "demand", "settled", "executed"];

fn run(words: &[&str]) -> Option<R<Members>> {
    let cut = words.iter().position(|w| w.starts_with("--")).unwrap_or(words.len());
    let (verb, opts) = words.split_at(cut);
    match verb {
        [] => None,
        ["address", role] => Some(Ok(vec![("address", text(Hand::of(role).address()))])),
        ["selector", sig] => Some(Ok(vec![("selector", text(hex_of(&miknah_terms::derive::keccak(sig.as_bytes())[..4])))])),
        ["named", topic] => Some(b32_of("主题", topic).map(|t| vec![("name", sol::event_by_topic(&t).map_or(Out::Null, |e| text(e.name)))])),
        ["refusal", data] => Some(bytes_of("回滚的数据", data).map(|b| Refusal::of(&miknah_chain::said::revert_in(&b), None)).map(|r| vec![("name", text(r.said())), ("group", text(r.group.word()))])),
        ["fits", t, r, m] => Some(fits(t, r, m)),
        ["initcode", part, file] => Some(initcode(part, file)),
        [head, ..] if !ON_A_CHAIN.contains(head) => None,
        _ => match world(opts) {
            Ok(w) => act::entry(&w.home, std::slice::from_ref(&w.net), || Ok(asked(&w, verb))).unwrap_or_else(|f: miknah_chain::Fault| Some(Err(f.into()))),
            Err(f) => Some(Err(f)),
        },
    }
}

fn fits(t: &str, r: &str, m: &str) -> R<Members> {
    let (t, r, m) = (number(t)?, number(r)?, number(m)?);
    Ok(vec![("gas", Out::N(gas::activation(t, r, m))), ("fits", Out::B(gas::fits(t, r, m)))])
}

fn initcode(part: &str, file: &str) -> R<Members> {
    let parts = present::five();
    let p = usize::try_from(number(part)?).ok().and_then(|i| parts.get(i)).ok_or_else(|| Fault::Form("只有五份".into()))?;
    let a = present::deploy(p, &read(file)?)?;
    Ok(vec![("to", text(hex_of(&a.to))), ("bytes", Out::N(a.data.len() as u64))])
}

fn asked(w: &World, verb: &[&str]) -> Option<R<Members>> {
    match verb {
        ["send", role, to, data] => Some(sends(w, role, to, data)),
        ["standing", addr] => Some(standing(w, addr)),
        _ => match &w.deal {
            Some(d) => on_deal(w, d, verb).transpose(),
            None => None,
        },
    }
}

fn standing(w: &World, addr: &str) -> R<Members> {
    let at = view::height(&w.net)?.0;
    let word = match (Asked { net: &w.net, at }).instance(addr)? {
        Standing::Ours => "ours",
        Standing::Absent => "absent",
        Standing::Other(_) => "other",
    };
    Ok(vec![("standing", text(word))])
}

fn claim_of<'l>(l: &'l Live, claim: &str) -> R<&'l Claim> {
    usize::try_from(number(claim)?).ok().and_then(|i| l.claims.get(i)).ok_or_else(|| Fault::Form("没有这一起索赔".into()))
}

fn on_deal(w: &World, d: &Deal, verb: &[&str]) -> R<Option<Members>> {
    let net = &w.net;
    let at = view::height(net)?.0;
    let figure = |n: Option<U256>| n.map_or(Out::Null, |n| text(n.to_dec()));
    Ok(Some(match verb {
        ["instance"] => vec![("instance", text(&d.instance)), ("id", text(hex_of(&d.id)))],
        ["data", what @ ..] => vec![("data", text(hex_of(&act_of(d, what)?.data(d)?)))],
        ["do", role, what @ ..] => {
            let s = Sender { home: &w.home, net, signer: &Hand::of(role), wait: Duration::from_secs(60), note: &|_| Ok(()), done: &|_| Ok(()) };
            told(run::send(&s, d, &act_of(d, what)?)?)
        }
        ["check", role, what @ ..] => {
            let c = precheck::check(net, d, &act_of(d, what)?, &Hand::of(role).address(), at)?;
            vec![("moves", Out::N(c.moves.len() as u64)), ("idle", Out::B(c.idle))]
        }
        ["told", tx, block, what @ ..] => told(run::landed(net, d, &act_of(d, what)?, tx.to_string(), number(block)?)?),
        ["rehearse"] => {
            let Act::Init(i) = init(d, "serving", "paying")? else { return Ok(None) };
            vec![match run::rehearse(net, d, &i, at)? {
                Rehearsal::Passes => ("rehearsed", text("passes")),
                Rehearsal::Refused(r) => ("rehearsed", text(r.said())),
                Rehearsal::Skipped(_) => ("rehearsed", text("skipped")),
            }]
        }
        ["state"] => {
            let l = live(net, d, at)?;
            let word = |p| text(state::state(d, &l, p).0.word());
            vec![("serving", word(Party::Serving)), ("paying", word(Party::Paying))]
        }
        ["demand", t, r] => vec![("demand", figure(ladder::demand(d, &live(net, d, at)?, number(t)?, number(r)?)))],
        ["settled", claim, amount] => {
            let l = live(net, d, at)?;
            vec![("settled", figure(ladder::settled_at(d, &l, claim_of(&l, claim)?, &whole(amount)?)))]
        }
        ["executed", claim, rung] => {
            let l = live(net, d, at)?;
            let c = claim_of(&l, claim)?;
            let theirs = Asked { net, at }.outcome_of(d, c.seat.saturating_sub(1), number(rung)?)?;
            vec![("executed", figure(ladder::executed(d, &l, c, number(rung)?))), ("contract", Out::A(theirs.shares.iter().map(|x| text(x.to_dec())).collect()))]
        }
        _ => return Ok(None),
    }))
}
