use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use miknah_casepost::host::{Fact, Known, Said, Shelf, Store, Want, UNREAD};
use miknah_casepost::letter::Case;
use miknah_casepost::member::{Members, Reading, SeatRead, SEATED};
use miknah_claims::{host::Kept, outbox};
use miknah_standard::chain::{Asked, Live};
use miknah_standard::order::hex_of;
use miknah_store::vault::Seat;
use miknah_terms::derive::Party;

use crate::book;
use crate::fault::{Fault, R};
use crate::home::Ctx;

pub const E_NO_CASE: &str = "E_MSG_NO_CASE";

const HEAD: &str = "facts-";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub chain: u64,
    pub venue: String,
    pub case_id: String,
    pub title: String,
    pub parties: [String; 2],
    pub current: [String; 2],
    pub judge: String,
    pub judge_now: String,
    pub accepted: u64,
    pub judges: Vec<String>,
    pub draw: bool,
    pub over: bool,
    pub no_judge: bool,
    pub read: u64,
}

impl Facts {
    pub fn case(&self) -> Option<Case> {
        Case::new(self.chain, &self.venue, &self.case_id)
    }

    pub fn members(&self) -> Result<Members, Said> {
        let case = self.case().ok_or_else(|| (E_NO_CASE.to_string(), self.venue.clone()))?;
        let sat = match () {
            () => vec![self.judge_now.clone()],
        };
        let seats = sat.into_iter().filter(|j| !j.is_empty()).map(|judge| SeatRead { judge, state: SEATED, accepted: self.accepted }).collect();
        let current = self.parties.iter().cloned().zip(self.current.iter().cloned()).collect();
        Reading { case, roles: miknah_literals::literals::PARTY_ROLES.to_string(), parties: self.parties.to_vec(), seats, current }.members().map_err(miknah_casepost::host::said)
    }

    pub fn seat_of(&self, who: &str) -> &'static str {
        let is = |x: &String| x.eq_ignore_ascii_case(who);
        let party = |p: Party| [&self.parties, &self.current].iter().any(|v| is(&v[usize::from(p == Party::Paying)]));
        match () {
            _ if party(Party::Serving) => Party::Serving.name(),
            _ if party(Party::Paying) => Party::Paying.name(),
            _ if is(&self.judge) || is(&self.judge_now) || self.judges.iter().any(is) => super::JUDGE,
            _ => "",
        }
    }

    pub fn judge_accepted(&self) -> bool {
        self.members().is_ok_and(|m| m.judge_accepted())
    }

    pub fn stands(&self) -> bool {
        !self.judge_now.is_empty()
    }

    pub fn owner_is(&self, party: Party, keys: &[String]) -> bool {
        let i = usize::from(party == Party::Paying);
        [&self.parties[i], &self.current[i]].iter().any(|p| keys.iter().any(|k| k.eq_ignore_ascii_case(p)))
    }
}

fn name_of(chain: u64, venue: &str) -> String {
    let h = miknah_casepost::file::sha256(format!("{chain}|{}", venue.to_ascii_lowercase()).as_bytes());
    format!("{HEAD}{}", miknah_casepost::hexs::lower(&h[..16]))
}

type Held = BTreeMap<(String, String), Facts>;

static HELD: Mutex<Held> = Mutex::new(Held::new());
static KEYS: Mutex<BTreeMap<(String, u64), (String, u64)>> = Mutex::new(BTreeMap::new());

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn forget() {
    lock(&HELD).clear();
    lock(&KEYS).clear();
    lock(&WANTED).clear();
    lock(&FAILED).clear();
}

fn fields(f: &Facts) -> Vec<(String, String)> {
    let yes = |b: bool| if b { "1" } else { "0" }.to_string();
    vec![
        ("chain".into(), f.chain.to_string()),
        ("venue".into(), f.venue.clone()),
        ("case".into(), f.case_id.clone()),
        ("title".into(), f.title.clone()),
        ("parties".into(), f.parties.join(",")),
        ("current".into(), f.current.join(",")),
        ("judge".into(), f.judge.clone()),
        ("judgeNow".into(), f.judge_now.clone()),
        ("accepted".into(), f.accepted.to_string()),
        ("judges".into(), f.judges.join(",")),
        ("draw".into(), yes(f.draw)),
        ("over".into(), yes(f.over)),
        ("noJudge".into(), yes(f.no_judge)),
        ("read".into(), f.read.to_string()),
    ]
}

fn of_fields(all: &[(String, String)]) -> Option<Facts> {
    let f = |k: &str| all.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let two = |k: &str| {
        let v = f(k);
        let (a, b) = v.split_once(',')?;
        Some([a.to_string(), b.to_string()])
    };
    let list = |k: &str| f(k).split(',').filter(|x| !x.is_empty()).map(str::to_string).collect();
    let made = Facts { chain: f("chain").parse().ok()?, venue: f("venue"), case_id: f("case"), title: f("title"), parties: two("parties")?, current: two("current")?, judge: f("judge"), judge_now: f("judgeNow"), accepted: f("accepted").parse().unwrap_or(0), judges: list("judges"), draw: f("draw") == "1", over: f("over") == "1", no_judge: f("noJudge") == "1", read: f("read").parse().unwrap_or(0) };
    made.case().map(|_| made)
}

fn on_disk(data: &str, owner: &str, chain: u64, venue: &str) -> Option<Facts> {
    let kept = Kept { data, writer: "", now: 0 };
    let all = kept.fields(owner, Shelf::Post, &name_of(chain, venue)).ok().flatten()?;
    of_fields(&all).filter(|f| f.chain == chain && f.venue.eq_ignore_ascii_case(venue))
}

pub fn known(data: &str, owner: &str, chain: u64, venue: &str) -> Option<Facts> {
    let key = (owner.to_ascii_lowercase(), name_of(chain, venue));
    if let Some(f) = lock(&HELD).get(&key) {
        return Some(f.clone());
    }
    let f = on_disk(data, owner, chain, venue)?;
    lock(&HELD).entry(key).or_insert(f.clone());
    Some(f)
}

fn same_but_time(a: &Facts, b: &Facts) -> bool {
    Facts { read: 0, ..a.clone() } == Facts { read: 0, ..b.clone() }
}

fn keep(kept: &Kept<'_>, owner: &str, f: &Facts) {
    let was = known(kept.data, owner, f.chain, &f.venue);
    lock(&HELD).insert((owner.to_ascii_lowercase(), name_of(f.chain, &f.venue)), f.clone());
    if !was.is_some_and(|w| same_but_time(&w, f)) {
        let _ = kept.put(owner, Shelf::Post, &name_of(f.chain, &f.venue), &fields(f), &[]);
    }
}

pub fn stamp() -> u64 {
    miknah_casepost::observe::wall_ms()
}

fn of_live(chain: u64, venue: &str, case_id: &str, title: &str, parties: [String; 2], l: &Live, read: u64) -> Facts {
    let low = |x: &str| x.to_ascii_lowercase();
    let seated = outbox::seated(l).map(|s| s.judge).unwrap_or_default();
    let accepted = if seated.is_empty() { 0 } else { l.standing_seat().map_or(0, |s| s.accepted) };
    Facts {
        chain,
        venue: low(venue),
        case_id: low(case_id),
        title: title.to_string(),
        parties: parties.map(|p| low(&p)),
        current: [low(&l.serving), low(&l.paying)],
        judge: seated,
        judge_now: String::new(),
        accepted,
        judges: l.seats.iter().map(|s| low(&s.judge)).fold(Vec::new(), |mut v, j| {
            if !v.contains(&j) {
                v.push(j);
            }
            v
        }),
        draw: l.status.pending_draw,
        over: l.status.phase == 3,
        no_judge: l.status.no_judge,
        read,
    }
}

pub fn of_opening(c: &Ctx, o: &book::Opening, read: u64) -> R<Facts> {
    let d = &o.contract.deal;
    let mut f = of_live(o.contract.chain, &o.contract.instance, &hex_of(&d.id), &crate::contracts::title_of(&o.contract), [d.offer().serving_key.clone(), d.terms.paying_key.clone()], &o.live, read);
    if !f.judge.is_empty() {
        f.judge_now = Asked { net: &o.net, at: o.at }.current(&f.judge)?.to_ascii_lowercase();
    }
    keep(&Kept { data: &c.data, writer: &c.writer, now: c.now }, &c.who()?, &f);
    Ok(f)
}

pub fn unread(e: &Fault) -> Said {
    let settled = matches!(e.token(), book::E_CONTRACT_NONE | "E_A1_CODEHASH");
    if settled { (E_NO_CASE.to_string(), e.detail()) } else { (UNREAD.to_string(), format!("{}: {}", e.token(), e.detail())) }
}

pub fn read(c: &Ctx, chain: u64, venue: &str) -> Result<Facts, Said> {
    let at = stamp();
    book::open(c, chain, venue).and_then(|o| of_opening(c, &o, at)).map_err(|e| unread(&e))
}

pub fn note(c: &Ctx, chain: u64, venue: &str, l: &Live, read: u64) {
    let Ok(who) = c.who() else { return };
    let Some(was) = known(&c.data, &who, chain, venue) else { return };
    let now = of_live(chain, venue, &was.case_id, &was.title, was.parties.clone(), l, read);
    if now.read <= was.read {
        return;
    }
    let same = now.judge == was.judge;
    if same_but_time(&Facts { judge_now: was.judge_now.clone(), ..now.clone() }, &was) {
        lock(&HELD).insert((who.to_ascii_lowercase(), name_of(chain, venue)), Facts { read, ..was });
        return;
    }
    if same || now.judge.is_empty() {
        keep(&Kept { data: &c.data, writer: &c.writer, now: c.now }, &who, &Facts { judge_now: if now.judge.is_empty() { String::new() } else { was.judge_now }, ..now });
        ring();
        return;
    }
    if let Some(case) = was.case() {
        ask(&who, &Want::Case(case));
    }
}

pub fn key_now(c: &Ctx, chain: u64) -> Result<(String, u64), Said> {
    let at = stamp();
    let down = |e: Fault| (UNREAD.to_string(), format!("{}: {}", e.token(), e.detail()));
    let who = c.who().map_err(down)?;
    let net = c.net(chain).map_err(down)?;
    let height = miknah_chain::view::height(&net).map_err(|e| down(e.into()))?.0;
    let now = Asked { net: &net, at: height }.current(&who).map_err(|e| down(e.into()))?.to_ascii_lowercase();
    lock(&KEYS).insert((who, chain), (now.clone(), at));
    Ok((now, at))
}

static WANTED: Mutex<Vec<(String, Want)>> = Mutex::new(Vec::new());
static FAILED: Mutex<Vec<(String, Want, Said, u64)>> = Mutex::new(Vec::new());
static RUNG: AtomicBool = AtomicBool::new(false);
static TURN: Mutex<u64> = Mutex::new(0);
static BELL: Condvar = Condvar::new();

pub const AGAIN_MS: u64 = 12_000;

pub fn ask(owner: &str, want: &Want) {
    let mut w = lock(&WANTED);
    if w.iter().any(|(o, x)| o.eq_ignore_ascii_case(owner) && x == want) {
        return;
    }
    w.push((owner.to_ascii_lowercase(), want.clone()));
    drop(w);
    if !rests(owner, want) {
        ring();
    }
}

fn rests(owner: &str, want: &Want) -> bool {
    lock(&FAILED).iter().any(|(o, w, _, at)| o.eq_ignore_ascii_case(owner) && w == want && stamp().saturating_sub(*at) < AGAIN_MS)
}

pub fn wanted() -> Vec<(String, Want)> {
    let all = std::mem::take(&mut *lock(&WANTED));
    let (later, now): (Vec<_>, Vec<_>) = all.into_iter().partition(|(o, w)| rests(o, w));
    lock(&WANTED).extend(later);
    now
}

fn overdue() -> bool {
    let all = lock(&WANTED).clone();
    all.iter().any(|(o, w)| !rests(o, w))
}

pub fn ring() {
    RUNG.store(true, Ordering::SeqCst);
    *lock(&TURN) += 1;
    BELL.notify_all();
}

pub fn rung(within: Duration) -> bool {
    if RUNG.swap(false, Ordering::SeqCst) {
        return true;
    }
    let g = lock(&TURN);
    drop(BELL.wait_timeout(g, within).unwrap_or_else(|e| e.into_inner()));
    RUNG.swap(false, Ordering::SeqCst) || overdue()
}

pub fn failed(owner: &str, want: &Want, said: Said) {
    let mut all = lock(&FAILED);
    all.retain(|(o, w, ..)| !(o.eq_ignore_ascii_case(owner) && w == want));
    all.push((owner.to_ascii_lowercase(), want.clone(), said, stamp()));
}

pub fn answered(owner: &str, want: &Want) {
    lock(&FAILED).retain(|(o, w, ..)| !(o.eq_ignore_ascii_case(owner) && w == want));
}

fn no_since(owner: &str, want: &Want, since: u64) -> Option<Said> {
    let (said, at) = lock(&FAILED).iter().find(|(o, w, _, at)| o.eq_ignore_ascii_case(owner) && w == want && *at >= since).map(|(_, _, s, at)| (s.clone(), *at))?;
    if stamp().saturating_sub(at) >= AGAIN_MS {
        return None;
    }
    Some(said)
}

pub fn members(data: &str, owner: &str, case: &Case, since: u64, inline: Option<&dyn Fn() -> Result<Facts, Said>>) -> Known<Fact<Members>> {
    let have = known(data, owner, case.chain, &case.venue).filter(|f| f.read >= since);
    let got = match (have, inline) {
        (Some(f), _) => f,
        (None, Some(read)) => match read() {
            Ok(f) => f,
            Err(s) => return Known::No(s),
        },
        (None, None) => return no_since(owner, &Want::Case(case.clone()), since).map_or(Known::NotYet, Known::No),
    };
    if !got.case_id.eq_ignore_ascii_case(&case.case_id) {
        return Known::No((E_NO_CASE.to_string(), case.venue.clone()));
    }
    match got.members() {
        Ok(value) => Known::Is(Fact { value, block: 0, read: got.read }),
        Err(s) => Known::No(s),
    }
}

pub fn key(owner: &str, chain: u64, since: u64, inline: Option<&dyn Fn() -> Result<(String, u64), Said>>) -> Known<Fact<String>> {
    let have = lock(&KEYS).get(&(owner.to_ascii_lowercase(), chain)).cloned().filter(|(_, read)| *read >= since);
    let got = match (have, inline) {
        (Some(k), _) => k,
        (None, Some(read)) => match read() {
            Ok(k) => k,
            Err(s) => return Known::No(s),
        },
        (None, None) => return no_since(owner, &Want::Current(chain), since).map_or(Known::NotYet, Known::No),
    };
    Known::Is(Fact { value: got.0, block: 0, read: got.1 })
}

pub const fn party(seat: Seat) -> Party {
    match seat {
        Seat::Serving => Party::Serving,
        Seat::Paying => Party::Paying,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one() -> Facts {
        Facts { chain: 1, venue: "0x00000000000000000000000000000000000000aa".into(), case_id: format!("0x{:0>64}", "7"), title: "网站维护, 一年".into(), parties: ["0x00000000000000000000000000000000000000a1".into(), "0x00000000000000000000000000000000000000b1".into()], current: ["0x00000000000000000000000000000000000000a2".into(), "0x00000000000000000000000000000000000000b1".into()], judge: "0x00000000000000000000000000000000000000d1".into(), judge_now: "0x00000000000000000000000000000000000000d2".into(), accepted: 5, judges: vec!["0x00000000000000000000000000000000000000d0".into(), "0x00000000000000000000000000000000000000d1".into()], draw: false, over: false, no_judge: false, read: 9 }
    }

    #[test]
    fn what_a_letter_waits_for_is_read_at_once_and_what_failed_rests_before_it_is_read_again() {
        forget();
        let (me, want) = ("0x00000000000000000000000000000000000000a9", Want::Current(77));
        while rung(Duration::ZERO) {}
        ask(me, &want);
        assert!(rung(Duration::from_secs(5)), "victim: one whose answer stands at the station until the next full minute");
        assert_eq!(wanted().len(), 1);
        failed(me, &want, (UNREAD.to_string(), String::new()));
        for _ in 0..3 {
            ask(me, &want);
            assert!(!rung(Duration::from_millis(1)), "a chain that does not answer is not asked without a pause");
        }
        assert!(wanted().is_empty() && !overdue());
        answered(me, &want);
        assert!(rung(Duration::from_millis(1)) && wanted().len() == 1, "what was put off is asked again once its rest is over");
    }

    #[test]
    fn who_the_members_are_reads_back_as_kept_and_only_the_seat_in_office_is_the_judge() {
        let f = one();
        assert_eq!(of_fields(&fields(&f)), Some(f.clone()));
        let m = f.members().expect("a case");
        assert_eq!(m.judges.iter().map(|j| j.address.as_str()).collect::<Vec<_>>(), [f.judge_now.as_str()], "victim: two parties whose letters a judge who has left still reads");
        assert_eq!(m.parties.iter().map(|p| (p.address.as_str(), p.stands_for.as_str())).collect::<Vec<_>>(), [(f.current[0].as_str(), f.parties[0].as_str()), (f.parties[1].as_str(), f.parties[1].as_str())]);
        assert_eq!([&f.parties[0], &f.current[0], &f.parties[1], &f.judges[0]].map(|a| f.seat_of(a)), ["serving", "serving", "paying", "judge"]);
        let none = Facts { judge: String::new(), judge_now: String::new(), accepted: 0, draw: true, ..one() };
        assert!(none.members().expect("a case").judges.is_empty() && !none.stands() && !none.judge_accepted());
        assert!(f.judge_accepted() && !Facts { accepted: 0, ..one() }.judge_accepted(), "victim: one who hides a file while no judge has taken the case, so that nobody can ever say it was sent");
    }
}
