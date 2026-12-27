#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    NotAccepted,
    Resigned,
    NoRuling,
    Exhausted,
    FiledAlone,
}

impl Case {
    pub const ALL: [Case; 5] = [Case::NotAccepted, Case::Resigned, Case::NoRuling, Case::Exhausted, Case::FiledAlone];

    pub const fn word(self) -> &'static str {
        match self {
            Case::NotAccepted => "notAccepted",
            Case::Resigned => "resigned",
            Case::NoRuling => "noRuling",
            Case::Exhausted => "exhausted",
            Case::FiledAlone => "filedAlone",
        }
    }

    pub const fn outcome(self, guild: bool) -> Outcome {
        match self {
            Case::NotAccepted | Case::Resigned | Case::NoRuling if guild => Outcome::Redraw,
            Case::NotAccepted => Outcome::Void,
            Case::Resigned | Case::NoRuling | Case::Exhausted => Outcome::Stopped,
            Case::FiledAlone => Outcome::DefaultRung,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Redraw,
    Void,
    Stopped,
    DefaultRung,
}

impl Outcome {
    pub const fn word(self) -> &'static str {
        match self {
            Outcome::Redraw => "redraw",
            Outcome::Void => "void",
            Outcome::Stopped => "stopped",
            Outcome::DefaultRung => "defaultRung",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guild_draws_again_where_a_named_judge_leaves_the_contract_without_one() {
        let of = |guild: bool| Case::ALL.map(|c| c.outcome(guild).word());
        assert_eq!(of(false), ["void", "stopped", "stopped", "stopped", "defaultRung"]);
        assert_eq!(of(true), ["redraw", "redraw", "redraw", "stopped", "defaultRung"], "victim: one who believes a guild's contract ends when one judge leaves it");
    }
}
