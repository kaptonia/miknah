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
}

impl One {
    pub fn row(&self) -> Out {
        let mut m = vec![("chain", Out::N(self.chain)), ("tx", s(&self.tx)), ("what", s(&self.what))];
        m.extend(self.block.map(|b| ("block", Out::N(b))));
        Out::O(m)
    }

    pub fn rows(&self) -> Rows {
        let receipt = match self.block {
            Some(b) => Out::O(vec![("block", Out::N(b)), ("gasUsed", self.gas_used.map_or(Out::Null, Out::N)), ("status", Out::N(1)), ("waited", Out::B(true))]),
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
        let who = c.who()?;
        Ok(Sending { c, net: c.net(chain)?, who })
    }

    pub fn at(&self) -> R<u64> {
        Ok(view::height(&self.net)?.0)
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
                return Err(Fault::down("A1", "E_FUND_SHORT", format!("金库 {} 余额不足,还差 {}(最小单位)", n.fund, short.to_dec())).with(vec![("short", s(short.to_dec())), ("fund", s(&n.fund))]));
            }
            if !n.unallowed() {
                continue;
            }
            let want = n.allowance();
            if !n.fund.eq_ignore_ascii_case(&self.who) {
                if n.allowed.cmp_u(&n.amount) != core::cmp::Ordering::Less {
                    self.c.note(low_allowance(&n.fund, &want));
                    continue;
                }
                let deed = fund::approving(token, &want)?;
                return Err(Fault::down("A1", "E_FUND_ALLOWANCE", format!("金库 {} 的额度不足,请由它自己的钱包授权", n.fund)).with(vec![("call", called(token, &deed.data)), ("fund", s(&n.fund))]));
            }
            for deed in fund::steps(&self.net, token, &n.fund, &want, self.at()?)? {
                out.push((deed, want));
            }
        }
        Ok(out)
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

    fn route(&self) -> R<Net> {
        let from = miknah_standard::order::addr_of("发送者", &self.who)?;
        let rows: Vec<send::Counted> = send::counted(&self.net, &from)?.into_iter().filter_map(|(_, r)| r.ok()).collect();
        let held: Vec<u64> = open_sends(self.c, &self.who, self.net.chain())?.iter().filter(|r| sent_by(r, &self.who).eq_ignore_ascii_case(&self.who)).filter_map(|r| field(r, "nonce")?.parse().ok()).collect();
        Ok(self.net.without(&send::over_told(&rows, &held)))
    }

    fn leaving(&self, signer: &dyn PlainSigner, deed: &Deed, what: &str, more: &[(String, String)], tx: &str) -> miknah_chain::R<()> {
        self.noted(signer, deed, what, more, tx)?;
        crate::deskops::underway::told_of(tx);
        Ok(())
    }

    fn noted(&self, signer: &dyn PlainSigner, deed: &Deed, what: &str, more: &[(String, String)], tx: &str) -> miknah_chain::R<()> {
        let unnoted = |f: Fault| miknah_chain::Fault::Usage(format!("本机记录:{} {}", f.token(), f.detail()));
        let nonce = send::signed_as(self.c.chain_home().map_err(unnoted)?, self.net.chain(), signer, deed, tx).map(|x| x.nonce);
        let mut fields: Vec<(String, String)> = vec![
            ("chain".into(), self.net.chain().to_string()),
            (FROM.into(), self.who.clone()),
            ("to".into(), hex_of(&deed.to)),
            ("data".into(), hex_of(&deed.data)),
            ("value".into(), deed.value.to_string()),
            ("again".into(), if deed.again == Again::Same { "same" } else { "another" }.into()),
            ("pushes".into(), deed.pushes.to_string()),
            ("route".into(), deed.route.to_string()),
            ("what".into(), what.to_string()),
            (STATE.into(), SUBMITTED.into()),
        ];
        fields.extend(nonce.map(|n| ("nonce".to_string(), n.to_string())));
        fields.extend(more.iter().cloned());
        let keep = || -> R<()> {
            self.c.write()?.put(&self.who, Kind::TxReceipt, tx.trim_start_matches("0x"), &fields, &[], self.c.now)?;
            Ok(())
        };
        keep().map_err(unnoted)
    }

    pub fn renoted(&self, r: &Record, tx: &str, gas_limit: u64) -> R<()> {
        self.c.write()?.put(&self.who, Kind::TxReceipt, tx.trim_start_matches("0x"), &r.fields, &[], self.c.now)?;
        crate::deskops::underway::told_of(tx);
        let nonce = field(r, "nonce").and_then(|n| n.parse().ok());
        self.put(One { chain: self.net.chain(), what: field(r, "what").unwrap_or_default().to_string(), tx: tx.to_string(), block: None, gas_used: None, seen: Vec::new(), nonce, gas_limit, fee_source: "chain", record_open: None });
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
        let priced = fund::priced(&self.net, deed, &self.who, self.at()?)?;
        let (priced, source) = self.priced(priced)?;
        let signer = self.c.signer(Purpose::Send)?;
        let wait = Duration::from_secs(waited);
        let note = |tx: &str| self.leaving(&signer, deed, what, more, tx);
        let done = |f: &Fell| self.settled(f);
        let net = self.route()?;
        crate::stop::leave()?;
        let out = send::send(self.c.chain_home()?, &net, &signer, deed, &priced, wait, &note, &done)?;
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
        };
        match out {
            Outcome::Landed { tx, block, status: 1 } => Ok(self.put(one(tx, Some(block), None))),
            Outcome::Landed { tx, .. } => {
                self.put(one(tx.clone(), None, None));
                Err(Fault::Reverted { tx })
            }
            Outcome::LandedUnnoted { tx, why } => Ok(self.put(one(tx, None, Some(why.detail())))),
            Outcome::Out { tx } => self.out(one(tx, None, None), waited),
            Outcome::Unsent { tx, why } => Err(Fault::Refused { tx, why: why.detail() }),
        }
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
        let signer = self.c.signer(Purpose::Send)?;
        let what = act.name().word();
        let waited = if then == Then::More { self.until_landed()? } else { self.c.flags.wait()? };
        let net = self.route()?;
        let note = |tx: &str| self.leaving(&signer, &ready.deed, what, more, tx);
        let fell: RefCell<Option<(String, u64)>> = RefCell::new(None);
        let done = |f: &Fell| {
            *fell.borrow_mut() = Some((f.tx.clone(), f.block));
            self.settled(f)
        };
        crate::stop::leave()?;
        let sender = Sender { home: self.c.chain_home()?, net: &net, signer: &signer, wait: Duration::from_secs(waited), note: &note, done: &done };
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
        };
        let got = got.map_err(|f| {
            if let Some((tx, block)) = fell.take() {
                self.put(one(tx, Some(block), None, Vec::new(), None));
            }
            Fault::from(f)
        })?;
        match got {
            Done::Idle { says } => Ok(Told::Idle(says)),
            Done::Landed { tx, block, gas_used, seen } => Ok(Told::Landed(self.put(one(tx, Some(block), Some(gas_used), seen, None)))),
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
        self.approve(&self.allowed(&d.offer().token, &needs)?, more, Then::More)?;
        self.act(d, act, more, then)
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
                rows.push(crate::fees::network(self, crate::fees::priced(self, d, act, &checked, at), at));
            }
        } else {
            rows.push(crate::fees::network(self, crate::fees::with_approvals(self, act.name(), approvals.len()), at));
            rows.push(("approvals", Out::A(approvals.iter().map(|(a, _)| called(&hex_of(&a.to), &a.data)).collect())));
        }
        Ok(rows)
    }

    pub fn single(&self, d: &Deal, act: &Act, more: &[(String, String)], nothing: &'static str, then: Then) -> R<(Rows, Sent)> {
        let mut rows = vec![("action", s(act.name().word()))];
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

fn low_allowance(fund: &str, want: &U256) -> String {
    use miknah_literals::misuse::{lang, Lang};
    match lang() {
        Lang::Zh => format!("外部金库 {fund} 的额度够这一次,但不够已许给其他要约的部分;请由它自己的钱包调到 {}(最小单位)", want.to_dec()),
        Lang::En => format!("The outside fund {fund} allows enough for this one but not for the offers already promised; set it to {} (smallest unit) from its own wallet", want.to_dec()),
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

pub fn deed_of(r: &Record) -> R<Deed> {
    let no_call = || Fault::named("E_TX_NO_CALL", "该记录没有保存原来的调用,不能重发");
    let get = |k: &str| field(r, k).ok_or_else(no_call);
    let to = miknah_standard::order::addr_of("收件", get("to")?).map_err(|_| no_call())?;
    let data = miknah_standard::order::bytes_of("数据", get("data")?).map_err(|_| no_call())?;
    Ok(Deed {
        to,
        value: get("value")?.parse().map_err(|_| no_call())?,
        data,
        again: if get("again")? == "same" { Again::Same } else { Again::Another },
        pushes: field(r, "pushes").and_then(|p| p.parse().ok()).unwrap_or(0),
        route: field(r, "route") == Some("true"),
    })
}

pub fn sent_by<'r>(r: &'r Record, me: &'r str) -> &'r str {
    field(r, FROM).unwrap_or(me)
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
