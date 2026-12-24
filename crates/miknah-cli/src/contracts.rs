use std::time::Duration;

use miknah_chain::{action, view, Net};
use miknah_file::read::{Document, Kind as Sort};
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_literals::misuse::lang;
use miknah_scan::panel::OnBook;
use miknah_scan::scan::{self, Moment};
use miknah_standard::abi::Val;
use miknah_standard::chain::{Asked, Live, Standing};
use miknah_standard::consent::slot_that_stands;
use miknah_standard::gate::{Act, Name};
use miknah_standard::order::{b32_of, bytes_of, hex_of, Deal, Init};
use miknah_standard::run::Rehearsal;
use miknah_standard::state::{self, state, Turn, Word};
use miknah_standard::{ladder, named, periods, run};
use miknah_store::record::Kind;
use miknah_terms::derive::Party;
use miknah_terms::doc::Who;

use crate::answer::{count, ok, s};
use crate::book::{self, Contract, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{One, Sending, Then, Told};
use crate::shared::Flags;

pub fn verb_of(n: Name) -> &'static [&'static str] {
    match n {
        Name::Pay => &["pay"],
        Name::Credit => &["contract-credit"],
        Name::ClaimOnce => &["contract-claim-once"],
        Name::RespondPay => &["claim-pay"],
        Name::Contest => &["claim-contest"],
        Name::FollowUp => &["claim-follow"],
        Name::Settle => &["settle-offer", "settle"],
        Name::AdvanceClaim => &["claim-advance"],
        Name::Advance => &["advance"],
        Name::Redraw => &["redraw"],
        Name::FileClaim => &["claim-file"],
        Name::Terminate => &["terminate"],
        Name::Release => &["release"],
        Name::Sweep => &["sweep"],
        Name::Commit => &["commit"],
        Name::Register => &["amend-register"],
        Name::Deploy | Name::Init => &["contract-activate"],
        Name::Consent | Name::AcceptFunding => &[],
    }
}

fn turn_row(t: &Turn) -> Out {
    let acts = t.acts.iter().flat_map(|a| verb_of(*a)).copied();
    Out::O(vec![("acts", crate::answer::strs(acts)), ("until", t.until.map_or(Out::Null, Out::N)), ("who", s(t.who.word()))])
}

fn status_row(l: &Live) -> Out {
    let x = &l.status;
    Out::O(vec![
        ("claims", Out::N(x.claims)),
        ("drawBlock", Out::N(x.draw_block)),
        ("drawDeadline", Out::N(x.draw_deadline)),
        ("lastPeriod", if x.last_set { Out::N(x.last_period + 1) } else { Out::Null }),
        ("noJudge", Out::B(x.no_judge)),
        ("openClaims", Out::N(x.open_claims)),
        ("paidThrough", Out::N(x.paid_through)),
        ("pendingDraw", Out::B(x.pending_draw)),
        ("phase", Out::N(x.phase)),
        ("seats", Out::N(x.seats)),
        ("settledThrough", Out::N(x.settled)),
        ("standing", Out::N(x.standing)),
        ("startedAt", Out::N(x.t0)),
        ("stopsAt", if x.last_set { Out::N(x.t_stop) } else { Out::Null }),
        ("terminal", Out::N(x.terminal)),
    ])
}

pub fn period_rows(d: &Deal, l: &Live, events: &[Moment]) -> Out {
    let logs: Vec<_> = events.iter().map(|m| &m.log).collect();
    let row = |p: periods::Period| {
        Out::O(vec![("dueAt", Out::N(p.due_at)), ("dues", s(p.dues.to_dec())), ("n", Out::N(p.n)), ("period", Out::N(p.n + 1)), ("standby", p.standby.map_or(Out::Null, |x| s(x.to_dec()))), ("starts", Out::N(p.starts)), ("state", s(p.word.word()))])
    };
    Out::A(periods::of(d, l, &logs).into_iter().map(row).collect())
}

fn escrow_row(l: &Live) -> Out {
    let e = &l.escrow;
    Out::O(vec![
        ("bond", s(e.bond.to_dec())),
        ("deposit", s(e.deposit.to_dec())),
        ("locked", s(e.locked.to_dec())),
        ("onceHeld", s(e.once_held.to_dec())),
        ("payingRow", s(e.row_paying.to_dec())),
        ("reserve", s(e.reserve.to_dec())),
        ("servingRow", s(e.row_serving.to_dec())),
        ("spare", s(l.spare().to_dec())),
        ("standbyHeld", s(e.standby_held.to_dec())),
        ("unpaid", s(e.unpaid.to_dec())),
    ])
}

fn judge_row(d: &Deal, l: &Live) -> Out {
    let standing = l.standing_seat();
    let word = match standing {
        Some(_) if l.judge_stands() => "accepted",
        Some(_) => "awaitingAccept",
        None if l.status.pending_draw => "awaitingDraw",
        None => "none",
    };
    let mut m = vec![("state", s(word)), ("address", standing.map_or(Out::Null, |x| s(&x.judge))), ("seat", if l.status.standing == 0 { Out::Null } else { Out::N(l.status.standing) })];
    if let Some(x) = standing.filter(|x| x.accepted == 0) {
        m.push(("until", Out::N(x.window_end)));
    }
    if d.by_guild() {
        m.push(("guild", s(&d.picked().guild)));
    }
    let absent = l.types.iter().enumerate().map(|(i, t)| Out::O(vec![("rung", Out::N(t.no_judge_rung)), ("type", Out::N(i as u64 + 1))]));
    m.push(("withoutJudge", Out::A(absent.collect())));
    Out::O(m)
}

fn release_row(l: &Live) -> Out {
    let from = if l.status.last_set { Out::N(state::release_from(l, l.status.t_stop)) } else { Out::Null };
    Out::O(vec![("due", Out::B(state::releasable(l))), ("from", from)])
}

fn val_out(v: &Val) -> Out {
    match v {
        Val::Addr(a) => s(hex_of(a)),
        Val::Bool(b) => Out::B(*b),
        Val::B32(w) => s(hex_of(w)),
        Val::Bytes(b) => s(hex_of(b)),
        Val::Str(x) => s(x),
        Val::U256(w) => match v.small() {
            Ok(n) if n <= miknah_store::doc::INT_MAX => Out::N(n),
            _ => s(miknah_terms::u256::U256::from_be(w).to_dec()),
        },
        Val::Arr(a) | Val::Tuple(a) => Out::A(a.iter().map(val_out).collect()),
    }
}

fn history_rows(events: &[Moment]) -> Out {
    Out::A(events.iter().map(|m| Out::O(vec![("args", Out::A(m.log.args.iter().map(val_out).collect())), ("block", Out::N(m.block)), ("kind", s(m.log.name)), ("tx", s(&m.tx))])).collect())
}

fn show(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = match book::asked(c) {
        Ok(o) => o,
        Err(e) if e.name() == "E_CONTRACT_PENDING" && e.extra().iter().any(|(k, _)| *k == book::PENDING) => return pending(c, f, e),
        Err(e) => return Err(e),
    };
    let events = o.events()?.to_vec();
    let (d, l) = (o.contract.deal.clone(), o.live.clone());
    let (word, turn) = state(&d, &l, c.party);
    let mut m = o.triple();
    m.extend([
        ("agreement", s(l.agreement.word())),
        ("amendments", crate::amends::rows(c, &mut o)?),
        ("claims", crate::claims::rows(&d, &l, None)),
        ("escrow", escrow_row(&l)),
        ("history", history_rows(&events)),
        ("judge", judge_row(&d, &l)),
        ("number", s(book::number_of(o.contract.chain, &d.instance))),
        ("paying", s(&l.paying)),
        ("periods", period_rows(&d, &l, &events)),
        ("release", release_row(&l)),
        ("serving", s(&l.serving)),
        ("state", s(word.word())),
        ("status", status_row(&l)),
        ("turn", turn_row(&turn)),
    ]);
    match &o.contract.pack {
        Some(p) => {
            m.extend(book::facts(&p.payload));
            m.extend(book::with_words(c, book::author(c, &p.payload.terms.terms_hash)?, &p.payload));
        }
        None => m.extend(book::facts_without_words(&d)),
    }
    m.extend(k7::explorer_of(o.contract.chain, &d.instance).map(|x| ("explorer", s(x))));
    m.extend(c.nodes_said(&o.net)?);
    if f.on("--units-text") {
        let dec = c.decimals(o.contract.chain, &d.offer().token)?;
        m.extend([("amountDecimals", Out::N(u64::from(dec))), ("amountText", s(miknah_literals::units::units_text(&l.head.dues.to_dec(), dec, false)))]);
    }
    Ok(ok(m))
}

fn pending(c: &Ctx, f: &Flags, e: Fault) -> R<Out> {
    let (chain, at) = (c.asked_chain.unwrap_or(0), f.need("--contract")?.to_ascii_lowercase());
    let k = book::all_kept(c)?.into_iter().find(|k| k.chain == chain && k.instance == at).ok_or_else(|| e.clone())?;
    let mut m = book::triple(k.chain, &k.deal);
    m.extend(e.extra().into_iter().filter(|(k, _)| *k == book::PENDING));
    m.extend([("state", s(book::PENDING)), ("status", Out::Null), ("turn", Out::Null)]);
    if let Some(p) = &k.pack {
        m.extend(book::facts(&p.payload));
        m.extend(book::with_words(c, book::author(c, &p.payload.terms.terms_hash)?, &p.payload));
    }
    Ok(ok(m))
}

fn list_row(c: &Ctx, k: &Contract, o: Option<&Opening>, word: Option<Word>, turn: Option<&Turn>) -> R<Rows> {
    let other = match (o, c.party) {
        (Some(o), Party::Serving) => o.live.paying.clone(),
        (Some(o), Party::Paying) => o.live.serving.clone(),
        (None, Party::Serving) => k.deal.terms.paying_key.clone(),
        (None, Party::Paying) => k.deal.offer().serving_key.clone(),
    };
    let mut m = book::triple(k.chain, &k.deal);
    m.extend([
        ("next", turn.and_then(|t| t.until).map_or(Out::Null, Out::N)),
        ("number", s(book::number_of(k.chain, &k.instance))),
        ("other", s(other)),
        ("state", word.map_or(Out::Null, |w| s(w.word()))),
        ("turn", turn.map_or(Out::Null, turn_row)),
    ]);
    m.extend(k7::explorer_of(k.chain, &k.instance).map(|x| ("explorer", s(x))));
    match &k.pack {
        Some(p) => m.extend(crate::theirs::said(c.party, book::author(c, &k.deal.offer().terms_hash)?, vec![("title", s(book::title(&p.payload.document)))])),
        None => m.push(("title", Out::Null)),
    }
    Ok(m)
}

pub struct Found {
    pub contracts: Vec<(u64, scan::Opened)>,
    pub foreign: u64,
    pub unscanned: Vec<(u64, String)>,
}

pub fn found(c: &Ctx, nets: &[Net], party: Party, keys: &[String], known: &[(u64, String)]) -> R<Found> {
    let got = scan::discover(c.chain_home()?, nets, party, keys, known);
    let mut unscanned: Vec<(u64, String)> = got.unscanned.iter().map(|(ch, f)| (*ch, f.name())).collect();
    unscanned.extend(got.not_found.iter().map(|ch| (*ch, "E_CHAIN_UNREAD".to_string())));
    Ok(Found { contracts: got.contracts, foreign: got.foreign, unscanned })
}

pub fn unscanned_row(rows: &[(u64, String)]) -> Out {
    let mut once: Vec<&(u64, String)> = Vec::new();
    rows.iter().for_each(|r| if !once.contains(&r) { once.push(r) });
    Out::A(once.into_iter().map(|(ch, why)| Out::O(vec![("chainId", Out::N(*ch)), ("why", s(why))])).collect())
}

fn list(c: &Ctx, f: &Flags) -> R<Out> {
    let mut held = book::all_kept(c)?;
    let chains = match c.asked_chain {
        Some(x) => vec![x],
        None => {
            let mut all = c.home_chains()?;
            all.extend(held.iter().map(|k| k.chain));
            let mut once = std::collections::BTreeSet::new();
            all.retain(|x| once.insert(*x));
            all
        }
    };
    held.retain(|k| chains.contains(&k.chain));
    let (mut nets, mut unscanned): (Vec<Net>, Vec<(u64, String)>) = (Vec::new(), Vec::new());
    for ch in &chains {
        match c.net(*ch) {
            Ok(n) => nets.push(n),
            Err(e) if chains.len() == 1 && held.is_empty() => return Err(e),
            Err(e) => unscanned.push((*ch, e.token().to_string())),
        }
    }
    let known: Vec<(u64, String)> = held.iter().map(|k| (k.chain, k.instance.clone())).collect();
    let mut got = found(c, &nets, c.party, &c.keys()?, &known)?;
    unscanned.append(&mut got.unscanned);
    let mut wanted: Vec<(u64, String, Option<Contract>)> = held.into_iter().map(|k| (k.chain, k.instance.clone(), Some(k))).collect();
    for (ch, o) in got.contracts.iter() {
        if !wanted.iter().any(|(x, i, _)| x == ch && i.eq_ignore_ascii_case(&o.instance)) {
            wanted.push((*ch, o.instance.clone(), None));
        }
    }
    let (mut rows, mut single) = (Vec::new(), false);
    for (ch, at, k) in wanted {
        let opened = nets.iter().find(|n| n.chain() == ch).map(|n| view::height(n).map_err(Fault::from).and_then(|(b, _)| book::open_at(c, n.clone(), b, &at)));
        let (m, done) = match (opened, k) {
            (Some(Ok(o)), _) => {
                single |= o.live.agreement.word() == "single";
                let (word, turn) = state(&o.contract.deal, &o.live, c.party);
                (list_row(c, &o.contract, Some(&o), Some(word), Some(&turn))?, matches!(word, Word::Released | Word::Voided))
            }
            (Some(Err(e)), Some(k)) if e.name() == "E_CONTRACT_PENDING" => {
                let mut m = list_row(c, &k, None, None, None)?;
                m.retain(|(k, _)| *k != "state");
                m.push(("state", s(book::PENDING)));
                (m, false)
            }
            (Some(Err(e)), None) if e.token() == book::E_CONTRACT_NONE => continue,
            (stop, k) => {
                if let Some(Err(e)) = stop {
                    if !unscanned.iter().any(|(x, _)| *x == ch) {
                        unscanned.push((ch, e.token().to_string()));
                    }
                }
                match k {
                    Some(k) => (list_row(c, &k, None, None, None)?, false),
                    None => (vec![("chainId", Out::N(ch)), ("instance", s(at)), ("state", Out::Null)], false),
                }
            }
        };
        if match f.one("--tab") {
            Some("done") => !done,
            Some("active") => done,
            _ => false,
        } {
            continue;
        }
        if let Some(q) = f.one("--q") {
            let said = String::from_utf8(miknah_literals::json::write(&Out::O(m.clone()))).unwrap_or_default().to_lowercase();
            if !said.contains(&q.to_lowercase()) {
                continue;
            }
        }
        rows.push(Out::O(m));
    }
    let mut m = vec![("agreement", s(if single { "single" } else { "agreed" })), ("count", count(rows.len())), ("foreign", Out::N(got.foreign)), ("rows", Out::A(rows))];
    if !unscanned.is_empty() {
        m.push(("unscanned", unscanned_row(&unscanned)));
    }
    Ok(ok(m))
}

fn import(c: &Ctx, f: &Flags) -> R<Out> {
    let k = match f.one("--file") {
        Some(path) => {
            let o = crate::drafts::opened(path, Sort::Pack)?;
            let Document::Pack(p) = &o.document else { return Err(Fault::named("E_FILE_OTHER_KIND", o.document.kind().word())) };
            let key = if c.party == Party::Serving { &p.payload.terms.serving_key } else { &p.receipt.paying_key };
            if !c.keys()?.iter().any(|k| k.eq_ignore_ascii_case(key)) {
                return Err(Fault::named("E_FILE_PARTY", format!("{} {key}", c.party.name())));
            }
            let k = book::keep_pack(c, &o.bytes, &[])?;
            let mut m = book::triple(k.chain, &k.deal);
            m.extend([("amendments", Out::Null), ("rebuilt", Out::B(false))]);
            return Ok(ok(m));
        }
        None => {
            let chain = c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
            let net = c.net(chain)?;
            let at = view::height(&net)?.0;
            let instance = f.need("--contract")?.to_ascii_lowercase();
            let (k, o, _) = book::locate(c, &net, &instance, at)?;
            (net, at, k, o)
        }
    };
    let (net, at, k, o) = k;
    let built = scan::rebuild(&net, &o, at)?;
    let tx = o.tx.clone();
    let block = o.block.to_string();
    match book::pack_as_signed(&k, &built.init)? {
        Some(bytes) => {
            book::keep_pack(c, &bytes, &[("tx", &tx), ("block", &block)])?;
        }
        None => {
            let init = miknah_standard::order::encode_init(&built.init)?;
            let body = miknah_literals::json::write(&Out::O(vec![("init", s(hex_of(&init)))]));
            let (chain, cid) = (k.chain.to_string(), hex_of(&k.deal.id));
            let rows = book::fields(&[("chainId", &chain), ("contractId", &cid), ("instance", &k.instance), ("tx", &tx), ("block", &block)]);
            book::put(c, Kind::Contract, &book::contract_record(k.chain, &k.instance), &rows, &[(book::REBUILT.to_string(), body)])?;
        }
    }
    let mut m = book::triple(k.chain, &k.deal);
    m.extend([("amendments", count(built.links.len())), ("rebuilt", Out::B(true))]);
    if let Some((n, why)) = &built.broken {
        m.push(("broken", Out::O(vec![("detail", s(why.detail())), ("seq", Out::N(*n)), ("token", s(why.name()))])));
    }
    Ok(ok(m))
}

fn export(c: &Ctx, f: &Flags) -> R<Out> {
    let o = book::asked(c)?;
    let k = o.need_pack()?;
    let bytes = match &o.opened {
        Some(opened) if k.receipt.sig.is_empty() => match scan::rebuild(&o.net, opened, o.at) {
            Ok(built) => book::pack_as_signed(&o.contract, &built.init)?,
            Err(e) => return Err(e.into()),
        },
        _ => o.contract.pack_bytes.clone(),
    }
    .unwrap_or_default();
    let at = book::landing(f.need("--out")?, &miknah_file::names::pack(lang(), &book::title(&k.payload.document)), true)?;
    Ok(ok(book::save(&at, &bytes)?))
}

pub fn simple(c: &Ctx, act: impl FnOnce(&Opening) -> R<Act>, nothing: &'static str, more: impl FnOnce(&Opening) -> Rows) -> R<Out> {
    let o = book::asked(c)?;
    let run = Sending::on(c, o.contract.chain)?;
    let act = act(&o)?;
    let (mut m, _) = run.single(&o.contract.deal, &act, &o.tag(), nothing, Then::Done)?;
    m.extend(o.triple());
    m.extend(more(&o));
    Ok(ok(m))
}

fn credit(c: &Ctx, f: &Flags) -> R<Out> {
    let n = f.place("--period")?.ok_or_else(|| Fault::Arg("要 --period".into()))?;
    simple(c, |_| Ok(Act::Credit { period: n }), "E_PAY_SETTLED", |o| {
        let dues = ladder::dues_of(&o.contract.deal, &o.live, n, n);
        let standby = ladder::standby(&o.contract.deal, &o.live, &dues);
        vec![("dues", s(dues.to_dec())), ("n", Out::N(n)), ("period", Out::N(n + 1)), ("spare", s(o.live.spare().to_dec())), ("standby", s(standby.to_dec()))]
    })
}

fn claim_once(c: &Ctx, f: &Flags) -> R<Out> {
    let i = f.place("--index")?.ok_or_else(|| Fault::Arg("要 --index".into()))?;
    simple(c, |_| Ok(Act::ClaimOnce { index: i }), "E_ONCE_DONE", |o| {
        let row = usize::try_from(i).ok().and_then(|i| o.live.items.once.get(i));
        let to = row.map(|r| if r.to_serving { Party::Serving } else { Party::Paying }.name());
        vec![("amount", row.map_or(Out::Null, |r| s(r.amount.to_dec()))), ("index", Out::N(i + 1)), ("to", to.map_or(Out::Null, s))]
    })
}

struct Plan {
    deal: Deal,
    init: Init,
    pack: Vec<u8>,
}

fn plan(c: &Ctx, f: &Flags, run: &Sending<'_>) -> R<Plan> {
    let (r, p) = crate::offers::one(c, f.need("--id")?)?;
    let t = &p.payload.terms;
    let slot = |x: &str| bytes_of("签名", if x.is_empty() { "0x" } else { x }).map_err(Fault::from);
    let serving = p.payload.sig.as_deref().map(slot).transpose()?.unwrap_or_default();
    let (deal, paying, sig) = match c.party {
        Party::Paying => {
            if f.one("--receipt").is_some() {
                return Err(Fault::Arg("付款方自行激活,不收 --receipt".into()));
            }
            let pick = crate::offers::picked(t, f.one("--candidate"), &r)?;
            (crate::offers::deal_with(t, &run.who, &c.fund()?, pick)?, Vec::new(), String::new())
        }
        Party::Serving => {
            let given = f.one("--receipt").map(crate::loose::text_of).transpose()?.map(|t| miknah_file::texts::read(&t)).transpose()?;
            let rec = match given {
                Some(miknah_file::texts::Text::Receipt(x)) => x,
                Some(_) => return Err(Fault::named("E_TEXT_KIND", "这不是回执")),
                None => crate::offers::stored_receipt(c, &r)?.ok_or_else(|| Fault::Arg("服务方代发激活要 --receipt,或先用 receipt-paste 收下回执".into()))?,
            };
            miknah_link::receipt::bind_receipt(&p.payload, &rec)?;
            (crate::offers::deal_with(t, &rec.paying_key, &rec.paying_fund, rec.pick)?, slot(&rec.sig)?, rec.sig)
        }
    };
    let pack = book::paired(&p.payload, &deal.terms.paying_key, &deal.terms.paying_fund, deal.terms.pick, &sig)?;
    let (mut members, mut amanah_hashes) = (Vec::new(), Vec::new());
    if let Who::Guild(g) = &t.candidates[deal.terms.pick as usize].who {
        let at = run.at()?;
        let now = view::now(&run.net, at)?.0.timestamp;
        let e = (OnBook { net: &run.net, at }).standing(g, now)?.ok_or_else(|| Fault::down("K5", "E_POOL_NO_PANEL", "行会没有在期的名册"))?;
        amanah_hashes = e.amanah_hashes.iter().map(|h| b32_of("约法", h).map_err(Fault::from)).collect::<R<Vec<_>>>()?;
        members = e.members;
    }
    let asked = Asked { net: &run.net, at: run.at()? };
    let serving = slot_that_stands(&asked, &deal.offer().serving_key, &deal.offer_digest(), serving)?;
    let paying = slot_that_stands(&asked, &deal.terms.paying_key, &deal.contract_digest(), paying)?;
    let init = Init { terms: deal.terms.clone(), quote: deal.quote.bytes.clone(), serving, paying, members, amanah_hashes };
    Ok(Plan { deal, init, pack })
}

fn activate(c: &Ctx, f: &Flags) -> R<Out> {
    let (_, p) = crate::offers::one(c, f.need("--id")?)?;
    let run = Sending::on(c, p.payload.chain_id)?;
    let Plan { deal, init, pack } = plan(c, f, &run)?;
    let tag = vec![("contract".to_string(), book::contract_record(deal.chain, &deal.instance))];
    let act = Act::Init(Box::new(init));
    let mut m = book::triple(deal.chain, &deal);
    m.push(("escrow", crate::templates::escrow_row(&p.payload.terms, deal.terms.pick as usize)));
    let at = run.at()?;
    let asked = Asked { net: &run.net, at };
    let stands = asked.standing(&deal.instance)? == Standing::Ours;
    if stands {
        let live = miknah_standard::chain::live(&run.net, &deal, at)?;
        if live.status.phase != 0 {
            if !c.flags.sends() {
                m.extend([("sent", Out::B(false)), ("state", s(state(&deal, &live, c.party).0.word())), ("why", s("合同已经激活"))]);
                return Ok(ok(m));
            }
            book::keep_pack(c, &pack, &[])?;
            return after(c, &run, &deal, m);
        }
    }
    let moves = run.moves(&deal, &act, at)?;
    let drawn = |p: Party| s(moves.iter().filter(|x| x.from == p).fold(miknah_terms::u256::U256::ZERO, |sum, x| ladder::plus(&sum, &x.amount)).to_dec());
    let judge = if deal.by_guild() { &deal.picked().guild } else { &deal.picked().judge };
    m.retain(|(k, _)| *k != "escrow");
    m.push(("escrow", Out::O(vec![("address", s(judge)), ("paying", drawn(Party::Paying)), ("serving", drawn(Party::Serving))])));
    let approvals = run.allowed(&deal.offer().token, &run.needs_for(&deal, &act, &moves, at)?)?;
    if approvals.is_empty() {
        if let Act::Init(i) = &act {
            if let Rehearsal::Refused(r) = run::rehearse(&run.net, &deal, i, at)? {
                let refused = miknah_standard::fault::Fault::Precheck { gate: miknah_standard::gate::Gate::of(r.name), refusal: r, why: "合批预演".into() };
                return Err(run.told(&deal, &act, at, refused));
            }
        }
    }
    if !c.flags.sends() {
        let mut calls: Vec<Out> = approvals.iter().map(|(a, _)| crate::send::called(&hex_of(&a.to), &a.data)).collect();
        if !stands {
            calls.push(crate::send::called(&Act::Deploy.to(&deal), &Act::Deploy.data(&deal)?));
        }
        calls.push(crate::send::called(&act.to(&deal), &act.data(&deal)?));
        m.extend([("calls", Out::A(calls)), ("sent", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]);
        return Ok(ok(m));
    }
    run.approve(&approvals, &tag, Then::More)?;
    book::keep_pack(c, &pack, &[])?;
    if !stands {
        landed(run.act(&deal, &Act::Deploy, &tag, Then::More)?)?;
    }
    let one = landed(run.act(&deal, &act, &tag, Then::Done)?)?;
    let block = one.block.map(|b| b.to_string());
    book::change(c, Kind::Contract, &book::contract_record(deal.chain, &deal.instance), &[("tx", Some(&one.tx)), ("block", block.as_deref())])?;
    if c.party == Party::Serving && one.block.is_some() {
        book::change(c, Kind::Offer, f.need("--id")?, &[(crate::offers::ACTIVATED, Some("true"))])?;
    }
    after(c, &run, &deal, m)
}

fn landed(t: Told) -> R<One> {
    match t {
        Told::Landed(one) | Told::Out(one) => Ok(one),
        Told::Idle(says) | Told::Quiet(_, says) => Err(Fault::State(says.to_string())),
    }
}

const BEATS: u32 = 40;
const BEAT: Duration = Duration::from_millis(500);

pub fn past_block(net: &Net, block: u64) -> R<u64> {
    let mut at = view::height(net)?.0;
    for _ in 0..BEATS {
        if at > block {
            return Ok(at);
        }
        at = action::after_a_beat(BEAT, || view::height(net))?.0;
    }
    Err(Fault::down("A1", "E_DRAW_BLOCK", format!("第 {} 块还没有出,抽签要等它", block + 1)))
}

fn after(c: &Ctx, run: &Sending<'_>, deal: &Deal, mut m: Rows) -> R<Out> {
    let mut live = miknah_standard::chain::live(&run.net, deal, run.at()?)?;
    let mut redrawn = Vec::new();
    if live.status.pending_draw {
        redrawn = match crate::bench::draw(run, deal, &live) {
            Ok(rows) => rows.into_iter().filter(|(k, _)| matches!(*k, "sent" | "state")).collect(),
            Err(e) => vec![("sent", Out::B(false)), ("why", s(e.token()))],
        };
        live = miknah_standard::chain::live(&run.net, deal, run.at()?)?;
    }
    let word = if live.status.phase == 0 { book::PENDING } else { state(deal, &live, c.party).0.word() };
    let sent = !c.sent.borrow().is_empty();
    m.extend([("sent", Out::B(sent)), ("state", s(word)), ("txs", run.txs())]);
    if !sent {
        m.push(("already", Out::B(true)));
    }
    if redrawn.iter().any(|(k, _)| matches!(*k, "state" | "why")) {
        m.push(("redraw", Out::O(redrawn)));
    }
    Ok(ok(m))
}

pub fn need_begun(l: &Live) -> R<()> {
    named::standing(l).map_or(Ok(()), |t| Err(Fault::down("A1", t.name, t.why)))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "contract-activate" => activate(c, f),
        "contract-list" => list(c, f),
        "contract-show" => show(c, f),
        "contract-import" => import(c, f),
        "contract-export" => export(c, f),
        "contract-credit" => credit(c, f),
        "contract-claim-once" => claim_once(c, f),
        "pay" => crate::bench::pay(c, f),
        _ => return None,
    })
}

pub fn title_of(c: &Contract) -> String {
    c.pack.as_ref().map(|p| book::title(&p.payload.document)).unwrap_or_default()
}

