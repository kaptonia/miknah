use miknah_literals::json::Out;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Pass,
    Mismatch,
    Unread,
}

impl State {
    pub const ALL: [State; 3] = [State::Pass, State::Mismatch, State::Unread];

    pub const fn word(self) -> &'static str {
        match self {
            State::Pass => "pass",
            State::Mismatch => "mismatch",
            State::Unread => "unread",
        }
    }
}

macro_rules! names {
    ($n:literal; $($at:ident => $word:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Name { $($at,)* }

        impl Name {
            pub const ALL: [Name; $n] = [$(Name::$at,)*];

            pub const fn word(self) -> &'static str {
                match self { $(Name::$at => $word,)* }
            }
        }
    };
}

names! { 21;
    Code => "code";
    RowTx => "row.tx";
    RowTime => "row.timestamp";
    RowKind => "row.kind";
    Offer => "consent.offer";
    Contract => "consent.contract";
    Link => "amendment.registered";
    LinkKeys => "amendment.keys";
    LinkSlots => "amendment.consent";
    Open => "amendment.open";
    Claim => "claim.filed";
    Outcome => "claim.outcome";
    Seat => "seat.seated";
    SeatPick => "seat.pick";
    SeatClaim => "seat.claim";
    Entry => "entry.anchored";
    EntryJudge => "entry.judge";
    EntryWord => "entry.amanah";
    Terminal => "terminal";
    Whole => "complete";
    Init => "init";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub item: Name,
    pub row: Option<u64>,
    pub kind: Option<String>,
    pub side: Option<&'static str>,
    pub state: State,
    pub read: String,
    pub why: Option<String>,
}

impl Item {
    pub fn judged(item: Name, same: bool, read: impl Into<String>) -> Item {
        Item { item, row: None, kind: None, side: None, state: if same { State::Pass } else { State::Mismatch }, read: read.into(), why: None }
    }

    pub fn unread(item: Name, read: impl Into<String>, why: impl Into<String>) -> Item {
        Item { item, row: None, kind: None, side: None, state: State::Unread, read: read.into(), why: Some(why.into()) }
    }

    pub fn at(self, row: u64) -> Item {
        Item { row: Some(row), ..self }
    }

    pub fn of(self, kind: &str) -> Item {
        Item { kind: Some(kind.to_string()), ..self }
    }

    pub fn by(self, side: &'static str) -> Item {
        Item { side: Some(side), ..self }
    }

    pub fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let mut m = vec![("item", s(self.item.word())), ("read", s(&self.read)), ("state", s(self.state.word()))];
        m.extend(self.row.map(|n| ("row", Out::N(n))));
        m.extend(self.kind.as_ref().map(|k| ("kind", s(k))));
        m.extend(self.side.map(|k| ("side", s(k))));
        m.extend(self.why.as_ref().map(|w| ("why", s(w))));
        Out::O(m)
    }
}

pub fn count(items: &[Item], s: State) -> usize {
    items.iter().filter(|x| x.state == s).count()
}

pub fn counts(items: &[Item]) -> Out {
    Out::O(State::ALL.map(|s| (s.word(), Out::N(count(items, s) as u64))).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_and_state_has_its_own_word_and_an_unread_one_says_why() {
        let mut words: Vec<&str> = Name::ALL.map(Name::word).to_vec();
        words.extend(State::ALL.map(State::word));
        words.sort_unstable();
        let n = words.len();
        words.dedup();
        assert_eq!((n, words.len()), (24, 24));
        let all = [Item::judged(Name::Code, true, "a"), Item::judged(Name::Terminal, false, "b"), Item::unread(Name::LinkKeys, "c", "no trace").at(2).by("paying")];
        assert_eq!(State::ALL.map(|s| count(&all, s)), [1, 1, 1]);
        let said = String::from_utf8(miknah_literals::json::write(&all[2].out())).unwrap();
        assert_eq!(said, r#"{"item":"amendment.keys","read":"c","row":2,"side":"paying","state":"unread","why":"no trace"}"#);
    }
}
