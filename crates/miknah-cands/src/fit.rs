use miknah_roster::pool::pool_of;
use miknah_terms::quote::Quote;
use miknah_terms::u256::U256;

use crate::fault::Absent;
use crate::state::{standing, Got, State};
use crate::view::Detail;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    CovenantMoved,
    QuoteMoved,
    QuoteWithdrawn,
    QuoteNone,
    JudgeParty,
    OverCap,
    NoMember,
    NoDocument,
    State(State),
}

impl Why {
    pub const fn word(self) -> &'static str {
        match self {
            Why::CovenantMoved => "covenantMoved",
            Why::QuoteMoved => "quoteMoved",
            Why::QuoteWithdrawn => "quoteWithdrawn",
            Why::QuoteNone => "quoteNone",
            Why::JudgeParty => "judgeParty",
            Why::OverCap => "overCap",
            Why::NoMember => "noMember",
            Why::NoDocument => "noDocument",
            Why::State(s) => s.word(),
        }
    }

    pub const OWN: [Why; 8] = [Why::CovenantMoved, Why::QuoteMoved, Why::QuoteWithdrawn, Why::QuoteNone, Why::JudgeParty, Why::OverCap, Why::NoMember, Why::NoDocument];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fit {
    Choosable,
    Not(Why),
    Unread(String),
}

impl Fit {
    pub const fn choosable(&self) -> Option<bool> {
        match self {
            Fit::Choosable => Some(true),
            Fit::Not(_) => Some(false),
            Fit::Unread(_) => None,
        }
    }

    pub const fn why(&self) -> Option<&'static str> {
        match self {
            Fit::Choosable => None,
            Fit::Not(w) => Some(w.word()),
            Fit::Unread(_) => Some(State::Unread.word()),
        }
    }
}

pub struct Terms<'a> {
    pub token: &'a str,
    pub fee: Option<U256>,
    pub parties: &'a [&'a str],
    pub signed: Option<(&'a str, &'a [u8])>,
}

fn over(q: &Quote, fee: Option<U256>) -> bool {
    q.direct() && !q.amount_cap.is_zero() && fee.is_some_and(|f| f.cmp_u(&q.amount_cap) == core::cmp::Ordering::Greater)
}

pub fn fit(got: &Got, t: &Terms<'_>) -> Fit {
    if let Some(why) = crate::state::unread(got) {
        return Fit::Unread(why);
    }
    let d = match got {
        Err(Absent::NoDocument) => return Fit::Not(Why::NoDocument),
        Err(_) => return Fit::Not(Why::State(standing(false, got))),
        Ok(d) => d,
    };
    let now = standing(false, got);
    let here = d.quote_in(t.token);
    let stopped = matches!(now, State::Selectable | State::NoQuote).then_some(()).is_none();
    let readable = !matches!(now, State::NoCovenant | State::Undecided | State::Failed | State::Malformed);
    if let Some((amanah, quote)) = t.signed.filter(|_| readable) {
        if !d.amanah().eq_ignore_ascii_case(amanah) {
            return Fit::Not(Why::CovenantMoved);
        }
        match here {
            None => return Fit::Not(Why::QuoteWithdrawn),
            Some(q) if miknah_galeed::hash::hex_encode(quote) != q.spelling => return Fit::Not(Why::QuoteMoved),
            Some(_) => {}
        }
    }
    if stopped {
        return Fit::Not(Why::State(now));
    }
    let Some(row) = here else { return Fit::Not(Why::QuoteNone) };
    let Ok(q) = &row.quote else { return Fit::Not(Why::QuoteNone) };
    let party = |a: &str| t.parties.iter().any(|p| p.eq_ignore_ascii_case(a));
    match d {
        Detail::Judge(j) if party(&j.listed) || party(&j.address) => return Fit::Not(Why::JudgeParty),
        Detail::Guild(_) if !row.paced => return Fit::Not(Why::State(State::WindowShort)),
        _ => {}
    }
    if over(q, t.fee) {
        return Fit::Not(Why::OverCap);
    }
    if let Detail::Guild(g) = d {
        let parties: Vec<String> = t.parties.iter().map(|p| p.to_string()).collect();
        let current = |a: &str| g.members.iter().find(|m| m.listed.eq_ignore_ascii_case(a)).map_or_else(|| a.to_ascii_lowercase(), |m| m.current.to_ascii_lowercase());
        if g.panel.as_ref().is_none_or(|p| pool_of(&p.members, &parties, &current).size == 0) {
            return Fit::Not(Why::NoMember);
        }
    }
    Fit::Choosable
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guild::{Covenant, GuildView};
    use crate::judge::{JudgeView, LedgerState, Undecided};
    use crate::quote::Row;
    use miknah_roster::book::Engaged;

    const J: &str = "0x00000000000000000000000000000000000000a1";
    const P: &str = "0x00000000000000000000000000000000000000b2";
    const TOKEN: &str = "0x0000000000000000000000000000000000000001";

    fn spelled(cap: u8, unit: u8) -> String {
        let mut b = vec![0u8; miknah_terms::quote::LEN];
        (b[31], b[2 * 32 + 31], b[10 * 32 + 31]) = (1, unit, cap);
        miknah_galeed::hash::hex_encode(&b)
    }

    fn row(spelling: &str, paced: bool) -> Row {
        Row { chain: 1, token: TOKEN.into(), spelling: spelling.into(), quote: crate::quote::decode(spelling, TOKEN), paced }
    }

    fn judge(spelling: &str) -> JudgeView {
        let ledger = LedgerState { in_lineage: true, amanah_found: true, amanah_discarded: false, guild_track: false, broken: false, undecided: None, unadded: vec![], unread: vec![] };
        JudgeView { listed: J.into(), address: J.into(), trail: vec![], attempts: vec![], published: None, name: None, home: None, note_md: None, beyond: vec![], amanah: "0xaa".into(), root: String::new(), basis: miknah_galeed::Value::Null, version: Some(1), text: None, accepting: true, ledger: Ok(ledger), quotes: vec![row(spelling, true)], records: Ok(vec![]) }
    }

    fn guild(paced: bool, members: &[&str]) -> Got {
        let members: Vec<String> = members.iter().map(|m| m.to_string()).collect();
        let panel = Engaged { index: 0, amanah_hashes: members.iter().map(|_| "0xaa".to_string()).collect(), members, roster_hash: String::new(), expires: 9, router: String::new() };
        let covenant = Some(Covenant { version: Some(1), sha256: "0xaa".into(), text: Ok("rules".into()) });
        let quotes = vec![row(&spelled(0, 0), paced), Row { token: "0x02".into(), ..row(&spelled(0, 0), true) }];
        Ok(Detail::Guild(Box::new(GuildView { pointer: String::new(), address: "0xc3".into(), published: None, name: None, home: None, note_md: None, beyond: vec![], members: vec![], covenant, quotes, panel: Some(panel) })))
    }

    fn asks(got: &Got, fee: u64, parties: &[&str], signed: Option<(&str, &str)>) -> Fit {
        let bytes = signed.map(|(_, q)| miknah_galeed::hexform::decode_digits(&q.as_bytes()[2..]).expect("hex"));
        fit(got, &Terms { token: TOKEN, fee: Some(U256::from_u64(fee)), parties, signed: signed.map(|(a, _)| a).zip(bytes.as_deref()) })
    }

    #[test]
    fn every_reason_not_to_choose_is_told_apart_and_a_read_that_failed_is_not_one_of_them() {
        let q = spelled(0, 0);
        let ok = |j: JudgeView| -> Got { Ok(Detail::Judge(Box::new(j))) };
        let j = ok(judge(&q));
        assert_eq!(asks(&j, 9, &[P], None), Fit::Choosable);
        assert_eq!(asks(&j, 9, &[P], Some(("0xAA", &q))), Fit::Choosable);
        assert_eq!(asks(&j, 9, &[P], Some(("0xbb", &q))), Fit::Not(Why::CovenantMoved));
        assert_eq!(asks(&j, 9, &[P], Some(("0xaa", &spelled(1, 0)))), Fit::Not(Why::QuoteMoved), "victim: one who pays a fee nobody showed him");
        assert_eq!(asks(&ok(JudgeView { quotes: vec![], ..judge(&q) }), 9, &[P], Some(("0xaa", &q))), Fit::Not(Why::QuoteWithdrawn));
        assert_eq!(asks(&ok(JudgeView { quotes: vec![Row { token: "0x02".into(), ..row(&q, true) }], ..judge(&q) }), 9, &[P], None), Fit::Not(Why::QuoteNone));
        assert_eq!(asks(&j, 9, &[&J.to_uppercase().replace("0X", "0x")], None), Fit::Not(Why::JudgeParty));
        assert_eq!((asks(&ok(judge(&spelled(8, 0))), 9, &[P], None), asks(&ok(judge(&spelled(9, 0))), 9, &[P], None)), (Fit::Not(Why::OverCap), Fit::Choosable));
        assert_eq!(asks(&ok(judge(&spelled(8, 1))), 9, &[P], None), Fit::Choosable, "priced in another unit, the cap is settled at activation");
        assert_eq!(asks(&guild(false, &[J]), 9, &[P], None), Fit::Not(Why::State(State::WindowShort)), "the window of the coin at hand, not of another");
        assert_eq!((asks(&guild(true, &[P]), 9, &[P], None), asks(&guild(true, &[P, J]), 9, &[P], None)), (Fit::Not(Why::NoMember), Fit::Choosable));
        assert_eq!(asks(&Err(Absent::Retired), 9, &[P], None), Fit::Not(Why::State(State::Closed)));
        let unread = asks(&Err(Absent::Unreachable("E_CHAIN_TRANSPORT:x".into())), 9, &[P], None);
        assert_eq!((unread.choosable(), unread.why()), (None, Some("unread")), "victim: one told a judge cannot be chosen when his own node was down");
        assert_eq!(asks(&ok(JudgeView { ledger: Err("E_CHAIN_UNREAD:x".into()), ..judge(&q) }), 9, &[P], None).choosable(), None);
        let led = |u: Undecided| {
            let l = LedgerState { amanah_found: false, undecided: Some(u), ..judge(&q).ledger.expect("a ledger") };
            asks(&ok(JudgeView { ledger: Ok(l), ..judge(&q) }), 9, &[P], Some(("0xaa", &q)))
        };
        assert_eq!(led(Undecided::Unread(vec![10, 8453])), Fit::Unread("unread:10,8453".into()), "victim: one who drops a judge because a node of another chain was down");
        assert_eq!([led(Undecided::Unadded(vec![5])), led(Undecided::Unproved(2)), led(Undecided::Stopped(1))].map(|f| f.choosable()), [None; 3]);
        assert_eq!(led(Undecided::Absent), Fit::Not(Why::State(State::Undecided)), "the whole ledger was read and the covenant is not in it");
    }
}
