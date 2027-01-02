use crate::literals as lit;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    DocumentVersion,
    TypedDataType,
    TypedDataDomain,
    TransportPrefix,
    TransactionKind,
    TerminalName,
    ClaimOutcome,
    PartyName,
    ConsentRole,
    FileName,
    FenceLine,
    DeploySalt,
    TypedDataPrefix,
    ProxyCodeFragment,
    AbiTuple,
    ZikaronSeam,
    PlatformIdentifier,
    LocalData,
    LocalDataKind,
    NameKind,
    CompanyView,
    ProductName,
    DocumentForm,
    Environment,
}

impl Role {
    pub const fn name(self) -> &'static str {
        match self {
            Role::DocumentVersion => "document-version",
            Role::TypedDataType => "typed-data-type",
            Role::TypedDataDomain => "typed-data-domain",
            Role::TransportPrefix => "transport-prefix",
            Role::TransactionKind => "transaction-kind",
            Role::TerminalName => "terminal-name",
            Role::ClaimOutcome => "claim-outcome",
            Role::PartyName => "party-name",
            Role::ConsentRole => "consent-role",
            Role::FileName => "file-name",
            Role::FenceLine => "fence-line",
            Role::DeploySalt => "deploy-salt",
            Role::TypedDataPrefix => "typed-data-prefix",
            Role::ProxyCodeFragment => "proxy-code-fragment",
            Role::AbiTuple => "abi-tuple",
            Role::ZikaronSeam => "zikaron-seam",
            Role::PlatformIdentifier => "platform-identifier",
            Role::LocalData => "local-data",
            Role::LocalDataKind => "local-data-kind",
            Role::NameKind => "name-kind",
            Role::CompanyView => "company-view",
            Role::ProductName => "product-name",
            Role::DocumentForm => "document-form",
            Role::Environment => "environment",
        }
    }

    pub fn family(self, literal: &str) -> &'static str {
        match self {
            Role::DocumentVersion | Role::TransactionKind | Role::TerminalName | Role::ClaimOutcome | Role::PartyName | Role::ConsentRole | Role::FenceLine
            | Role::DeploySalt | Role::ProxyCodeFragment | Role::AbiTuple | Role::CompanyView => "spec-value",
            Role::TypedDataType | Role::TypedDataDomain | Role::TypedDataPrefix => "signing-domain",
            Role::TransportPrefix => "payload-prefix",
            Role::FileName | Role::PlatformIdentifier | Role::ZikaronSeam | Role::ProductName => "name",
            Role::LocalDataKind | Role::DocumentForm => "document-form",
            Role::NameKind => "derivation-purpose",
            Role::Environment => "environment",
            Role::LocalData => {
                if literal == lit::BACKUP_MAGIC || (literal.starts_with("miknah-local/") && literal.ends_with('\n')) {
                    "file-magic"
                } else if literal == lit::BACKUP_SUFFIX {
                    "name"
                } else {
                    "derivation-purpose"
                }
            }
        }
    }

    pub const ALL: [Role; 24] = [
        Role::DocumentVersion,
        Role::TypedDataType,
        Role::TypedDataDomain,
        Role::TransportPrefix,
        Role::TransactionKind,
        Role::TerminalName,
        Role::ClaimOutcome,
        Role::PartyName,
        Role::ConsentRole,
        Role::FileName,
        Role::FenceLine,
        Role::DeploySalt,
        Role::TypedDataPrefix,
        Role::ProxyCodeFragment,
        Role::AbiTuple,
        Role::ZikaronSeam,
        Role::PlatformIdentifier,
        Role::LocalData,
        Role::LocalDataKind,
        Role::NameKind,
        Role::CompanyView,
        Role::ProductName,
        Role::DocumentForm,
        Role::Environment,
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub literal: &'static str,
    pub at: &'static str,
    pub also: &'static [&'static str],
    pub role: Role,
    pub sources: &'static [&'static str],
}

const fn e(literal: &'static str, at: &'static str, role: Role, sources: &'static [&'static str]) -> Entry {
    Entry { literal, at, also: &[], role, sources }
}

const fn e_at(literal: &'static str, at: &'static str, also: &'static [&'static str], role: Role, sources: &'static [&'static str]) -> Entry {
    Entry { literal, at, also, role, sources }
}

impl Entry {
    pub fn places(&self) -> Vec<&'static str> {
        std::iter::once(self.at).chain(self.also.iter().copied()).collect()
    }
}

const S_TERMS: &[&str] = &["miknah.terms/1 §2.3", "miknah.terms/1 §7"];
const S_LINK_V: &[&str] = &["miknah.link/1 §2.1"];
const S_RECEIPT_V: &[&str] = &["miknah.link/1 §3.1"];
const S_PACK_V: &[&str] = &["miknah.link/1 §4.1"];
const S_SETTLE_V: &[&str] = &["miknah.link/1 §5.1"];
const S_RELEASE_V: &[&str] = &["miknah.link/1 §6.1"];
const S_AMENDMENT_V: &[&str] = &["miknah.amendment/1 §2.3"];
const S_ENVELOPE_V: &[&str] = &["miknah.amendment/1 §4.1"];
const S_DOSSIER_V: &[&str] = &["miknah.dossier/1 §2.1"];
const S_CHELEK_PROPOSAL: &[&str] = &["CHELEK's proposal law; the file company mode writes"];
const S_COMPLAINT: &[&str] = &["chosen by this product: the complaint file about a judge in office"];
const S_TYPE_712: &[&str] = &["miknah.terms/1 §4.1", "base/miknah-standard/src/MiknahVerifier.sol"];
const S_TYPE_ACTION: &[&str] = &["miknah.terms/1 §4.4", "base/miknah-standard/src/MiknahTerm.sol"];
const S_TYPE_AMENDMENT: &[&str] = &["miknah.amendment/1 §3.1", "base/miknah-standard/src/MiknahVerifier.sol"];
const S_DOMAIN: &[&str] = &["miknah.terms/1 §4.1", "base/miknah-standard/src/MiknahStore.sol"];
const S_TRANSPORT: &[&str] = &["miknah.link/1 §7.1"];
const S_PARTY: &[&str] = &["miknah.terms/1 §7"];
const S_CONSENT_ROLE: &[&str] = &["chosen by this product: the role a key takes when its address is signed into a ZIKARON identity"];
const S_TX_KIND: &[&str] = &["miknah.dossier/1 §2.4", "miknah-standard-v1.md §11"];
const S_TX_KIND_OWN: &[&str] = &["miknah.dossier/1 §2.4 (an open word)", "chosen by this product: the name of the function the transaction calls"];
const S_TERMINAL: &[&str] = &["miknah.dossier/1 §2.5"];
const S_OUTCOME: &[&str] = &["miknah.dossier/1 §2.2"];
const S_INDEX_FILE: &[&str] = &["miknah.dossier/1 §1"];
const S_FENCE: &[&str] = &["miknah.terms/1 §2.2"];
const S_FENCE_AMENDMENT: &[&str] = &["miknah.amendment/1 §2.2"];
const S_EIP712_PREFIX: &[&str] = &["miknah.terms/1 §4.1"];
const S_PROXY_CODE: &[&str] = &["miknah.terms/1 §1", "miknah-standard-v1.md §1"];
const S_QUOTE_TYPE: &[&str] = &["miknah.terms/1 §3.1", "base/miknah-standard/src/Miknah.sol"];
const S_SALT: &[&str] = &["miknah-standard-v1.md §1", "base/miknah-standard/CODEHASH.md"];
const S_ZIKARON: &[&str] = &["zikaron.kit/1", "chosen by this product: local ZIKARON discovery"];
const S_ZIKARON_WRITES: &[&str] = &["written word for word by the ZIKARON snapshot (vendor/zikaron-crates) into this product's own machine folder"];
const S_PLATFORM: &[&str] = &["chosen by this product: URL scheme and bundle identifier"];
const S_NAMES: &[&str] = &["chosen by this product: key store format and file name derivation"];
const S_COMPANY_VIEW: &[&str] =
    &["CHELEK standard (Chelek.sol)", "chosen by this product: company mode views"];
const S_LOCAL: &[&str] = &["chosen by this product: local data encryption and backups"];
const S_PRODUCT: &[&str] = &["chosen by this product: its names"];
const S_LOWER_NAME: &[&str] = &["chosen by this product: its names", "chosen by this product: URL scheme and bundle identifier"];
const S_FORMS: &[&str] = &["chosen by this product: the format of its own files"];
const S_LAYOUT: &[&str] = &["chosen by this product: the data root's layout and the single-writer lock"];
const S_ENV: &[&str] = &["chosen by this product: environment variables it reads or passes"];

pub const ENTRIES: &[Entry] = FULL_ENTRIES;


const FULL_ENTRIES: &[Entry] = &[
    e(lit::DOC_TERMS, "miknah_literals::literals::DOC_TERMS", Role::DocumentVersion, S_TERMS),
    e(lit::DOC_LINK, "miknah_literals::literals::DOC_LINK", Role::DocumentVersion, S_LINK_V),
    e(lit::DOC_RECEIPT, "miknah_literals::literals::DOC_RECEIPT", Role::DocumentVersion, S_RECEIPT_V),
    e(lit::DOC_PACK, "miknah_literals::literals::DOC_PACK", Role::DocumentVersion, S_PACK_V),
    e(lit::DOC_SETTLE, "miknah_literals::literals::DOC_SETTLE", Role::DocumentVersion, S_SETTLE_V),
    e(lit::DOC_RELEASE, "miknah_literals::literals::DOC_RELEASE", Role::DocumentVersion, S_RELEASE_V),
    e(lit::DOC_AMENDMENT, "miknah_literals::literals::DOC_AMENDMENT", Role::DocumentVersion, S_AMENDMENT_V),
    e(lit::DOC_ENVELOPE, "miknah_literals::literals::DOC_ENVELOPE", Role::DocumentVersion, S_ENVELOPE_V),
    e(lit::DOC_DOSSIER, "miknah_literals::literals::DOC_DOSSIER", Role::DocumentVersion, S_DOSSIER_V),
    e(lit::DOC_CHELEK_PROPOSAL, "miknah_literals::literals::DOC_CHELEK_PROPOSAL", Role::DocumentVersion, S_CHELEK_PROPOSAL),
    e(lit::DOC_COMPLAINT, "miknah_literals::literals::DOC_COMPLAINT", Role::DocumentVersion, S_COMPLAINT),
    e(lit::TYPE_RUNG, "miknah_literals::literals::TYPE_RUNG", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_CLAIM_TYPE, "miknah_literals::literals::TYPE_CLAIM_TYPE", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_CANDIDATE, "miknah_literals::literals::TYPE_CANDIDATE", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_OFFER, "miknah_literals::literals::TYPE_OFFER", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_CONTRACT_TERMS, "miknah_literals::literals::TYPE_CONTRACT_TERMS", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_EIP712_DOMAIN, "miknah_literals::literals::TYPE_EIP712_DOMAIN", Role::TypedDataType, S_TYPE_712),
    e(lit::TYPE_FILE_CLAIM, "miknah_literals::literals::TYPE_FILE_CLAIM", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_RESPOND_PAY, "miknah_literals::literals::TYPE_RESPOND_PAY", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_CONTEST, "miknah_literals::literals::TYPE_CONTEST", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_FOLLOW_UP, "miknah_literals::literals::TYPE_FOLLOW_UP", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_SETTLE, "miknah_literals::literals::TYPE_SETTLE", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_TERMINATE, "miknah_literals::literals::TYPE_TERMINATE", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_RELEASE, "miknah_literals::literals::TYPE_RELEASE", Role::TypedDataType, S_TYPE_ACTION),
    e(lit::TYPE_ITEM, "miknah_literals::literals::TYPE_ITEM", Role::TypedDataType, S_TYPE_AMENDMENT),
    e(lit::TYPE_AMENDMENT, "miknah_literals::literals::TYPE_AMENDMENT", Role::TypedDataType, S_TYPE_AMENDMENT),
    e(lit::DOMAIN_NAME, "miknah_literals::literals::DOMAIN_NAME", Role::TypedDataDomain, S_DOMAIN),
    e(lit::DOMAIN_VERSION, "miknah_literals::literals::DOMAIN_VERSION", Role::TypedDataDomain, S_DOMAIN),
    e(lit::PREFIX_RECEIPT, "miknah_literals::literals::PREFIX_RECEIPT", Role::TransportPrefix, S_TRANSPORT),
    e(lit::PREFIX_SETTLE, "miknah_literals::literals::PREFIX_SETTLE", Role::TransportPrefix, S_TRANSPORT),
    e(lit::PREFIX_SETTLE_SCHEME, "miknah_literals::literals::PREFIX_SETTLE_SCHEME", Role::TransportPrefix, S_TRANSPORT),
    e(lit::PREFIX_RELEASE, "miknah_literals::literals::PREFIX_RELEASE", Role::TransportPrefix, S_TRANSPORT),
    e(lit::PREFIX_RELEASE_SCHEME, "miknah_literals::literals::PREFIX_RELEASE_SCHEME", Role::TransportPrefix, S_TRANSPORT),
    e(lit::PARTIES[0], "miknah_literals::literals::PARTIES[0]", Role::PartyName, S_PARTY),
    e(lit::PARTIES[1], "miknah_literals::literals::PARTIES[1]", Role::PartyName, S_PARTY),
    e(lit::CONSENT_ROLES[0], "miknah_literals::literals::CONSENT_ROLES[0]", Role::ConsentRole, S_CONSENT_ROLE),
    e(lit::CONSENT_ROLES[1], "miknah_literals::literals::CONSENT_ROLES[1]", Role::ConsentRole, S_CONSENT_ROLE),
    e(lit::TRANSACTION_KINDS[0], "miknah_literals::literals::TRANSACTION_KINDS[0]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[1], "miknah_literals::literals::TRANSACTION_KINDS[1]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[2], "miknah_literals::literals::TRANSACTION_KINDS[2]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[3], "miknah_literals::literals::TRANSACTION_KINDS[3]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[4], "miknah_literals::literals::TRANSACTION_KINDS[4]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[5], "miknah_literals::literals::TRANSACTION_KINDS[5]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[6], "miknah_literals::literals::TRANSACTION_KINDS[6]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[7], "miknah_literals::literals::TRANSACTION_KINDS[7]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[8], "miknah_literals::literals::TRANSACTION_KINDS[8]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[9], "miknah_literals::literals::TRANSACTION_KINDS[9]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[10], "miknah_literals::literals::TRANSACTION_KINDS[10]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[11], "miknah_literals::literals::TRANSACTION_KINDS[11]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[12], "miknah_literals::literals::TRANSACTION_KINDS[12]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[13], "miknah_literals::literals::TRANSACTION_KINDS[13]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[14], "miknah_literals::literals::TRANSACTION_KINDS[14]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[15], "miknah_literals::literals::TRANSACTION_KINDS[15]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[16], "miknah_literals::literals::TRANSACTION_KINDS[16]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[17], "miknah_literals::literals::TRANSACTION_KINDS[17]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[18], "miknah_literals::literals::TRANSACTION_KINDS[18]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[19], "miknah_literals::literals::TRANSACTION_KINDS[19]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[20], "miknah_literals::literals::TRANSACTION_KINDS[20]", Role::TransactionKind, S_TX_KIND),
    e(lit::TRANSACTION_KINDS[21], "miknah_literals::literals::TRANSACTION_KINDS[21]", Role::TransactionKind, S_TX_KIND_OWN),
    e(lit::TRANSACTION_KINDS[22], "miknah_literals::literals::TRANSACTION_KINDS[22]", Role::TransactionKind, S_TX_KIND_OWN),
    e(lit::TRANSACTION_KINDS[23], "miknah_literals::literals::TRANSACTION_KINDS[23]", Role::TransactionKind, S_TX_KIND_OWN),
    e(lit::TRANSACTION_KINDS[24], "miknah_literals::literals::TRANSACTION_KINDS[24]", Role::TransactionKind, S_TX_KIND_OWN),
    e(lit::TERMINAL_NAMES[0], "miknah_literals::literals::TERMINAL_NAMES[0]", Role::TerminalName, S_TERMINAL),
    e(lit::TERMINAL_NAMES[1], "miknah_literals::literals::TERMINAL_NAMES[1]", Role::TerminalName, S_TERMINAL),
    e(lit::TERMINAL_NAMES[2], "miknah_literals::literals::TERMINAL_NAMES[2]", Role::TerminalName, S_TERMINAL),
    e(lit::CLAIM_OUTCOMES[0], "miknah_literals::literals::CLAIM_OUTCOMES[0]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::CLAIM_OUTCOMES[1], "miknah_literals::literals::CLAIM_OUTCOMES[1]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::CLAIM_OUTCOMES[2], "miknah_literals::literals::CLAIM_OUTCOMES[2]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::CLAIM_OUTCOMES[3], "miknah_literals::literals::CLAIM_OUTCOMES[3]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::CLAIM_OUTCOMES[4], "miknah_literals::literals::CLAIM_OUTCOMES[4]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::CLAIM_OUTCOMES[5], "miknah_literals::literals::CLAIM_OUTCOMES[5]", Role::ClaimOutcome, S_OUTCOME),
    e(lit::DOSSIER_INDEX_FILE, "miknah_literals::literals::DOSSIER_INDEX_FILE", Role::FileName, S_INDEX_FILE),
    e(lit::TERMS_FENCE_OPEN, "miknah_literals::literals::TERMS_FENCE_OPEN", Role::FenceLine, S_FENCE),
    e(lit::AMENDMENT_FENCE_OPEN, "miknah_literals::literals::AMENDMENT_FENCE_OPEN", Role::FenceLine, S_FENCE_AMENDMENT),
    e(lit::TERMS_FENCE_CLOSE, "miknah_literals::literals::TERMS_FENCE_CLOSE", Role::FenceLine, S_FENCE),
    e(lit::EIP712_DIGEST_PREFIX, "miknah_literals::literals::EIP712_DIGEST_PREFIX", Role::TypedDataPrefix, S_EIP712_PREFIX),
    e(lit::PROXY_INITCODE_PREFIX, "miknah_literals::literals::PROXY_INITCODE_PREFIX", Role::ProxyCodeFragment, S_PROXY_CODE),
    e(lit::PROXY_INITCODE_SUFFIX, "miknah_literals::literals::PROXY_INITCODE_SUFFIX", Role::ProxyCodeFragment, S_PROXY_CODE),
    e(lit::QUOTE_TYPE, "miknah_literals::literals::QUOTE_TYPE", Role::AbiTuple, S_QUOTE_TYPE),
    e(lit::SALT_LOGIC, "miknah_literals::literals::SALT_LOGIC", Role::DeploySalt, S_SALT),
    e(lit::SALT_VERIFIER, "miknah_literals::literals::SALT_VERIFIER", Role::DeploySalt, S_SALT),
    e(lit::SALT_PANEL_BOOK, "miknah_literals::literals::SALT_PANEL_BOOK", Role::DeploySalt, S_SALT),
    e(lit::SALT_TERM, "miknah_literals::literals::SALT_TERM", Role::DeploySalt, S_SALT),
    e(lit::SALT_BENCH, "miknah_literals::literals::SALT_BENCH", Role::DeploySalt, S_SALT),
    e(lit::ZIKARON_KIT_PREFIX, "miknah_literals::literals::ZIKARON_KIT_PREFIX", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_POINTER_FILE, "miknah_literals::literals::ZIKARON_POINTER_FILE", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_DEFAULT_DIR, "miknah_literals::literals::ZIKARON_DEFAULT_DIR", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_LEGACY_DIR, "miknah_literals::literals::ZIKARON_LEGACY_DIR", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_DATA_VAR, "miknah_literals::literals::ZIKARON_DATA_VAR", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_APP_FOLDER, "miknah_literals::literals::ZIKARON_APP_FOLDER", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_INDEX_PATH, "miknah_literals::literals::ZIKARON_INDEX_PATH", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_INDEX_FORM, "miknah_literals::literals::ZIKARON_INDEX_FORM", Role::ZikaronSeam, S_ZIKARON),
    e(lit::ZIKARON_SETTLED_FORM, "miknah_literals::literals::ZIKARON_SETTLED_FORM", Role::ZikaronSeam, S_ZIKARON_WRITES),
    e(lit::ZIKARON_SENT_DIR, "miknah_literals::literals::ZIKARON_SENT_DIR", Role::ZikaronSeam, S_ZIKARON_WRITES),
    e(lit::ZIKARON_SENT_INFO, "miknah_literals::literals::ZIKARON_SENT_INFO", Role::ZikaronSeam, S_ZIKARON_WRITES),
    e("zikaron-kit-file/1\n", "miknah_recordkit::v2::tokens::ONE_FILE_MAGIC", Role::ZikaronSeam, S_ZIKARON),
    e_at(lit::URL_SCHEME, "miknah_literals::literals::URL_SCHEME", &["miknah_literals::literals::DOCUMENT_EXT", "miknah_os::cli_path::NAME", "miknah_cli::verbs_own::PROGRAM"], Role::ProductName, S_LOWER_NAME),
    e(lit::BUNDLE_ID, "miknah_literals::literals::BUNDLE_ID", Role::PlatformIdentifier, S_PLATFORM),
    e(lit::PREFIX_CONTRACT, "miknah_literals::literals::PREFIX_CONTRACT", Role::PlatformIdentifier, S_PLATFORM),
    e(lit::DOCUMENT_MIME, "miknah_literals::literals::DOCUMENT_MIME", Role::PlatformIdentifier, S_PLATFORM),
    e(lit::DOCUMENT_UTI, "miknah_literals::literals::DOCUMENT_UTI", Role::PlatformIdentifier, S_PLATFORM),
    e(lit::DOCUMENT_CLASS_WINDOWS, "miknah_literals::literals::DOCUMENT_CLASS_WINDOWS", Role::PlatformIdentifier, S_PLATFORM),
    e_at(lit::LOCAL_KEY_INFO, "miknah_literals::literals::LOCAL_KEY_INFO", &["miknah_seal::keybox::LOCAL_INFO"], Role::LocalData, S_LOCAL),
    e(lit::BACKUP_SUFFIX, "miknah_literals::literals::BACKUP_SUFFIX", Role::LocalData, S_LOCAL),
    e_at(lit::BACKUP_MAGIC, "miknah_literals::literals::BACKUP_MAGIC", &["miknah_vault::backup::MAGIC"], Role::LocalData, S_LOCAL),
    e("miknahChains", "miknah_vault::chains::OWN", Role::LocalData, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[0], "miknah_literals::literals::LOCAL_DATA_KINDS[0]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[1], "miknah_literals::literals::LOCAL_DATA_KINDS[1]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[2], "miknah_literals::literals::LOCAL_DATA_KINDS[2]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[3], "miknah_literals::literals::LOCAL_DATA_KINDS[3]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[4], "miknah_literals::literals::LOCAL_DATA_KINDS[4]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[5], "miknah_literals::literals::LOCAL_DATA_KINDS[5]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[6], "miknah_literals::literals::LOCAL_DATA_KINDS[6]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[7], "miknah_literals::literals::LOCAL_DATA_KINDS[7]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[8], "miknah_literals::literals::LOCAL_DATA_KINDS[8]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[9], "miknah_literals::literals::LOCAL_DATA_KINDS[9]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[10], "miknah_literals::literals::LOCAL_DATA_KINDS[10]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[11], "miknah_literals::literals::LOCAL_DATA_KINDS[11]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[12], "miknah_literals::literals::LOCAL_DATA_KINDS[12]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[13], "miknah_literals::literals::LOCAL_DATA_KINDS[13]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[14], "miknah_literals::literals::LOCAL_DATA_KINDS[14]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[15], "miknah_literals::literals::LOCAL_DATA_KINDS[15]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[16], "miknah_literals::literals::LOCAL_DATA_KINDS[16]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[17], "miknah_literals::literals::LOCAL_DATA_KINDS[17]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[18], "miknah_literals::literals::LOCAL_DATA_KINDS[18]", Role::LocalDataKind, S_LOCAL),
    e(lit::LOCAL_DATA_KINDS[19], "miknah_literals::literals::LOCAL_DATA_KINDS[19]", Role::LocalDataKind, S_LOCAL),
    e("miknah-local/1\n", "miknah_glue::sealed::MAGIC", Role::LocalData, S_LOCAL),
    e("miknah-local/2\n", "miknah_glue::sealed::MAGIC_V2", Role::LocalData, S_LOCAL),
    e("miknah-local/owner", "miknah_seal::envelope::OWNER_DOMAIN", Role::LocalData, S_LOCAL),
    e("miknah-local/place", "miknah_seal::envelope::PLACE_DOMAIN", Role::LocalData, S_LOCAL),
    e("miknah-local/place-key", "miknah_seal::envelope::PLACE_KEY_INFO", Role::LocalData, S_LOCAL),
    e("miknah-local/gone", "miknah_vault::local::GONE", Role::LocalData, S_LOCAL),
    e("miknah/cli-credential/2", "miknah_seal::credential::DOMAIN", Role::LocalData, S_LOCAL),
    e("miknah-keybox/2", "miknah_seal::keybox::BIND_DOMAIN", Role::LocalData, S_NAMES),
    e("miknah/keybox/member/v1", "miknah_seal::keybox::MEMBER_INFO", Role::LocalData, S_NAMES),
    e("miknah/names/v1", "miknah_seal::keybox::NAMES_INFO", Role::LocalData, S_NAMES),
    e(lit::NAME_KINDS[0], "miknah_literals::literals::NAME_KINDS[0]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[1], "miknah_literals::literals::NAME_KINDS[1]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[2], "miknah_literals::literals::NAME_KINDS[2]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[3], "miknah_literals::literals::NAME_KINDS[3]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[4], "miknah_literals::literals::NAME_KINDS[4]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[5], "miknah_literals::literals::NAME_KINDS[5]", Role::NameKind, S_NAMES),
    e(lit::NAME_KINDS[6], "miknah_literals::literals::NAME_KINDS[6]", Role::NameKind, S_NAMES),
    e(lit::COMPANY_VIEWS[0], "miknah_literals::literals::COMPANY_VIEWS[0]", Role::CompanyView, S_COMPANY_VIEW),
    e(lit::COMPANY_VIEWS[1], "miknah_literals::literals::COMPANY_VIEWS[1]", Role::CompanyView, S_COMPANY_VIEW),
    e(lit::COMPANY_VIEWS[2], "miknah_literals::literals::COMPANY_VIEWS[2]", Role::CompanyView, S_COMPANY_VIEW),
    e(lit::COMPANY_VIEWS[3], "miknah_literals::literals::COMPANY_VIEWS[3]", Role::CompanyView, S_COMPANY_VIEW),
    e_at("MIKNAH", "miknah_os::house::APP_FOLDER", &["miknah_literals::literals::USER_AGENT", "miknah_net::USER_AGENT", "miknah_os::house::DATA_FOLDER", "miknah_os::windows::APP_FOLDER", "miknah_vault::home::HOME_STEM"], Role::ProductName, S_PRODUCT),
    e(".miknah-desk.d", "miknah_os::machine::APP_DIR", Role::ProductName, S_PRODUCT),
    e(".miknah-desk", "miknah_os::machine::POINTER", Role::ProductName, S_PRODUCT),
    e("miknah-handoff.txt", "miknah_glue::names::HANDOFF_NOTE", Role::FileName, S_NAMES),
    e("miknah/1", "miknah::tokens::SPEC", Role::DocumentForm, S_FORMS),
    e(crate::REGISTRY_NAME, "miknah_literals::REGISTRY_NAME", Role::ProductName, S_PRODUCT),
    e("miknah-cli.exe", "miknah_os::house::CLI_EXE_WINDOWS", Role::ProductName, S_PRODUCT),
    e("miknah-door-", "miknah_os::door::NAME_HEAD", Role::ProductName, S_PRODUCT),
    e("miknah-unpack-", "miknah_glue::read::UNPACK_HEAD", Role::ProductName, S_PRODUCT),
    e("miknah-", "miknah_os::house::THREAD_HEAD", Role::ProductName, S_PRODUCT),
    e("miknah-desk", "miknah_vault::backup::APP", Role::ProductName, S_PRODUCT),
    e("miknah-backup", "miknah_vault::backup::EXT", Role::ProductName, S_PRODUCT),
    e("miknah-key-", "miknah_vault::seam::KEYFILE_PREFIX", Role::ProductName, S_PRODUCT),
    e("miknah:", "app::house::openurl::SCHEME", Role::ProductName, S_PRODUCT),
    e("miknah-app", "app::house::WRITER", Role::ProductName, S_PRODUCT),
    e_at("Miknah", "app::app_name::APP_NAME", &["miknah_os::house::CAME_BY", "miknah_export::flow::BRAND"], Role::ProductName, S_PRODUCT),
    e("miknah-logic.abi.json", "miknah_standard::proposal::LOGIC_ABI_NAME", Role::FileName, S_PRODUCT),
    e("miknah-instance.abi.json", "miknah_standard::proposal::INSTANCE_ABI_NAME", Role::FileName, S_PRODUCT),
    e("miknah.statement/1", "miknah_statement::V_STATEMENT", Role::DocumentVersion, S_PRODUCT),
    e("kaptonia/miknah", "app::own::UPDATE_REPO", Role::ProductName, S_PRODUCT),
    e("crates/miknah-ui/fonts", "miknah_pack::notices::FONTS", Role::FileName, S_PRODUCT),
    e("Miknah.app", "app::house::bundle::APP_DIR", Role::FileName, S_PRODUCT),
    e("miknah-window", "miknah_os::unix::TOOLBAR_ID", Role::ProductName, S_PRODUCT),
    e("miknah-entry-key", "miknah_ui::nav::ENTRY_KEY", Role::ProductName, S_PRODUCT),
    e("miknah-mdedit", "miknah_ui::mdedit::ID_HEAD", Role::ProductName, S_PRODUCT),
    e("miknah-grid-cell-h", "miknah_ui::grid::TARGET", Role::ProductName, S_PRODUCT),
    e("miknah-probe-rows", "miknah_ui::probe::ROWS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-spots", "miknah_ui::probe::SPOTS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-inner", "miknah_ui::probe::INNER", Role::ProductName, S_PRODUCT),
    e("miknah-probe-inner-head", "miknah_ui::probe::HEAD", Role::ProductName, S_PRODUCT),
    e("miknah-probe-head-keys", "miknah_ui::probe::HEAD_KEYS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-cells", "miknah_ui::probe::CELLS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-tiles", "miknah_ui::probe::TILES", Role::ProductName, S_PRODUCT),
    e("miknah-probe-route", "miknah_ui::probe::ROUTE", Role::ProductName, S_PRODUCT),
    e("miknah-probe-history", "miknah_ui::probe::HISTORY", Role::ProductName, S_PRODUCT),
    e("miknah-probe-qr", "miknah_ui::probe::QR", Role::ProductName, S_PRODUCT),
    e("miknah-probe-parts", "miknah_ui::probe::PARTS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-boxes", "miknah_ui::probe::BOXES", Role::ProductName, S_PRODUCT),
    e("miknah-probe-lits", "miknah_ui::probe::LITS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-sheets", "miknah_ui::probe::SHEETS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-grey-keys", "miknah_ui::probe::GREY_KEYS", Role::ProductName, S_PRODUCT),
    e("miknah-probe-cut-short", "miknah_ui::probe::CUT_SHORT", Role::ProductName, S_PRODUCT),
    e("miknah-probe-whole-on-hover", "miknah_ui::probe::WHOLE_ON_HOVER", Role::ProductName, S_PRODUCT),
    e("miknah-probe-tables", "miknah_ui::probe::TABLES", Role::ProductName, S_PRODUCT),
    e("miknah-menu-card", "miknah_ui::menu::CARD", Role::ProductName, S_PRODUCT),
    e("miknah-page-bar-floor", "miknah_ui::formparts::FLOOR", Role::ProductName, S_PRODUCT),
    e("miknah-door/1", "miknah_cli::door::FORM", Role::DocumentForm, S_FORMS),
    e(".mks-tmp-", "miknah_glue::layout::TMP_PREFIX", Role::FileName, S_LAYOUT),
    e(".mks-lock", "miknah_glue::layout::LOCK_SUFFIX", Role::FileName, S_LAYOUT),
    e(".mk-next", "miknah_seal::envelope::NEXT", Role::FileName, S_LAYOUT),
    e(".mk-sealed", "miknah_seal::places::MACHINE_EXT", Role::FileName, S_LAYOUT),
    e_at(".lock", "miknah_store::seam::F_LOCK", &["miknah_seal::envelope::WRITER_LOCK"], Role::FileName, S_LAYOUT),
    e_at(".writer-mark", "miknah_store::seam::F_WRITER_MARK", &["miknah_seal::writer::MARK_FILE"], Role::FileName, S_LAYOUT),
    e_at("miknah-machine-mark", "miknah_store::seam::F_MACHINE_MARK", &["miknah_seal::writer::MACHINE_FILE"], Role::FileName, S_LAYOUT),
    e(".mirror", "miknah_store::seam::F_MIRROR", Role::FileName, S_LAYOUT),
    e("miknah-desk/keybox/3", "miknah_seal::keybox::SHAPE", Role::DocumentForm, S_FORMS),
    e("miknah-desk/keybox/2", "miknah_seal::keybox::SHAPE_V2", Role::DocumentForm, S_FORMS),
    e("miknah-desk/keybox/1", "miknah_seal::keybox::SHAPE_V1", Role::DocumentForm, S_FORMS),
    e("miknah-desk/identities/2", "miknah_seal::identities::SHAPE", Role::DocumentForm, S_FORMS),
    e("miknah-desk/identities/1", "miknah_seal::identities::SHAPE_V1", Role::DocumentForm, S_FORMS),
    e("miknah-desk/update/1", "app::update::FORM", Role::DocumentForm, S_FORMS),
    e("miknah-desk/machine/1", "miknah_vault::machine::SHAPE", Role::DocumentForm, S_FORMS),
    e("miknah-desk/backup-index/1", "miknah_vault::backup::INDEX_FORM", Role::DocumentForm, S_FORMS),
    e("miknah.store.settings/3", "miknah_store::seam::V_SETTINGS", Role::DocumentForm, S_FORMS),
    e("miknah.store.identity-settings/2", "miknah_store::seam::V_IDENTITY_SETTINGS", Role::DocumentForm, S_FORMS),
    e("miknah.store.candidates/1", "miknah_store::seam::V_CANDIDATES", Role::DocumentForm, S_FORMS),
    e("miknah.store.reading/3", "miknah_store::seam::V_READING", Role::DocumentForm, S_FORMS),
    e("miknah.store.readings/1", "miknah_store::seam::V_READINGS", Role::DocumentForm, S_FORMS),
    e("miknah.store.record/1", "miknah_store::seam::V_RECORD", Role::DocumentForm, S_FORMS),
    e("miknah.store.archive/1", "miknah_store::seam::V_ARCHIVE", Role::DocumentForm, S_FORMS),
    e("miknah.store.lock/1", "miknah_store::seam::V_LOCK", Role::DocumentForm, S_FORMS),
    e("miknah.store.mirror/1", "miknah_store::seam::V_MIRROR", Role::DocumentForm, S_FORMS),
    e("miknah.store.consents/1", "miknah_store::seam::V_CONSENTS", Role::DocumentForm, S_FORMS),
    e("miknah.store.read-floor/1", "miknah_store::seam::V_READ_FLOOR", Role::DocumentForm, S_FORMS),
    e("miknah.block-times/1", "miknah_scan::times::FORM", Role::LocalData, S_LOCAL),
    e("miknah.standard-emitters/1", "miknah_scan::codes::FORM", Role::LocalData, S_LOCAL),
    e("miknah.judged-anchors/1", "miknah_scan::judged::FORM", Role::DocumentForm, S_FORMS),
    e("miknah.ended-contracts/1", "miknah_contracts::ended::FORM", Role::DocumentForm, S_FORMS),
    e(crate::trace::V_TRACE_DOC, "miknah_literals::trace::V_TRACE_DOC", Role::DocumentForm, S_FORMS),
    e(crate::ANSWER_VERSION, "miknah_literals::ANSWER_VERSION", Role::DocumentForm, S_FORMS),
    e_at(crate::trace::ENV_TRACE, "miknah_literals::trace::ENV_TRACE", &["miknah_glue::trace::TRACE_ENV", "miknah_vault::trace::SINK_ENV"], Role::Environment, S_ENV),
    e(crate::trace::CAP_ENV, "miknah_literals::trace::CAP_ENV", Role::Environment, S_ENV),
    e("MIKNAH_DESK_HOME", "miknah_vault::home::HOME_ENV", Role::Environment, S_ENV),
    e("MIKNAH_LAUNCH", "app::house::seam::ENV_LAUNCH", Role::Environment, S_ENV),
    e("MIKNAH_NOTIFY_FILE", "app::notifier::NOTIFY_FILE_ENV", Role::Environment, S_ENV),
    e("notify.log", "app::notifier::NOTIFY_FILE", Role::FileName, S_LOCAL),
    e("real-notify", "app::notifier::FEATURE", Role::ProductName, S_PRODUCT),
    e("MIKNAH_TOAST_TITLE", "app::notifier::program::TOAST_TITLE", Role::Environment, S_ENV),
    e("MIKNAH_TOAST_BODY", "app::notifier::program::TOAST_BODY", Role::Environment, S_ENV),
    e("MIKNAH_REST_KEYS", "miknah_vault::chainx::REST_KEYS_ENV", Role::Environment, S_ENV),
    e("MIKNAH_CLI_LINK_DIR", "miknah_os::cli_path::ENV_DIR", Role::Environment, S_ENV),
    e(crate::constants::ATTEST_HOST_VAR, "miknah_literals::constants::ATTEST_HOST_VAR", Role::Environment, S_ENV),
    e(crate::constants::COW_HOST_VAR, "miknah_literals::constants::COW_HOST_VAR", Role::Environment, S_ENV),
    e(crate::constants::POST_STATIONS_VAR, "miknah_literals::constants::POST_STATIONS_VAR", Role::Environment, S_ENV),
    e(crate::constants::UPDATE_HOST_VAR, "miknah_literals::constants::UPDATE_HOST_VAR", Role::Environment, S_ENV),
    e("MIKNAH_ASKS_OUT", "miknah::asks::VAR", Role::Environment, S_ENV),
    e("MIKNAH_CLI_PASS", "miknah_seal::credential::PASS_ENV", Role::Environment, S_ENV),
    e(lit::TIMEOUT_SECS_VAR, "miknah_literals::literals::TIMEOUT_SECS_VAR", Role::Environment, S_ENV),
    e(lit::TIMEOUT_MS_VAR, "miknah_literals::literals::TIMEOUT_MS_VAR", Role::Environment, S_ENV),
    e(lit::MAX_ANSWER_BYTES_VAR, "miknah_literals::literals::MAX_ANSWER_BYTES_VAR", Role::Environment, S_ENV),
    e(miknah_os::DATA_VAR, "miknah_os::DATA_VAR", Role::Environment, S_ENV),
];

pub const PAIRS: &[(&str, &[Role])] = &[
    ("MIKNAH", &[Role::TypedDataDomain, Role::ProductName]),
    ("miknah/1", &[Role::DeploySalt, Role::DocumentForm]),
];

#[derive(Clone, Copy, Debug)]
pub struct DerivationPath {
    pub path: &'static str,
    pub role: &'static str,
    pub sources: &'static [&'static str],
}

const S_DERIVE: &[&str] = &["BIP-44", "chosen by this product: project number 4' and a key for each side"];

pub const DERIVATION_PATHS: &[DerivationPath] = &[
    DerivationPath { path: crate::constants::SERVING_KEY_PATH, role: "serving", sources: S_DERIVE },
    DerivationPath { path: crate::constants::PAYING_KEY_PATH, role: "paying", sources: S_DERIVE },
];

pub fn self_check() -> Result<(), &'static str> {
    if ENTRIES.is_empty() {
        return Err("E_REGISTRY_EMPTY");
    }
    for (i, a) in ENTRIES.iter().enumerate() {
        if a.sources.is_empty() || a.at.is_empty() {
            return Err("E_REGISTRY_NO_SOURCE");
        }
        for b in ENTRIES.iter().skip(i + 1) {
            if a.literal == b.literal {
                if a.role == b.role {
                    return Err("E_REGISTRY_DUPLICATE");
                }
                let paired = PAIRS.iter().any(|(l, roles)| *l == a.literal && roles.contains(&a.role) && roles.contains(&b.role));
                if !paired {
                    return Err("E_REGISTRY_CROSS_ROLE");
                }
            }
        }
    }
    Ok(())
}

pub fn borrowed(e: &Entry) -> bool {
    e.role == Role::ZikaronSeam
}

pub fn literals() -> Vec<&'static str> {
    ENTRIES.iter().filter(|x| !borrowed(x)).map(|x| x.literal).collect()
}

pub fn family_json() -> Vec<u8> {
    use crate::json::Out;
    const ROLES: [&str; 10] = [
        "name", "file-magic", "document-form", "spec-value", "signing-domain", "payload-prefix", "recording-mark",
        "derivation-purpose", "derivation-path", "environment",
    ];
    let says = |e: &Entry| format!("[{}] {}", e.role.name(), e.sources.join("; "));
    let row = |e: &Entry, role: &str| Out::O(vec![("at", Out::S(e.places().join(", "))), ("literal", Out::S(e.literal.to_string())), ("role", Out::S(role.to_string())), ("says", Out::S(says(e)))]);
    let mut entries: Vec<Out> = ENTRIES.iter().filter(|e| !borrowed(e)).map(|e| row(e, e.role.family(e.literal))).collect();
    for d in DERIVATION_PATHS {
        entries.push(Out::O(vec![
            ("at", Out::S(format!("miknah_literals::registry::DERIVATION_PATHS[{}]", d.role))),
            ("literal", Out::S(d.path.to_string())),
            ("role", Out::S("derivation-path".to_string())),
            ("says", Out::S(format!("[{}] {}", d.role, d.sources.join("; ")))),
        ]));
    }
    let foreign: Vec<&Entry> = ENTRIES.iter().filter(|e| borrowed(e)).collect();
    let pairs = PAIRS.iter().map(|(l, roles)| Out::O(vec![("literal", Out::S(l.to_string())), ("roles", Out::A(roles.iter().map(|r| Out::S(r.family(l).to_string())).collect()))])).collect();
    let mut b = crate::json::write(&Out::O(vec![
        ("schema", Out::S("miknah-family-literals/1".to_string())),
        ("family", Out::S(crate::FAMILY.to_string())),
        ("says", Out::S("MIKNAH's family literal register, generated from crates/miknah-literals/src/registry.rs (the one place it lives); entries are this family's own, foreign.zikaron are ZIKARON's literals MIKNAH reads and never claims.".to_string())),
        ("roles", Out::A(ROLES.iter().map(|r| Out::S(r.to_string())).collect())),
        ("entries", Out::A(entries)),
        ("pairs", Out::A(pairs)),
        (
            "foreign",
            Out::O(vec![(
                "zikaron",
                Out::O(vec![
                    ("entries", Out::A(foreign.iter().map(|e| row(e, e.role.family(e.literal))).collect())),
                    ("literals", Out::A(foreign.iter().map(|e| Out::S(e.literal.to_string())).collect())),
                ]),
            )]),
        ),
    ]));
    b.push(b'\n');
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_passes_its_own_three_questions() {
        assert_eq!(self_check(), Ok(()));
    }

    #[test]
    fn every_role_of_the_closed_set_is_used() {
        for r in Role::ALL {
            assert!(
                ENTRIES.iter().any(|x| x.role == r),
                "角色闭集里 {} 一条字面也没有:闭集与登记簿对不上",
                r.name()
            );
        }
    }

    #[test]
    fn counts_match_the_claim() {
        let n = |r: Role| ENTRIES.iter().filter(|x| x.role == r).count();
        assert_eq!(n(Role::DocumentVersion), 12, "nine documents of the four laws, the company proposal file, the complaint file and the statement");
        assert_eq!(n(Role::TypedDataType), 15, "six of the terms, seven actions, two of the amendment");
        assert_eq!(n(Role::TransportPrefix), 5, "the five prefixes a text may open with");
        assert_eq!(n(Role::TransactionKind), 25, "the twenty-one the standard lists and four more this product sends or meets");
        assert_eq!((n(Role::TerminalName), n(Role::ClaimOutcome), n(Role::PartyName)), (3, 6, 2));
        assert_eq!(n(Role::DeploySalt), 5, "one salt for each of the five contracts");
        assert_eq!(n(Role::FenceLine), 3, "two opening fences and the closing one");
        assert_eq!(n(Role::LocalDataKind), lit::LOCAL_DATA_KINDS.len());
        assert_eq!(n(Role::NameKind), lit::NAME_KINDS.len());
        assert_eq!(n(Role::CompanyView), lit::COMPANY_VIEWS.len());
        assert_eq!(DERIVATION_PATHS.len(), 2, "a key for each side");
    }

    #[test]
    fn a_backup_is_never_named_as_a_document() {
        assert_eq!(lit::BACKUP_SUFFIX, ".miknah-backup");
        assert_ne!(lit::BACKUP_SUFFIX.trim_start_matches('.'), lit::DOCUMENT_EXT, "victim: one who double-clicks a whole-machine backup and has it read as a contract document");
    }

    #[test]
    fn fence_lines_have_the_byte_lengths_the_law_states() {
        assert_eq!(lit::TERMS_FENCE_OPEN.len(), 17);
        assert_eq!(lit::AMENDMENT_FENCE_OPEN.len(), 21);
        assert_eq!(lit::TERMS_FENCE_CLOSE.len(), 3);
    }
}
