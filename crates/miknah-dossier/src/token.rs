miknah_terms::tokens! {
    over Amend(miknah_amend::token::Token);
    Dossier => "E_DOSSIER",
    DossierMissing => "E_DOSSIER_MISSING",
    DossierClosed => "E_DOSSIER_CLOSED",
    DossierV => "E_DOSSIER_V",
    DossierChain => "E_DOSSIER_CHAIN",
    DossierInstance => "E_DOSSIER_INSTANCE",
    DossierId => "E_DOSSIER_ID",
    DossierLogic => "E_DOSSIER_LOGIC",
    DossierCodeHash => "E_DOSSIER_CODEHASH",
    DossierFiles => "E_DOSSIER_FILES",
    DossierFile => "E_DOSSIER_FILE",
    DossierClaims => "E_DOSSIER_CLAIMS",
    DossierSeats => "E_DOSSIER_SEATS",
    DossierTransactions => "E_DOSSIER_TRANSACTIONS",
    DossierTerminal => "E_DOSSIER_TERMINAL",
    DossierCompliance => "E_DOSSIER_COMPLIANCE",
    ClaimRow => "E_CLAIMROW",
    ClaimRowMissing => "E_CLAIMROW_MISSING",
    ClaimRowClosed => "E_CLAIMROW_CLOSED",
    ClaimRowClaim => "E_CLAIMROW_CLAIM",
    ClaimRowType => "E_CLAIMROW_TYPE",
    ClaimRowRung => "E_CLAIMROW_RUNG",
    ClaimRowOutcome => "E_CLAIMROW_OUTCOME",
    DupClaim => "E_DOSSIER_DUP_CLAIM",
    DupType => "E_DOSSIER_DUP_TYPE",
    Seat => "E_SEAT",
    SeatMissing => "E_SEAT_MISSING",
    SeatClosed => "E_SEAT_CLOSED",
    SeatSeat => "E_SEAT_SEAT",
    SeatJudge => "E_SEAT_JUDGE",
    SeatAmanah => "E_SEAT_AMANAH",
    SeatQuote => "E_SEAT_QUOTE",
    SeatClaim => "E_SEAT_CLAIM",
    SeatEntry => "E_SEAT_ENTRY",
    DupSeat => "E_DOSSIER_DUP_SEAT",
    SeatNamesNoClaim => "E_DOSSIER_SEAT_CLAIM",
    Tx => "E_TX",
    TxMissing => "E_TX_MISSING",
    TxClosed => "E_TX_CLOSED",
    TxKind => "E_TX_KIND",
    TxHash => "E_TX_HASH",
    TxBlock => "E_TX_BLOCK",
    TxTime => "E_TX_TIME",
    TxNote => "E_TX_NOTE",
    FileUnreadable => "E_FILE_UNREADABLE",
    FileHash => "E_FILE_HASH",
    Payload => "E_DOSSIER_PAYLOAD",
    Receipt => "E_DOSSIER_RECEIPT",
    Bind => "E_DOSSIER_BIND",
    Mismatch => "E_DOSSIER_MISMATCH",
    Amendments => "E_DOSSIER_AMENDMENTS",
    Text => "E_DOSSIER_TEXT",
    DupText => "E_DOSSIER_DUP_TEXT",
    ClaimOfNoType => "E_DOSSIER_CLAIM_TYPE",
    ClaimOfNoRung => "E_DOSSIER_CLAIM_RUNG",
    SeatOfOtherPick => "E_DOSSIER_SEAT_PICK",
    SeatOfOtherJudge => "E_DOSSIER_SEAT_JUDGE",
    Entries => "E_DOSSIER_ENTRIES",
    Entry => "E_DOSSIER_ENTRY",
    EntryType => "E_DOSSIER_ENTRY_TYPE",
    EntrySubject => "E_DOSSIER_ENTRY_SUBJECT",
    EntrySeat => "E_DOSSIER_ENTRY_SEAT",
}

pub type Fault = miknah_terms::token::Fault<Token>;

impl From<miknah_link::token::Token> for Token {
    fn from(t: miknah_link::token::Token) -> Token {
        Token::Amend(t.into())
    }
}

impl From<miknah_terms::token::Token> for Token {
    fn from(t: miknah_terms::token::Token) -> Token {
        Token::Amend(t.into())
    }
}

pub fn within<T>(token: Token) -> impl Fn(miknah_terms::token::Fault<T>) -> Fault
where
    Token: From<T>,
{
    move |f| Fault::new(token).with_inner(f.lift())
}

pub fn keyed(token: Token, key: &str) -> Fault {
    Fault { key: Some(key.to_string()), ..Fault::new(token) }
}
