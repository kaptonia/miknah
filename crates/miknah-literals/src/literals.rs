use crate::law;

pub const DOC_TERMS: &str = "miknah.terms/1";
pub const DOC_LINK: &str = "miknah.link/1";
pub const DOC_RECEIPT: &str = "miknah.receipt/1";
pub const DOC_PACK: &str = "miknah.pack/1";
pub const DOC_SETTLE: &str = "miknah.settle/1";
pub const DOC_RELEASE: &str = "miknah.release/1";
pub const DOC_AMENDMENT: &str = "miknah.amendment/1";
pub const DOC_ENVELOPE: &str = "miknah.envelope/1";
pub const DOC_DOSSIER: &str = "miknah.dossier/1";

pub const DOCUMENT_VERSIONS: [&str; 9] =
    [DOC_TERMS, DOC_LINK, DOC_RECEIPT, DOC_PACK, DOC_SETTLE, DOC_RELEASE, DOC_AMENDMENT, DOC_ENVELOPE, DOC_DOSSIER];

pub const DOC_CHELEK_PROPOSAL: &str = "chelek.proposal/1";

pub const DOC_COMPLAINT: &str = "miknah.complaint/1";

pub const COMPANY_VIEWS: [&str; 4] = ["calendarBound()", "wallet()", "ledger()", "holds(address)"];

pub const TYPE_RUNG: &str = law::TYPE_RUNG;
pub const TYPE_CLAIM_TYPE: &str = law::TYPE_CLAIM_TYPE;
pub const TYPE_CANDIDATE: &str = law::TYPE_CANDIDATE;
pub const TYPE_OFFER: &str = law::TYPE_OFFER;
pub const TYPE_CONTRACT_TERMS: &str = law::TYPE_CONTRACT_TERMS;
pub const TYPE_EIP712_DOMAIN: &str = law::TYPE_EIP712_DOMAIN;

pub const TYPE_FILE_CLAIM: &str = law::TYPE_FILE_CLAIM;
pub const TYPE_RESPOND_PAY: &str = law::TYPE_RESPOND_PAY;
pub const TYPE_CONTEST: &str = law::TYPE_CONTEST;
pub const TYPE_FOLLOW_UP: &str = law::TYPE_FOLLOW_UP;
pub const TYPE_SETTLE: &str = law::TYPE_SETTLE;
pub const TYPE_TERMINATE: &str = law::TYPE_TERMINATE;
pub const TYPE_RELEASE: &str = law::TYPE_RELEASE;

pub const TYPE_ITEM: &str = law::TYPE_ITEM;
pub const TYPE_AMENDMENT: &str = law::TYPE_AMENDMENT;

pub const TYPE_STRINGS: [&str; 15] = [
    TYPE_RUNG,
    TYPE_CLAIM_TYPE,
    TYPE_CANDIDATE,
    TYPE_OFFER,
    TYPE_CONTRACT_TERMS,
    TYPE_EIP712_DOMAIN,
    TYPE_FILE_CLAIM,
    TYPE_RESPOND_PAY,
    TYPE_CONTEST,
    TYPE_FOLLOW_UP,
    TYPE_SETTLE,
    TYPE_TERMINATE,
    TYPE_RELEASE,
    TYPE_ITEM,
    TYPE_AMENDMENT,
];

pub fn type_name(string: &str) -> &str {
    string.split('(').next().unwrap_or("")
}

pub fn encoded_type(own: &str) -> String {
    let named = |s: &str| -> Vec<&'static str> {
        let inside = s.split_once('(').map_or("", |(_, r)| r.trim_end_matches(')'));
        let members: Vec<&str> = inside.split(',').filter_map(|m| m.split(' ').next()).map(|t| t.trim_end_matches("[]")).collect();
        TYPE_STRINGS.iter().copied().filter(|t| members.contains(&type_name(t))).collect()
    };
    let mut met: Vec<&'static str> = Vec::new();
    let mut todo = named(own);
    while let Some(t) = todo.pop() {
        if !met.contains(&t) {
            met.push(t);
            todo.extend(named(t));
        }
    }
    met.sort_unstable_by_key(|t| type_name(t));
    std::iter::once(own).chain(met).collect()
}

pub const DOMAIN_NAME: &str = law::DOMAIN_NAME;
pub const DOMAIN_VERSION: &str = law::DOMAIN_VERSION;

pub const EVENT_OPENED: &str = law::EVENT_OPENED;
pub const EVENT_CONSENTED: &str = law::EVENT_CONSENTED;
pub const EVENT_PULLED: &str = law::EVENT_PULLED;
pub const EVENT_FUND_BOUND: &str = law::EVENT_FUND_BOUND;
pub const EVENT_ENGAGED: &str = law::EVENT_ENGAGED;

pub const PREFIX_RECEIPT: &str = "miknah-receipt:";
pub const PREFIX_SETTLE: &str = "miknah-settle:";
pub const PREFIX_SETTLE_SCHEME: &str = "miknah://settle?s=";
pub const PREFIX_RELEASE: &str = "miknah-release:";
pub const PREFIX_RELEASE_SCHEME: &str = "miknah://release?r=";

pub const TRANSPORT_PREFIXES: [&str; 5] = [PREFIX_RECEIPT, PREFIX_SETTLE, PREFIX_SETTLE_SCHEME, PREFIX_RELEASE, PREFIX_RELEASE_SCHEME];

pub const PREFIX_CONTRACT: &str = "miknah://contract?";

pub const PARTIES: [&str; 2] = ["serving", "paying"];

pub const CONSENT_ROLES: [&str; 2] = ["miknah-serving", "miknah-paying"];

pub const TRANSACTION_KINDS: [&str; 25] = [
    "init", "redraw", "accept", "pay", "credit", "register", "claimOnce", "fileClaim", "respondPay", "settle", "advanceClaim", "contest",
    "followUp", "terminate", "rule", "resign", "advance", "commit", "release", "sweep", "withdraw", "deploy", "consent", "acceptFunding", "setPayout",
];

pub const TERMINAL_NAMES: [&str; 3] = ["Released", "NoJudge", "Voided"];

pub const CLAIM_OUTCOMES: [&str; 6] = ["paid", "executed", "ruled", "settled", "lapsed", "noJudge"];

pub const DOSSIER_INDEX_FILE: &str = "dossier.json";

pub const TERMS_FENCE_OPEN: &str = "```miknah.terms/1";
pub const AMENDMENT_FENCE_OPEN: &str = "```miknah.amendment/1";
pub const TERMS_FENCE_CLOSE: &str = "```";

pub const EIP712_DIGEST_PREFIX: &str = "0x1901";

pub const PROXY_INITCODE_PREFIX: &str = "0x3d602d80600a3d3981f3363d3d373d3d3d363d73";
pub const PROXY_INITCODE_SUFFIX: &str = "0x5af43d82803e903d91602b57fd5bf3";

pub const QUOTE_TYPE: &str = law::QUOTE_TYPE;

pub const EXTRA_TYPE: &str = "";

pub const PARTY_ROLES: &str = "serving,paying";

pub const SALT_LOGIC: &str = law::SALT_LOGIC;
pub const SALT_VERIFIER: &str = law::SALT_VERIFIER;
pub const SALT_PANEL_BOOK: &str = law::SALT_PANEL_BOOK;
pub const SALT_TERM: &str = law::SALT_TERM;
pub const SALT_BENCH: &str = law::SALT_BENCH;

pub const ZIKARON_KIT_PREFIX: &str = "zikaron-kit/";
pub const ZIKARON_POINTER_FILE: &str = ".zikaron-desk";
pub const ZIKARON_DEFAULT_DIR: &str = ".zikaron-desk.d";
pub const ZIKARON_LEGACY_DIR: &str = "Library/Application Support/ZIKARON";
pub const ZIKARON_DATA_VAR: &str = "ZIKARON_DATA";
pub const ZIKARON_APP_FOLDER: &str = "ZIKARON";
pub const ZIKARON_INDEX_PATH: &str = "kits/index.json";
pub const ZIKARON_INDEX_FORM: &str = "zikaron.kits-index/1";

pub const URL_SCHEME: &str = "miknah";
pub const DOCUMENT_EXT: &str = URL_SCHEME;

pub const BUNDLE_ID: &str = "com.kaptonia.miknah.app";
pub const DOCUMENT_MIME: &str = "application/vnd.miknah";
pub const DOCUMENT_UTI: &str = "com.kaptonia.miknah.document";
pub const DOCUMENT_CLASS_WINDOWS: &str = "Miknah.Document";

pub const LOCAL_KEY_INFO: &str = "miknah/local/v1";

pub const USER_AGENT: &str = "MIKNAH";
pub const TIMEOUT_SECS_VAR: &str = "MIKNAH_TIMEOUT_SECS";
pub const TIMEOUT_MS_VAR: &str = "MIKNAH_TIMEOUT_MS";
pub const MAX_ANSWER_BYTES_VAR: &str = "MIKNAH_MAX_ANSWER_BYTES";

pub const ZIKARON_SETTLED_FORM: &str = "zikaron.settled-logs/2";
pub const ZIKARON_SENT_DIR: &str = "cli-sent";
pub const ZIKARON_SENT_INFO: &str = "zikaron cli-sent/1";

pub const BACKUP_SUFFIX: &str = ".miknah-backup";

pub const BACKUP_MAGIC: &str = "miknah-backup/1\n";

pub const LOCAL_DATA_KINDS: [&str; 20] = [
    "miknah/local/global-settings",
    "miknah/local/identity-settings",
    "miknah/local/template",
    "miknah/local/annex",
    "miknah/local/draft",
    "miknah/local/offer",
    "miknah/local/offer-received",
    "miknah/local/contract",
    "miknah/local/label",
    "miknah/local/amendment",
    "miknah/local/claim",
    "miknah/local/consent",
    "miknah/local/proposal",
    "miknah/local/read-floor",
    "miknah/local/tx-receipt",
    "miknah/local/notice-read",
    "miknah/local/candidates",
    "miknah/local/reading",
    "miknah/local/case-post",
    "miknah/local/evidence-outbox",
];

pub const NAME_KINDS: [&str; 7] = [
    "miknah/name/identity",
    "miknah/name/templates",
    "miknah/name/annexes",
    "miknah/name/contracts",
    "miknah/name/cases",
    "miknah/name/packs",
    "miknah/name/staging",
];

const fn ends_in(name: &str, last: &str) -> bool {
    let (n, l) = (name.as_bytes(), last.as_bytes());
    if n.len() <= l.len() || n[n.len() - l.len() - 1] != b'/' {
        return false;
    }
    let mut i = 0;
    while i < l.len() {
        if n[n.len() - l.len() + i] != l[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn named(table: &[&'static str], last: &str) -> &'static str {
    let mut i = 0;
    while i < table.len() {
        if ends_in(table[i], last) {
            return table[i];
        }
        i += 1;
    }
    panic!("no kind of that name in the table")
}

pub const fn local_kind(last: &str) -> &'static str {
    named(&LOCAL_DATA_KINDS, last)
}

pub const fn name_kind(last: &str) -> &'static str {
    named(&NAME_KINDS, last)
}
