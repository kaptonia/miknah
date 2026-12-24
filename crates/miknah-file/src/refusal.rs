use miknah_amend::token::Fault as AmendFault;
use miknah_link::token::Fault as LinkFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Class(usize),
    Annex(usize, String),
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
    Exists(String),
    Unwritten(String),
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
            Refusal::Unwritten(_) => "E_APP_WRITE",
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Refusal::Unreadable(s) | Refusal::Mismatch(s) | Refusal::Exists(s) | Refusal::Unwritten(s) => s.clone(),
            Refusal::TooLarge { bytes, cap } => format!("{bytes} > {cap}"),
            Refusal::Instead(kind) => kind.to_string(),
            Refusal::Link { place: Some(Place::Class(i)), .. } => format!("class {i}"),
            Refusal::Link { place: Some(Place::Annex(i, name)), .. } => format!("annex {i} {name}"),
            Refusal::Link { fault, .. } => fault.inner.as_ref().map_or(String::new(), |f| f.token.name().to_string()),
            Refusal::Amendment(fault) => fault.inner.as_ref().map_or(String::new(), |f| f.token.name().to_string()),
            _ => String::new(),
        }
    }
}

impl From<LinkFault> for Refusal {
    fn from(fault: LinkFault) -> Refusal {
        Refusal::Link { fault, place: None }
    }
}
