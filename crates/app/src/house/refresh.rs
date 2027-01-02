use miknah_cli::home::Ctx;
use miknah_cli::shared::Flags;
use miknah_literals::json::Out;
use miknah_vault::session::Session;

use crate::house::parts::Said;
use crate::house::queue::{Row, State};
use crate::house::shell::Seat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Unlock,
    Key,
    Switch,
    Endpoints,
    Landed,
    Period,
    Page,
}

impl Cause {
    pub const ALL: [Cause; 7] = [Cause::Unlock, Cause::Key, Cause::Switch, Cause::Endpoints, Cause::Landed, Cause::Period, Cause::Page];

    pub const fn name(self) -> &'static str {
        match self {
            Cause::Unlock => "unlock",
            Cause::Key => "key",
            Cause::Switch => "switch",
            Cause::Endpoints => "endpoints",
            Cause::Landed => "landed",
            Cause::Period => "period",
            Cause::Page => "page",
        }
    }
}

pub const SYNC_SAID_SECS: u64 = 3;
const KEPT: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub cause: Cause,
    pub read: usize,
    pub failed: Vec<(u64, String)>,
    pub rows: usize,
}

impl Seen {
    pub fn row(&self) -> Out {
        Out::O(vec![
            ("cause", Out::S(self.cause.name().to_string())),
            ("failed", Out::A(self.failed.iter().map(|(c, n)| Out::O(vec![("chain", Out::N(*c)), ("name", Out::S(n.clone()))])).collect())),
            ("read", Out::N(self.read as u64)),
            ("rows", Out::N(self.rows as u64)),
        ])
    }
}

pub fn note(all: &mut Vec<Seen>, s: Seen) {
    if all.len() == KEPT {
        all.remove(0);
    }
    all.push(s);
}

pub fn due(last: Option<u64>, now: u64, every: u64) -> bool {
    every > 0 && last.is_some_and(|t| now < t || now - t >= every)
}

#[derive(Clone, Debug)]
pub struct Head {
    pub chain: u64,
    pub got: Result<(u64, String), (String, String)>,
}

#[derive(Clone, Debug)]
pub struct Round {
    pub cause: Cause,
    pub me: String,
    pub heads: Vec<Head>,
    pub rows: Result<Vec<Row>, Said>,
    pub local: Option<crate::house::home::Local>,
    pub at: u64,
}

pub struct Plan {
    pub session: Session,
    pub data: String,
    pub me: String,
    pub seat: Seat,
    pub now: u64,
    pub chains: Vec<u64>,
    pub cause: Cause,
}

pub fn ctx_of(session: Session, data: &str, me: &str, seat: Seat, now: u64) -> Result<Ctx, Said> {
    let argv: Vec<String> = [("--data", data), ("--now", now.to_string().as_str()), ("--address", me)].iter().flat_map(|(k, v)| [k.to_string(), v.to_string()]).collect();
    let made = Flags::read(&argv).and_then(|f| Ctx::of(&f, seat.store()));
    made.map(|c| c.lent(session)).map_err(|m| Said::bad("E_V_ARG", m.said().zh.to_string()))
}

pub fn run(p: Plan) -> Round {
    let done = |heads: Vec<Head>, rows: Result<Vec<Row>, Said>, local| Round { cause: p.cause, me: p.me.clone(), heads, rows, local, at: crate::house::desk::wall_now() };
    let own = p.session.fork().map_err(|e| crate::house::said_of(&e)).and_then(|s| ctx_of(s, &p.data, &p.me, p.seat, p.now));
    let c = match own {
        Ok(c) => c,
        Err(s) => return done(Vec::new(), Err(s), None),
    };
    let kept = if p.me.is_empty() { Ok(Vec::new()) } else { crate::house::queue::kept(&c, &p.me) };
    let open = kept.as_ref().map(Vec::as_slice).unwrap_or(&[]).to_vec();
    let forks: Vec<(u64, Option<Session>)> = p.chains.iter().map(|chain| (*chain, p.session.fork().ok())).collect();
    let legs: Vec<(Head, Vec<Row>)> = std::thread::scope(|s| {
        let runs: Vec<_> = forks.into_iter().map(|(chain, session)| (chain, s.spawn({
            let (p, open) = (&p, &open);
            move || leg(p, session, chain, open)
        }))).collect();
        runs.into_iter().map(|(chain, r)| r.join().unwrap_or_else(|_| (Head { chain, got: Err(("E_CHAIN_UNREAD".into(), "这条链的读取中断了".into())) }, Vec::new()))).collect()
    });
    let (heads, told): (Vec<Head>, Vec<Vec<Row>>) = legs.into_iter().unzip();
    let told: Vec<Row> = told.into_iter().flatten().collect();
    let now = if open.is_empty() { kept } else { crate::house::queue::kept(&c, &p.me) };
    let local = (!p.me.is_empty()).then(|| crate::house::home::Local::read(&c)).flatten();
    done(heads, now.map(|rows| told_over(rows, &told)), local)
}

fn told_over(rows: Vec<Row>, told: &[Row]) -> Vec<Row> {
    let over = |r: Row| if matches!(r.state, State::Waiting | State::Lost) { told.iter().find(|t| t.tx == r.tx).cloned().unwrap_or(r) } else { r };
    rows.into_iter().map(over).filter(|r| r.state.listed()).collect()
}

fn leg(p: &Plan, session: Option<Session>, chain: u64, open: &[Row]) -> (Head, Vec<Row>) {
    let refused = |name: &str, why: String| (Head { chain, got: Err((name.to_string(), why)) }, Vec::new());
    let Some(session) = session else { return refused("E_VAULT_LOCKED", String::new()) };
    let c = match ctx_of(session, &p.data, &p.me, p.seat, p.now) {
        Ok(c) => c,
        Err(s) => return refused(&s.name, s.detail),
    };
    let net = match c.net(chain) {
        Ok(n) => n,
        Err(f) => return refused(f.token(), f.detail()),
    };
    let got = miknah_chain::view::height(&net).map(|(block, r)| (block, r.agreement.word().to_string())).map_err(|f| (f.name().to_string(), f.detail()));
    if got.is_err() {
        return (Head { chain, got }, Vec::new());
    }
    let mine: Vec<&Row> = open.iter().filter(|r| r.chain == chain && matches!(r.state, State::Waiting | State::Lost)).collect();
    let kept = if mine.is_empty() { Vec::new() } else { miknah_cli::send::receipts(&c, &p.me).unwrap_or_default() };
    let mut told = Vec::new();
    for r in mine {
        let Some(record) = kept.iter().find(|x| r.tx.trim_start_matches("0x") == x.id) else { continue };
        if let Ok(f) = miknah_cli::direct::fared(&c, &net, &p.me, record) {
            told.push(judged(r, f.word, f.block, f.unrecorded.is_some()));
        }
    }
    (Head { chain, got }, told)
}

fn judged(r: &Row, word: &str, block: Option<u64>, unrecorded: bool) -> Row {
    let state = match word {
        miknah_cli::send::INCLUDED if unrecorded => State::Unrecorded,
        miknah_cli::send::INCLUDED => State::Landed,
        miknah_cli::send::REVERTED => State::Reverted,
        miknah_cli::send::VOID => State::Voided,
        miknah_cli::send::LOST => State::Lost,
        _ => State::Waiting,
    };
    Row { state, block: block.or(r.block), judged: true, ..r.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_period_is_due_after_its_seconds_and_never_when_set_to_none() {
        assert!(!due(None, 100, 60) && !due(Some(100), 159, 60) && due(Some(100), 160, 60));
        assert!(!due(Some(0), u64::MAX, 0), "victim: one who set refresh to manual and whose window keeps asking");
        assert!(due(Some(200), 100, 60), "a clock set back does not stop it for good");
    }

    #[test]
    fn each_of_the_five_ends_of_a_sent_transaction_is_told_apart() {
        let r = Row { tx: "0x01".into(), what: "pay".into(), contract: None, period: None, title: None, to: String::new(), from: String::new(), nonce: Some(1), chain: 1, block: None, state: State::Waiting, judged: false, replaced: false };
        use miknah_cli::send as c;
        let of = |w: &str, un: bool| judged(&r, w, Some(5), un).state;
        assert_eq!([of(c::SUBMITTED, false), of(c::LOST, false), of(c::REVERTED, false), of(c::INCLUDED, true), of(c::INCLUDED, false)], [State::Waiting, State::Lost, State::Reverted, State::Unrecorded, State::Landed]);
    }

    #[test]
    fn what_ended_while_a_slow_chain_was_read_is_not_put_back_as_waiting() {
        let of = |tx: &str, state: State| Row { tx: tx.into(), what: "pay".into(), contract: None, period: None, title: None, to: String::new(), from: String::new(), nonce: Some(1), chain: 1, block: None, state, judged: false, replaced: false };
        let told = [of("0x01", State::Waiting), of("0x02", State::Unrecorded), of("0x03", State::Lost)];
        let now = told_over(vec![of("0x02", State::Waiting), of("0x03", State::Waiting), of("0x04", State::Waiting)], &told);
        assert_eq!(now.iter().map(|r| (r.tx.as_str(), r.state)).collect::<Vec<_>>(), [("0x02", State::Unrecorded), ("0x03", State::Lost), ("0x04", State::Waiting)], "victim: one told his payment is still on its way, after it landed");
        let landed = told_over(vec![of("0x01", State::Reverted)], &told);
        assert_eq!(landed[0].state, State::Reverted, "victim: one whose own list is newer than what was read before it");
    }

    #[test]
    fn the_rounds_kept_are_the_last_ones() {
        let mut all = Vec::new();
        for i in 0..KEPT + 2 {
            note(&mut all, Seen { cause: Cause::Key, read: i, failed: Vec::new(), rows: 0 });
        }
        assert_eq!((all.len(), all[0].read), (KEPT, 2));
        let mut names: Vec<&str> = Cause::ALL.iter().map(|c| c.name()).collect();
        names.dedup();
        assert_eq!(names.len(), Cause::ALL.len());
    }
}
