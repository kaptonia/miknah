use miknah_chain::fate::Fate;
use miknah_chain::send as chain_send;
use miknah_chain::view;
use miknah_literals::json::Out;
use miknah_standard::gate::Gate;
use miknah_standard::order::{addr_of, b32_of, hex_of};
use miknah_store::record::Record;
use miknah_vault::sign::Purpose;

use crate::answer::{ok, s};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::{called, deed_of, field, sent_by, settle, Sending, INCLUDED, LOST, REVERTED, SUBMITTED, VOID};
use crate::shared::Flags;

pub const CARRIED: [&str; 10] = ["contract", "period", "amount", "flow", "payee", "step", "token", "get", "toChain", "all"];

struct Found {
    who: String,
    tx: String,
    chain: u64,
    record: Record,
}

impl Found {
    fn by_this_key(&self) -> bool {
        sent_by(&self.record, &self.who).eq_ignore_ascii_case(&self.who)
    }
}

fn found(c: &Ctx, f: &Flags) -> R<Found> {
    let tx = f.need("--tx")?.to_ascii_lowercase();
    b32_of("--tx", &tx).map_err(|_| Fault::Arg("--tx 要是一枚交易号".into()))?;
    let who = c.who()?;
    let bare = tx.trim_start_matches("0x");
    let record = crate::send::receipts(c, &who)?.into_iter().find(|r| r.id == bare).ok_or_else(|| Fault::Missing(format!("本机没有记过这一笔:{tx}")))?;
    let chain = field(&record, "chain").and_then(|n| n.parse().ok()).ok_or_else(|| Fault::State(format!("这一笔的记录里没有链号:{tx}")))?;
    Ok(Found { who: c.who_on(chain)?, tx, chain, record })
}

struct Known {
    word: &'static str,
    block: Option<u64>,
    another_landed: bool,
}

fn judged(c: &Ctx, net: &miknah_chain::Net, x: &Found) -> R<Known> {
    if let Some(word) = field(&x.record, "state").and_then(|w| [INCLUDED, REVERTED, VOID].into_iter().find(|k| *k == w)) {
        return Ok(Known { word, block: field(&x.record, "block").and_then(|b| b.parse().ok()), another_landed: crate::send::landed_beside(c, &x.who, &x.record)? });
    }
    let got = crate::send::judged(c, net, &x.who, &x.record)?;
    let known = |word, block| Ok(Known { word, block, another_landed: got.landed_other });
    match got.fate {
        Some(Fate::Included { block, .. }) => known(INCLUDED, Some(block)),
        Some(Fate::Reverted { block, .. }) => known(REVERTED, Some(block)),
        Some(Fate::Held { .. }) => known(SUBMITTED, None),
        Some(Fate::Unused { .. }) => known(LOST, None),
        Some(Fate::Void) => known(VOID, None),
        None => {
            let said: Vec<String> = got.told.iter().map(|(n, f)| format!("{} {}", n.said(), f.as_ref().map_or_else(|e| e.detail(), |f| format!("{f:?}")))).collect();
            Err(Fault::down("A2", "E_CHAIN_DISAGREE", format!("这一笔的去向未能确认:{}", said.join(";"))))
        }
    }
}

fn row(x: &Found, word: &str, block: Option<u64>) -> crate::fault::Rows {
    let mut m = vec![("state", s(word)), ("tx", s(&x.tx))];
    m.extend(block.map(|b| ("block", Out::N(b))));
    m
}

fn check(c: &Ctx, f: &Flags) -> R<Out> {
    let x = found(c, f)?;
    let net = c.net(x.chain)?;
    let got = fared_of(c, &net, &x)?;
    match got.unrecorded {
        Some(why) if c.writer_here().is_ok() => Err(why),
        _ => Ok(ok(row(&x, got.word, got.block))),
    }
}

pub struct Fared {
    pub word: &'static str,
    pub block: Option<u64>,
    pub unrecorded: Option<Fault>,
}

fn fared_of(c: &Ctx, net: &miknah_chain::Net, x: &Found) -> R<Fared> {
    let Known { word, block, .. } = judged(c, net, x)?;
    let over = [INCLUDED, REVERTED, VOID].contains(&word) && field(&x.record, "state") == Some(SUBMITTED);
    let unrecorded = if over { c.writer_here().and_then(|()| settle(c, &x.who, &x.tx, word, block)).err() } else { None };
    Ok(Fared { word, block, unrecorded })
}

pub fn fared(c: &Ctx, net: &miknah_chain::Net, who: &str, record: &Record) -> R<Fared> {
    fared_of(c, net, &Found { who: who.to_string(), tx: format!("0x{}", record.id), chain: net.chain(), record: record.clone() })
}

fn not_void(x: &Found, word: &str, block: Option<u64>) -> Fault {
    let why = match word {
        SUBMITTED => "节点仍持有该交易",
        INCLUDED => "该交易已上链",
        REVERTED => "该交易已上链,但链上没有执行",
        _ => "该交易已作废",
    };
    let m = row(x, word, block).into_iter().filter(|(k, _)| *k != "tx").collect();
    Fault::down("A2", "E_WATCH_NOT_VOID", format!("{}:{why}", x.tx)).with(m)
}

fn give_up(c: &Ctx, f: &Flags) -> R<Out> {
    let x = found(c, f)?;
    let net = c.net(x.chain)?;
    let Known { word, block, another_landed } = judged(c, &net, &x)?;
    if ![LOST, VOID].contains(&word) {
        return Err(not_void(&x, word, block));
    }
    crate::stop::signs()?;
    if let Some(nonce) = field(&x.record, "nonce").and_then(|n| n.parse().ok()).filter(|_| !another_landed) {
        let deed = deed_of(&x.record)?;
        let own = if x.by_this_key() { Some(c.signer_here(x.chain, Purpose::Send)?) } else { signer(c, &x, &deed).ok() };
        if let Some(s) = own {
            chain_send::void(c.chain_home()?, &net, &s, &deed, nonce)?;
        }
    }
    settle(c, &x.who, &x.tx, VOID, None)?;
    Ok(ok(row(&x, VOID, None)))
}

fn handled(c: &Ctx, f: &Flags) -> R<Out> {
    let x = found(c, f)?;
    let word = field(&x.record, "state").unwrap_or(SUBMITTED).to_string();
    if word == SUBMITTED {
        return Err(Fault::State(format!("{} 还没有结果,请先用 direct-check 核它的去向", x.tx)));
    }
    crate::send::marked(c, &x.who, &x.tx, crate::send::HANDLED, "1")?;
    Ok(ok(vec![("handled", Out::B(true)), ("state", s(word)), ("tx", s(&x.tx))]))
}

fn gap(c: &Ctx, run: &Sending<'_>, x: &Found) -> R<()> {
    let Some(nonce) = field(&x.record, "nonce").and_then(|n| n.parse().ok()) else { return Ok(()) };
    let mut sent = Vec::new();
    for r in crate::send::open_sends(c, &x.who, x.chain)?.iter().filter(|r| sent_by(r, &x.who).eq_ignore_ascii_case(&run.who)) {
        let Some(n) = field(r, "nonce").and_then(|n| n.parse().ok()) else { continue };
        sent.push((n, miknah_standard::order::b32_of("交易号", &format!("0x{}", r.id))?));
    }
    Ok(chain_send::gap(&run.net, &addr_of("发送者", &run.who)?, &sent, nonce).map_err(|f| match f {
        miknah_chain::Fault::NonceGap(_) => Fault::from(f).with(vec![("nonce", Out::N(nonce))]),
        f => f.into(),
    })?)
}

fn signer(c: &Ctx, x: &Found, deed: &chain_send::Deed) -> R<miknah_vault::sign::Signer> {
    if x.by_this_key() {
        return c.signer(x.chain, Purpose::Send);
    }
    c.left_to_the_desktop()?;
    let from = sent_by(&x.record, &x.who);
    let theirs = miknah_vault::sign::Signer::former(c.session()?, from, &x.who).map_err(|_| by_a_former_key(x))?;
    if theirs.may(x.chain, deed.to, &deed.data) { Ok(theirs) } else { Err(by_a_former_key(x)) }
}

fn rest_now(run: &Sending<'_>, deed: chain_send::Deed) -> R<chain_send::Deed> {
    if deed.again != chain_send::Again::Rest {
        return Ok(deed);
    }
    let (value, _) = chain_send::rest_of(&run.net, &addr_of("发送者", &run.who)?, &deed, 0, run.at()?)?;
    Ok(chain_send::Deed { value: if value > 0 { value } else { deed.value }, ..deed })
}

fn by_a_former_key(x: &Found) -> Fault {
    Fault::Precheck { gate: Gate::Current.word(), why: format!("{} 是由已换下的钥 {} 发出的,不能重发", x.tx, sent_by(&x.record, &x.who)).into(), contract: None }
}

fn resend(c: &Ctx, f: &Flags) -> R<Out> {
    let x = found(c, f)?;
    let run = Sending { who: sent_by(&x.record, &x.who).to_ascii_lowercase(), ..Sending::on(c, x.chain)? };
    let deed = deed_of(&x.record)?;
    let Known { word, block, .. } = judged(c, &run.net, &x)?;
    if f.on("--raise") {
        return raised(c, &run, &x, &deed, word, block);
    }
    if word != LOST {
        return Err(not_void(&x, word, block));
    }
    let signer = signer(c, &x, &deed)?;
    let deed = rest_now(&run, deed)?;
    gap(c, &run, &x)?;
    let to = hex_of(&deed.to);
    if let Err(said) = view::preview(&run.net, &run.who, &to, &hex_of(&deed.data), run.at()?)? {
        let r = miknah_standard::fault::Refusal::of(&said, None);
        if miknah_standard::fund::deadline_passed(r.name) {
            return Err(Fault::down("A1", "E_RESEND_LATE", "该操作的期限已过,未重发"));
        }
        return Err(miknah_standard::fault::Fault::Precheck { gate: Gate::of(r.name), refusal: r, why: "重发之前的预演".into() }.into());
    }
    let mut m = row(&x, LOST, None);
    m.push(("was", s(&x.tx)));
    if !c.flags.sends() {
        m.retain(|(k, _)| *k != "tx");
        m.extend([("sent", Out::B(false)), ("tx", called(&to, &deed.data)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    let more: Vec<(String, String)> = CARRIED.into_iter().filter_map(|k| Some((k.to_string(), field(&x.record, k)?.to_string()))).collect();
    let what = field(&x.record, "what").unwrap_or_default();
    let one = run.errand_by(&signer, &deed, &crate::send::Errand::plain(what, &more, c.flags.wait()?))?;
    if !one.tx.eq_ignore_ascii_case(&x.tx) {
        settle(c, &x.who, &x.tx, VOID, None)?;
    }
    m.retain(|(k, _)| !matches!(*k, "state" | "tx"));
    m.extend([("sent", Out::B(true)), ("state", s(if one.block.is_some() { INCLUDED } else { SUBMITTED })), ("tx", s(&one.tx))]);
    m.extend(one.block.map(|b| ("block", Out::N(b))));
    m.extend(one.rows());
    m.push(("txs", run.txs()));
    Ok(ok(m))
}

fn most(f: &chain_send::Fees) -> Out {
    s(f.cap_wei().to_string())
}

fn raised(c: &Ctx, run: &Sending<'_>, x: &Found, deed: &chain_send::Deed, word: &str, block: Option<u64>) -> R<Out> {
    if [INCLUDED, REVERTED].contains(&word) && field(&x.record, "state") == Some(SUBMITTED) {
        settle(c, &x.who, &x.tx, word, block)?;
    }
    if word != SUBMITTED {
        return Err(not_void(x, word, block));
    }
    let signer = signer(c, x, deed)?;
    gap(c, run, x)?;
    let was = chain_send::signed_as(c.chain_home()?, x.chain, &signer, deed, &x.tx).ok_or_else(|| Fault::named("E_TX_NO_CALL", "该记录没有保存签过的原文,不能加价"))?;
    let fees = chain_send::raising(c.chain_home()?, &run.net, &signer, deed, was.nonce, &was.fees)?;
    let mut m = vec![("fees", Out::O(vec![("maxFee", s(fees.max_fee.to_string())), ("most", most(&fees)), ("priorityFee", s(fees.priority.to_string())), ("wasMost", most(&was.fees))])), ("state", s(SUBMITTED)), ("was", s(&x.tx))];
    if !c.flags.sends() {
        m.extend([("sent", Out::B(false)), ("tx", called(&hex_of(&deed.to), &deed.data)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    crate::stop::leave()?;
    let carried = |tx: &str| {
        let mut r = x.record.clone();
        let now = chain_send::signed_as(c.chain_home().ok()?, x.chain, &signer, deed, tx).filter(|n| n.value != was.value)?;
        r.fields.iter_mut().filter(|(k, v)| k == "value" || k == "amount" && *v == was.value.to_string()).for_each(|(_, v)| *v = now.value.to_string());
        Some(r)
    };
    let note = |tx: &str| run.renoted(carried(tx).as_ref().unwrap_or(&x.record), tx, fees.gas_limit).map_err(|f| miknah_chain::Fault::Usage(format!("本机记录:{} {}", f.token(), f.detail())));
    let tx = chain_send::replace(c.chain_home()?, &run.net, &signer, deed, &was.fees, was.nonce, &note)?;
    crate::send::marked(c, &x.who, &x.tx, crate::send::REPLACED, &tx)?;
    m.extend([("sent", Out::B(true)), ("tx", s(&tx)), ("nonce", Out::N(was.nonce)), ("txs", run.txs())]);
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "direct-check" => check(c, f),
        "direct-give-up" => give_up(c, f),
        "direct-handled" => handled(c, f),
        "direct-resend" => resend(c, f),
        _ => return None,
    })
}
