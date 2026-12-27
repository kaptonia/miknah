use std::path::{Path, PathBuf};

use miknah_amend::token::Fault as AmendFault;
use miknah_link::token::Fault as LinkFault;

#[derive(Clone, PartialEq, Eq)]
pub struct Theirs(String);

impl Theirs {
    pub fn of(words: impl Into<String>) -> Theirs {
        Theirs(words.into())
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Theirs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Theirs")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Class(usize),
    Annex(usize, Theirs),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    Own(PathBuf),
    Theirs { dir: PathBuf, name: Theirs },
}

impl Spot {
    pub fn at(&self) -> PathBuf {
        match self {
            Spot::Own(at) => at.clone(),
            Spot::Theirs { dir, name } => dir.join(name.text()),
        }
    }

    fn shown(&self) -> &Path {
        match self {
            Spot::Own(at) => at,
            Spot::Theirs { dir, .. } => dir,
        }
    }

    pub(crate) fn unwritten(&self, said: &str) -> Refusal {
        Refusal::Unwritten(self.clone(), said.replace(&self.at().display().to_string(), &self.shown().display().to_string()))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unreadable(String),
    NotRegular,
    TooLarge { bytes: u64, cap: u64 },
    NotOurs,
    Instead(&'static str),
    Newer,
    Link { fault: LinkFault, place: Option<Place> },
    Amendment(AmendFault),
    OtherStandard,
    ByFile,
    IsContract,
    Mismatch(String),
    Exists(Spot),
    Unwritten(Spot, String),
}

impl Refusal {
    pub fn token(&self) -> &'static str {
        match self {
            Refusal::Unreadable(_) => "E_UNREADABLE",
            Refusal::NotRegular => "E_FILE_NOT_REGULAR",
            Refusal::TooLarge { .. } => "E_FILE_TOO_LARGE",
            Refusal::NotOurs | Refusal::Instead(_) => "E_FILE_KIND",
            Refusal::Newer => "E_FILE_VERSION",
            Refusal::Link { fault, .. } => fault.token.name(),
            Refusal::Amendment(fault) => fault.token.name(),
            Refusal::OtherStandard => "E_FILE_STANDARD",
            Refusal::ByFile => "E_TEXT_PREFIX",
            Refusal::IsContract => "E_LINK_IS_CONTRACT",
            Refusal::Mismatch(_) => "E_DOCUMENTS_MISMATCH",
            Refusal::Exists(_) => "E_V_EXISTS",
            Refusal::Unwritten(..) => "E_APP_WRITE",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Refusal::Unreadable(s) | Refusal::Mismatch(s) | Refusal::Unwritten(_, s) => s.clone(),
            Refusal::Exists(spot) => spot.shown().display().to_string(),
            Refusal::TooLarge { bytes, cap } => format!("{bytes} > {cap}"),
            Refusal::Instead(kind) => kind.to_string(),
            Refusal::Link { place: Some(Place::Class(i)), .. } => format!("class {i}"),
            Refusal::Link { place: Some(Place::Annex(i, _)), .. } => format!("annex {i}"),
            Refusal::Link { fault, .. } => fault.inner.as_ref().map_or(String::new(), |f| f.token.name().to_string()),
            Refusal::Amendment(fault) => fault.inner.as_ref().map_or(String::new(), |f| f.token.name().to_string()),
            _ => String::new(),
        }
    }

    pub fn theirs(&self) -> Option<(&'static str, &Theirs)> {
        match self {
            Refusal::Link { place: Some(Place::Annex(_, name)), .. } => Some(("annexNames", name)),
            Refusal::Exists(Spot::Theirs { name, .. }) | Refusal::Unwritten(Spot::Theirs { name, .. }, _) => Some(("file", name)),
            _ => None,
        }
    }
}

impl From<LinkFault> for Refusal {
    fn from(fault: LinkFault) -> Refusal {
        Refusal::Link { fault, place: None }
    }
}
