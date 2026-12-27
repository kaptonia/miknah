use miknah_store::fault::Fault as StoreFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Label,
    Address(String),
    Pointer(String),
    Chain(u64),
    Exists(String),
    Missing(String),
    Kind(String),
    Store { name: &'static str, detail: String },
}

pub type R<T> = Result<T, Fault>;

impl Fault {
    pub const NAMES: [&'static str; 7] = ["E_CANDS_LABEL", "E_CANDS_ADDRESS", "E_CANDS_POINTER", "E_CANDS_CHAIN", "E_CANDS_EXISTS", "E_CANDS_MISSING", "E_CANDS_KIND"];

    pub fn name(&self) -> &'static str {
        match self {
            Fault::Label => Fault::NAMES[0],
            Fault::Address(_) => Fault::NAMES[1],
            Fault::Pointer(_) => Fault::NAMES[2],
            Fault::Chain(_) => Fault::NAMES[3],
            Fault::Exists(_) => Fault::NAMES[4],
            Fault::Missing(_) => Fault::NAMES[5],
            Fault::Kind(_) => Fault::NAMES[6],
            Fault::Store { name, .. } => name,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Label => String::new(),
            Fault::Address(a) | Fault::Pointer(a) | Fault::Exists(a) | Fault::Missing(a) | Fault::Kind(a) => a.clone(),
            Fault::Chain(c) => c.to_string(),
            Fault::Store { detail, .. } => detail.clone(),
        }
    }
}

impl From<StoreFault> for Fault {
    fn from(e: StoreFault) -> Fault {
        Fault::Store { name: e.name(), detail: e.detail() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Absent {
    Unreachable(String),
    NoDocument,
    Malformed(String),
    Unverified(String),
    Retired,
    Succeeded { to: String, block: u64 },
}

impl Absent {
    pub const NAMES: [&'static str; 6] = ["E_CANDS_UNREACHABLE", "E_CANDS_NO_DOCUMENT", "E_CANDS_MALFORMED", "E_CANDS_UNVERIFIED", "E_CANDS_RETIRED", "E_CANDS_SUCCEEDED"];

    pub fn name(&self) -> &'static str {
        match self {
            Absent::Unreachable(_) => Absent::NAMES[0],
            Absent::NoDocument => Absent::NAMES[1],
            Absent::Malformed(_) => Absent::NAMES[2],
            Absent::Unverified(_) => Absent::NAMES[3],
            Absent::Retired => Absent::NAMES[4],
            Absent::Succeeded { .. } => Absent::NAMES[5],
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Absent::Unreachable(e) | Absent::Malformed(e) | Absent::Unverified(e) => e.clone(),
            Absent::NoDocument | Absent::Retired => String::new(),
            Absent::Succeeded { to, block } => format!("{to} {block}"),
        }
    }

    pub fn unread(&self) -> bool {
        matches!(self, Absent::Unreachable(_))
    }
}

impl From<miknah_chain::Fault> for Absent {
    fn from(f: miknah_chain::Fault) -> Absent {
        Absent::Unreachable(format!("{}:{}", f.name(), f.detail()))
    }
}

impl From<miknah_scan::fault::Fault> for Absent {
    fn from(f: miknah_scan::fault::Fault) -> Absent {
        Absent::Unreachable(format!("{}:{}", f.name(), f.detail()))
    }
}
