#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    Form(String),
    Rebuild { want: String, got: String },
    Untraced(String),
    Upstream { token: String, detail: String },
}

impl Fault {
    pub fn name(&self) -> String {
        match self {
            Fault::Form(_) => "E_A3_FORM".into(),
            Fault::Rebuild { .. } => "E_A3_REBUILD".into(),
            Fault::Untraced(_) => "E_SCAN_UNTRACED".into(),
            Fault::Upstream { token, .. } => token.clone(),
        }
    }
    pub fn detail(&self) -> String {
        match self {
            Fault::Form(s) | Fault::Untraced(s) => s.clone(),
            Fault::Rebuild { want, got } => {
                format!("链上的合同编号是 {want},重建出来的条款算出的是 {got}")
            }
            Fault::Upstream { detail, .. } => detail.clone(),
        }
    }
}

impl From<miknah_chain::fault::Fault> for Fault {
    fn from(f: miknah_chain::fault::Fault) -> Fault {
        Fault::Upstream { token: f.name().to_string(), detail: f.detail() }
    }
}

impl From<miknah_standard::fault::Fault> for Fault {
    fn from(f: miknah_standard::fault::Fault) -> Fault {
        Fault::Upstream { token: f.name(), detail: f.detail() }
    }
}

pub type R<T> = Result<T, Fault>;
