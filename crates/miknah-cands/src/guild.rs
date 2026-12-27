use miknah_roster::adapter::{self, CovenantReading, Logs, Refusal};
use miknah_roster::book::Engaged;
use miknah_scan::panel::OnBook;

use crate::fault::Absent;
use crate::judge::{self, Attempt};
use crate::quote;
use crate::registry::{self, Read};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub listed: String,
    pub current: String,
    pub attempts: Vec<Attempt>,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Covenant {
    pub version: Option<u64>,
    pub sha256: String,
    pub text: Result<String, String>,
}

#[derive(Clone, Debug)]
pub struct GuildView {
    pub pointer: String,
    pub address: String,
    pub published: Option<u64>,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub beyond: Vec<(String, String)>,
    pub members: Vec<Member>,
    pub covenant: Option<Covenant>,
    pub quotes: Vec<quote::Row>,
    pub panel: Option<Engaged>,
}

impl GuildView {
    pub fn amanah(&self) -> &str {
        self.covenant.as_ref().map_or("", |c| c.sha256.as_str())
    }

    pub fn laned(&self) -> bool {
        let word = self.amanah();
        !word.is_empty() && self.panel.as_ref().is_some_and(|p| !p.members.is_empty() && p.amanah_hashes.iter().all(|w| w.eq_ignore_ascii_case(word)))
    }

    pub fn unpaced(&self) -> bool {
        self.quotes.iter().any(quote::Row::usable) && !self.quotes.iter().any(|q| q.paced)
    }
}

fn absent_of(r: &Refusal) -> Absent {
    match r {
        Refusal::Retired => Absent::Retired,
        Refusal::NoDocument => Absent::NoDocument,
        Refusal::Decode(_) | Refusal::UnknownKind(_) => Absent::Malformed(r.name().to_string()),
        Refusal::GuildMismatch | Refusal::ChainMismatch => Absent::Unverified(r.name().to_string()),
    }
}

pub fn open(w: &Read<'_>, logs: &Logs, addr: &str) -> Result<GuildView, Absent> {
    crate::mark::mark(crate::mark::FEATURE);
    let chain = w.net.chain();
    let g = adapter::guild_of(logs, chain, &addr.to_ascii_lowercase()).map_err(|r| absent_of(&r))?;
    let covenant = match &g.covenant {
        CovenantReading::Covenant(c) => Some(Covenant { version: Some(c.version), sha256: c.sha256.to_ascii_lowercase(), text: Ok(c.covenant.text_md.clone()) }),
        CovenantReading::Stop(why) => Some(Covenant { version: None, sha256: String::new(), text: Err((*why).to_string()) }),
        CovenantReading::None => None,
    };
    let face = g.current_covenant();
    let panel = if covenant.is_some() { (OnBook { net: w.net, at: w.at }).standing(&g.guild, w.now)? } else { None };
    let card = match &g.card {
        adapter::CardReading::Card { document, .. } => Some(document.as_ref()),
        _ => None,
    };
    Ok(GuildView {
        pointer: crate::table::pointer_of(chain, &g.guild),
        address: g.guild.clone(),
        published: face.and_then(|c| registry::stamp(w.net, c.block_number)),
        name: card.and_then(|c| c.name.clone()),
        home: card.and_then(|c| c.home.clone()),
        note_md: card.and_then(|c| c.note_md.clone()),
        beyond: judge::beyond(&g.roster.raw, &g.roster.unknown_fields),
        members: g.judges.iter().map(|row| member(logs, row)).collect(),
        quotes: quote::rows(face.and_then(|c| c.quotes.as_ref()), chain, w.net.block_ms()),
        covenant,
        panel,
    })
}

fn member(logs: &Logs, row: &adapter::Row) -> Member {
    let doc = match adapter::judge_of(logs, &row.walk.final_addr) {
        adapter::JudgeReading::Judge { document, .. } => Some(document),
        _ => None,
    };
    Member {
        listed: row.listed.clone(),
        current: row.walk.final_addr.clone(),
        attempts: judge::attempts_of(&row.walk),
        name: doc.as_ref().and_then(|d| d.name.clone()),
        home: doc.as_ref().and_then(|d| d.home.clone()),
        note_md: doc.as_ref().and_then(|d| d.note_md.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(word: &str, members: usize) -> Engaged {
        let of = |s: &str| (0..members).map(|_| s.to_string()).collect::<Vec<_>>();
        Engaged { index: 0, members: of("0x01"), amanah_hashes: of(word), roster_hash: String::new(), expires: 9, router: String::new() }
    }

    fn view(covenant: Option<&str>, panel: Option<Engaged>) -> GuildView {
        let covenant = covenant.map(|w| Covenant { version: Some(1), sha256: w.into(), text: Ok("rules".into()) });
        GuildView { pointer: String::new(), address: String::new(), published: None, name: None, home: None, note_md: None, beyond: vec![], members: vec![], covenant, quotes: vec![], panel }
    }

    #[test]
    fn a_guild_can_be_drawn_from_only_while_a_panel_stands_under_the_covenant_it_offers() {
        assert!(view(Some("0xaa"), Some(panel("0xAA", 3))).laned());
        for (why, v) in [("no panel in force", view(Some("0xaa"), None)), ("the panel was set under an earlier covenant", view(Some("0xbb"), Some(panel("0xaa", 3)))), ("nobody on it", view(Some("0xaa"), Some(panel("0xaa", 0)))), ("no covenant of its own", view(None, None))] {
            assert!(!v.laned(), "victim: one who signs an offer naming a guild and can never have it activated: {why}");
        }
    }
}
