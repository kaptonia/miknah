use miknah_store::fault::Fault as StoreFault;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Address(String),
    Store { name: &'static str, detail: String },
}

pub type R<T> = Result<T, Fault>;

impl Fault {
    pub fn name(&self) -> &'static str {
        match self {
            Fault::Address(_) => "E_VAULT_ADDRESS",
            Fault::Store { name, .. } => name,
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Address(s) => s.clone(),
            Fault::Store { detail, .. } => detail.clone(),
        }
    }

    pub const NAMES: [&'static str; 2] = ["E_VAULT_ADDRESS", "E_STORE_*"];
}

impl From<StoreFault> for Fault {
    fn from(e: StoreFault) -> Fault {
        Fault::Store { name: e.name(), detail: e.detail() }
    }
}
