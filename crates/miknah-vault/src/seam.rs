pub const RULE_SHAPE: &str = "shape";
pub const RULE_MATCH: &str = "match";
pub const RULE_SAME: &str = "all-same";
pub const RULE_RUN: &str = "run";
pub const RULE_DATE: &str = "date-like";
pub const RULE_FILE_LEN: &str = "too-short";

pub const V_IMPORT: &str = "vault-import";

pub const GATE_OPEN: &str = "open";
pub const GATE_LOCKED: &str = "locked";
pub const GATE_DEAD: &str = "dead";

pub const WORDS: usize = 12;

pub const KEYFILE_PREFIX: &str = "miknah-key-";
pub const KEYFILE_EXT: &str = "json";

pub fn keyfile_name(address: &str) -> String {
    format!("{KEYFILE_PREFIX}{}.{KEYFILE_EXT}", address.trim_start_matches("0x").to_ascii_lowercase())
}

pub const V_NEW_KEY: &str = "vault-new-key";
pub const V_SWITCH: &str = "vault-switch";
pub const V_REMOVE: &str = "vault-remove";
pub const V_RESET: &str = "vault-reset";
pub const V_PHRASE: &str = "vault-phrase";
