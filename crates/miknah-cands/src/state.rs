use crate::fault::Absent;
use crate::judge::Unread as Law;
use crate::quote::Row;
use crate::view::Detail;

macro_rules! words {
    ($($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum State { $($at,)* }

        impl State {
            pub const ALL: [State; 14] = [$(State::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(State::$at => $word,)* }
            }

            pub fn of_word(w: &str) -> Option<State> {
                State::ALL.into_iter().find(|s| s.word() == w)
            }
        }
    };
}

words! {
    Unread => "unread";
    Malformed => "malformed";
    Unreachable => "unreachable";
    Failed => "failed";
    Closed => "closed";
    HandedOn => "handedOn";
    Paused => "paused";
    NeedsResign => "needsResign";
    NoCovenant => "noCovenant";
    NoGuildLane => "noGuildLane";
    WindowShort => "windowShort";
    Undecided => "undecided";
    Selectable => "selectable";
    NoQuote => "noQuote";
}

pub type Got = Result<Detail, Absent>;

fn quoted(rows: &[Row]) -> State {
    if rows.iter().any(Row::usable) { State::Selectable } else { State::NoQuote }
}

pub fn unread(got: &Got) -> Option<String> {
    match got {
        Err(Absent::Unreachable(why)) => Some(why.clone()),
        Err(_) => None,
        Ok(d) => d.unread(),
    }
}

pub fn standing(flaw: bool, got: &Got) -> State {
    if flaw {
        return State::Malformed;
    }
    match got {
        Err(Absent::Malformed(_)) => State::Malformed,
        Err(Absent::Unreachable(_) | Absent::NoDocument) => State::Unreachable,
        Err(Absent::Unverified(_)) => State::Failed,
        Err(Absent::Retired) => State::Closed,
        Err(Absent::Succeeded { .. }) => State::HandedOn,
        Ok(Detail::Judge(j)) => match j.law() {
            Err(Law::Stranger | Law::Discarded) => State::Failed,
            _ if !j.accepting => State::Paused,
            Err(Law::GuildTrack) => State::NoCovenant,
            Err(Law::Undecided | Law::Broken | Law::Ledger(_)) => State::Undecided,
            Ok(()) => quoted(&j.quotes),
        },
        Ok(Detail::Guild(g)) => match &g.covenant {
            Some(c) if c.text.is_err() => State::Malformed,
            _ if !g.laned() => State::NoGuildLane,
            _ if g.unpaced() => State::WindowShort,
            _ => quoted(&g.quotes),
        },
    }
}

pub fn state(flaw: bool, got: &Got, resign: bool) -> State {
    let now = standing(flaw, got);
    let before = [State::Malformed, State::Unreachable, State::Failed, State::Closed, State::HandedOn, State::Paused];
    if resign && !before.contains(&now) { State::NeedsResign } else { now }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::{Covenant, GuildView};
    use crate::judge::{JudgeView, LedgerState, Undecided};
    use miknah_roster::book::Engaged;

    fn row(usable: bool, paced: bool) -> Row {
        let quote = if usable { crate::quote::decode(&miknah_galeed::hash::hex_encode(&[[0; 31].as_slice(), &[1], &[0; 13 * 32]].concat()), &format!("0x{:040x}", 1)) } else { Err("E_QUOTE_FORM".into()) };
        Row { chain: 1, token: "0x01".into(), spelling: String::new(), quote, paced }
    }

    fn judge(edit: impl FnOnce(&mut JudgeView)) -> Got {
        let ledger = LedgerState { in_lineage: true, amanah_found: true, amanah_discarded: false, guild_track: false, broken: false, undecided: None, unadded: vec![], unread: vec![] };
        let mut j = JudgeView { listed: String::new(), address: String::new(), trail: vec![], attempts: vec![], published: None, name: None, home: None, note_md: None, beyond: vec![], amanah: String::new(), root: String::new(), basis: miknah_galeed::Value::Null, version: Some(1), text: None, accepting: true, ledger: Ok(ledger), quotes: vec![row(true, true)], records: Ok(vec![]) };
        edit(&mut j);
        Ok(Detail::Judge(Box::new(j)))
    }

    fn led(edit: impl FnOnce(&mut LedgerState)) -> Got {
        judge(|j| edit(j.ledger.as_mut().expect("a ledger")))
    }

    fn guild(edit: impl FnOnce(&mut GuildView)) -> Got {
        let panel = Engaged { index: 0, members: vec!["0x01".into()], amanah_hashes: vec!["0xaa".into()], roster_hash: String::new(), expires: 9, router: String::new() };
        let mut g = GuildView { pointer: String::new(), address: String::new(), published: None, name: None, home: None, note_md: None, beyond: vec![], members: vec![], covenant: Some(Covenant { version: Some(1), sha256: "0xaa".into(), text: Ok("rules".into()) }), quotes: vec![row(true, true)], panel: Some(panel) };
        edit(&mut g);
        Ok(Detail::Guild(Box::new(g)))
    }

    #[test]
    fn each_of_the_fourteen_is_reached_and_a_failed_read_is_never_said_as_a_refusal() {
        let of = |g: Got| state(false, &g, false);
        let away = || Absent::Unreachable("E_CHAIN_TRANSPORT:x".into());
        assert_eq!(of(judge(|_| ())), State::Selectable);
        assert_eq!(of(guild(|_| ())), State::Selectable);
        assert_eq!(state(true, &judge(|_| ()), false), State::Malformed);
        assert_eq!(of(Err(Absent::Malformed("E_JUDGE".into()))), State::Malformed);
        assert_eq!(of(guild(|g| g.covenant.as_mut().expect("a covenant").text = Err("E".into()))), State::Malformed);
        assert_eq!((of(Err(away())), of(Err(Absent::NoDocument))), (State::Unreachable, State::Unreachable));
        assert_eq!((of(Err(Absent::Unverified("JUDGE_MISMATCH".into()))), of(led(|l| l.in_lineage = false))), (State::Failed, State::Failed));
        assert_eq!((of(Err(Absent::Retired)), of(Err(Absent::Succeeded { to: String::new(), block: 1 }))), (State::Closed, State::HandedOn));
        assert_eq!(of(judge(|j| j.accepting = false)), State::Paused);
        assert_eq!(of(led(|l| (l.amanah_found, l.guild_track) = (false, true))), State::NoCovenant);
        assert_eq!((of(guild(|g| g.panel = None)), of(guild(|g| g.covenant = None))), (State::NoGuildLane, State::NoGuildLane));
        assert_eq!(of(guild(|g| g.quotes = vec![row(true, false)])), State::WindowShort);
        assert_eq!(of(led(|l| l.undecided = Some(Undecided::Unproved(1)))), State::Undecided);
        assert_eq!((of(led(|l| l.broken = true)), of(judge(|j| j.ledger = Err("E_CHAIN_UNREAD:x".into())))), (State::Undecided, State::Undecided), "victim: one told a judge offers nothing when it was the judge's ledger that did not answer");
        assert_eq!((of(judge(|j| j.quotes.clear())), of(judge(|j| j.quotes = vec![row(false, false)]))), (State::NoQuote, State::NoQuote));
        assert_eq!(state(false, &judge(|_| ()), true), State::NeedsResign);
        assert_eq!(state(false, &Err(away()), true), State::Unreachable, "a read that failed says nothing about what changed");
        assert_eq!(State::ALL.map(State::word).iter().collect::<std::collections::BTreeSet<_>>().len(), 14);
        assert!(State::ALL.iter().all(|s| State::of_word(s.word()) == Some(*s)));
    }
}
