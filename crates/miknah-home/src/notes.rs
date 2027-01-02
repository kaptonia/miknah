use miknah_claims::view;
use miknah_literals::json::Out;
use miknah_standard::chain::Live;
use miknah_standard::order::Deal;
use miknah_standard::state::{self, Who, Word};
use miknah_standard::ladder;
use miknah_term::pay;
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::facts::{Awaits, Case, Facts, Leg};
use crate::mark::{mark, FEATURE};

pub const DAY: u64 = 86_400;
pub const RULED_FOR: u64 = 14 * DAY;
pub const EXPIRES_WITHIN: u64 = 2 * DAY;
pub const RINGS_AHEAD: u64 = DAY;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Warn,
    Bad,
    Ok,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rings {
    Never,
    Now,
    Ahead,
}

macro_rules! kinds {
    ($($kind:ident $word:literal $head:literal $tone:ident $keeps:literal $rings:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Kind { $($kind,)* }

        impl Kind {
            pub const ALL: [Kind; 37] = [$(Kind::$kind,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Kind::$kind => $word,)* }
            }

            pub const fn head(self) -> &'static str {
                match self { $(Kind::$kind => $head,)* }
            }

            pub const fn tone(self) -> Tone {
                match self { $(Kind::$kind => Tone::$tone,)* }
            }

            pub const fn keeps(self) -> bool {
                match self { $(Kind::$kind => $keeps,)* }
            }

            pub const fn rings(self) -> Rings {
                match self { $(Kind::$kind => Rings::$rings,)* }
            }
        }
    };
}

kinds! {
    ChainUnread "chainUnread" "unread" Bad true Never;
    AcceptOverdue "acceptOverdue" "due" Warn false Now;
    DrawOverdue "drawOverdue" "due" Warn false Now;
    ResponseOverdue "responseOverdue" "due" Warn false Now;
    FollowUpOverdue "followUpOverdue" "due" Warn false Now;
    RulingOverdue "rulingOverdue" "due" Warn false Now;
    ClaimToClose "claimToClose" "due" Warn false Now;
    AwaitingResponse "awaitingResponse" "turn" Warn false Ahead;
    AwaitingFollowUp "awaitingFollowUp" "turn" Warn false Ahead;
    SettleOffered "settleOffered" "settle" Warn false Never;
    AmendToSign "amendToSign" "tosign" Warn false Never;
    AmendToRegister "amendToRegister" "toregister" Warn false Never;
    PeriodToPay "periodToPay" "pay" Warn false Ahead;
    PeriodOverdue "periodOverdue" "pay" Bad false Now;
    PeriodUnpaid "periodOverdue" "unpaid" Warn false Now;
    Releasable "releasable" "releasable" Warn false Now;
    ReleaseOffered "releaseOffered" "releasesigned" Warn false Never;
    DossierNotSent "dossierNotSent" "dossier" Warn false Never;
    DossierChanged "dossierChanged" "redossier" Warn false Never;
    Undelivered "evidenceUndelivered" "undelivered" Bad false Never;
    OnceDue "onceDue" "once" Warn false Never;
    AwaitingDraw "awaitingDraw" "redraw" Warn false Never;
    Owed "owed" "owed" Warn false Never;
    KnownConsent "strangeConsent" "consent" Warn false Now;
    StrangeConsent "strangeConsent" "stranger" Bad true Now;
    DraftReceived "draftReceived" "draft" Warn false Never;
    OffersToResign "offersToResign" "renew" Warn true Never;
    OffersResigned "offersResigned" "autosigned" Warn true Never;
    OfferMoved "offerCandidatesMoved" "candidate" Warn false Never;
    OfferExpiring "offerExpiring" "expiring" Warn false Now;
    BridgeClaimable "bridgeClaimable" "crosschain" Warn true Now;
    BridgeProvable "bridgeProvable" "crosschain" Warn true Now;
    TxLost "txLost" "stuck" Bad false Never;
    TxReverted "txReverted" "stuck" Bad false Never;
    OfferTaken "offerTaken" "taken" Ok false Never;
    ClaimRuled "claimRuled" "ruled" Ok false Never;
    NotBackedUp "notBackedUp" "backup" Warn true Never;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Periods,
    Amendments,
    Claims,
    Judge,
}

impl Tab {
    pub const fn word(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Periods => "periods",
            Tab::Amendments => "amendments",
            Tab::Claims => "claims",
            Tab::Judge => "judge",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum To {
    Contract { chain: u64, contract: String, tab: Tab },
    Draft(String),
    Offer(String),
    Updates { why: String, address: String },
    Sent(String),
    Flow { id: String, on_network_page: bool },
    Network,
    Keys,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Unread { why: String },
    Due { claim: Option<u64> },
    Turn { claim: u64, lapses: bool },
    Settle { claim: u64, amount: U256 },
    Amend { seq: u64, note: String },
    Period { n: u64, total: U256 },
    Release,
    DossierNotSent { accept_by: Option<u64> },
    DossierChanged,
    Undelivered { manifest: String, dossier: bool, at: miknah_claims::outbox::At },
    Once { index: u64, amount: U256 },
    Draw,
    Owed { who: String, amount: U256 },
    Consent { digest: String },
    Draft { from: String },
    Renew { why: String, address: String, guild: bool, count: u64 },
    Offer { id: String },
    Flow { to: u64 },
    Sent { tx: String, what: String, period: Option<u64> },
    Taken { by: String },
    Ruled { claim: u64, rung: u64, executed: U256 },
    Backup,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: Kind,
    pub key: String,
    pub chain: Option<u64>,
    pub title: String,
    pub token: String,
    pub what: What,
    pub to: To,
    pub at: u64,
    pub until: Option<u64>,
    pub stale: bool,
}

pub fn key(kind: Kind, chain: Option<u64>, object: &str, at: u64) -> String {
    let object = object.to_ascii_lowercase();
    match chain {
        Some(c) => format!("{}-{c}-{object}-{at}", kind.head()),
        None => format!("{}-{object}-{at}", kind.head()),
    }
}

pub fn head_of(key: &str) -> Option<&'static str> {
    let head = key.split('-').next()?;
    Kind::ALL.iter().map(|k| k.head()).find(|h| *h == head)
}

pub fn keeps(key: &str) -> bool {
    head_of(key).is_some_and(|h| Kind::ALL.iter().any(|k| k.head() == h && k.keeps()))
}

pub fn consent_of(key: &str) -> Option<(u64, &str)> {
    let mut parts = key.split('-');
    let (head, chain, digest) = (parts.next()?, parts.next()?, parts.next()?);
    (head == Kind::KnownConsent.head()).then_some((chain.parse().ok()?, digest))
}

impl Note {
    fn on(kind: Kind, chain: Option<u64>, object: &str, at: u64, what: What, to: To) -> Note {
        Note { kind, key: key(kind, chain, object, at), chain, title: String::new(), token: String::new(), what, to, at: 0, until: None, stale: false }
    }

    pub fn contract(&self) -> Option<(u64, &str)> {
        match &self.to {
            To::Contract { chain, contract, .. } => Some((*chain, contract)),
            _ => None,
        }
    }

    pub fn tab(&self) -> Option<Tab> {
        match &self.to {
            To::Contract { tab, .. } => Some(*tab),
            _ => None,
        }
    }

    pub fn items(&self) -> Vec<(&'static str, Out)> {
        let (s, n) = (|x: &str| Out::S(x.to_string()), Out::N);
        let mut m = match &self.what {
            What::Unread { why } => vec![("why", s(why))],
            What::Due { claim } => claim.map(|c| ("claim", n(c + 1))).into_iter().collect(),
            What::Turn { claim, .. } => vec![("claim", n(claim + 1))],
            What::Settle { claim, amount } => vec![("amount", s(&amount.to_dec())), ("claim", n(claim + 1))],
            What::Amend { seq, .. } => vec![("seq", n(*seq))],
            What::Period { n: p, total } => vec![("amount", s(&total.to_dec())), ("period", n(p + 1))],
            What::Release | What::DossierNotSent { .. } | What::DossierChanged | What::Draw | What::Backup => Vec::new(),
            What::Undelivered { manifest, dossier, at } => {
                let mut m = vec![("dossier", Out::B(*dossier)), ("manifest", s(manifest))];
                m.extend(at.why().map(|w| ("why", s(w))));
                m
            }
            What::Once { index, amount } => vec![("amount", s(&amount.to_dec())), ("index", n(index + 1))],
            What::Owed { who, amount } => vec![("amount", s(&amount.to_dec())), ("who", s(who))],
            What::Consent { digest } => vec![("digest", s(digest)), ("known", Out::B(self.kind == Kind::KnownConsent))],
            What::Draft { from } => vec![("from", s(from))],
            What::Renew { why, address, count, .. } => {
                let mut m = vec![("count", n(*count)), ("reason", s(why))];
                m.extend((!address.is_empty()).then(|| ("candidate", s(address))));
                m
            }
            What::Offer { id } => vec![("offer", s(id))],
            What::Flow { to } => vec![("toChain", n(*to))],
            What::Sent { tx, what, period } => {
                let mut m = vec![("tx", s(tx)), ("what", s(what))];
                m.extend(period.map(|p| ("period", n(p + 1))));
                m
            }
            What::Taken { by } => vec![("by", s(by))],
            What::Ruled { claim, rung, executed } => vec![("claim", n(claim + 1)), ("executed", s(&executed.to_dec())), ("rung", n(*rung))],
        };
        match &self.to {
            To::Draft(id) => m.push(("draft", s(id))),
            To::Offer(id) if !matches!(self.what, What::Offer { .. }) => m.push(("offer", s(id))),
            To::Flow { id, .. } => m.push(("flow", s(id))),
            _ => {}
        }
        m
    }

    pub fn row(&self) -> Out {
        let mut m = vec![("at", Out::N(self.at)), ("id", Out::S(self.key.clone())), ("items", Out::O(self.items())), ("keeps", Out::B(self.kind.keeps())), ("kind", Out::S(self.kind.word().to_string()))];
        m.extend(self.chain.map(|c| ("chainId", Out::N(c))));
        m.extend(self.contract().map(|(_, k)| ("contract", Out::S(k.to_string()))));
        m.extend(self.tab().map(|t| ("tab", Out::S(t.word().to_string()))));
        m.extend(self.until.map(|t| ("until", Out::N(t))));
        Out::O(m)
    }

    pub fn rings_at(&self) -> Option<u64> {
        match (self.kind.rings(), self.until) {
            (Rings::Never, _) => None,
            (Rings::Now, _) => Some(0),
            (Rings::Ahead, Some(t)) => Some(t.saturating_sub(RINGS_AHEAD)),
            (Rings::Ahead, None) => Some(0),
        }
    }
}

struct On<'a, 'f> {
    x: &'f Case<'a>,
    stale: bool,
    out: Vec<Note>,
}

impl On<'_, '_> {
    fn put(&mut self, kind: Kind, object: &str, at: u64, tab: Tab, what: What, until: Option<u64>) {
        let x = self.x;
        let to = To::Contract { chain: x.chain, contract: x.contract.to_string(), tab };
        self.out.push(Note { title: x.title.to_string(), token: x.token.to_string(), at: x.now, until, stale: self.stale, ..Note::on(kind, Some(x.chain), object, at, what, to) });
    }
}

fn seat_due(o: &mut On<'_, '_>, l: &Live) {
    let at = o.x.contract;
    if let Some(s) = l.standing_seat().filter(|s| s.accepted == 0 && l.now.timestamp > s.window_end) {
        o.put(Kind::AcceptOverdue, &format!("{at}.accept"), s.window_end, Tab::Overview, What::Due { claim: None }, None);
    } else if state::draw_lapsed(l) {
        o.put(Kind::DrawOverdue, &format!("{at}.draw"), l.status.draw_deadline, Tab::Overview, What::Due { claim: None }, None);
    }
}

fn claims(o: &mut On<'_, '_>, d: &Deal, l: &Live, me: Party) {
    let at = o.x.contract.to_string();
    let mut benched = Vec::new();
    for (i, c) in l.claims.iter().enumerate() {
        let i = i as u64;
        let ends = state::window_of(l, c);
        let mut due = |kind: Kind, step: &str, t: u64| o.put(kind, &format!("{at}.{i}.{step}"), t, Tab::Claims, What::Due { claim: Some(i) }, None);
        match view::word(l, c) {
            Some(Word::ResponseOverdue) => due(Kind::ResponseOverdue, "respond", c.respond_by),
            Some(Word::FollowUpOverdue) => due(Kind::FollowUpOverdue, "follow", c.follow_by),
            Some(Word::NoJudge) => due(Kind::ClaimToClose, "default", 0),
            Some(Word::RulingOverdue) if !benched.contains(&c.seat) => {
                benched.push(c.seat);
                o.put(Kind::RulingOverdue, &format!("{at}.{}.ruling", c.seat), ends.unwrap_or_default(), Tab::Claims, What::Due { claim: Some(i) }, None);
            }
            Some(w @ (Word::AwaitingResponse | Word::AwaitingFollowUp)) if state::whose(l, c, me) == Who::Me => {
                let kind = if w == Word::AwaitingResponse { Kind::AwaitingResponse } else { Kind::AwaitingFollowUp };
                o.put(kind, &format!("{at}.{i}"), ends.unwrap_or_default(), Tab::Claims, What::Turn { claim: i, lapses: miknah_claims::tick::lapses_unpaid(d, l, c) }, ends);
            }
            _ => {}
        }
    }
    let more = o.x.more.clone();
    for x in more.offers.iter().filter(|x| x.expiry > l.now.timestamp && l.claims.get(x.claim as usize).is_some_and(|c| c.step != 4)) {
        o.put(Kind::SettleOffered, &format!("{at}.{}", x.claim), x.expiry, Tab::Claims, What::Settle { claim: x.claim, amount: x.amount }, Some(x.expiry));
    }
}

fn periods(o: &mut On<'_, '_>, d: &Deal, l: &Live, me: Party) {
    let Some(r) = pay::next(d, l) else { return };
    let late = ladder::past_due(d, l, r.n);
    if late && pay::from_the_deposit(d, l).iter().any(|(n, _)| *n == r.n) {
        return;
    }
    let object = format!("{}.{}", o.x.contract, r.n);
    let what = |total: U256| What::Period { n: r.n, total };
    match (me, late) {
        (Party::Paying, _) if l.status.no_judge && late || o.x.more.paying == Some(r.n) => {}
        (Party::Paying, false) => o.put(Kind::PeriodToPay, &object, r.due, Tab::Periods, what(r.total), Some(r.due)),
        (Party::Paying, true) => o.put(Kind::PeriodOverdue, &object, r.due, Tab::Periods, what(r.total), Some(r.due)),
        (Party::Serving, true) => o.put(Kind::PeriodUnpaid, &object, r.due, Tab::Periods, what(r.dues), Some(r.due)),
        (Party::Serving, false) => {}
    }
}

fn judge_box(o: &mut On<'_, '_>, d: &Deal, l: &Live, me: Party) {
    let (at, more) = (o.x.contract.to_string(), o.x.more.clone());
    if l.status.no_judge {
        return;
    }
    let seat = l.standing_seat();
    if l.status.phase == 1 && me == Party::Paying && !d.quote.auto_accept && more.told && !more.dossier.handed {
        let by = seat.filter(|s| s.accepted == 0).map(|s| s.window_end);
        o.put(Kind::DossierNotSent, &at, by.unwrap_or(l.status.draw_deadline), Tab::Judge, What::DossierNotSent { accept_by: by }, by);
    }
    if let Some(since) = more.dossier.judge_after.filter(|_| !more.dossier.current) {
        o.put(Kind::DossierChanged, &at, since, Tab::Judge, What::DossierChanged, None);
    }
    for p in o.x.packages.clone() {
        let id = p.manifest.trim_start_matches("0x").chars().take(16).collect::<String>();
        o.put(Kind::Undelivered, &format!("{at}.{id}"), 0, Tab::Judge, What::Undelivered { manifest: p.manifest, dossier: p.dossier, at: p.at }, None);
    }
}

fn running(o: &mut On<'_, '_>, d: &Deal, l: &Live, me: Party) {
    let (at, more) = (o.x.contract.to_string(), o.x.more.clone());
    seat_due(o, l);
    claims(o, d, l, me);
    if l.running() {
        for a in &more.amends {
            let kind = if a.awaits == Awaits::Sign { Kind::AmendToSign } else { Kind::AmendToRegister };
            o.put(kind, &format!("{at}.{}", a.seq), a.made, Tab::Amendments, What::Amend { seq: a.seq, note: a.note.clone() }, None);
        }
    }
    periods(o, d, l, me);
    if state::releasable(l) {
        o.put(Kind::Releasable, &at, state::release_from(l, l.status.t_stop), Tab::Overview, What::Release, None);
    } else if more.release_signed && l.status.phase == 2 {
        o.put(Kind::ReleaseOffered, &at, 0, Tab::Overview, What::Release, None);
    }
    judge_box(o, d, l, me);
    if l.status.phase == 2 && l.status.pending_draw {
        o.put(Kind::AwaitingDraw, &format!("{at}.{}", l.seats.len()), l.status.draw_deadline, Tab::Overview, What::Draw, None);
    }
}

fn of_contract(x: &Case<'_>, me: Party, stale: bool) -> Vec<Note> {
    let mut o = On { x, stale, out: Vec::new() };
    let at = x.contract;
    if let Some((d, l)) = &x.stands {
        if l.status.phase != 3 {
            running(&mut o, d, l, me);
        }
        for s in pay::sums(l).into_iter().filter(|s| s.ready) {
            o.put(Kind::OnceDue, &format!("{at}.{}", s.index), s.at, Tab::Overview, What::Once { index: s.index, amount: s.amount }, None);
        }
    }
    for w in &x.more.owed {
        o.put(Kind::Owed, &format!("{at}.{}.{}", w.who, w.amount.to_dec()), 0, Tab::Overview, What::Owed { who: w.who.clone(), amount: w.amount }, None);
    }
    for r in x.more.past.ruled.iter().filter(|r| x.now.saturating_sub(r.at) < RULED_FOR) {
        o.put(Kind::ClaimRuled, &format!("{at}.{}", r.claim), r.at, Tab::Judge, What::Ruled { claim: r.claim, rung: r.rung, executed: r.executed }, None);
    }
    o.out
}

fn of_offers(f: &Facts<'_>, out: &mut Vec<Note>) {
    for d in &f.drafts {
        let n = Note::on(Kind::DraftReceived, Some(d.chain), &d.id, d.came, What::Draft { from: d.from.clone() }, To::Draft(d.id.clone()));
        out.push(Note { title: d.title.clone(), at: f.now, ..n });
    }
    for (kind, all) in [(Kind::OffersToResign, &f.renews), (Kind::OffersResigned, &f.autos)] {
        for r in all {
            let object = if r.address.is_empty() { r.why.clone() } else { format!("{}.{}", r.why, r.address) };
            let what = What::Renew { why: r.why.clone(), address: r.address.clone(), guild: r.guild, count: r.count };
            let until = Some(r.first_expiry).filter(|t| *t != 0);
            out.push(Note { at: f.now, until, ..Note::on(kind, None, &object, 0, what, To::Updates { why: r.why.clone(), address: r.address.clone() }) });
        }
    }
    for g in f.got.iter().filter(|g| g.expiry > g.now) {
        let kind = match () {
            () if g.moved => Kind::OfferMoved,
            () if g.expiry - g.now < EXPIRES_WITHIN => Kind::OfferExpiring,
            () => continue,
        };
        let n = Note::on(kind, Some(g.chain), &g.id, g.expiry, What::Offer { id: g.id.clone() }, To::Offer(g.id.clone()));
        out.push(Note { title: g.title.clone(), at: g.now, until: Some(g.expiry), ..n });
    }
}

pub fn gather(f: &Facts<'_>) -> Vec<Note> {
    mark(FEATURE);
    let mut out: Vec<Note> = Vec::new();
    let unread = |(c, why): &(u64, String)| Note { at: f.now, ..Note::on(Kind::ChainUnread, Some(*c), "chain", 0, What::Unread { why: why.clone() }, To::Network) };
    out.extend(f.unread.iter().map(unread));
    for x in f.cases.iter() {
        out.extend(of_contract(x, f.me, f.is_away(x.chain)));
    }
    for r in &f.regs {
        let kind = if r.title.is_some() { Kind::KnownConsent } else { Kind::StrangeConsent };
        let n = Note::on(kind, Some(r.chain), &r.digest, 0, What::Consent { digest: r.digest.clone() }, To::Keys);
        out.push(Note { title: r.title.clone().unwrap_or_default(), at: r.at.unwrap_or(f.now), ..n });
    }
    of_offers(f, &mut out);
    for m in &f.moves {
        let (kind, leg) = if m.leg == Leg::Claim { (Kind::BridgeClaimable, "claim") } else { (Kind::BridgeProvable, "prove") };
        let to = To::Flow { id: m.flow.clone(), on_network_page: m.on_network_page };
        out.push(Note { at: f.now, ..Note::on(kind, Some(m.to), &format!("{}.{leg}", m.flow), 0, What::Flow { to: m.to }, to) });
    }
    for s in &f.sent {
        let (kind, end) = if s.lost { (Kind::TxLost, "lost") } else { (Kind::TxReverted, "reverted") };
        let what = What::Sent { tx: s.tx.clone(), what: s.what.clone(), period: s.period };
        out.push(Note { at: f.now, ..Note::on(kind, Some(s.chain), &format!("{}.{end}", s.tx), 0, what, To::Sent(s.tx.clone())) });
    }
    for x in &f.taken {
        let to = To::Contract { chain: x.chain, contract: x.contract.clone(), tab: Tab::Overview };
        out.push(Note { title: x.title.clone(), at: f.now, ..Note::on(Kind::OfferTaken, Some(x.chain), &x.id, 0, What::Taken { by: x.by.clone() }, to) });
    }
    if !f.backed_up {
        out.push(Note { at: f.now, ..Note::on(Kind::NotBackedUp, None, f.address, 0, What::Backup, To::Keys) });
    }
    for n in out.iter_mut().filter(|n| n.kind != Kind::ChainUnread) {
        n.stale |= n.chain.is_some_and(|c| f.is_away(c));
    }
    once_each(out)
}

fn once_each(all: Vec<Note>) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for n in all {
        if !out.iter().any(|x| x.key == n.key) {
            out.push(n);
        }
    }
    out
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    pub key: String,
    pub handled: bool,
    pub rung: bool,
}

pub fn open(all: Vec<Note>, marks: &[Mark]) -> Vec<Note> {
    let gone = |n: &Note| !n.kind.keeps() && marks.iter().any(|m| m.handled && m.key == n.key);
    all.into_iter().filter(|n| !gone(n)).collect()
}

pub fn to_handle(open: &[Note]) -> usize {
    let mut seen: Vec<String> = Vec::new();
    for n in open {
        let one = n.contract().map_or_else(|| n.key.clone(), |(c, k)| format!("{c}:{k}"));
        if !seen.contains(&one) {
            seen.push(one);
        }
    }
    seen.len()
}

pub fn to_ring<'a>(open: &'a [Note], marks: &[Mark]) -> Vec<&'a Note> {
    let due = |n: &&Note| !n.stale && n.rings_at().is_some_and(|t| n.at >= t);
    let rung = |n: &&Note| marks.iter().any(|m| m.rung && m.key == n.key);
    open.iter().filter(due).filter(|n| !rung(n)).collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::facts::{Amend, Draft, Got, More, Move, Offered, Package, Reg, Renew, Sent, Taken};
    use crate::sample::{claim, deal, live, BEGAN, DAY};

    fn told(d: &Deal, l: &Live, more: More, me: Party) -> Vec<Note> {
        let mut f = Facts::none(me, "0x01", l.now.timestamp);
        f.cases.push(Case { chain: 1, contract: "0xc0", title: "甲", token: "0xaa", now: l.now.timestamp, stands: Some((d, l.clone())), more: Arc::new(more), packages: Vec::new() });
        gather(&f)
    }

    fn kinds(v: &[Note]) -> Vec<Kind> {
        v.iter().map(|n| n.kind).collect()
    }

    fn between(d: &Deal, edit: impl Fn(&mut Live)) -> [Vec<Kind>; 2] {
        let mut l = live(d, BEGAN + 2 * DAY);
        l.status.settled = 5;
        l.status.open_claims = 1;
        edit(&mut l);
        [Party::Serving, Party::Paying].map(|me| kinds(&told(d, &l, More::default(), me)))
    }

    #[test]
    fn each_deadline_that_has_passed_is_told_to_both_sides_and_by_its_own_name() {
        let d = deal(|_| {});
        let (past, ahead) = (BEGAN + DAY, BEGAN + 3 * DAY);
        let both = |k: Kind| [vec![k], vec![k]];
        assert_eq!(between(&d, |l| l.claims = vec![claim(0, 1, past, 0)]), both(Kind::ResponseOverdue));
        assert_eq!(between(&d, |l| l.claims = vec![claim(0, 2, past, past)]), both(Kind::FollowUpOverdue));
        assert_eq!(between(&d, |l| (l.claims, l.seats[0].window_end) = (vec![claim(0, 3, past, past), claim(1, 3, past, past)], past)), both(Kind::RulingOverdue), "one late judge is one thing to do, not one for each claim before him");
        assert_eq!(between(&d, |l| (l.claims, l.status.no_judge, l.seats[0].window_end) = (vec![claim(0, 3, past, past)], true, ahead)), both(Kind::ClaimToClose));
        assert_eq!(between(&d, |l| (l.status.phase, l.seats[0].accepted, l.seats[0].window_end) = (1, 0, past))[0], [Kind::AcceptOverdue]);
        assert_eq!(between(&d, |l| (l.status.phase, l.status.pending_draw, l.status.draw_deadline, l.seats) = (1, true, past, Vec::new()))[0], [Kind::DrawOverdue]);
        assert_eq!(between(&d, |l| l.claims = vec![claim(0, 1, ahead, 0)]), [vec![], vec![Kind::AwaitingResponse]], "victim: one told to answer the claim he filed himself");
        assert_eq!(between(&d, |l| l.claims = vec![claim(0, 2, past, ahead)]), [vec![Kind::AwaitingFollowUp], vec![]]);
    }

    #[test]
    fn a_period_is_told_by_whose_turn_it_is_and_not_while_the_payment_is_on_its_way() {
        let d = deal(|_| {});
        let at = |days: u64, more: More, me: Party| kinds(&told(&d, &live(&d, BEGAN + days * DAY), more, me));
        assert_eq!((at(2, More::default(), Party::Paying), at(2, More::default(), Party::Serving)), (vec![Kind::PeriodToPay], vec![]));
        assert_eq!((at(36, More::default(), Party::Paying), at(36, More::default(), Party::Serving)), (vec![Kind::PeriodOverdue], vec![Kind::PeriodUnpaid]));
        assert_eq!(at(36, More { paying: Some(0), ..More::default() }, Party::Paying), [], "victim: one who has paid and is told to pay while the payment is landing");
        let v = told(&d, &live(&d, BEGAN + 36 * DAY), More::default(), Party::Paying);
        assert_eq!((v[0].key.as_str(), v[0].rings_at()), (format!("pay-1-0xc0.0-{}", BEGAN + 35 * DAY).as_str(), Some(0)));
    }

    fn everything<'a>(d: &'a Deal, me: Party, address: &'a str) -> Facts<'a> {
        let now = BEGAN + 2 * DAY;
        let mut l = live(d, now);
        l.status.settled = 5;
        l.claims = vec![claim(0, 1, now + DAY, 0)];
        let more = More {
            amends: vec![Amend { seq: 1, made: 5, awaits: Awaits::Sign, note: "改期".into() }, Amend { seq: 2, made: 6, awaits: Awaits::Register, note: String::new() }],
            offers: vec![Offered { claim: 0, amount: U256::from_u64(5), expiry: now + DAY }],
            release_signed: true,
            ..More::default()
        };
        let packages = vec![Package { manifest: "0xabcdef0123456789aa".into(), dossier: true, at: miknah_claims::outbox::At::NoKey(miknah_claims::recipient::No::None) }];
        let mut f = Facts::none(me, address, now);
        f.unread = vec![(7, "E_CHAIN_UNREAD".into())];
        f.cases = vec![Case { chain: 1, contract: "0xc0", title: "甲", token: "0xaa", now, stands: Some((d, l)), more: Arc::new(more), packages }];
        f.regs = vec![Reg { chain: 1, digest: "0xd1".into(), at: None, title: Some("乙".into()) }, Reg { chain: 1, digest: "0xd2".into(), at: Some(9), title: None }];
        f.drafts = vec![Draft { chain: 1, id: "dr-1".into(), title: "丙".into(), from: "0x02".into(), came: 3 }];
        let renew = Renew { why: "covenant".into(), address: "0x03".into(), guild: false, count: 2, first_expiry: now };
        (f.renews, f.autos) = (vec![renew.clone()], vec![renew]);
        let got = |id: &str, expiry: u64, moved: bool| Got { chain: 1, id: id.into(), title: "丁".into(), expiry, now, moved };
        f.got = vec![got("of-1", now + DAY, false), got("of-2", now + 9 * DAY, true), got("of-3", now + 9 * DAY, false), got("of-4", now - 1, true)];
        f.taken = vec![Taken { chain: 1, id: "of-9".into(), title: "戊".into(), contract: "0xc1".into(), by: "0x02".into() }];
        f.moves = vec![Move { flow: "fl-1".into(), leg: Leg::Claim, to: 10, on_network_page: false }, Move { flow: "fl-2".into(), leg: Leg::Prove, to: 1, on_network_page: true }];
        f.sent = vec![Sent { chain: 1, tx: "0xt1".into(), what: "pay".into(), period: Some(0), lost: true }, Sent { chain: 1, tx: "0xt2".into(), what: "pay".into(), period: None, lost: false }];
        f.backed_up = false;
        f
    }

    #[test]
    fn a_chain_not_read_comes_first_and_an_offer_past_its_day_is_not_told() {
        let d = deal(|_| {});
        let all = gather(&everything(&d, Party::Paying, "0x01"));
        assert_eq!((all[0].kind, all[0].chain, all[0].kind.keeps()), (Kind::ChainUnread, Some(7), true));
        let offers: Vec<&str> = all.iter().filter_map(|n| if let What::Offer { id } = &n.what { Some(id.as_str()) } else { None }).collect();
        assert_eq!(offers, ["of-1", "of-2"]);
        let mut keys: Vec<&String> = all.iter().map(|n| &n.key).collect();
        let n = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), n);
    }

    #[test]
    fn what_must_be_done_in_time_stays_however_it_is_marked_and_the_rest_goes() {
        let d = deal(|_| {});
        let all = gather(&everything(&d, Party::Paying, "0x01"));
        let marks: Vec<Mark> = all.iter().map(|n| Mark { key: n.key.clone(), handled: true, rung: true }).collect();
        let left = kinds(&open(all.clone(), &marks));
        assert_eq!(left, [Kind::ChainUnread, Kind::StrangeConsent, Kind::OffersToResign, Kind::OffersResigned, Kind::BridgeClaimable, Kind::BridgeProvable, Kind::NotBackedUp], "victim: one who waved away what could not wait");
        for n in &all {
            assert_eq!((keeps(&n.key), head_of(&n.key)), (n.kind.keeps(), Some(n.kind.head())), "{}", n.key);
        }
        assert!(to_ring(&all, &marks).is_empty() && !to_ring(&all, &[]).is_empty(), "victim: one told again of everything each time the window opens");
        assert_eq!(consent_of("consent-1-0xd1-0"), Some((1, "0xd1")));
        assert_eq!((consent_of("stranger-1-0xd2-0"), head_of("nothing-1")), (None, None));
    }

    #[test]
    fn several_things_of_one_contract_count_once() {
        let d = deal(|_| {});
        let all = gather(&everything(&d, Party::Paying, "0x01"));
        let of_the_contract = all.iter().filter(|n| n.contract() == Some((1, "0xc0"))).count();
        assert!(of_the_contract > 3);
        assert_eq!(to_handle(&all), all.len() - of_the_contract + 1);
    }
}
