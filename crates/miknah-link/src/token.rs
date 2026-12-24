use miknah_terms::token::Token as Terms;

miknah_terms::tokens! {
    over Terms(miknah_terms::token::Token);
    Link => "E_LINK",
    LinkMissing => "E_LINK_MISSING",
    LinkClosed => "E_LINK_CLOSED",
    LinkV => "E_LINK_V",
    LinkChain => "E_LINK_CHAIN",
    LinkLogic => "E_LINK_LOGIC",
    LinkCodeHash => "E_LINK_CODEHASH",
    LinkTerms => "E_LINK_TERMS",
    LinkHash => "E_LINK_HASH",
    LinkDoc => "E_LINK_DOC",
    LinkMismatch => "E_LINK_MISMATCH",
    LinkStage => "E_LINK_STAGE",
    LinkSig => "E_LINK_SIG",
    LinkEnclosures => "E_LINK_ENCLOSURES",
    LinkEnclosure => "E_LINK_ENCLOSURE",
    Receipt => "E_RECEIPT",
    ReceiptMissing => "E_RECEIPT_MISSING",
    ReceiptClosed => "E_RECEIPT_CLOSED",
    ReceiptV => "E_RECEIPT_V",
    ReceiptTerms => "E_RECEIPT_TERMS",
    ReceiptPick => "E_RECEIPT_PICK",
    ReceiptPaying => "E_RECEIPT_PAYING",
    ReceiptFund => "E_RECEIPT_FUND",
    ReceiptSig => "E_RECEIPT_SIG",
    Pack => "E_PACK",
    PackMissing => "E_PACK_MISSING",
    PackClosed => "E_PACK_CLOSED",
    PackV => "E_PACK_V",
    PackChain => "E_PACK_CHAIN",
    PackInstance => "E_PACK_INSTANCE",
    PackId => "E_PACK_ID",
    PackPayload => "E_PACK_PAYLOAD",
    PackReceipt => "E_PACK_RECEIPT",
    PackBind => "E_PACK_BIND",
    PackMismatch => "E_PACK_MISMATCH",
    Settle => "E_SETTLE",
    SettleMissing => "E_SETTLE_MISSING",
    SettleClosed => "E_SETTLE_CLOSED",
    SettleV => "E_SETTLE_V",
    SettleChain => "E_SETTLE_CHAIN",
    SettleInstance => "E_SETTLE_INSTANCE",
    SettleBy => "E_SETTLE_BY",
    SettleClaim => "E_SETTLE_CLAIM",
    SettleAmount => "E_SETTLE_AMOUNT",
    SettleExpiry => "E_SETTLE_EXPIRY",
    SettleSig => "E_SETTLE_SIG",
    Release => "E_RELEASE",
    ReleaseMissing => "E_RELEASE_MISSING",
    ReleaseClosed => "E_RELEASE_CLOSED",
    ReleaseV => "E_RELEASE_V",
    ReleaseChain => "E_RELEASE_CHAIN",
    ReleaseInstance => "E_RELEASE_INSTANCE",
    ReleaseBy => "E_RELEASE_BY",
    ReleaseSig => "E_RELEASE_SIG",
    BindDraft => "E_BIND_DRAFT",
    BindTerms => "E_BIND_TERMS",
    BindInstance => "E_BIND_INSTANCE",
    TextPrefix => "E_TEXT_PREFIX",
    TextAlphabet => "E_TEXT_ALPHABET",
    TextLength => "E_TEXT_LENGTH",
    TextTail => "E_TEXT_TAIL",
}

pub type Fault = miknah_terms::token::Fault<Token>;

pub fn canon(t: miknah_galeed::Token) -> Token {
    Token::Terms(Terms::Canon(t))
}

pub fn up(f: miknah_terms::token::Fault) -> Fault {
    f.lift()
}
