use miknah_literals::json::Out;
use miknah_store::settings::Passed;
use miknah_store::vault::Seat;
use miknah_vault::accounts::{self, Handing};
use miknah_vault::paper::Paper;

use crate::answer::{ok, s, strs};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::shared::{flag_on, Flags};

mod cost;
pub mod former;
pub mod list;
pub mod moving;
pub mod run;

pub use list::{Checklist, Due, Leg, Need, Stand};
pub use moving::Moved;
pub use run::{legs_now, Done, Left, Words};

pub const E_DUE_FIRST: &str = "E_V_ROTATE_DUE_FIRST";
pub const E_MOVED: &str = "E_V_ROTATE_MOVED";
pub const E_ENTERED: &str = "E_V_ROTATE_ENTERED";
pub const E_NOT_LANDED: &str = "E_V_ROTATE_NOT_LANDED";
pub const E_UNUSED: &str = "E_V_ROTATE_UNUSED";
pub const E_FEE: &str = "E_V_ROTATE_FEE";
pub const E_OPEN: &str = "E_V_ROTATE_OPEN";

pub struct Side {
    pub c: Ctx,
    pub seat: Seat,
    pub old: String,
    pub new: Option<String>,
}

pub fn sides(c: &Ctx) -> R<(Vec<Side>, bool)> {
    let me = c.who()?;
    let begun = accounts::handing(&c.data, &me)?;
    let mut out = Vec::new();
    for seat in [c.seat, crate::seam::other_seat(c.seat)] {
        let key = if seat == c.seat { Some(me.clone()) } else { accounts::other_seat(&c.data, &me).map(|k| k.to_ascii_lowercase()) };
        let Some(key) = key else { continue };
        let pair = begun.iter().find(|h| h.seat == seat);
        let (old, new) = pair.map_or_else(|| (key.clone(), None), |h| (h.old.to_ascii_lowercase(), Some(h.new.to_ascii_lowercase())));
        if !begun.is_empty() && pair.is_none() {
            continue;
        }
        out.push(Side { c: c.beside(seat, &key)?, seat, old, new });
    }
    Ok((out, !begun.is_empty()))
}

pub fn started(all: &[Side]) -> bool {
    all.iter().any(|x| x.new.is_some() && x.c.who().is_ok_and(|k| !passed(&x.c.data, &k, &x.old).is_empty()))
}

pub fn passed(data: &str, key: &str, from: &str) -> Vec<Passed> {
    miknah_vault::store::read_identity(data, key).map(|t| t.rotation.into_iter().filter(|p| p.from.eq_ignore_ascii_case(from)).collect()).unwrap_or_default()
}

pub fn done_on(c: &Ctx, chain: u64) -> R<()> {
    if c.who_on(chain)?.eq_ignore_ascii_case(&c.who()?) {
        return Ok(());
    }
    Err(Fault::named(E_OPEN, format!("第 {chain} 条链上的换钥还没有做完")))
}

pub fn open_here(c: &Ctx) -> R<Vec<Handing>> {
    Ok(accounts::handing(&c.data, &c.who()?)?)
}

fn seat_of(x: Seat) -> Out {
    s(x.word())
}

fn leg_row(l: &Leg) -> Out {
    let mut m = vec![("seat", seat_of(l.seat)), ("short", Out::B(l.short)), ("state", s(l.stand.word()))];
    m.extend(l.stop.as_ref().map(|(step, why)| ("stop", Out::O(vec![("step", s(step)), ("why", s(why))]))));
    if let Stand::Unread(why) = &l.stand {
        m.push(("why", s(why)));
    }
    Out::O(m)
}

pub fn legs_out(legs: &[Leg]) -> Out {
    let mut chains: Vec<(u64, &str)> = Vec::new();
    for l in legs {
        if !chains.iter().any(|(c, _)| *c == l.chain) {
            chains.push((l.chain, &l.name));
        }
    }
    Out::A(chains.into_iter().map(|(chain, name)| Out::O(vec![("chainId", Out::N(chain)), ("name", s(name)), ("seats", Out::A(legs.iter().filter(|l| l.chain == chain).map(leg_row).collect()))])).collect())
}

fn due_row(d: &Due) -> Out {
    let mut m = vec![("chainId", Out::N(d.chain)), ("contract", s(&d.instance)), ("does", s(d.does.word())), ("seat", seat_of(d.seat))];
    m.extend(d.does.nth().map(|(k, n)| (k, Out::N(n + 1))));
    m.extend(d.does.owed().map(|(who, amount)| [("amount", s(amount.to_dec())), ("who", s(who))]).into_iter().flatten());
    m.extend(d.why.as_ref().map(|w| ("why", s(w))));
    Out::O(m)
}

fn need_row(n: &Need) -> Out {
    let why = n.why.iter().map(|(w, x)| Out::O(vec![("amount", s(x.to_dec())), ("for", s(w.word()))]));
    Out::O(vec![("amount", s(n.amount.to_dec())), ("chainId", Out::N(n.chain)), ("seat", seat_of(n.seat)), ("token", s(&n.token)), ("uses", Out::A(why.collect()))])
}

fn list_rows(l: &Checklist, resign: &[String]) -> Rows {
    let offers = l.offers.iter().map(|o| Out::O(vec![("chainId", Out::N(o.chain)), ("expiry", Out::N(o.expiry)), ("id", s(&o.id)), ("registered", Out::B(o.registered))]));
    let held = l.held.iter().map(|h| Out::O(vec![("chainId", Out::N(h.chain)), ("contract", s(&h.instance)), ("fixed", strs(&h.fixed)), ("follows", strs(&h.follows)), ("seat", seat_of(h.seat))]));
    let void = l.void.iter().map(|v| {
        let mut m = vec![("chainId", Out::N(v.chain)), ("id", s(&v.id)), ("kind", s(v.kind))];
        m.extend(v.n.map(|n| ("n", Out::N(n))));
        Out::O(m)
    });
    vec![
        ("allowances", Out::A(l.needs.iter().map(need_row).collect())),
        ("balances", Out::A(l.coins.iter().map(|x| Out::O(vec![("amount", s(x.amount.to_dec())), ("chainId", Out::N(x.chain)), ("seat", seat_of(x.seat)), ("token", x.token.as_ref().map_or(Out::Null, s))])).collect())),
        ("byChain", legs_out(&l.legs)),
        ("contracts", Out::A(held.collect())),
        ("dueFirst", Out::A(l.due.iter().map(due_row).collect())),
        ("formerOn", Out::A(l.former_on.iter().map(|(c, k)| Out::O(vec![("chainId", Out::N(*c)), ("key", s(k))])).collect())),
        ("feeSource", s(crate::fees::source(l.fixed))),
        ("most", s(l.most(resign, &[]).to_string())),
        ("offers", Out::A(offers.collect())),
        ("strangeConsents", l.strange().map_or(Out::Null, |n| Out::N(n as u64))),
        ("stuck", Out::A(l.stuck.iter().map(due_row).collect())),
        ("txsAtLeast", Out::N(l.txs())),
        ("txsAtMost", Out::N(l.txs_most(resign))),
        ("unread", Out::A(l.unread.iter().map(|(c, w)| Out::O(vec![("chainId", Out::N(*c)), ("why", s(w))])).collect())),
        ("void", Out::A(void.collect())),
    ]
}

pub fn moved_row(x: &Moved) -> Out {
    let mut m = vec![("amount", s(&x.amount)), ("chainId", Out::N(x.chain)), ("fee", if x.fee.is_empty() { Out::Null } else { s(&x.fee) }), ("seat", seat_of(x.seat)), ("state", s(x.state.word())), ("token", x.token.as_ref().map_or(Out::Null, s))];
    m.extend(x.fixed.then(|| ("feeSource", s(crate::fees::source(true)))));
    m.extend((!x.stays.is_empty()).then(|| ("for", strs(&x.stays))));
    m.extend((x.state == moving::State::Refused).then(|| ("why", s(moving::REFUSED))));
    Out::O(m)
}

fn done_rows(d: &Done, c: &Ctx) -> Rows {
    let left = d.left.iter().map(|l| {
        let mut m = vec![("seat", seat_of(l.seat)), ("step", s(&l.step)), ("token", s(l.why.token())), ("what", s(&l.what)), ("why", s(l.why.detail()))];
        m.extend(l.chain.map(|c| ("chainId", Out::N(c))));
        m.extend(l.why.extra().into_iter().filter(|(k, _)| *k == "next"));
        Out::O(m)
    });
    let moved = d.moved.iter().map(moved_row);
    let mut m = vec![
        ("allowances", Out::A(d.needs.iter().map(need_row).collect())),
        ("backupAgain", Out::B(true)),
        ("byChain", legs_out(&d.legs)),
        ("left", Out::A(left.collect())),
        ("keys", Out::A(d.keys.iter().map(|(x, old, new)| Out::O(vec![("new", s(new)), ("old", s(old)), ("seat", seat_of(*x))])).collect())),
        ("letExpire", strs(&d.let_expire)),
        ("new", s(&d.new)),
        ("old", s(&d.old)),
        ("published", d.published.map_or(Out::Null, Out::B)),
        ("registered", strs(&d.registered)),
        ("resigned", Out::A(d.resigned.iter().map(|(was, now)| Out::O(vec![("now", s(now)), ("was", s(was))])).collect())),
        ("sent", Out::B(!c.sent.borrow().is_empty())),
        ("swept", Out::A(moved.collect())),
        ("txs", c.txs()),
    ];
    m.extend(d.file.as_ref().map(|f| ("file", s(f))));
    m
}

pub fn answered(d: &Done, c: &Ctx) -> Out {
    let undone: Vec<(String, Fault)> = d.left.iter().map(|l| (l.chain.map_or_else(|| l.what.clone(), |c| format!("{c} {}", l.seat.word())), l.why.clone())).collect();
    if undone.is_empty() { ok(done_rows(d, c)) } else { crate::answer::undone(&undone, done_rows(d, c)) }
}

fn apart(c: &Ctx, f: &Flags) -> R<Out> {
    let old = c.who()?;
    if ["--resign", "--let-expire", "--leave-coins"].iter().any(|k| f.one(k).is_some()) {
        return Err(Fault::named(E_UNUSED, "--continue false 只新建一个身份,不接 --resign、--let-expire 与 --leave-coins"));
    }
    if !c.flags.sends() {
        return Ok(ok(vec![("action", s("rotate")), ("continue", Out::B(false)), ("old", s(old)), ("sent", Out::B(false)), ("txsAtMost", Out::N(0)), ("unfinished", Out::B(false)), ("why", s(crate::send::NOT_ASKED))]));
    }
    let paper = Paper::at(f.need("--mnemonic-out")?)?;
    let made = c.desk().new_key(&paper, &miknah_vault::acts::Asked { label: None, chain: None, testing: None }, c.passcode()?)?;
    let new = made.iter().find(|(k, _)| *k == "address").map_or(Out::Null, |(_, v)| v.clone());
    let mut m: Rows = vec![("backupAgain", Out::B(true)), ("continue", Out::B(false)), ("new", new), ("old", s(old)), ("sent", Out::B(false)), ("txs", Out::A(Vec::new()))];
    m.extend(made.into_iter().filter(|(k, _)| *k == "file"));
    Ok(ok(m))
}

fn rotate(c: &Ctx, f: &Flags) -> R<Out> {
    if crate::post::ops::company(c)? {
        return Err(crate::company::proposes(Some("公司换代请给 --export-proposal,并用 --to 写接任的公司,或用 --was 写交出的公司")));
    }
    if let Some(chain) = c.asked_chain {
        if !crate::consents::home_chains(c)?.contains(&chain) {
            return Err(Fault::named(crate::home::E_CHAIN_NOT_ADDED, format!("本机没有添过第 {chain} 条链,换钥只走添过的交易链")));
        }
    }
    let (all, waits) = sides(c)?;
    let begun = started(&all);
    if f.one("--continue").is_some() && !flag_on(f, "--continue")? {
        return if waits { Err(Fault::named(E_OPEN, "上次换钥没有做完,请先续做")) } else { apart(c, f) };
    }
    let l = list::checklist(&all)?;
    let (resign, expire) = (f.many("--resign"), f.many("--let-expire"));
    if let Some(id) = resign.iter().chain(&expire).find(|id| !l.offers.iter().any(|o| o.id == **id && l.untouched(Seat::Serving, o.chain))) {
        return Err(Fault::named(E_UNUSED, format!("没有这一份待补登记的要约:{id}")));
    }
    if !c.flags.sends() {
        let mut m = vec![("action", s("rotate")), ("continue", Out::B(true)), ("old", s(&all[0].old)), ("sent", Out::B(false)), ("unfinished", Out::B(begun)), ("why", s(crate::send::NOT_ASKED))];
        m.extend(all[0].new.as_ref().map(|n| ("new", s(n))));
        m.extend(begun.then(|| ("next", s(run::on_again(c.seat)))));
        m.push(("keys", Out::A(all.iter().map(|x| Out::O(vec![("new", x.new.as_ref().map_or(Out::Null, s)), ("old", s(&x.old)), ("seat", seat_of(x.seat))])).collect())));
        m.extend(list_rows(&l, &resign));
        return Ok(ok(m));
    }
    let paper = f.one("--mnemonic-out").map(Paper::at).transpose()?;
    let words = match (&paper, waits) {
        (Some(p), _) => Words::Written(p),
        (None, true) => Words::Kept,
        (None, false) => return Err(Fault::Arg("要 --mnemonic-out:新助记词写进这一份文件".into())),
    };
    let how = run::How { words, resign, expire, leave_coins: f.one("--leave-coins").map(|_| flag_on(f, "--leave-coins")).transpose()?.unwrap_or(false) };
    let d = run::go(c, all, l.clone(), &how).map_err(|e| if e.token() == E_DUE_FIRST { e.with(list_rows(&l, &how.resign)) } else { e })?;
    Ok(answered(&d, c))
}

pub fn verb(name: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match name {
        "vault-rotate" => rotate(c, f),
        "wallet-former-move" => former::run(c, f),
        _ => return None,
    })
}
