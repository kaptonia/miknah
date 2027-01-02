pub const V_SCHEMA: &str = "schema";
pub const V_FORM: &str = "form";
pub const V_SKIN: &str = "skin";
pub const V_I18N: &str = "i18n";
pub const V_DRIVE: &str = "drive";
pub const V_WINDOW: &str = "window";
pub const V_BUNDLE: &str = "bundle";
pub const OPEN: &str = "--open";

pub const ENV_LAUNCH: &str = "MIKNAH_LAUNCH";

pub const PAYOUT_PLACEHOLDER: &str = "0x…";

pub const WRITER: &str = crate::house::WRITER;

pub const PAGE_HOME: &str = "home";
pub const PAGE_CONTRACTS: &str = "contracts";
pub const PAGE_BOOK: &str = "book";
pub const PAGE_CANDS: &str = "cands";
pub const PAGE_PAPERS: &str = "offers";
pub const PAGE_DUES: &str = "dues";
pub const PAGE_QUEUE: &str = "queue";
pub const PAGE_ALERTS: &str = "alerts";
pub const PAGE_SETTINGS: &str = "settings";
pub const PAGE_WALLET: &str = "wallet";
pub const PAGE_EXPORT: &str = "export";

pub const ROUTE_WORDS: &str = "words";
pub const ROUTE_BACKUP: &str = "backup";
pub const ROUTE_KEYFILE: &str = "keyfile";

pub const PICK_NO_PANEL: &str = "无法打开文件选择框,可将文件拖入";

pub use miknah_store::seam::{trace_dir, trace_path};

pub fn door_machine() -> Option<std::path::PathBuf> {
    static KEPT: std::sync::Mutex<Option<(std::path::PathBuf, std::path::PathBuf)>> = std::sync::Mutex::new(None);
    let m = crate::home::machine_dir().ok()?;
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, real)) = kept.as_ref() {
        if *at == m {
            return Some(real.clone());
        }
    }
    let real = std::fs::canonicalize(&m).unwrap_or_else(|_| m.clone());
    *kept = Some((m, real.clone()));
    Some(real)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportWay {
    Words,
    KeyFile,
    PrivateKey,
}

impl ImportWay {
    pub const ALL: [ImportWay; 3] = [ImportWay::Words, ImportWay::KeyFile, ImportWay::PrivateKey];

    pub const fn name(self) -> &'static str {
        match self {
            ImportWay::Words => "words",
            ImportWay::KeyFile => "key-file",
            ImportWay::PrivateKey => "private-key",
        }
    }

    pub fn of(form: &crate::action::ImportForm) -> ImportWay {
        match form {
            crate::action::ImportForm::Words(_) => ImportWay::Words,
            crate::action::ImportForm::Keystore { .. } => ImportWay::KeyFile,
            crate::action::ImportForm::PrivateKey { .. } => ImportWay::PrivateKey,
        }
    }
}

pub const IMPORT_WAYS: &[ImportWay] = &[ImportWay::Words];

pub(crate) fn import_seat(form: &crate::action::ImportForm) -> Result<crate::roles::Role, crate::fault::Fault> {
    if IMPORT_WAYS.contains(&ImportWay::of(form)) {
        Ok(crate::roles::Role::Grantee)
    } else {
        Err(crate::fault::Fault::known(crate::fault::Known::PartyKey, String::new()))
    }
}

#[cfg(test)]
mod import_way_tests {
    use super::*;
    use crate::action::ImportForm;
    use crate::secret::Secret;

    fn form(w: ImportWay) -> ImportForm {
        match w {
            ImportWay::Words => ImportForm::Words(Secret::of("abandon")),
            ImportWay::KeyFile => ImportForm::Keystore { path: "/k.json".to_string(), password: Secret::of("pw") },
            ImportWay::PrivateKey => ImportForm::PrivateKey { key: Secret::of("00"), keyfile: None },
        }
    }

    #[test]
    fn the_ways_offered_for_import_are_exactly_the_ways_the_import_takes() {
        for w in ImportWay::ALL {
            assert_eq!(ImportWay::of(&form(w)), w);
            assert_eq!(import_seat(&form(w)).is_ok(), IMPORT_WAYS.contains(&w), "{w:?}: offered if and only if taken");
        }
        assert!(!IMPORT_WAYS.is_empty());
    }
}


pub fn laws() -> String {
    use miknah_literals::literals as l;
    [l::DOC_TERMS, l::DOC_LINK, l::DOC_AMENDMENT, l::DOC_DOSSIER].map(|d| d.trim_start_matches("miknah.")).join(" \u{b7} ")
}
