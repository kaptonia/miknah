use miknah_chain::Net;
use miknah_scan::panel::OnBook;
use miknah_standard::chain::{Live, Status};
use miknah_standard::gate::{Act, Name};
use miknah_standard::order::{amount, b32_of, hex_of, who, Deal};
use miknah_standard::run::Seen;
use miknah_standard::state::{self, Due};
use miknah_terms::u256::U256;

use crate::mark::{mark, FEATURE};
use crate::{why, Why};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Accepted,
    AwaitingAccept,
    AwaitingDraw,
    None,
}

impl At {
    pub const fn word(self) -> &'static str {
        match self {
            At::Accepted => "accepted",
            At::AwaitingAccept => "awaitingAccept",
            At::AwaitingDraw => "awaitingDraw",
            At::None => "none",
        }
    }
}

pub fn at(l: &Live) -> At {
    mark(FEATURE);
    match l.standing_seat() {
        Some(_) if l.judge_stands() => At::Accepted,
        Some(_) => At::AwaitingAccept,
        None if l.status.pending_draw => At::AwaitingDraw,
        None => At::None,
    }
}

pub fn shown(l: &Live) -> Option<&miknah_standard::chain::Seat> {
    l.standing_seat().or_else(|| l.seats.last().filter(|_| l.status.phase == 3 && !l.status.no_judge))
}

pub fn due(l: &Live) -> Option<u64> {
    (0..l.seats.len() as u64).find(|n| state::seat_due(l, *n).is_some()).or_else(|| state::draw_lapsed(l).then_some(0))
}

pub fn leaves_none(d: &Deal, l: &Live, seat: u64) -> Option<Live> {
    let ruling = state::seat_due(l, seat) == Some(Due::Ruling);
    (ruling && state::judge_goes(d, l) == state::Then::NoJudge).then(|| Live { status: Status { no_judge: true, ..l.status.clone() }, ..l.clone() })
}

pub fn left_open(l: &Live) -> Vec<u64> {
    let left = l.claims.iter().enumerate().filter(|(_, c)| matches!(c.step, 2 | 3)).map(|(i, _)| i as u64);
    left.collect()
}

pub fn follows(d: &Deal, l: &Live, seat: u64) -> Option<(Name, usize)> {
    if !matches!(state::seat_due(l, seat), Some(Due::Offer | Due::Ruling)) {
        return None;
    }
    match state::judge_goes(d, l) {
        state::Then::NoJudge => Some((Name::AdvanceClaim, left_open(l).len())),
        state::Then::Redraw | state::Then::LastDrawVoids | state::Then::LastDrawLeavesNone => Some((Name::Redraw, 1)),
        _ => None,
    }
}

fn has(seen: &[Seen], name: &str) -> bool {
    seen.iter().any(|x| x.log.name == name)
}

pub fn did(seen: &[Seen]) -> &'static str {
    if has(seen, "Closed") {
        "voided"
    } else if has(seen, "NoJudge") {
        "noJudge"
    } else if has(seen, "DrawArmed") {
        "drawArmed"
    } else {
        let lapsed = seen.iter().filter(|x| x.log.name == "ClaimEnded").any(|x| x.log.args.get(1).and_then(|v| v.small().ok()) == Some(5));
        if lapsed { "lapsed" } else { "executed" }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Drew {
    Judge(String),
    Voided,
    NoJudge,
    Armed,
}

pub fn drew(seen: &[Seen]) -> Option<Drew> {
    if let Some(judge) = seen.iter().find(|x| x.log.name == "Seated").and_then(|x| x.log.args.iter().find_map(|v| who(v).ok())) {
        return Some(Drew::Judge(judge));
    }
    let word = [("Closed", Drew::Voided), ("NoJudge", Drew::NoJudge), ("DrawArmed", Drew::Armed)];
    word.into_iter().find(|(name, _)| has(seen, name)).map(|(_, d)| d)
}

pub fn drew_live(now: &Live) -> Option<Drew> {
    match now.standing_seat() {
        _ if now.status.phase == 3 => Some(Drew::Voided),
        _ if now.status.no_judge => Some(Drew::NoJudge),
        Some(x) => Some(Drew::Judge(x.judge.clone())),
        None => now.status.pending_draw.then_some(Drew::Armed),
    }
}

pub struct Roster {
    pub members: Vec<String>,
    pub amanah_hashes: Vec<[u8; 32]>,
}

type Kept = Vec<((u64, [u8; 32]), (Vec<String>, Vec<[u8; 32]>))>;

static ROSTERS: std::sync::Mutex<Kept> = std::sync::Mutex::new(Vec::new());

pub fn roster(net: &Net, at: u64, l: &Live) -> Result<Roster, Why> {
    let key = (net.chain(), l.panel.hash);
    let held = || ROSTERS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, (members, amanah_hashes))) = held().iter().find(|(k, _)| *k == key) {
        return Ok(Roster { members: members.clone(), amanah_hashes: amanah_hashes.clone() });
    }
    let wanted = l.panel.hash;
    let e = OnBook { net, at }.of_hash(&l.panel.root, &hex_of(&wanted)).map_err(|f| why(&f.name(), f.detail()))?.ok_or_else(|| why("E_POOL_PANEL_HASH", "名册簿上找不到冻结的那一份名册"))?;
    let amanah_hashes = e.amanah_hashes.iter().map(|h| b32_of("约法", h).map_err(|f| why(&f.name(), f.detail()))).collect::<Result<Vec<_>, _>>()?;
    held().push((key, (e.members.clone(), amanah_hashes.clone())));
    Ok(Roster { members: e.members, amanah_hashes })
}

pub fn redraw(r: Roster) -> Act {
    Act::Redraw { members: r.members, amanah_hashes: r.amanah_hashes }
}

pub fn credited(l: &Live) -> (U256, U256) {
    let sum = |of: fn(&miknah_standard::chain::Seat) -> &U256| l.seats.iter().fold(U256::ZERO, |x, s| miknah_standard::ladder::plus(&x, of(s)));
    (sum(|s| &s.standby_credited), sum(|s| &s.ruling_credited))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claimed {
    Seated,
    Disputed,
    Ruled,
    Resigned,
    Lapsed,
    Closed,
}

pub fn claimed(l: &Live) -> Vec<(usize, u64, Claimed)> {
    let of = |i: usize| l.claims.iter().position(|c| c.seat == i as u64 + 1).map(|c| c as u64).or_else(|| {
        let s = &l.seats[i];
        l.claims.iter().position(|c| l.types.get(c.ctype as usize).is_some_and(|t| t.class_hash == s.terms_hash)).map(|c| c as u64)
    });
    let word = |s: u64| match s {
        0 => Claimed::Seated,
        1 => Claimed::Disputed,
        2 => Claimed::Ruled,
        3 => Claimed::Resigned,
        4 => Claimed::Lapsed,
        _ => Claimed::Closed,
    };
    (0..l.seats.len()).filter_map(|i| of(i).map(|c| (i, c, word(l.seats[i].state)))).collect()
}

pub fn paid_to(seen: &[Seen]) -> Vec<(String, U256)> {
    let of = |x: &Seen| Some((who(x.log.args.first()?).ok()?, amount(x.log.args.get(2)?).ok()?));
    seen.iter().filter(|x| x.log.name == "Swept").filter_map(of).collect()
}
