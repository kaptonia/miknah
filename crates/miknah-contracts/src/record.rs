use miknah_galeed::Value;
use miknah_scan::scan::Moment;
use miknah_standard::chain::Live;
use miknah_standard::order::{amount, hex_of, who};
use miknah_standard::sol::{self, Ev};
use miknah_terms::derive::Party;
use miknah_terms::u256::U256;

use crate::mark::{mark, FEATURE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    pub claim: u64,
    pub outcome: u64,
    pub rung: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Name {
    Activated { in_force: bool },
    Released { no_judge: bool },
    Voided { declined: bool },
    Paid { periods: Vec<u64>, credited: bool },
    Registered(Vec<u64>),
    Filed(Vec<u64>),
    Contested(Vec<u64>),
    FollowedUp(Vec<u64>),
    ClaimsEnded(Vec<Ended>),
    OnceCredited,
    Noticed(Party),
    Evidence,
    NoJudge { left: bool },
    JudgeLeft { redraw: bool },
    InForce,
    Seated,
    SeatedAsNamed,
    SeatedForFiled,
    SeatedForClaims,
    DrawArmed { declined: bool },
    ByDeposit,
    NewJudge,
    Withdrawn,
    StandbySettled,
    TermStopped { no_judge: bool },
    Other,
}

impl Name {
    pub fn word(&self) -> &'static str {
        match self {
            Name::Activated { in_force: true } => "activatedInForce",
            Name::Activated { .. } => "activated",
            Name::Released { no_judge: false } => "released",
            Name::Released { .. } => "releasedNoJudge",
            Name::Voided { .. } => "voided",
            Name::Paid { .. } => "paid",
            Name::Registered(_) => "registered",
            Name::Filed(_) => "claimFiled",
            Name::Contested(_) => "claimContested",
            Name::FollowedUp(_) => "claimFollowedUp",
            Name::ClaimsEnded(_) => "claimEnded",
            Name::OnceCredited => "onceCredited",
            Name::Noticed(_) => "noticed",
            Name::Evidence => "evidence",
            Name::NoJudge { .. } => "noJudge",
            Name::JudgeLeft { .. } => "judgeLeft",
            Name::InForce => "inForce",
            Name::Seated | Name::SeatedAsNamed => "seated",
            Name::SeatedForFiled | Name::SeatedForClaims => "seatedForClaims",
            Name::DrawArmed { .. } => "drawArmed",
            Name::ByDeposit => "byDeposit",
            Name::NewJudge => "newJudge",
            Name::Withdrawn => "withdrawn",
            Name::StandbySettled => "standbySettled",
            Name::TermStopped { .. } => "termStopped",
            Name::Other => "other",
        }
    }
}

impl Name {
    fn kept(&self) -> Value {
        let (tag, nums): (&str, Vec<u64>) = match self {
            Name::Activated { in_force } => ("activated", vec![u64::from(*in_force)]),
            Name::Released { no_judge } => ("released", vec![u64::from(*no_judge)]),
            Name::Voided { declined } => ("voided", vec![u64::from(*declined)]),
            Name::Paid { periods, credited } => ("paid", [vec![u64::from(*credited)], periods.clone()].concat()),
            Name::Registered(v) => ("registered", v.clone()),
            Name::Filed(v) => ("filed", v.clone()),
            Name::Contested(v) => ("contested", v.clone()),
            Name::FollowedUp(v) => ("followedUp", v.clone()),
            Name::ClaimsEnded(v) => ("claimsEnded", v.iter().flat_map(|e| [e.claim, e.outcome, e.rung]).collect()),
            Name::OnceCredited => ("onceCredited", Vec::new()),
            Name::Noticed(p) => ("noticed", vec![p.number()]),
            Name::Evidence => ("evidence", Vec::new()),
            Name::NoJudge { left } => ("noJudge", vec![u64::from(*left)]),
            Name::JudgeLeft { redraw } => ("judgeLeft", vec![u64::from(*redraw)]),
            Name::InForce => ("inForce", Vec::new()),
            Name::Seated => ("seated", Vec::new()),
            Name::SeatedAsNamed => ("seatedAsNamed", Vec::new()),
            Name::SeatedForFiled => ("seatedForFiled", Vec::new()),
            Name::SeatedForClaims => ("seatedForClaims", Vec::new()),
            Name::DrawArmed { declined } => ("drawArmed", vec![u64::from(*declined)]),
            Name::ByDeposit => ("byDeposit", Vec::new()),
            Name::NewJudge => ("newJudge", Vec::new()),
            Name::Withdrawn => ("withdrawn", Vec::new()),
            Name::StandbySettled => ("standbySettled", Vec::new()),
            Name::TermStopped { no_judge } => ("termStopped", vec![u64::from(*no_judge)]),
            Name::Other => ("other", Vec::new()),
        };
        Value::Arr(std::iter::once(Value::Str(tag.to_string())).chain(nums.into_iter().map(Value::Int)).collect())
    }

    fn of_kept(v: &Value) -> Option<Name> {
        let (tag, nums) = v.as_arr()?.split_first()?;
        let nums: Vec<u64> = nums.iter().map(|n| if let Value::Int(n) = n { Some(*n) } else { None }).collect::<Option<_>>()?;
        let yes = || nums.first().map(|n| *n == 1);
        Some(match tag.as_str()? {
            "activated" => Name::Activated { in_force: yes()? },
            "released" => Name::Released { no_judge: yes()? },
            "voided" => Name::Voided { declined: yes()? },
            "paid" => Name::Paid { credited: yes()?, periods: nums[1..].to_vec() },
            "registered" => Name::Registered(nums),
            "filed" => Name::Filed(nums),
            "contested" => Name::Contested(nums),
            "followedUp" => Name::FollowedUp(nums),
            "claimsEnded" => Name::ClaimsEnded(nums.chunks_exact(3).map(|x| Ended { claim: x[0], outcome: x[1], rung: x[2] }).collect()),
            "onceCredited" => Name::OnceCredited,
            "noticed" => Name::Noticed(Party::ALL.into_iter().find(|p| Some(&p.number()) == nums.first())?),
            "evidence" => Name::Evidence,
            "noJudge" => Name::NoJudge { left: yes()? },
            "judgeLeft" => Name::JudgeLeft { redraw: yes()? },
            "inForce" => Name::InForce,
            "seated" => Name::Seated,
            "seatedAsNamed" => Name::SeatedAsNamed,
            "seatedForFiled" => Name::SeatedForFiled,
            "seatedForClaims" => Name::SeatedForClaims,
            "drawArmed" => Name::DrawArmed { declined: yes()? },
            "byDeposit" => Name::ByDeposit,
            "newJudge" => Name::NewJudge,
            "withdrawn" => Name::Withdrawn,
            "standbySettled" => Name::StandbySettled,
            "termStopped" => Name::TermStopped { no_judge: yes()? },
            "other" => Name::Other,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub tx: Option<String>,
    pub block: Option<u64>,
    pub at: Option<u64>,
    pub name: Name,
    pub also: Vec<Name>,
}

impl Line {
    pub fn kept(&self) -> Value {
        let mut m = vec![("also".to_string(), Value::Arr(self.also.iter().map(Name::kept).collect())), ("name".to_string(), self.name.kept())];
        m.extend(self.at.map(|t| ("at".to_string(), Value::Int(t))));
        m.extend(self.block.map(|b| ("block".to_string(), Value::Int(b))));
        m.extend(self.tx.as_ref().map(|t| ("tx".to_string(), Value::Str(t.clone()))));
        Value::Obj(m)
    }

    pub fn of_kept(v: &Value) -> Option<Line> {
        let int = |k: &str| if let Some(Value::Int(n)) = v.get(k) { Some(*n) } else { None };
        let also = v.get("also")?.as_arr()?.iter().map(Name::of_kept).collect::<Option<_>>()?;
        Some(Line { tx: v.get("tx").and_then(Value::as_str).map(str::to_string), block: int("block"), at: int("at"), name: Name::of_kept(v.get("name")?)?, also })
    }
}

macro_rules! kinds {
    ($($kind:ident = $ev:ident;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Kind { $($kind,)* }

        const RANK: &[(Kind, Ev)] = &[$((Kind::$kind, sol::$ev),)*];
    };
}

kinds! {
    Opened = OPENED;
    Closed = CLOSED;
    PeriodPaid = PERIOD_PAID;
    Registered = REGISTERED;
    ClaimFiled = CLAIM_FILED;
    ClaimContested = CLAIM_CONTESTED;
    ClaimFollowedUp = CLAIM_FOLLOWED_UP;
    ClaimEnded = CLAIM_ENDED;
    OnceCredited = ONCE_CREDITED;
    Noticed = NOTICED;
    Committed = COMMITTED;
    NoJudge = NO_JUDGE;
    JudgeLeft = JUDGE_LEFT;
    Activated = ACTIVATED;
    Seated = SEATED;
    DrawArmed = DRAW_ARMED;
    OverduePaid = OVERDUE_PAID;
    Swept = SWEPT;
    StandbySettled = STANDBY_SETTLED;
    TermStopped = TERM_STOPPED;
}

const BESIDE: [Ev; 7] = [sol::PRICED, sol::PANEL_FROZEN, sol::ANCHORED, sol::CONSENTED_EV, sol::PULLED_EV, sol::FUND_BOUND_EV, sol::ENGAGED];

const fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut i = 0;
    while a.len() == b.len() && i < a.len() && a[i] == b[i] {
        i += 1;
    }
    a.len() == b.len() && i == a.len()
}

const fn placed(name: &str) -> bool {
    let (mut i, mut hit) = (0, false);
    while i < RANK.len() {
        hit |= alike(RANK[i].1.name, name);
        i += 1;
    }
    i = 0;
    while i < BESIDE.len() {
        hit |= alike(BESIDE[i].name, name);
        i += 1;
    }
    hit
}

const _: () = {
    let mut i = 0;
    while i < sol::STANDARD_EVENTS.len() {
        assert!(placed(sol::STANDARD_EVENTS[i].name), "an event of the standard has no name in the records");
        i += 1;
    }
};

pub struct Told<'a> {
    pub kind: &'a str,
    pub small: Vec<u64>,
}

fn told(m: &Moment) -> Told<'_> {
    Told { kind: m.log.name, small: m.log.args.iter().map(|v| v.small().or_else(|_| v.boolean().map(u64::from)).unwrap_or(u64::MAX)).collect() }
}

fn name_of(kind: Kind, all: &[Told<'_>], for_claim: &dyn Fn(u64) -> bool) -> Name {
    let word = |k: Kind| RANK.iter().find(|(x, _)| *x == k).map_or("", |(_, e)| e.name);
    let of: Vec<&Told<'_>> = all.iter().filter(|t| t.kind == word(kind)).collect();
    let has = |k: Kind| all.iter().any(|t| t.kind == word(k));
    let signed = all.iter().any(|t| t.kind == sol::ANCHORED.name);
    let nth = |i: usize| of.iter().filter_map(|t| t.small.get(i).copied()).collect::<Vec<_>>();
    let one = |i: usize| of.first().and_then(|t| t.small.get(i).copied());
    match kind {
        Kind::Opened => Name::Activated { in_force: has(Kind::Activated) },
        Kind::Closed if one(0) == Some(2) => Name::Voided { declined: signed },
        Kind::Closed => Name::Released { no_judge: one(0) == Some(1) },
        Kind::PeriodPaid => Name::Paid { periods: nth(0), credited: of.iter().any(|t| t.small.get(3) == Some(&1)) },
        Kind::Registered => Name::Registered(nth(0)),
        Kind::ClaimFiled => Name::Filed(nth(0)),
        Kind::ClaimContested => Name::Contested(nth(0)),
        Kind::ClaimFollowedUp => Name::FollowedUp(nth(0)),
        Kind::ClaimEnded => Name::ClaimsEnded(of.iter().filter_map(|t| Some(Ended { claim: *t.small.first()?, outcome: *t.small.get(1)?, rung: *t.small.get(2)? })).collect()),
        Kind::OnceCredited => Name::OnceCredited,
        Kind::Noticed => Name::Noticed(if one(0) == Some(0) { Party::Serving } else { Party::Paying }),
        Kind::Committed => Name::Evidence,
        Kind::NoJudge => Name::NoJudge { left: has(Kind::JudgeLeft) },
        Kind::JudgeLeft => Name::JudgeLeft { redraw: has(Kind::DrawArmed) },
        Kind::Activated => Name::InForce,
        Kind::Seated if has(Kind::Opened) => Name::SeatedAsNamed,
        Kind::Seated if nth(2).iter().any(|n| !for_claim(*n)) => Name::Seated,
        Kind::Seated if has(Kind::ClaimFiled) => Name::SeatedForFiled,
        Kind::Seated => Name::SeatedForClaims,
        Kind::DrawArmed => Name::DrawArmed { declined: signed },
        Kind::OverduePaid => Name::ByDeposit,
        Kind::Swept => Name::Withdrawn,
        Kind::StandbySettled => Name::StandbySettled,
        Kind::TermStopped => Name::TermStopped { no_judge: one(2) == Some(2) },
    }
}

fn named(all: &[Told<'_>], for_claim: &dyn Fn(u64) -> bool) -> (Name, Vec<Name>) {
    let kinds: Vec<Kind> = RANK.iter().filter(|(_, e)| all.iter().any(|t| t.kind == e.name)).map(|(k, _)| *k).collect();
    let Some((top, rest)) = kinds.split_first() else { return (Name::Other, Vec::new()) };
    (name_of(*top, all, for_claim), rest.iter().map(|k| name_of(*k, all, for_claim)).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Records {
    pub lines: Vec<Line>,
    pub elsewhere: usize,
}

pub fn of(l: &Live, parties: &[String], events: &[Moment], at: impl Fn(u64) -> Option<u64>) -> Records {
    mark(FEATURE);
    let ours = |a: &str| parties.iter().any(|p| p.eq_ignore_ascii_case(a));
    let by = |m: &Moment| m.log.args.get(1).and_then(|v| who(v).ok());
    let foreign = |m: &Moment| m.log.name == "Committed" && !by(m).is_some_and(|a| ours(&a));
    let elsewhere = events.iter().filter(|m| foreign(m)).count();
    let for_claim = |n: u64| usize::try_from(n).ok().and_then(|n| l.seats.get(n)).is_some_and(|s| l.types.iter().any(|t| t.class_hash == s.terms_hash));
    let mut lines: Vec<Line> = Vec::new();
    let mut i = 0;
    let shown: Vec<&Moment> = events.iter().filter(|m| !foreign(m)).collect();
    while i < shown.len() {
        let tx = &shown[i].tx;
        let n = shown[i..].iter().take_while(|m| m.tx == *tx).count();
        let all: Vec<Told<'_>> = shown[i..i + n].iter().map(|m| told(m)).collect();
        let (name, also) = named(&all, &for_claim);
        lines.push(Line { tx: Some(tx.clone()), block: Some(shown[i].block), at: at(shown[i].block), name, also });
        i += n;
    }
    let taken: Vec<u64> = (0..l.seats.len() as u64).filter(|n| !for_claim(*n)).filter_map(|n| l.seats.get(n as usize)).map(|s| s.accepted).filter(|t| *t != 0).collect();
    for x in lines.iter_mut().filter(|x| x.name == Name::StandbySettled && x.also.is_empty() && x.at.is_some_and(|t| taken.contains(&t))) {
        (x.name, x.also) = (Name::NewJudge, vec![Name::StandbySettled]);
    }
    lines.extend(silent(&taken, &lines));
    lines.sort_by_key(|x| (x.at.unwrap_or(u64::MAX), x.block.unwrap_or(u64::MAX)));
    Records { lines, elsewhere }
}

fn silent(taken: &[u64], lines: &[Line]) -> Vec<Line> {
    let first = lines.iter().any(|x| matches!(x.name, Name::Activated { in_force: true } | Name::InForce) || x.also.contains(&Name::InForce));
    let seen = |t: u64| lines.iter().any(|x| x.at == Some(t) && matches!(x.name, Name::Seated | Name::SeatedAsNamed | Name::SeatedForClaims | Name::NewJudge | Name::InForce | Name::Activated { .. }));
    let quiet = taken.iter().filter(|t| first && !seen(**t));
    quiet.map(|t| Line { tx: None, block: None, at: Some(*t), name: Name::NewJudge, also: Vec::new() }).collect()
}

pub fn swept(events: &[Moment], tx: &str) -> Vec<(String, U256)> {
    let of = |m: &Moment| Some((who(m.log.args.first()?).ok()?, amount(m.log.args.get(2)?).ok()?));
    events.iter().filter(|m| m.tx == tx && m.log.name == "Swept").filter_map(of).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handed {
    pub manifest: String,
    pub by: Party,
    pub tx: String,
    pub block: u64,
}

pub fn handed(serving: &[String], paying: &[String], events: &[Moment]) -> Vec<Handed> {
    let has = |all: &[String], a: &str| all.iter().any(|p| p.eq_ignore_ascii_case(a));
    let of = |m: &Moment| {
        let from = who(m.log.args.get(1)?).ok()?;
        let by = if has(serving, &from) {
            Party::Serving
        } else if has(paying, &from) {
            Party::Paying
        } else {
            return None;
        };
        Some(Handed { manifest: hex_of(&m.log.args.get(2)?.word().ok()?), by, tx: m.tx.clone(), block: m.block })
    };
    events.iter().filter(|m| m.log.name == "Committed").filter_map(of).collect()
}

pub fn seated_at<'a>(judge: &str, events: &'a [Moment]) -> Option<&'a Moment> {
    events.iter().find(|m| m.log.name == "Seated" && m.log.args.first().and_then(|a| who(a).ok()).is_some_and(|a| a.eq_ignore_ascii_case(judge)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(kind: &'static str, small: &[u64]) -> Told<'static> {
        Told { kind, small: small.to_vec() }
    }

    fn named(all: &[Told<'_>]) -> (Name, Vec<Name>) {
        super::named(all, &|n| n > 0)
    }

    #[test]
    fn one_transaction_is_one_line_named_by_what_matters_most_in_it() {
        let (name, also) = named(&[t("PeriodPaid", &[3, 0, 0, 0]), t("Swept", &[]), t("PeriodPaid", &[4, 0, 0, 0])]);
        assert_eq!((name, also), (Name::Paid { periods: vec![3, 4], credited: false }, vec![Name::Withdrawn]));
        let (name, _) = named(&[t("Opened", &[]), t("Seated", &[]), t("Activated", &[9])]);
        assert_eq!(name, Name::Activated { in_force: true });
        let (name, also) = named(&[t("Anchored", &[]), t("JudgeLeft", &[]), t("DrawArmed", &[7, 0])]);
        assert_eq!((name, also), (Name::JudgeLeft { redraw: true }, vec![Name::DrawArmed { declined: true }]));
        assert_eq!(named(&[t("Closed", &[2, 0, 0, 0]), t("Anchored", &[])]).0, Name::Voided { declined: true }, "victim: one whose contract was voided and who reads that it was released");
        assert_eq!(named(&[t("JudgeLeft", &[]), t("NoJudge", &[]), t("TermStopped", &[1, 2, 2])]).0, Name::NoJudge { left: true });
        assert_eq!(named(&[t("Unheard", &[])]).0, Name::Other);
    }

    #[test]
    fn every_line_is_kept_and_read_back_as_it_was() {
        let ended = vec![Ended { claim: 0, outcome: 3, rung: 2 }, Ended { claim: 1, outcome: 1, rung: 0 }];
        let both = |f: fn(bool) -> Name| [f(true), f(false)];
        let mut all: Vec<Name> = [both(|x| Name::Activated { in_force: x }), both(|x| Name::Released { no_judge: x }), both(|x| Name::Voided { declined: x }), both(|x| Name::NoJudge { left: x }), both(|x| Name::JudgeLeft { redraw: x }), both(|x| Name::DrawArmed { declined: x }), both(|x| Name::TermStopped { no_judge: x }), both(|x| Name::Paid { periods: vec![3, 4], credited: x })].concat();
        all.extend([Name::Registered(vec![1]), Name::Filed(vec![0, 1]), Name::Contested(vec![0]), Name::FollowedUp(vec![1]), Name::ClaimsEnded(ended), Name::OnceCredited, Name::Noticed(Party::Serving), Name::Noticed(Party::Paying), Name::Evidence, Name::InForce, Name::Seated, Name::SeatedAsNamed, Name::SeatedForFiled, Name::SeatedForClaims, Name::ByDeposit, Name::NewJudge, Name::Withdrawn, Name::StandbySettled, Name::Other]);
        for (i, name) in all.iter().enumerate() {
            let l = Line { tx: (i % 2 == 0).then(|| "0x01".into()), block: Some(7), at: (i % 3 == 0).then_some(9), name: name.clone(), also: vec![Name::Withdrawn, name.clone()] };
            assert_eq!(Line::of_kept(&l.kept()), Some(l), "victim: one whose ended contract is told with another history the next day");
        }
    }

    #[test]
    fn a_seat_is_called_drawn_only_when_a_judge_was_drawn_and_a_term_that_stops_is_named() {
        let filed = [t("TermStopped", &[1, 2, 1]), t("ClaimFiled", &[0, 0, 1, 5]), t("Seated", &[u64::MAX, u64::MAX, 1])];
        assert_eq!(named(&filed), (Name::Filed(vec![0]), vec![Name::SeatedForFiled, Name::TermStopped { no_judge: false }]), "victim: one who sues under a judge he named and reads that a judge was drawn");
        assert_eq!(named(&[t("Opened", &[]), t("Seated", &[u64::MAX, u64::MAX, 0])]).1, [Name::SeatedAsNamed]);
        assert_eq!(named(&[t("Seated", &[u64::MAX, u64::MAX, 0]), t("StandbySettled", &[1, 2, 0]), t("Seated", &[u64::MAX, u64::MAX, 4])]).0, Name::Seated, "a draw that is accepted at once and opens the seats of the claims");
        assert_eq!(named(&[t("Seated", &[u64::MAX, u64::MAX, 3])]).0, Name::SeatedForClaims);
        assert_eq!(named(&[t("NoJudge", &[]), t("TermStopped", &[1, 2, 2])]).1, [Name::TermStopped { no_judge: true }]);
    }

    #[test]
    fn every_judge_who_took_the_seat_without_a_word_on_the_chain_has_his_line() {
        let line = |at: u64, name: Name| Line { tx: Some("0x1".into()), block: Some(at), at: Some(at), name, also: Vec::new() };
        let lines = [line(10, Name::Activated { in_force: true }), line(20, Name::Seated)];
        let got: Vec<(Option<u64>, Name)> = silent(&[10, 25, 40], &lines).into_iter().map(|x| (x.at, x.name)).collect();
        assert_eq!(got, [(Some(25), Name::NewJudge), (Some(40), Name::NewJudge)], "victim: one who looks up which judge sat when, after the next one took over");
        assert!(silent(&[25], &lines[1..]).is_empty(), "before the contract is in force the first acceptance is its start");
    }
}
