use miknah_chain::Net;
use miknah_cli::answer::s;
use miknah_cli::fault::{Fault, Rows, R};
use miknah_cli::funds::Glance;
use miknah_cli::home::Ctx;
use miknah_cli::rotate::list;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_standard::chain::{Asked, Live};
use miknah_standard::order::Deal;
use miknah_standard::worth::{self, Worth};
use miknah_standard::ladder;
use miknah_terms::u256::U256;
use miknah_vault::chains as cs;

use crate::purse::{chain_now, height, said, Said};

pub const ONE_ETH: u128 = 1_000_000_000_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coin {
    pub token: String,
    pub label: String,
    pub decimals: Option<u8>,
    pub have: Result<String, Said>,
    pub worth: Worth,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Former {
    pub key: String,
    pub coins: Vec<(Option<String>, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    pub instance: String,
    pub title: String,
    pub token: String,
    pub who: String,
    pub amount: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waiting {
    pub token: String,
    pub id: String,
    pub title: String,
    pub stake: String,
}

#[derive(Clone, Debug)]
pub struct Place {
    pub instance: String,
    pub title: String,
    pub deal: Deal,
    pub live: Live,
}

#[derive(Clone, Debug, Default)]
pub struct Contracts {
    pub places: Vec<(u64, Place)>,
    pub unread: Vec<(u64, String)>,
}

impl Contracts {
    fn on(&self, chain: u64) -> (Vec<Place>, Option<String>) {
        (self.places.iter().filter(|(c, _)| *c == chain).map(|(_, p)| p.clone()).collect(), self.unread.iter().find(|(c, _)| *c == chain).map(|(_, w)| w.clone()))
    }
}

pub fn contracts_of(t: &miknah_cli::standing::Table) -> Contracts {
    use miknah_contracts::table::At;
    let mut out = Contracts { places: Vec::new(), unread: t.read.unread.clone() };
    for r in &t.rows {
        match &r.at {
            At::Stands(x) => out.places.push((r.chain, Place { instance: r.instance.clone(), title: r.title.clone().unwrap_or_default(), deal: x.deal.clone(), live: x.read.live(&x.live) })),
            At::Unread(why) if !out.unread.iter().any(|(c, _)| *c == r.chain) => out.unread.push((r.chain, why.clone())),
            At::Reading if !out.unread.iter().any(|(c, _)| *c == r.chain) => out.unread.push((r.chain, "E_CHAIN_UNREAD".to_string())),
            _ => {}
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct Read {
    pub native: String,
    pub native_worth: Worth,
    pub eth_cents: Option<U256>,
    pub coins: Vec<Coin>,
    pub fund: Option<Result<Glance, Said>>,
    pub held: Result<Vec<(String, U256)>, Said>,
    pub owed: Result<Vec<Owed>, Said>,
    pub formers: Result<Vec<Former>, Said>,
    pub waiting: Result<Vec<Waiting>, Said>,
    pub held_cents: U256,
    pub free_cents: U256,
}

#[derive(Clone, Debug)]
pub struct OnChain {
    pub chain: u64,
    pub key: String,
    pub trade: bool,
    pub got: Result<Read, Said>,
}

impl OnChain {
    pub fn cents(&self) -> U256 {
        self.got.as_ref().map_or(U256::ZERO, |r| worth::total(r.coins.iter().map(|c| &c.worth)).0)
    }

    pub fn whole(&self) -> bool {
        self.troubles().is_empty()
    }

    pub fn troubles(&self) -> Vec<Said> {
        match &self.got {
            Err(e) => vec![e.clone()],
            Ok(r) => {
                let mut out: Vec<Said> = r.coins.iter().filter_map(|c| c.have.clone().err()).filter(|(n, _)| n != miknah_vault::tokens::R_NO_CODE).collect();
                out.extend(r.fund.as_ref().and_then(|f| f.clone().err()));
                out.extend([r.held.clone().err(), r.owed.clone().err(), r.formers.clone().err(), r.waiting.clone().err()].into_iter().flatten());
                out
            }
        }
    }
}

fn balances(asked: &Asked<'_>, who: &str, tokens: &[String]) -> R<Vec<Result<U256, Said>>> {
    let of = |got: Result<Option<U256>, miknah_standard::fault::Fault>, t: &String| match got.map_err(Fault::from) {
        Ok(Some(n)) => Ok(n),
        Ok(None) => Err((miknah_vault::tokens::R_NO_CODE.to_string(), t.clone())),
        Err(e) if e.token() == "E_CHAIN_UNREAD" => Err(said(&e)),
        Err(_) => Err(("E_VIEW_REFUSED".to_string(), t.clone())),
    };
    Ok(asked.held(tokens, who)?.into_iter().zip(tokens).map(|(got, t)| of(got, t)).collect())
}

fn native_worth(net: &Net, at: u64, have: &U256, now: u64) -> (Worth, Option<U256>) {
    match worth::native_legs(net, at, now).and_then(|legs| Ok((worth::cents(have, k7::NATIVE_DECIMALS, &legs)?, worth::cents(&crate::send::of_wei(ONE_ETH), k7::NATIVE_DECIMALS, &legs)?))) {
        Ok((c, one)) => (Worth::Cents(c), Some(one)),
        Err(why) => (Worth::Unpriced(why), None),
    }
}

fn formers(c: &Ctx, asked: &Asked<'_>) -> R<Vec<Former>> {
    let mut out = Vec::new();
    for key in list::formers(c)? {
        let coins: Vec<(Option<String>, String)> = list::held_by(c, asked, &key)?.into_iter().map(|(t, a)| (t, a.to_dec())).collect();
        if !coins.is_empty() {
            out.push(Former { key, coins });
        }
    }
    Ok(out)
}

fn escrowed(c: &Ctx, places: &[Place]) -> Vec<(String, U256)> {
    let mut out: Vec<(String, U256)> = Vec::new();
    for p in places {
        let token = p.deal.offer().token.to_ascii_lowercase();
        let mine = ladder::held_of(&p.deal, &p.live, c.party.number());
        match out.iter_mut().find(|(t, _)| *t == token) {
            Some((_, sum)) => *sum = ladder::plus(sum, &mine),
            None if mine.is_zero() => {}
            None => out.push((token, mine)),
        }
    }
    out
}

fn owed(c: &Ctx, asked: &Asked<'_>, places: &[Place]) -> R<Vec<Owed>> {
    let mut out = Vec::new();
    for p in places.iter().filter(|p| !p.live.escrow.unpaid.is_zero()) {
        let token = p.deal.offer().token.to_ascii_lowercase();
        out.extend(miknah_cli::standing::owed_on(c, asked, &p.deal, &p.live)?.into_iter().map(|x| Owed { instance: p.instance.clone(), title: p.title.clone(), token: token.clone(), who: x.who, amount: x.amount.to_dec() }));
    }
    Ok(out)
}

fn waiting(c: &Ctx, asked: &Asked<'_>) -> R<Vec<Waiting>> {
    if c.party != miknah_terms::derive::Party::Serving {
        return Ok(Vec::new());
    }
    let chain = asked.net.chain();
    let mut tokens: Vec<String> = Vec::new();
    for r in miknah_cli::book::list(c, miknah_store::record::Kind::Offer)? {
        let t = miknah_cli::drafts::payload_of(c, &r)?.payload.terms;
        let token = t.token.to_ascii_lowercase();
        if t.chain_id == chain && !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let fund = c.fund(chain)?;
    let mut out = Vec::new();
    for token in tokens {
        out.extend(miknah_cli::funds::promised(c, asked, &token, &fund, None)?.into_iter().map(|p| Waiting { token: token.clone(), id: p.id, title: p.title, stake: p.stake.to_dec() }));
    }
    Ok(out)
}

fn read_chain(c: &Ctx, chain: u64, key: &str, trade: bool, held: &Contracts) -> R<Read> {
    let net = c.net(chain)?;
    let at = height(&net)?;
    let (now, asked) = (chain_now(&net)?, Asked { net: &net, at });
    let rows = miknah_vault::tokens::on_chain(&miknah_vault::tokens::list(&c.data), chain);
    let tokens = list::coins_of(c, chain);
    let native = list::native(&net, key, at)?;
    let coins = balances(&asked, key, &tokens)?.into_iter().zip(&tokens).map(|(have, t)| {
        let row = rows.iter().find(|r| r.address.eq_ignore_ascii_case(t));
        let decimals = row.and_then(|r| r.decimals).or_else(|| have.is_ok().then(|| c.decimals(chain, t).ok()).flatten());
        let have = have.map(|h| h.to_dec());
        let worth = match &have {
            Ok(h) if h != "0" => worth::on(&net, at, t, h, decimals.map(u64::from), now),
            Ok(_) => Worth::Cents(U256::ZERO),
            Err(_) => Worth::Unpriced(worth::UNREAD),
        };
        Coin { token: t.clone(), label: row.map(|r| r.label.clone()).unwrap_or_default(), decimals, have, worth }
    });
    let coins = coins.collect();
    let (places, unread) = held.on(chain);
    let fund = trade.then(|| miknah_cli::funds::glance(c, chain)).filter(|g| !g.as_ref().is_err_and(|e| e.token() == miknah_cli::home::E_FUND_UNSET)).map(|g| g.map_err(|e| said(&e)));
    let whole = |x: Said| -> Result<(), Said> { Err(x) };
    let read = unread.map_or(Ok(()), |w| whole((w, String::new())));
    let escrow = escrowed(c, &places);
    let coins: Vec<Coin> = coins;
    let cents = |token: &str, amount: &str| {
        let known = coins.iter().find(|x| x.token.eq_ignore_ascii_case(token)).and_then(|x| x.decimals);
        if amount == "0" { Worth::Cents(U256::ZERO) } else { worth::on(&net, at, token, amount, known.or_else(|| c.decimals(chain, token).ok()).map(u64::from), now) }
    };
    let held_cents = worth::total(escrow.iter().map(|(t, a)| cents(t, &a.to_dec())).collect::<Vec<_>>().iter()).0;
    let free = fund.as_ref().and_then(|f| f.as_ref().ok()).map(|g| g.coins.iter().filter_map(|x| x.held.as_ref().ok().map(|h| cents(&x.token, &h.free))).collect::<Vec<_>>()).unwrap_or_default();
    let free_cents = worth::total(free.iter()).0;
    let (native_worth, eth_cents) = native_worth(&net, at, &native, now);
    Ok(Read {
        held_cents,
        free_cents,
        native_worth,
        eth_cents,
        native: native.to_dec(),
        coins,
        fund,
        held: read.clone().map(|()| escrow),
        owed: read.and_then(|()| owed(c, &asked, &places).map_err(|e| said(&e))),
        formers: formers(c, &asked).map_err(|e| said(&e)),
        waiting: if trade { waiting(c, &asked).map_err(|e| said(&e)) } else { Ok(Vec::new()) },
    })
}

pub fn chains(c: &Ctx) -> R<Vec<(u64, bool)>> {
    let home = miknah_vault::store::home_settings(&c.data, &c.who()?)?.unwrap_or_default();
    let all = c.asked_chain.map_or_else(|| cs::all_chains(&home), |x| vec![x]);
    Ok(all.into_iter().map(|x| (x, cs::kind_of(&home, x) == cs::Kind::Trade)).collect())
}

pub fn read(c: &Ctx, held: &Contracts) -> R<Vec<OnChain>> {
    crate::mark::mark(crate::mark::WALLET);
    let mut legs = Vec::new();
    for (chain, trade) in chains(c)? {
        legs.push((c.fork()?, chain, c.who_on(chain)?, trade, held.clone()));
    }
    Ok(miknah_chain::act::side_by_side(legs, |(c, chain, key, trade, held)| {
        let got = read_chain(&c, chain, &key, trade, &held).map_err(|e| said(&e.of_a_read()));
        OnChain { chain, key, trade, got }
    }))
}

fn worth_row(w: &Worth) -> (&'static str, Out) {
    match w {
        Worth::Cents(c) => ("worth", s(worth::usd_text(c))),
        Worth::Unpriced(why) => ("unpriced", s(*why)),
    }
}

fn unread(e: &Said) -> Out {
    Out::O(vec![("detail", s(&e.1)), ("name", s(&e.0))])
}

fn row(c: &Ctx, x: &OnChain) -> Out {
    let mut m: Rows = vec![("chainId", Out::N(x.chain)), ("key", s(&x.key)), ("kind", s(if x.trade { "trade" } else { "wallet" })), ("name", s(list::name_on(c, x.chain)))];
    let r = match &x.got {
        Ok(r) => r,
        Err(e) => {
            m.push(("unread", unread(e)));
            return Out::O(m);
        }
    };
    let text = |raw: &str, d: Option<u8>| d.map(|d| ("text", s(miknah_literals::units::units_text(raw, d, false))));
    let coin = |x: &Coin| {
        let mut m: Rows = vec![("label", s(&x.label)), ("token", s(&x.token)), worth_row(&x.worth)];
        match &x.have {
            Ok(h) => {
                m.push(("balance", s(h)));
                m.extend(text(h, x.decimals));
            }
            Err(e) => m.push(("unread", unread(e))),
        }
        Out::O(m)
    };
    m.extend([("coins", Out::A(r.coins.iter().map(coin).collect())), ("native", s(&r.native)), ("nativeText", s(miknah_literals::units::units_text(&r.native, k7::NATIVE_DECIMALS, false)))]);
    m.push(match worth_row(&r.native_worth) {
        ("worth", v) => ("nativeWorth", v),
        (_, v) => ("nativeUnpriced", v),
    });
    m.extend(r.fund.as_ref().map(|f| {
        let v = match f {
            Ok(g) => Out::O(vec![
                ("bound", Out::B(g.bound)),
                ("coins", Out::A(g.coins.iter().filter_map(|c| c.held.as_ref().ok().filter(|h| h.balance != "0" || h.allowance != "0").map(|h| Out::O(vec![("allowance", s(&h.allowance)), ("available", s(&h.free)), ("balance", s(&h.balance)), ("token", s(&c.token))]))).collect())),
            ]),
            Err(e) => Out::O(vec![("unread", unread(e))]),
        };
        ("fund", v)
    }));
    let or = |x: Result<Out, &Said>| x.unwrap_or_else(|e| Out::O(vec![("unread", unread(e))]));
    let moved = |(t, a): &(Option<String>, String)| Out::O(vec![("amount", s(a)), ("token", t.as_ref().map_or(Out::Null, s))]);
    if x.trade {
        m.push(("escrow", or(r.held.as_ref().map(|h| Out::A(h.iter().map(|(t, a)| Out::O(vec![("amount", s(a.to_dec())), ("token", s(t))])).collect())))));
        m.push(("owed", or(r.owed.as_ref().map(|o| Out::A(o.iter().map(|x| Out::O(vec![("amount", s(&x.amount)), ("contract", s(&x.instance)), ("title", s(&x.title)), ("token", s(&x.token)), ("who", s(&x.who))])).collect())))));
    }
    if x.trade && c.party == miknah_terms::derive::Party::Serving {
        m.push(("waiting", or(r.waiting.as_ref().map(|w| Out::A(w.iter().map(|x| Out::O(vec![("amount", s(&x.stake)), ("id", s(&x.id)), ("title", s(&x.title)), ("token", s(&x.token))])).collect())))));
    }
    m.push(("formers", or(r.formers.as_ref().map(|f| Out::A(f.iter().map(|x| Out::O(vec![("balances", Out::A(x.coins.iter().map(moved).collect())), ("key", s(&x.key))])).collect())))));
    Out::O(m)
}

pub fn balance(c: &Ctx) -> R<Out> {
    let held = contracts_of(&miknah_cli::standing::table(c)?);
    let mut all = read(c, &held)?;
    if let Some(only) = c.flags.one("--token") {
        all.iter_mut().filter_map(|x| x.got.as_mut().ok()).for_each(|r| r.coins.retain(|k| k.token.eq_ignore_ascii_case(only)));
    }
    let (mut sum, mut unpriced) = (U256::ZERO, 0);
    for x in &all {
        if let Ok(r) = &x.got {
            let (cents, n) = worth::total(r.coins.iter().map(|c| &c.worth));
            sum = ladder::plus(&sum, &cents);
            unpriced += n;
        }
    }
    let lacks: Vec<String> = all.iter().flat_map(|x| x.troubles().into_iter().map(|(n, d)| format!("{} {n} {d}", x.chain))).collect();
    let mut m: Rows = vec![("chains", Out::A(all.iter().map(|x| row(c, x)).collect())), ("me", s(c.who()?)), ("unpriced", Out::N(unpriced as u64))];
    if lacks.is_empty() {
        m.push(("worth", s(worth::usd_text(&sum))));
        return Ok(miknah_cli::answer::ok(m));
    }
    Err(miknah_cli::fault::Fault::down("W1", "E_UNCHECKED", lacks.join(";")).with(m))
}

pub fn receive_qr(address: &str) -> Option<(usize, Vec<bool>)> {
    code_of(&format!("ethereum:{address}"))
}

pub fn code_of(text: &str) -> Option<(usize, Vec<bool>)> {
    let code = miknah_qr::make(text.as_bytes()).ok()?;
    Some((code.size, code.modules.into_iter().flatten().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_shown_for_an_address_reads_back_as_that_address() {
        let at = "0x3c44cdddb6a900fa2b585dd299e03d12fa4293bc";
        let code = miknah_qr::make(format!("ethereum:{at}").as_bytes()).expect("made");
        assert_eq!(miknah_qr::decode(&code), Ok(format!("ethereum:{at}").into_bytes()), "victim: one who is paid at an address the code does not hold");
        assert_eq!(receive_qr(at).expect("fits").1, code.modules.concat());
    }

    #[test]
    fn a_chain_with_one_cell_unread_is_not_whole() {
        let ok = Read { native: "1".into(), native_worth: Worth::Unpriced(worth::NO_FEED), eth_cents: None, coins: Vec::new(), fund: None, held: Ok(Vec::new()), owed: Ok(Vec::new()), formers: Ok(Vec::new()), waiting: Ok(Vec::new()), held_cents: U256::ZERO, free_cents: U256::ZERO };
        let on = |got| OnChain { chain: 1, key: String::new(), trade: true, got };
        assert!(on(Ok(ok.clone())).whole());
        let gone = Coin { token: "0xaa".into(), label: String::new(), decimals: None, have: Err((miknah_vault::tokens::R_NO_CODE.into(), String::new())), worth: Worth::Cents(U256::ZERO) };
        assert!(on(Ok(Read { coins: vec![gone.clone()], ..ok.clone() })).whole(), "a coin that is not on this chain is not a failed read");
        let cut = Coin { have: Err(("E_CHAIN_UNREAD".into(), String::new())), ..gone };
        assert!(!on(Ok(Read { coins: vec![cut], ..ok.clone() })).whole() && !on(Ok(Read { formers: Err(("x".into(), String::new())), ..ok })).whole() && !on(Err(("x".into(), String::new()))).whole());
    }
}
