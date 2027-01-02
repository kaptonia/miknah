use miknah_fundset::ways::{self, Edit};
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_scan::{consents, succession};
use miknah_standard::chain::Asked;
use miknah_standard::fund;
use miknah_standard::order::hex_of;
use miknah_store::record::Kind;
use miknah_terms::derive::{offer, Party};
use miknah_terms::u256::U256;

use crate::answer::{ok, s};
use crate::book;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::send::{called, Sending};
use crate::shared::Flags;

fn token_of(c: &Ctx, f: &Flags, chain: u64) -> R<String> {
    if let Some(t) = f.one("--token") {
        return Ok(t.to_ascii_lowercase());
    }
    c.session()?;
    let first = k7::network_of(chain).and_then(|n| n.tokens.first().map(|t| t.address.to_ascii_lowercase()));
    first.or_else(|| miknah_vault::tokens::list(&c.data).into_iter().find(|t| t.chain == chain).map(|t| t.address.to_ascii_lowercase())).ok_or_else(|| Fault::Arg("这条链没有出厂的结算币,要 --token".into()))
}

type Unscanned = Vec<(u64, String)>;

struct Used {
    rows: Out,
    promised: U256,
    reserve: U256,
    unscanned: Unscanned,
}

fn in_use(c: &Ctx, asked: &Asked<'_>, token: &str, fund: &str) -> R<Used> {
    let chain = asked.net.chain();
    let got = crate::contracts::owned_on(c, asked.net)?;
    let mut unscanned = got.unscanned;
    let (mut contracts, mut reserve) = (Vec::new(), U256::ZERO);
    for x in got.rows {
        let o = match book::open_at(c, asked.net.clone(), asked.at, &x.instance) {
            Ok(o) => o,
            Err(e) if matches!(e.token(), book::E_CONTRACT_NONE | "E_CONTRACT_PENDING") => continue,
            Err(e) => {
                unscanned.push((chain, e.token().to_string()));
                continue;
            }
        };
        let (d, l) = (&o.contract.deal, &o.live);
        let mine = d.offer().token.eq_ignore_ascii_case(token) && miknah_standard::consent::fund_now(d, l, c.party).eq_ignore_ascii_case(fund);
        if mine && matches!(l.status.phase, 1 | 2) {
            reserve = miknah_standard::ladder::plus(&reserve, &miknah_standard::ladder::respond_reserve(d, l, c.party.number()));
            let mut m = vec![("contractId", s(hex_of(&d.id))), ("instance", s(&d.instance)), ("number", s(book::number_of(chain, &d.instance)))];
            m.extend(Some(crate::contracts::title_of(&o.contract)).filter(|t| !t.is_empty()).map(|t| ("title", s(t))));
            contracts.push(Out::O(m));
        }
    }
    let promised = promised(c, asked, token, fund, None)?;
    let sum = promised.iter().fold(U256::ZERO, |x, p| miknah_standard::ladder::plus(&x, &p.stake));
    let offers = promised.into_iter().map(|p| {
        let mut m = vec![("amount", s(p.stake.to_dec())), ("expiry", Out::N(p.expiry)), ("id", s(p.id))];
        m.extend((!p.title.is_empty()).then(|| ("title", s(p.title))));
        Out::O(m)
    });
    Ok(Used { rows: Out::O(vec![("contracts", Out::A(contracts)), ("offers", Out::A(offers.collect()))]), promised: sum, reserve, unscanned })
}

pub struct Promised {
    pub id: String,
    pub title: String,
    pub expiry: u64,
    pub stake: U256,
}

pub fn promised(c: &Ctx, asked: &Asked<'_>, token: &str, fund: &str, but: Option<&str>) -> R<Vec<Promised>> {
    let now = miknah_chain::view::now(asked.net, asked.at)?.0.timestamp;
    let mut out = Vec::new();
    for r in book::list(c, if c.party == Party::Serving { Kind::Offer } else { Kind::OfferReceived })?.into_iter().filter(|r| Some(r.id.as_str()) != but) {
        let p = crate::drafts::payload_of(c, &r)?;
        let t = &p.payload.terms;
        let (from, pick) = match c.party {
            Party::Serving => (t.serving_fund.clone(), None),
            Party::Paying => match crate::offers::stored_receipt(c, &r)? {
                Some(x) => (x.paying_fund, Some(x.pick)),
                None => continue,
            },
        };
        let under = if c.party == Party::Serving { &t.serving_key } else { &from };
        let here = t.chain_id == asked.net.chain() && t.token.eq_ignore_ascii_case(token);
        let from = if here && from.eq_ignore_ascii_case(under) { asked.current(&from)? } else { from.clone() };
        let here = here && from.eq_ignore_ascii_case(fund) && (crate::offers::could_open(c, asked, &r, &p.payload)?);
        if here && !miknah_standard::offered::expired(now, t.expiry) && !asked.taken(&offer(t)?.struct_hash())? {
            let stake = match pick {
                None => crate::offers::staked(asked, t)?,
                Some(n) => crate::offers::stake(asked, t, n, Party::Paying)?,
            };
            out.push(Promised { title: book::title(&p.payload.document), id: r.id, expiry: t.expiry, stake });
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    pub balance: String,
    pub allowance: String,
    pub free: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coin {
    pub token: String,
    pub held: Result<Held, (String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glance {
    pub bound: bool,
    pub coins: Vec<Coin>,
}

pub fn glance(c: &Ctx, chain: u64) -> R<Glance> {
    glanced(c, chain).map_err(Fault::of_a_read)
}

fn glanced(c: &Ctx, chain: u64) -> R<Glance> {
    let (who, fund) = (c.party_on(chain)?, c.fund(chain)?);
    let net = c.net(chain)?;
    let asked = Asked { net: &net, at: miknah_chain::view::height(&net)?.0 };
    let bound = fund.eq_ignore_ascii_case(&who) || asked.bound(&who, &fund)?;
    let held = |token: &str| -> R<Held> {
        let Some(balance) = asked.held_one(token, &fund)? else { return Err(Fault::down("A1", miknah_vault::tokens::R_NO_CODE, token)) };
        let allowance = asked.allowance(token, &fund)?;
        let free = if balance.cmp_u(&allowance) == core::cmp::Ordering::Less { balance } else { allowance };
        Ok(Held { balance: balance.to_dec(), allowance: allowance.to_dec(), free: free.to_dec() })
    };
    let coins = miknah_vault::tokens::on_chain(&miknah_vault::tokens::list(&c.data), chain).into_iter().map(|t| {
        let token = t.address.to_ascii_lowercase();
        Coin { held: held(&token).map_err(Fault::of_a_read).map_err(|f| (f.token().to_string(), f.detail())), token }
    });
    Ok(Glance { bound, coins: coins.collect() })
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let token = token_of(c, f, chain)?;
    let (who, fund) = (c.party_on(chain)?, c.fund(chain)?);
    let net = c.net(chain)?;
    let (at, reading) = miknah_chain::view::height(&net)?;
    let asked = Asked { net: &net, at };
    let own = fund.eq_ignore_ascii_case(&who);
    let bound = own || asked.bound(&who, &fund)?;
    let (balance, allowance) = (asked.balance(&token, &fund)?, asked.allowance(&token, &fund)?);
    let least = if balance.cmp_u(&allowance) == core::cmp::Ordering::Less { balance } else { allowance };
    let used = in_use(c, &asked, &token, &fund)?;
    let keys = bound_keys(c, &asked, &fund);
    let mut m = vec![
        ("agreement", s(if reading.single() { "single" } else { "agreed" })),
        ("allowance", s(allowance.to_dec())),
        ("available", s(miknah_standard::ladder::less(&least, &used.promised).to_dec())),
        ("balance", s(balance.to_dec())),
        ("bound", Out::B(bound)),
        ("boundKeys", keys.map_or(Out::Null, |k| bound_row(&k))),
        ("chainId", Out::N(chain)),
        ("exposed", crate::offers::exposed(c, &net, at)?),
        ("fund", s(fund)),
        ("inUse", used.rows),
        ("own", Out::B(own)),
        ("reserve", if used.unscanned.is_empty() { s(used.reserve.to_dec()) } else { Out::Null }),
        ("token", s(token)),
    ];
    m.extend(not_scanned(&used.unscanned));
    let proposals = crate::company::elsewhere(c, &net)?;
    m.extend((!proposals.is_empty()).then(|| ("proposals", Out::A(proposals.iter().map(crate::company::kept_row).collect()))));
    Ok(ok(m))
}

fn not_scanned(rows: &[(u64, String)]) -> crate::fault::Rows {
    if rows.is_empty() { Vec::new() } else { vec![("unscanned", crate::contracts::unscanned_row(rows))] }
}

fn bind(c: &Ctx) -> R<Out> {
    let chain = c.chain()?;
    let (who, fund) = (c.party_on(chain)?, c.fund(chain)?);
    if fund.eq_ignore_ascii_case(&who) {
        return Err(Fault::down("A1", "E_FUND_OWN", "金库就是本席的钥,无须绑定"));
    }
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let bound = Asked { net: &net, at }.bound(&who, &fund)?;
    Ok(ok(binding(chain, &who, &fund, bound)?))
}

fn binding(chain: u64, who: &str, fund: &str, bound: bool) -> R<crate::fault::Rows> {
    let deed = fund::binding(who)?;
    let to = hex_of(&deed.to);
    Ok(vec![("bound", Out::B(bound)), ("call", called(&to, &deed.data)), ("chainId", Out::N(chain)), ("fund", s(fund)), ("qr", s(format!("ethereum:{to}@{chain}/acceptFunding?address={who}")))])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known {
    Ours(String),
    Book(String),
    Nobody,
}

impl Known {
    pub const fn word(&self) -> &'static str {
        match self {
            Known::Ours(_) => "own",
            Known::Book(_) => "book",
            Known::Nobody => "unknown",
        }
    }
}

pub const E_BOUND_UNKNOWN: &str = "E_FUND_BOUND_UNKNOWN";
pub const E_BOUND_UNREAD: &str = "E_FUND_BOUND_UNREAD";

pub fn known(c: &Ctx, key: &str) -> Known {
    if let Ok((row, _)) = miknah_vault::records::seat_of(key) {
        return Known::Ours(row.label);
    }
    let book = crate::labels::entries(c).unwrap_or_default();
    book.into_iter().find(|e| e.address.eq_ignore_ascii_case(key)).map_or(Known::Nobody, |e| Known::Book(e.label))
}

pub fn bound_keys(c: &Ctx, asked: &Asked<'_>, fund: &str) -> R<Vec<(String, Known)>> {
    let (rows, _) = miknah_chain::logs::bound_to(asked.net, fund, miknah_chain::seam::Upto::Block(asked.at))?;
    let mut out: Vec<(String, Known)> = Vec::new();
    for r in &rows {
        let topic = r.get("topics").and_then(miknah_literals::json::In::as_arr).and_then(|t| t.get(1)).and_then(miknah_literals::json::In::as_str).unwrap_or_default();
        let key = format!("0x{}", topic.get(26..66).ok_or_else(|| Fault::State(format!("绑定事件读不成:{topic}")))?).to_ascii_lowercase();
        if !out.iter().any(|(k, _)| *k == key) {
            out.push((key.clone(), known(c, &key)));
        }
    }
    Ok(out)
}

fn bound_row(rows: &[(String, Known)]) -> Out {
    Out::A(
        rows.iter()
            .map(|(k, w)| {
                let mut m = vec![("key", s(k)), ("known", s(w.word()))];
                m.extend(match w {
                    Known::Ours(l) | Known::Book(l) => Some(("label", s(l))),
                    Known::Nobody => None,
                });
                Out::O(m)
            })
            .collect(),
    )
}

pub fn no_stranger(got: &R<Vec<(String, Known)>>) -> R<()> {
    match got {
        Err(e) => Err(Fault::named(E_BOUND_UNREAD, format!("{}: {}", e.token(), e.detail()))),
        Ok(rows) => match rows.iter().find(|(_, w)| *w == Known::Nobody) {
            Some((k, _)) => Err(Fault::named(E_BOUND_UNKNOWN, k.clone()).with(vec![("boundKeys", bound_row(rows))])),
            None => Ok(()),
        },
    }
}

const NAME_LONGEST: usize = 64;

fn said_name(raw: &str) -> Option<String> {
    let hex = raw.trim_start_matches("0x");
    let word = |i: usize| hex.get(i * 64..(i + 1) * 64).and_then(|w| u64::from_str_radix(w.get(48..)?, 16).ok().filter(|_| w[..48].bytes().all(|b| b == b'0')));
    let bytes = |from: usize, n: usize| (0..n).map(|i| u8::from_str_radix(hex.get(from + i * 2..from + i * 2 + 2)?, 16).ok()).collect::<Option<Vec<u8>>>();
    let held = match (word(0), word(1)) {
        (Some(32), Some(n)) => bytes(128, usize::try_from(n).ok().filter(|n| *n <= 4 * NAME_LONGEST)?)?,
        _ if hex.len() == 64 => bytes(0, 32)?.into_iter().take_while(|b| *b != 0).collect(),
        _ => return None,
    };
    let shown: String = String::from_utf8(held).ok()?.chars().filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')).take(NAME_LONGEST).collect();
    Some(shown.trim().to_string()).filter(|s| !s.is_empty())
}

fn token_name(net: &miknah_chain::Net, token: &str, at: u64) -> Option<String> {
    miknah_chain::view::call(net, token, "0x06fdde03", at).ok().and_then(|(raw, _)| said_name(&raw))
}

fn allow(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let run = Sending::on(c, chain)?;
    let token = f.need("--token")?.to_ascii_lowercase();
    let want = f.amount(|| c.decimals(chain, &token))?.ok_or_else(|| Fault::Arg("要 --amount 或 --amount-text".into()))?;
    let fund = c.fund(chain)?;
    let asked = Asked { net: &run.net, at: run.at()? };
    let was = asked.allowance(&token, &fund)?;
    let companys = c.company_at(chain)?.is_some();
    if companys && !crate::company::exporting(c) && c.flags.sends() {
        return Err(crate::company::proposes(None));
    }
    let bound = (!companys && !fund.eq_ignore_ascii_case(&run.who)).then(|| bound_keys(c, &asked, &fund));
    if let Some(b) = bound.as_ref().filter(|_| !want.is_zero()) {
        no_stranger(b)?;
    }
    let used = in_use(c, &asked, &token, &fund)?;
    let steps = fund::steps(&run.net, &token, &fund, &want, asked.at)?;
    let mut m = vec![("action", s("approve")), ("allowance", s(want.to_dec())), ("chainId", Out::N(chain)), ("fund", s(&fund)), ("inUse", used.rows), ("token", s(&token)), ("was", s(was.to_dec()))];
    m.extend(bound.and_then(R::ok).map(|b| ("boundKeys", bound_row(&b))));
    m.extend(not_scanned(&used.unscanned));
    m.extend(token_name(&run.net, &token, asked.at).map(|n| ("tokenName", s(n))));
    if crate::company::exporting(c) {
        m.extend(crate::company::allow(&run, &token, &want, &was)?);
        return Ok(ok(m));
    }
    let calls = || Out::A(steps.iter().map(|d| called(&token, &d.data)).collect());
    if companys {
        m.extend([("sent", Out::B(false)), ("why", s(crate::company::E_PROPOSES))]);
        return Ok(ok(m));
    }
    if !fund.eq_ignore_ascii_case(&run.who) {
        let spent = |i: usize| if i + 1 == steps.len() { want.to_dec() } else { "0".to_string() };
        let paper = |i: usize| s(format!("ethereum:{token}@{chain}/approve?address={}&uint256={}", k7::LOGIC, spent(i)));
        let steps = steps.clone();
        let calls = || Out::A(steps.iter().map(|d| called(&token, &d.data)).collect());
        m.extend([("call", calls()), ("qr", Out::A((0..steps.len()).map(paper).collect()))]);
        if c.flags.sends() {
            return Err(Fault::named("E_FUND_NOT_YOURS", format!("金库 {fund} 不是本席的钥,请由它自己的钱包发送")).with(m));
        }
        m.extend([("sent", Out::B(false)), ("why", s("E_FUND_NOT_YOURS"))]);
        return Ok(ok(m));
    }
    if !c.flags.sends() {
        m.extend([("calls", calls()), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    if want == was {
        m.extend([("already", Out::B(true)), ("sent", Out::B(false))]);
        return Ok(ok(m));
    }
    let mut last = None;
    for (i, d) in steps.iter().enumerate() {
        last = Some(if i + 1 < steps.len() { run.step(d, &[])? } else { run.deed(d, "approve", &[])? });
    }
    m.push(("sent", Out::B(true)));
    m.extend(last.map(|o| o.rows()).unwrap_or_default());
    m.push(("txs", run.txs()));
    Ok(ok(m))
}

fn history(c: &Ctx, f: &Flags) -> R<Out> {
    let chain = c.chain()?;
    let me = c.who()?;
    let who = f.one("--who").map_or_else(|| me.clone(), str::to_ascii_lowercase);
    let net = c.net(chain)?;
    let at = miknah_chain::view::height(&net)?.0;
    let keys = if who == me { c.keys_on(chain)? } else { vec![who.clone()] };
    let (mut cases, mut unscanned) = (Vec::new(), Vec::new());
    for party in [Party::Serving, Party::Paying] {
        let mut got = crate::contracts::found(std::slice::from_ref(&net), party, &keys, &[])?;
        unscanned.append(&mut got.unscanned);
        for (_, o) in got.contracts {
            cases.push((o.block, Out::O(vec![("block", Out::N(o.block)), ("contractId", s(hex_of(&o.contract_id))), ("instance", s(&o.instance)), ("number", s(book::number_of(chain, &o.instance))), ("seat", s(party.name())), ("tx", s(&o.tx))])));
        }
    }
    cases.sort_by_key(|(b, _)| *b);
    let held = crate::fault::present(miknah_vault::store::read_consents(&c.data, &me))?.unwrap_or_default();
    let w = consents::watch(&net, &keys, &held, &[], net.standard_from(), at)?;
    let mut said = Vec::new();
    for x in &w.rows {
        let digest = hex_of(&x.digest);
        let own = held.find(chain, &digest);
        said.push(Out::O(vec![("block", Out::N(x.block)), ("digest", s(&digest)), ("key", s(&x.key)), ("local", Out::B(own.is_some_and(|o| o.own))), ("tx", s(&x.tx))]));
    }
    let lines = succession::lines(&net, &keys, at)?;
    let mut line: Vec<(u64, Out)> = lines.declarations.iter().map(|d| (d.block_number, Out::O(vec![("block", Out::N(d.block_number)), ("key", s(&d.emitter)), ("kind", s("Declared")), ("to", s(&d.to))]))).collect();
    line.extend(lines.accessions.iter().map(|a| (a.block_number, Out::O(vec![("block", Out::N(a.block_number)), ("key", s(&a.emitter)), ("kind", s("Acceded")), ("to", s(&a.holder))]))));
    line.sort_by_key(|(b, _)| *b);
    let rows = |v: Vec<(u64, Out)>| Out::A(v.into_iter().map(|(_, o)| o).collect());
    let mut m = vec![("chainId", Out::N(chain)), ("consentsRead", Out::B(w.read.is_ok())), ("history", Out::O(vec![("cases", rows(cases)), ("consents", Out::A(said)), ("keys", rows(line))])), ("who", s(who))];
    m.extend(not_scanned(&unscanned));
    Ok(ok(m))
}

fn switched(f: &Flags) -> R<Option<bool>> {
    f.one("--own").map(|_| crate::shared::flag_on(f, "--own")).transpose()
}

fn again(f: &Flags, given: &str, must: bool) -> R<()> {
    match f.one("--again") {
        Some(b) if !b.trim().eq_ignore_ascii_case(given.trim()) => Err(Fault::down("H2", "E_VAULT_ADDRESS", "两次填写的地址不一致")),
        None if must => Err(Fault::Arg("地址要给两遍:--again 再给一次".into())),
        _ => Ok(()),
    }
}

fn pending(c: &Ctx) -> R<u64> {
    if c.party == Party::Serving {
        return crate::renew::elsewhere(c);
    }
    let ways = c.ways()?;
    let kept = book::all_kept(c)?;
    let mut nets = crate::offers::Nets::new(c);
    let mut taken = |t: &miknah_terms::doc::Terms| -> R<bool> {
        let (net, at) = nets.on(t.chain_id)?;
        Ok(Asked { net: &net, at }.taken(&offer(t)?.struct_hash())?)
    };
    let mut n = 0;
    for r in book::list(c, Kind::OfferReceived)? {
        let t = crate::drafts::payload_of(c, &r)?.payload.terms;
        let stale = crate::offers::stored_receipt(c, &r)?.is_some_and(|x| !x.paying_fund.eq_ignore_ascii_case(&ways.fund.at));
        let waits = stale && t.expiry > c.now && !kept.iter().any(|k| k.deal.offer().terms_hash == t.terms_hash);
        n += u64::from(waits && !taken(&t).unwrap_or(false));
    }
    Ok(n)
}

fn fund_set(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who()?;
    let (fund, fund_own) = (f.one("--fund").map(str::to_string), switched(f)?);
    if let Some(a) = &fund {
        again(f, a, false)?;
    }
    let ways = ways::save(&c.data, &c.writer, c.now, c.seat, &who, &Edit { fund, fund_own, ..Edit::default() })?;
    let mut m = ways::fund_rows(&ways);
    if let Some(at) = ways.fund.set().filter(|_| !ways.fund.own) {
        let read = || -> R<bool> {
            let net = c.net(c.chain()?)?;
            let at_block = miknah_chain::view::height(&net)?.0;
            Ok(Asked { net: &net, at: at_block }.bound(&who, at)?)
        };
        m.extend(read().ok().map(|b| ("bound", Out::B(b))));
    }
    m.push(("resignsPending", Out::N(pending(c)?)));
    Ok(ok(m))
}

pub const E_PAYOUT_CONTRACT: &str = "E_PAYOUT_CONTRACT";

const DELEGATED: [u8; 3] = [0xef, 0x01, 0x00];

pub fn contract_on(c: &Ctx, address: &str) -> R<Option<u64>> {
    let address = address.trim().to_ascii_lowercase();
    if !miknah_galeed::hexform::is_hex20(&address) {
        return Ok(None);
    }
    let read = |chain: u64| -> R<bool> {
        let net = c.net(chain)?;
        let code = miknah_chain::view::code(&net, &address, miknah_chain::view::height(&net)?.0)?.0;
        Ok(!code.is_empty() && !code.starts_with(&DELEGATED))
    };
    Ok(crate::consents::home_chains(c)?.into_iter().find(|chain| read(*chain).unwrap_or(false)))
}

fn payout_set(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who()?;
    let (payout, payout_own) = (f.one("--payout").map(str::to_string), switched(f)?);
    if let Some(a) = &payout {
        again(f, a, true)?;
    }
    if let Some(a) = payout.as_deref() {
        if let Some(chain) = contract_on(c, a)? {
            return Err(Fault::named(E_PAYOUT_CONTRACT, format!("{} 在第 {chain} 条链上是一份合同", a.to_ascii_lowercase())));
        }
    }
    let ways = ways::save(&c.data, &c.writer, c.now, c.seat, &who, &Edit { payout, payout_own, ..Edit::default() })?;
    let mut m = ways::payout_rows(&ways, &who);
    m.push(("resignsPending", Out::N(pending(c)?)));
    Ok(ok(m))
}

fn payout_show(c: &Ctx) -> R<Out> {
    let w = match c.asked_chain {
        Some(chain) => c.ways_on(chain)?,
        None => c.ways()?,
    };
    Ok(ok(ways::payout_rows(&w, &c.who()?)))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "fund-show" => show(c, f),
        "fund-set" => fund_set(c, f),
        "payout-set" => payout_set(c, f),
        "payout-show" => payout_show(c),
        "fund-bind" => bind(c),
        "fund-allow" => allow(c, f),
        "history" => history(c, f),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_coins_own_name_is_read_in_either_form_and_nothing_in_it_can_turn_the_line_round() {
        let word = |n: usize| format!("{n:064x}");
        let text = |t: &str| format!("0x{}{}{:0<64}", word(32), word(t.len()), t.bytes().map(|b| format!("{b:02x}")).collect::<String>());
        assert_eq!(said_name(&text("USD Coin")), Some("USD Coin".into()), "victim: one who grants an allowance on a coin he took for another");
        assert_eq!(said_name(&format!("0x{:0<64}", "4d616b6572")), Some("Maker".into()));
        assert_eq!(said_name(&text("USD\u{202e}nioC")), Some("USDnioC".into()));
        assert_eq!((said_name("0x"), said_name(&text("")), said_name(&format!("0x{}{}", word(32), word(1 << 40)))), (None, None, None));
    }

    #[test]
    fn an_outside_fund_is_told_the_one_call_its_own_wallet_makes() {
        let (key, fund) = (format!("0x{}", "11".repeat(20)), format!("0x{}", "22".repeat(20)));
        let m = Out::O(binding(8453, &key, &fund, false).expect("a call"));
        let text = String::from_utf8(miknah_literals::json::write(&m)).expect("utf-8");
        let to = k7::LOGIC.to_ascii_lowercase();
        assert!(text.contains(&format!("ethereum:{to}@8453/acceptFunding?address={key}")), "{text}");
        assert!(text.contains(&format!("{}{}", "0".repeat(24), "11".repeat(20))) && text.contains(&format!("\"to\":\"{to}\"")), "victim: one whose fund binds itself to another key: {text}");
        assert!(text.contains("\"bound\":false"));
    }
}
