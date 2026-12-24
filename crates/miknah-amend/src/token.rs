miknah_terms::tokens! {
    over Link(miknah_link::token::Token);
    AmendUtf8 => "E_AMEND_UTF8",
    AmendBlock => "E_AMEND_BLOCK",
    AmendFences => "E_AMEND_FENCES",
    AmendUnclosed => "E_AMEND_UNCLOSED",
    Amend => "E_AMEND",
    AmendMissing => "E_AMEND_MISSING",
    AmendClosed => "E_AMEND_CLOSED",
    AmendV => "E_AMEND_V",
    AmendChain => "E_AMEND_CHAIN",
    AmendInstance => "E_AMEND_INSTANCE",
    AmendPrev => "E_AMEND_PREV",
    AmendSeq => "E_AMEND_SEQ",
    AmendItems => "E_AMEND_ITEMS",
    AmendDepositPeriods => "E_AMEND_DEPOSIT_PERIODS",
    AmendDepositExtra => "E_AMEND_DEPOSIT_EXTRA",
    AmendBond => "E_AMEND_BOND",
    AmendNotice => "E_AMEND_NOTICE",
    AmendRefsAdd => "E_AMEND_REFS_ADD",
    AmendRefsRemove => "E_AMEND_REFS_REMOVE",
    AmendNote => "E_AMEND_NOTE",
    Item => "E_ITEM",
    ItemMissing => "E_ITEM_MISSING",
    ItemClosed => "E_ITEM_CLOSED",
    ItemAmount => "E_ITEM_AMOUNT",
    ItemForm => "E_ITEM_FORM",
    ItemPeriod => "E_ITEM_PERIOD",
    ItemAt => "E_ITEM_AT",
    ItemTitle => "E_ITEM_TITLE",
    ItemSign => "E_ITEM_SIGN",
    Env => "E_ENV",
    EnvMissing => "E_ENV_MISSING",
    EnvClosed => "E_ENV_CLOSED",
    EnvV => "E_ENV_V",
    EnvChain => "E_ENV_CHAIN",
    EnvInstance => "E_ENV_INSTANCE",
    EnvAmendment => "E_ENV_AMENDMENT",
    EnvHash => "E_ENV_HASH",
    EnvDoc => "E_ENV_DOC",
    EnvMismatch => "E_ENV_MISMATCH",
    EnvServingSig => "E_ENV_SERVING_SIG",
    EnvPayingSig => "E_ENV_PAYING_SIG",
    ChainPack => "CHAIN_PACK",
    ChainEnvelope => "CHAIN_ENVELOPE",
    ChainInstance => "CHAIN_INSTANCE",
    ChainSeq => "CHAIN_SEQ",
    ChainPrev => "CHAIN_PREV",
    ChainRefs => "CHAIN_REFS",
    ChainItems => "CHAIN_ITEMS",
    ChainDues => "CHAIN_DUES",
    ChainDeposit => "CHAIN_DEPOSIT",
    ChainBond => "CHAIN_BOND",
    ChainCap => "CHAIN_CAP",
    ChainOverflow => "CHAIN_OVERFLOW",
    ChainSig => "CHAIN_SIG",
    ChainOpen => "CHAIN_OPEN",
}

pub const CHAIN_BOUND: &str = "CHAIN_BOUND";

pub type Fault = miknah_terms::token::Fault<Token>;

impl From<miknah_terms::token::Token> for Token {
    fn from(t: miknah_terms::token::Token) -> Token {
        Token::Link(t.into())
    }
}

pub fn up<T>(f: miknah_terms::token::Fault<T>) -> Fault
where
    Token: From<T>,
{
    f.lift()
}
