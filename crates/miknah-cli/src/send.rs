use std::cell::RefCell;
use std::time::Duration;

use miknah_chain::fate::{self, Fate};
use miknah_chain::send::{self, Again, Deed, Fell, Outcome, PlainSigner, Priced};
use miknah_chain::{view, Net};
use miknah_literals::json::Out;
use miknah_standard::fault::Fault as A1;
use miknah_standard::fund::{self, Need};
use miknah_standard::gate::Act;
use miknah_standard::order::{hex_of, Deal};
use miknah_standard::run::{self, Done, Seen, Sender};
use miknah_standard::{named, precheck};
use miknah_store::record::{Kind, Record};
use miknah_standard::chain::Asked;
use miknah_store::seam::Box_;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;
use miknah_vault::sign::Purpose;

use crate::answer::s;
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;

pub const NOT_ASKED: &str = "没有给 --send true";

const STATE: &str = "state";
const FROM: &str = "from";
pub const SUBMITTED: &str = "submitted";
pub const INCLUDED: &str = "included";
pub const REVERTED: &str = "reverted";
pub const VOID: &str = "void";
pub const LOST: &str = "lost";

#[derive(Clone, Debug)]
pub struct One {
    pub chain: u64,
    pub what: String,
    pub tx: String,
    pub block: Option<u64>,
    pub gas_used: Option<u64>,
    pub seen: Vec<Seen>,
    pub nonce: Option<u64>,
    pub gas_limit: u64,
    pub fee_source: &'static str,
    pub record_open: Option<String>,
    pub unread: Option<String>,
}

impl One {
    pub fn blind(&self) -> bool {
        self.unread.is_some() && self.seen.is_empty()
    }

    pub fn row(&self) -> Out {
        let mut m = vec![("chain", Out::N(self.chain)), ("tx", s(&self.tx)), ("what", s(&self.what))];
        m.extend(self.block.map(|b| ("block", Out::N(b))));
        Out::O(m)
    }

    pub fn rows(&self) -> Rows {
        let receipt = match self.block {
            Some(b) => {
                let mut m = vec![("block", Out::N(b)), ("gasUsed", self.gas_used.map_or(Out::Null, Out::N)), ("status", Out::N(1)), ("waited", Out::B(true))];
                m.extend(self.unread.as_ref().map(|why| ("unread", s(why))));
                Out::O(m)
            }
            None => Out::O(vec![("waited", Out::B(false))]),
        };
        let mut m = vec![("txHash", s(&self.tx)), ("gasLimit", Out::N(self.gas_limit)), ("feeSource", s(self.fee_source)), ("receipt", receipt)];
        m.extend(self.nonce.map(|n| ("nonce", Out::N(n))));
        m.extend(self.record_open.as_ref().map(|why| ("recordOpen", Out::O(vec![("detail", s(why)), ("name", s(miknah_watch::send::E_AFTER_SEND))]))));
        m
    }
}

pub fn called(to: &str, data: &[u8]) -> Out {
    Out::O(vec![("data", s(hex_of(data))), ("to", s(to)), ("value", s("0"))])
}

pub struct Sending<'a> {
    pub c: &'a Ctx,
    pub net: Net,
    pub who: String,
}

pub struct Errand<'e> {
    pub what: &'e str,
    pub more: &'e [(String, String)],
    pub waited: u64,
    pub through: Option<&'e Net>,
    pub note: Option<&'e dyn Fn(&str) -> R<()>>,
    pub back: Option<&'e dyn Fn(&str)>,
}

impl<'e> Errand<'e> {
    pub fn plain(what: &'e str, more: &'e [(String, String)], waited: u64) -> Errand<'e> {
        Errand { what, more, waited, through: None, note: None, back: None }
    }
}

pub fn short_of_gas(chain: u64, who: &str, have: u128, need: u128) -> Fault {
    A1::fee_short(chain, who, &have.to_string(), &need.to_string(), None).into()
}

pub fn no_fee(e: &Fault) -> bool {
    matches!(e, Fault::Precheck { gate, .. } if *gate == miknah_standard::gate::Gate::Fee.word()) || e.detail().contains("insufficient")
}

#[derive(Clone, Debug)]
pub struct Rest {
    pub deed: Deed,
    pub priced: (Priced, &'static str),
}

pub enum Told {
    Landed(One),
    Out(One),
    Idle(&'static str),
    Quiet(One, &'static str),
}

pub enum Sent {
    No,
    Out(One),
    Landed(One),
}

impl Sent {
    pub fn seen(&self) -> &[Seen] {
        match self {
            Sent::Landed(one) => &one.seen,
            Sent::No | Sent::Out(_) => &[],
        }
    }

    pub fn state(&self) -> Rows {
        match self {
            Sent::Out(_) => vec![(STATE, s(SUBMITTED))],
            Sent::No | Sent::Landed(_) => Vec::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Then {
    More,
    Done,
}

impl<'a> Sending<'a> {
    pub fn on(c: &'a Ctx, chain: u64) -> R<Sending<'a>> {
        c.writer_here()?;
        let who = c.who_on(chain)?;
        Ok(Sending { c, net: c.net(chain)?, who })
    }

    pub fn at(&self) -> R<u64> {
        let stood = self.c.stood.borrow().iter().find(|(x, _)| *x == self.net.chain()).map(|(_, at)| *at);
        stood.map_or_else(|| Ok(view::height(&self.net)?.0), Ok)
    }

    pub fn txs(&self) -> Out {
        self.c.txs()
    }

    pub fn told(&self, d: &Deal, act: &Act, at: u64, f: A1) -> Fault {
        match named::of(&self.net, d, act, at, &f) {
            Some(t) => {
                let contract = f.refusal().filter(|r| r.by_contract()).map(|r| ("contractError", s(r.name)));
                Fault::Down { layer: "A1", token: t.name.to_string(), why: t.why, index: t.index }.with(contract.into_iter().collect())
            }
            None => f.into(),
        }
    }

    pub fn moves(&self, d: &Deal, act: &Act, at: u64) -> R<Vec<precheck::Move>> {
        precheck::moves(&self.net, d, act, &self.who, at).map_err(|f| self.told(d, act, at, f))
    }

    pub fn needs(&self, d: &Deal, act: &Act, at: u64) -> R<Vec<Need>> {
        self.needs_for(d, act, &self.moves(d, act, at)?, at)
    }

    pub fn needs_for(&self, d: &Deal, act: &Act, moves: &[precheck::Move], at: u64) -> R<Vec<Need>> {
        let head = if self.c.party == Party::Serving { "o-" } else { "r-" };
        let own = matches!(act, Act::Init(_)).then(|| crate::book::paper_id(head, &d.offer().terms_hash));
        self.needs_but(&d.offer().token, moves, own.as_deref(), at)
    }

    pub fn needs_but(&self, token: &str, moves: &[precheck::Move], but: Option<&str>, at: u64) -> R<Vec<Need>> {
        let stopped = RefCell::new(None);
        let promised = |side: Party, fund: &str| {
            if side != self.c.party {
                return Ok(U256::ZERO);
            }
            self.promised(token, fund, but, at).map_err(|f| {
                let said = A1::Form(f.detail());
                *stopped.borrow_mut() = Some(f);
                said
            })
        };
        let got = fund::needs(&self.net, token, moves, at, &promised);
        match stopped.take() {
            Some(f) => Err(f),
            None => Ok(got?),
        }
    }

    fn promised(&self, token: &str, fund: &str, but: Option<&str>, at: u64) -> R<U256> {
        let key = (self.net.chain(), token.to_ascii_lowercase(), fund.to_ascii_lowercase(), but.map(str::to_string));
        if let Some((_, sum)) = self.c.promised.borrow().iter().find(|(k, _)| *k == key) {
            return Ok(*sum);
        }
        let held = crate::funds::promised(self.c, &Asked { net: &self.net, at }, token, fund, but)?;
        let sum = held.iter().fold(U256::ZERO, |x, p| miknah_standard::ladder::plus(&x, &p.stake));
        self.c.promised.borrow_mut().push((key, sum));
        Ok(sum)
    }

    pub fn guarded(&self) -> bool {
        let chain = self.net.chain();
        if let Some((_, on)) = self.c.strange.borrow().iter().find(|(c, _)| *c == chain) {
            return *on;
        }
        let on = self.at().and_then(|at| crate::consents::exposed(self.c, &self.net, at)).ok().flatten() == Some(true);
        self.c.strange.borrow_mut().push((chain, on));
        on
    }

    fn ours(&self, fund: &str) -> bool {
        fund.eq_ignore_ascii_case(&self.who) || self.c.fund(self.net.chain()).is_ok_and(|f| f.eq_ignore_ascii_case(fund))
    }

    pub fn leaves(&self, needs: &[Need]) -> Vec<(String, U256)> {
        let own = |n: &&Need| n.fund.eq_ignore_ascii_case(&self.who);
        if !needs.iter().any(|n| own(&n)) || !self.guarded() {
            return Vec::new();
        }
        needs.iter().filter(own).map(|n| (n.fund.clone(), n.standing())).collect()
    }

    pub fn tidy(&self, token: &str, left: &[(String, U256)], more: &[(String, String)]) {
        for (fund, keep) in left {
            let again = || -> R<()> {
                let at = self.at()?;
                if (Asked { net: &self.net, at }).allowance(token, fund)?.cmp_u(keep) != core::cmp::Ordering::Greater {
                    return Ok(());
                }
                self.step(&fund::approving(token, keep)?, more).map(drop)
            };
            if let Err(e) = again() {
                self.c.note(format!("{}:{}", crate::said::line("E_ALLOWANCE_LEFT").unwrap_or_default(), e.detail()));
            }
        }
    }

    pub fn approve(&self, approvals: &[(Deed, U256)], more: &[(String, String)], then: Then) -> R<()> {
        for (i, (deed, _)) in approvals.iter().enumerate() {
            if then == Then::More || i + 1 < approvals.len() {
                self.step(deed, more)?;
            } else {
                self.deed(deed, "approve", more)?;
            }
        }
        Ok(())
    }

    pub fn allowed(&self, token: &str, needs: &[Need]) -> R<Vec<(Deed, U256)>> {
        let mut out = Vec::new();
        for n in needs.iter() {
            if let Some(short) = n.short() {
                return Err(Fault::down("A1", "E_FUND_SHORT", format!("金库 {} 余额不足,还差 {}", n.fund, crate::book::sum_said(self.c, self.net.chain(), token, &short))).with(vec![("short", s(short.to_dec())), ("fund", s(&n.fund))]));
            }
            let guarded = self.ours(&n.fund) && self.guarded();
            let exact = n.exact();
            if guarded && n.allowed == exact || !guarded && !n.unallowed() {
                continue;
            }
            let want = if guarded { exact } else { n.allowance() };
            if let Some(co) = self.c.company_at(self.net.chain())?.filter(|co| miknah_standard::company::wallet_of(co).eq_ignore_ascii_case(&n.fund)) {
                if n.allowed.cmp_u(&n.amount) != core::cmp::Ordering::Less {
                    continue;
                }
                return Err(Fault::down("A1", "E_FUND_ALLOWANCE", format!("公司钱包 {} 的额度不足,请先用 fund-allow --export-proposal 导出额度提案", n.fund)).with(vec![("company", s(co)), ("fund", s(&n.fund))]));
            }
            if !n.fund.eq_ignore_ascii_case(&self.who) {
                if n.allowed.cmp_u(&n.amount) != core::cmp::Ordering::Less {
                    self.c.note(if guarded { standing_allowance(&n.fund) } else { low_allowance(&n.fund, &crate::book::sum_said(self.c, self.net.chain(), token, &want)) });
                    continue;
                }
                crate::funds::no_stranger(&crate::funds::bound_keys(self.c, &Asked { net: &self.net, at: self.at()? }, &n.fund))?;
                let deed = fund::approving(token, &want)?;
                return Err(Fault::down("A1", "E_FUND_ALLOWANCE", format!("金库 {} 的额度不足,请由它自己的钱包授权", n.fund)).with(vec![("call", called(token, &deed.data)), ("fund", s(&n.fund))]));
            }
            for deed in fund::steps(&self.net, token, &n.fund, &want, self.at()?)? {
                out.push((deed, want));
            }
        }
        Ok(out)
    }

    fn price_of(&self, deed: &Deed) -> R<(Priced, &'static str)> {
        self.priced(fund::priced(&self.net, deed, &self.who, self.at()?)?)
    }

    pub fn rest(&self, deed: &Deed, keep: u128) -> R<Option<Rest>> {
        let (from, at) = (miknah_standard::order::addr_of("发送者", &self.who)?, self.at()?);
        let (_, p) = send::rest_of(&self.net, &from, deed, keep, at)?;
        let priced = self.priced(p)?;
        let have = miknah_standard::money::wei(&crate::rotate::list::native(&self.net, &self.who, at)?).unwrap_or(u128::MAX);
        let value = have.saturating_sub(keep).saturating_sub(priced.0.fees.emptying().cap_wei());
        Ok((value > 0).then(|| Rest { deed: Deed { value, ..deed.clone() }, priced }))
    }

    fn priced(&self, mut p: Priced) -> R<(Priced, &'static str)> {
        let f = &self.c.flags;
        let mut source = if p.fees.from_chain { "chain" } else { "fallback" };
        if let Some(g) = f.int("--gas-limit")? {
            p.limit = g;
            p.fees.gas_limit = g;
            source = "given";
        }
        if let (Some(m), Some(t)) = (f.int("--max-fee")?, f.int("--priority-fee")?) {
            p.fees.max_fee = m;
            p.fees.priority = t;
            p.fees.from_chain = false;
            source = "given";
        }
        Ok((p, source))
    }

    fn leaving(&self, signer: &dyn PlainSigner, deed: &Deed, what: &str, more: &[(String, String)], tx: &str) -> miknah_chain::R<()> {
        self.noted(signer, deed, what, more, tx)?;
        self.c.stood.borrow_mut().retain(|(x, _)| *x != self.net.chain());
        crate::deskops::underway::told_of(tx);
        Ok(())
    }

    fn noted(&self, signer: &dyn PlainSigner, deed: &Deed, what: &str, more: &[(String, String)], tx: &str) -> miknah_chain::R<()> {
        let unnoted = |f: Fault| miknah_chain::Fault::Usage(format!("本机记录:{} {}", f.token(), f.detail()));
        let signed = send::signed_as(self.c.chain_home().map_err(unnoted)?, self.net.chain(), signer, deed, tx);
        let nonce = signed.map(|x| x.nonce);
        let value = signed.filter(|_| deed.again == Again::Rest).map_or(deed.value, |x| x.value);
        let mut fields: Vec<(String, String)> = vec![
            ("chain".into(), self.net.chain().to_string()),
            (FROM.into(), self.who.clone()),
            ("to".into(), hex_of(&deed.to)),
            ("data".into(), hex_of(&deed.data)),
            ("value".into(), value.to_string()),
            ("again".into(), again_word(deed.again).into()),
            ("pushes".into(), deed.pushes.to_string()),
            ("route".into(), deed.route.to_string()),
            ("what".into(), what.to_string()),
            (STATE.into(), SUBMITTED.into()),
        ];
        fields.extend(nonce.map(|n| ("nonce".to_string(), n.to_string())));
        let whole = |k: &str, v: &str| k == "amount" && deed.again == Again::Rest && v == deed.value.to_string();
        fields.extend(more.iter().map(|(k, v)| (k.clone(), if whole(k, v) { value.to_string() } else { v.clone() })));
        let keep = || -> R<()> {
            self.c.write()?.put(&self.who, Kind::TxReceipt, tx.trim_start_matches("0x"), &fields, &[], self.c.now)?;
            Ok(())
        };
        keep().map_err(unnoted)
    }

    pub fn left_with(&self, tx: &str) -> Option<u128> {
        let r = self.c.read().ok()?.get(&self.c.who().ok()?, Box_::Contracts, tx.trim_start_matches("0x")).ok()?;
        field(&r, "value")?.parse().ok()
    }

    fn stands_beside(&self, tx: &str) -> R<Vec<Record>> {
        let me = self.c.who()?;
        let all = receipts(self.c, &me)?;
        let id = tx.trim_start_matches("0x").to_ascii_lowercase();
        let Some(r) = all.iter().find(|r| r.id == id) else { return Ok(Vec::new()) };
        Ok(all.iter().filter(|x| x.id != id && field(x, STATE) == Some(SUBMITTED) && same_place(x, r, &me)).cloned().collect())
    }

    fn replaces(&self, tx: &str) -> R<()> {
        let me = self.c.who()?;
        for r in self.stands_beside(tx)?.iter().filter(|r| field(r, REPLACED).is_none()) {
            marked(self.c, &me, &r.id, REPLACED, tx)?;
        }
        Ok(())
    }

    fn in_the_way(&self, f: miknah_chain::Fault, tried: Option<&str>) -> miknah_chain::Fault {
        let miknah_chain::Fault::InTheWay { tx, said } = f else { return f };
        let there = tried.and_then(|t| self.stands_beside(t).ok()).unwrap_or_default();
        let on_record = there.iter().rev().find(|r| field(r, REPLACED).is_none()).map(|r| format!("0x{}", r.id));
        miknah_chain::Fault::InTheWay { tx: on_record.unwrap_or(tx), said }
    }

    pub fn renoted(&self, r: &Record, tx: &str, gas_limit: u64) -> R<()> {
        self.c.write()?.put(&self.who, Kind::TxReceipt, tx.trim_start_matches("0x"), &r.fields, &[], self.c.now)?;
        crate::deskops::underway::told_of(tx);
        let nonce = field(r, "nonce").and_then(|n| n.parse().ok());
        self.put(One { chain: self.net.chain(), what: field(r, "what").unwrap_or_default().to_string(), tx: tx.to_string(), block: None, gas_used: None, seen: Vec::new(), nonce, gas_limit, fee_source: "chain", record_open: None, unread: None });
        Ok(())
    }

    fn settled(&self, fell: &Fell) -> miknah_chain::R<()> {
        let word = if fell.status == 1 { INCLUDED } else { REVERTED };
        let kept = settle(self.c, &self.who, &fell.tx, word, Some(fell.block)).and_then(|()| self.c.keep_floors());
        kept.map_err(|f| miknah_chain::Fault::Usage(format!("{} {}", f.token(), f.detail())))
    }

    fn put(&self, one: One) -> One {
        self.c.sent.borrow_mut().push(one.clone());
        one
    }

    pub fn step(&self, deed: &Deed, more: &[(String, String)]) -> R<One> {
        self.deed_within(deed, "approve", more, self.until_landed()?)
    }

    pub fn landed(&self, deed: &Deed, what: &str, more: &[(String, String)]) -> R<One> {
        self.deed_within(deed, what, more, self.until_landed()?)
    }

    fn until_landed(&self) -> R<u64> {
        Ok(match self.c.flags.wait()? {
            0 => crate::shared::WAIT,
            n => n,
        })
    }

    pub fn deed(&self, deed: &Deed, what: &str, more: &[(String, String)]) -> R<One> {
        self.deed_within(deed, what, more, self.c.flags.wait()?)
    }

    fn deed_within(&self, deed: &Deed, what: &str, more: &[(String, String)], waited: u64) -> R<One> {
        let priced = self.price_of(deed)?;
        let signer = self.c.signer(self.net.chain(), Purpose::Send)?;
        self.signed_by(&signer, deed, priced, &Errand::plain(what, more, waited))
    }

    pub fn errand(&self, deed: &Deed, e: &Errand<'_>) -> R<One> {
        self.errand_at(deed, None, e)
    }

    pub fn errand_at(&self, deed: &Deed, priced: Option<(Priced, &'static str)>, e: &Errand<'_>) -> R<One> {
        let priced = priced.map_or_else(|| self.price_of(deed), Ok)?;
        let signer = self.c.signer(self.net.chain(), Purpose::Send)?;
        self.signed_by(&signer, deed, priced, e)
    }

    pub fn left_before(&self, deed: &Deed, what: &str) -> R<Option<One>> {
        let me = self.c.who()?;
        let same = |r: &Record| {
            let is = |k: &str, v: &str| field(r, k).is_some_and(|x| x.eq_ignore_ascii_case(v));
            let amount = if deed.again == Again::Rest { is("again", again_word(Again::Rest)) } else { is("value", &deed.value.to_string()) };
            is("what", what) && is("to", &hex_of(&deed.to)) && is("data", &hex_of(&deed.data)) && amount && sent_by(r, &me).eq_ignore_ascii_case(&self.who)
        };
        for r in open_sends(self.c, &me, self.net.chain())?.iter().filter(|r| same(r)) {
            if let Some(one) = self.told_again(r, &[INCLUDED])? {
                return Ok(Some(one));
            }
        }
        Ok(None)
    }

    pub fn told_again(&self, r: &Record, words: &[&str]) -> R<Option<One>> {
        let now = crate::direct::fared(self.c, &self.net, &self.c.who()?, r)?;
        if !words.contains(&now.word) {
            return Ok(None);
        }
        let (what, nonce) = (field(r, "what").unwrap_or_default().to_string(), field(r, "nonce").and_then(|n| n.parse().ok()));
        Ok(Some(self.put(One { chain: self.net.chain(), what, tx: format!("0x{}", r.id), block: now.block, gas_used: None, seen: Vec::new(), nonce, gas_limit: 0, fee_source: "chain", record_open: None, unread: None })))
    }

    pub fn errand_by(&self, signer: &miknah_vault::sign::Signer, deed: &Deed, e: &Errand<'_>) -> R<One> {
        self.signed_by(signer, deed, self.price_of(deed)?, e)
    }

    pub fn afford(&self, first: &Deed, later: &[u64]) -> R<u128> {
        let at = self.at()?;
        let from = miknah_standard::order::addr_of("发送者", &self.who)?;
        let p = send::price(&self.net, &from, first, at)?;
        let more = if later.is_empty() { 0 } else { send::new_state(&self.net, &from) };
        let need = later.iter().fold(p.need_wei, |x, gas| x.saturating_add(p.fees.at_gas(gas.saturating_add(more))));
        let have = miknah_standard::money::wei(&crate::rotate::list::native(&self.net, &self.who, at)?).unwrap_or(u128::MAX);
        if have < need {
            return Err(short_of_gas(self.net.chain(), &self.who, have, need));
        }
        Ok(need.saturating_sub(first.value))
    }

    pub fn handed(&self, signer: &miknah_vault::sign::Signer, deed: &Deed, priced: Option<(Priced, &'static str)>, what: &str) -> R<One> {
        self.signed_by(signer, deed, priced.map_or_else(|| self.price_of(deed), Ok)?, &Errand { back: Some(&|_| {}), ..Errand::plain(what, &[], self.until_landed()?) })
    }

    fn signed_by(&self, signer: &miknah_vault::sign::Signer, deed: &Deed, priced: (Priced, &'static str), e: &Errand<'_>) -> R<One> {
        let (priced, source) = priced;
        let (what, waited) = (e.what, e.waited);
        let handed: RefCell<Option<String>> = RefCell::new(None);
        let note = |tx: &str| {
            self.leaving(signer, deed, what, e.more, tx)?;
            if let Some(own) = e.note {
                own(tx).map_err(|f| miknah_chain::Fault::Usage(format!("本机记录:{} {}", f.token(), f.detail())))?;
            }
            *handed.borrow_mut() = Some(tx.to_string());
            Ok(())
        };
        let done = |f: &Fell| self.settled(f);
        crate::stop::leave()?;
        let out = match send::send(self.c.chain_home()?, e.through.unwrap_or(&self.net), signer, deed, &priced, Duration::from_secs(waited), &note, &done) {
            Ok(out) => out,
            Err(f) => {
                let f = self.in_the_way(f, handed.borrow().as_deref());
                if let (Some(back), Some(tx)) = (e.back, handed.take()) {
                    if self.taken_back(signer, deed, &tx) {
                        back(&tx);
                    }
                }
                return Err(f.into());
            }
        };
        let one = |tx: String, block: Option<u64>, record_open: Option<String>| One {
            chain: self.net.chain(),
            what: what.to_string(),
            nonce: self.nonce_of(&tx),
            tx,
            block,
            gas_used: None,
            seen: Vec::new(),
            gas_limit: priced.limit,
            fee_source: source,
            record_open,
            unread: None,
        };
        match out {
            Outcome::Landed { tx, block, status: 1 } => Ok(self.put(one(tx, Some(block), None))),
            Outcome::Landed { tx, .. } => {
                self.put(one(tx.clone(), None, None));
                Err(Fault::Reverted { tx })
            }
            Outcome::LandedUnnoted { tx, why } => Ok(self.put(one(tx, None, Some(why.detail())))),
            Outcome::Out { tx } => {
                if let Err(f) = self.replaces(&tx) {
                    self.c.note(f.detail());
                }
                self.out(one(tx, None, None), waited)
            }
            Outcome::Unsent { tx, why } => Err(Fault::Refused { tx, why: why.detail() }),
        }
    }

    fn taken_back(&self, signer: &dyn PlainSigner, deed: &Deed, tx: &str) -> bool {
        let gone = || -> R<bool> {
            let id = tx.trim_start_matches("0x").to_ascii_lowercase();
            let r = self.c.read()?.get(&self.c.who()?, Box_::Contracts, &id)?;
            let got = judged(self.c, &self.net, &self.who, &r)?;
            let Some(Fate::Unused { .. }) = got.fate else { return Ok(false) };
            if let Some(nonce) = field(&r, "nonce").and_then(|n| n.parse().ok()) {
                send::took_back(self.c.chain_home()?, &self.net, signer, deed, nonce)?;
            }
            self.c.write()?.delete(&self.c.who()?, Kind::TxReceipt, &id)?;
            Ok(true)
        };
        gone().unwrap_or(false)
    }

    fn out(&self, one: One, waited: u64) -> R<One> {
        let one = self.put(one);
        if waited == 0 {
            return Ok(one);
        }
        Err(Fault::NotYet { tx: one.tx, waited })
    }

    fn nonce_of(&self, tx: &str) -> Option<u64> {
        let r = self.c.read().ok()?.get(&self.who, Box_::Contracts, tx.trim_start_matches("0x")).ok()?;
        field(&r, "nonce")?.parse().ok()
    }

    pub fn act(&self, d: &Deal, act: &Act, more: &[(String, String)], then: Then) -> R<Told> {
        let at = self.at()?;
        let mut ready = run::ready(&self.net, d, act, &self.who, at).map_err(|f| self.told(d, act, at, f))?;
        let mut source = "chain";
        if let Some(p) = ready.priced.take() {
            let (p, from) = self.priced(p)?;
            ready.priced = Some(p);
            source = from;
        }
        let limit = ready.priced.as_ref().map_or(0, |p| p.limit);
        let signer = self.c.signer(self.net.chain(), Purpose::Send)?;
        let what = act.name().word();
        let waited = if then == Then::More { self.until_landed()? } else { self.c.flags.wait()? };
        let note = |tx: &str| self.leaving(&signer, &ready.deed, what, more, tx);
        let fell: RefCell<Option<(String, u64)>> = RefCell::new(None);
        let done = |f: &Fell| {
            *fell.borrow_mut() = Some((f.tx.clone(), f.block));
            self.settled(f)
        };
        crate::stop::leave()?;
        let sender = Sender { home: self.c.chain_home()?, net: &self.net, signer: &signer, wait: Duration::from_secs(waited), note: &note, done: &done };
        let got = run::send_ready(&sender, d, act, &ready);
        let one = |tx: String, block: Option<u64>, gas_used: Option<u64>, seen: Vec<Seen>, record_open: Option<String>| One {
            chain: self.net.chain(),
            what: what.to_string(),
            nonce: self.nonce_of(&tx),
            tx,
            block,
            gas_used,
            seen,
            gas_limit: limit,
            fee_source: source,
            record_open,
            unread: None,
        };
        let got = got.map_err(|f| {
            if let Some((tx, block)) = fell.take() {
                self.put(one(tx, Some(block), None, Vec::new(), None));
            }
            Fault::from(f)
        })?;
        match got {
            Done::Idle { says } => Ok(Told::Idle(says)),
            Done::Landed { tx, block, gas_used, seen, unread } => Ok(Told::Landed(self.put(One { unread, ..one(tx, Some(block), gas_used, seen, None) }))),
            Done::Quiet { tx, block, says } => Ok(Told::Quiet(self.put(one(tx, Some(block), None, Vec::new(), None)), says)),
            Done::Reverted { tx, .. } => {
                self.put(one(tx.clone(), None, None, Vec::new(), None));
                Err(Fault::Reverted { tx })
            }
            Done::Out { tx } => self.out(one(tx, None, None, Vec::new(), None), waited).map(Told::Out),
            Done::Unsent { tx, why } => Err(Fault::Refused { tx, why }),
            Done::Unnoted { tx, why } => Ok(Told::Landed(self.put(one(tx, None, None, Vec::new(), Some(why))))),
        }
    }

    pub fn whole(&self, d: &Deal, act: &Act, more: &[(String, String)], then: Then) -> R<Told> {
        let needs = self.needs(d, act, self.at()?)?;
        let left = self.leaves(&needs);
        self.approve(&self.allowed(&d.offer().token, &needs)?, more, Then::More)?;
        let got = self.act(d, act, more, if left.is_empty() { then } else { Then::More });
        self.tidy(&d.offer().token, &left, more);
        got
    }

    pub fn companys(&self, d: &Deal, act: &Act) -> R<Option<String>> {
        if !crate::company::takes(act, None) {
            return Ok(None);
        }
        let Some(co) = crate::company::stands_for(self, d)? else { return Ok(None) };
        let still = !matches!(act, Act::Release { .. }) || crate::company::release_votes(&miknah_standard::chain::live(&self.net, d, self.at()?)?);
        Ok(still.then_some(co))
    }

    fn told_only(&self, d: &Deal, act: &Act) -> R<Rows> {
        let at = self.at()?;
        let mut rows = vec![("sent", Out::B(false)), ("tx", called(&act.to(d), &act.data(d)?)), ("why", s(crate::company::E_PROPOSES))];
        let short = |f: &A1| f.refusal().is_some_and(|r| r.name == "TransferFailed");
        match precheck::check(&self.net, d, act, &self.who, at) {
            Ok(x) => rows.extend(x.idle.then_some(("idle", Out::B(true)))),
            Err(f) if short(&f) => {}
            Err(f) => return Err(self.told(d, act, at, f)),
        }
        Ok(rows)
    }

    pub fn preview(&self, d: &Deal, act: &Act) -> R<Rows> {
        let at = self.at()?;
        let approvals = self.allowed(&d.offer().token, &self.needs(d, act, at)?)?;
        let mut rows = vec![("sent", Out::B(false)), ("tx", called(&act.to(d), &act.data(d)?)), ("why", s(crate::send::NOT_ASKED))];
        if approvals.is_empty() {
            let checked = precheck::check(&self.net, d, act, &self.who, at).map_err(|f| self.told(d, act, at, f))?;
            if checked.idle {
                rows.push(("idle", Out::B(true)));
            } else {
                rows.push(crate::fees::network(self, crate::fees::priced(self, d, act, &checked, at), 1, false, at));
            }
        } else {
            rows.push(crate::fees::network(self, crate::fees::with_approvals(self, act.name(), approvals.len()), approvals.len() + 1, true, at));
            rows.push(("approvals", Out::A(approvals.iter().map(|(a, _)| called(&hex_of(&a.to), &a.data)).collect())));
        }
        Ok(rows)
    }

    pub fn single(&self, d: &Deal, act: &Act, more: &[(String, String)], nothing: &'static str, then: Then) -> R<(Rows, Sent)> {
        let mut rows = vec![("action", s(act.name().word()))];
        if crate::company::exporting(self.c) {
            rows.extend(crate::company::act(self, d, act)?);
            return Ok((rows, Sent::No));
        }
        if let Some(co) = self.companys(d, act)? {
            if self.c.flags.sends() {
                return Err(crate::company::proposes(None));
            }
            rows.extend(Sending { c: self.c, net: self.net.clone(), who: co }.told_only(d, act)?);
            return Ok((rows, Sent::No));
        }
        if !self.c.flags.sends() {
            rows.extend(self.preview(d, act)?);
            if rows.iter().any(|(k, _)| *k == "idle") {
                return Err(Fault::down("A1", nothing, run::SAY_NOTHING_DUE));
            }
            return Ok((rows, Sent::No));
        }
        let sent = match self.whole(d, act, more, then)? {
            Told::Idle(says) | Told::Quiet(_, says) => return Err(Fault::down("A1", nothing, says)),
            Told::Landed(one) => Sent::Landed(one),
            Told::Out(one) => Sent::Out(one),
        };
        if let Sent::Landed(one) | Sent::Out(one) = &sent {
            rows.push(("sent", Out::B(true)));
            rows.extend(one.rows());
            rows.push(("txs", self.txs()));
        }
        Ok((rows, sent))
    }
}

fn standing_allowance(fund: &str) -> String {
    use miknah_literals::misuse::{lang, Lang};
    match lang() {
        Lang::Zh => format!("名下有不认得的登记,外部金库 {fund} 仍留着额度;请由它自己的钱包归零"),
        Lang::En => format!("There are unrecognized registrations, and the outside fund {fund} still leaves an allowance; set it to 0 from its own wallet"),
    }
}

fn low_allowance(fund: &str, want: &str) -> String {
    use miknah_literals::misuse::{lang, Lang};
    match lang() {
        Lang::Zh => format!("外部金库 {fund} 的额度够这一次,但不够已许给其他要约的部分;请由它自己的钱包调到 {want}"),
        Lang::En => format!("The outside fund {fund} allows enough for this one but not for the offers already promised; set it to {want} from its own wallet"),
    }
}

pub fn field<'r>(r: &'r Record, name: &str) -> Option<&'r str> {
    r.fields.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

pub fn receipts(c: &Ctx, who: &str) -> R<Vec<Record>> {
    Ok(c.read()?.list(who, Box_::Contracts)?.into_iter().filter(|r| r.kind == Kind::TxReceipt).collect())
}

pub fn open_sends(c: &Ctx, who: &str, chain: u64) -> R<Vec<Record>> {
    let on = chain.to_string();
    Ok(receipts(c, who)?.into_iter().filter(|r| field(r, STATE) == Some(SUBMITTED) && field(r, "chain") == Some(on.as_str())).collect())
}

fn same_place(a: &Record, b: &Record, me: &str) -> bool {
    let nonce = field(a, "nonce");
    nonce.is_some() && nonce == field(b, "nonce") && field(a, "chain") == field(b, "chain") && sent_by(a, me).eq_ignore_ascii_case(sent_by(b, me))
}

pub fn settle(c: &Ctx, who: &str, tx: &str, state: &str, block: Option<u64>) -> R<()> {
    mark_as(c, who, tx, state, block)?;
    if ![INCLUDED, REVERTED].contains(&state) {
        return Ok(());
    }
    let all = receipts(c, who)?;
    let Some(landed) = all.iter().find(|r| r.id.eq_ignore_ascii_case(tx.trim_start_matches("0x"))) else { return Ok(()) };
    for r in all.iter().filter(|r| r.id != landed.id && field(r, STATE) == Some(SUBMITTED) && same_place(r, landed, who)) {
        mark_as(c, who, &r.id, VOID, None)?;
    }
    Ok(())
}

fn mark_as(c: &Ctx, who: &str, tx: &str, state: &str, block: Option<u64>) -> R<()> {
    c.write()?.change_fields(who, Kind::TxReceipt, tx.trim_start_matches("0x"), c.now, |f| {
        f.retain(|(k, _)| k != STATE && k != "block");
        f.push((STATE.into(), state.into()));
        f.extend(block.map(|b| ("block".to_string(), b.to_string())));
    })?;
    Ok(())
}

pub const HANDLED: &str = "handled";

pub const REPLACED: &str = "replacedBy";

pub(crate) fn marked(c: &Ctx, who: &str, tx: &str, key: &str, value: &str) -> R<()> {
    c.write()?.change_fields(who, Kind::TxReceipt, tx.trim_start_matches("0x"), c.now, |f| {
        f.retain(|(k, _)| k != key);
        f.push((key.into(), value.into()));
    })?;
    Ok(())
}

const fn again_word(a: Again) -> &'static str {
    match a {
        Again::Same => "same",
        Again::Another => "another",
        Again::Rest => "rest",
    }
}

fn again_of(word: &str) -> Again {
    [Again::Same, Again::Rest].into_iter().find(|a| again_word(*a) == word).unwrap_or(Again::Another)
}

pub fn whole(r: &Record) -> bool {
    field(r, "again") == Some(again_word(Again::Rest))
}

pub fn deed_of(r: &Record) -> R<Deed> {
    let no_call = || Fault::named("E_TX_NO_CALL", "该记录没有保存原来的调用,不能重发");
    let get = |k: &str| field(r, k).ok_or_else(no_call);
    let to = miknah_standard::order::addr_of("收件", get("to")?).map_err(|_| no_call())?;
    let data = miknah_standard::order::bytes_of("数据", get("data")?).map_err(|_| no_call())?;
    Ok(Deed {
        to,
        value: get("value")?.parse().map_err(|_| no_call())?,
        data,
        again: again_of(get("again")?),
        pushes: field(r, "pushes").and_then(|p| p.parse().ok()).unwrap_or(0),
        route: field(r, "route") == Some("true"),
    })
}

pub fn sent_by<'r>(r: &'r Record, me: &'r str) -> &'r str {
    field(r, FROM).unwrap_or(me)
}

pub fn stands_for(all: &[Record], me: &str, tx: &str) -> String {
    let id = tx.trim_start_matches("0x").to_ascii_lowercase();
    let Some(r) = all.iter().find(|r| r.id == id) else { return tx.to_ascii_lowercase() };
    let over = |x: &&Record| field(x, STATE).is_some_and(|w| [INCLUDED, REVERTED].contains(&w));
    if over(&r) {
        return tx.to_ascii_lowercase();
    }
    if let Some(x) = all.iter().filter(|x| x.id != r.id && same_place(x, r, me)).find(over) {
        return format!("0x{}", x.id);
    }
    let mut last = r;
    for _ in 0..all.len() {
        let Some(next) = field(last, REPLACED).and_then(|n| all.iter().find(|x| x.id == n.trim_start_matches("0x").to_ascii_lowercase())) else { break };
        last = next;
    }
    format!("0x{}", last.id)
}

pub fn landed_beside(c: &Ctx, me: &str, r: &Record) -> R<bool> {
    Ok(receipts(c, me)?.iter().any(|x| x.id != r.id && same_place(x, r, me) && field(x, STATE).is_some_and(|w| [INCLUDED, REVERTED].contains(&w))))
}

pub struct Judged {
    pub fate: Option<Fate>,
    pub landed_other: bool,
    pub told: fate::Told,
}

pub fn judged(c: &Ctx, net: &Net, me: &str, r: &Record) -> R<Judged> {
    let from = miknah_standard::order::addr_of("发送者", sent_by(r, me))?;
    let nonce: u64 = field(r, "nonce").and_then(|n| n.parse().ok()).ok_or_else(|| Fault::named("E_TX_NO_CALL", "该记录没有保存序号,无法核对"))?;
    let of = |r: &Record| Ok((nonce, miknah_standard::order::b32_of("交易号", &format!("0x{}", r.id))?));
    let all = receipts(c, me)?;
    let group = all.iter().filter(|x| x.id == r.id || same_place(x, r, me)).map(of).collect::<R<Vec<_>>>()?;
    let told = fate::fate(net, &from, &group)?;
    let fate = fate::settle(&told, net.places());
    let landed_other = matches!(&fate, Some(Fate::Included { tx, .. } | Fate::Reverted { tx, .. }) if !tx.trim_start_matches("0x").eq_ignore_ascii_case(&r.id));
    Ok(Judged { fate: if landed_other { Some(Fate::Void) } else { fate }, landed_other, told })
}
