use miknah_galeed as k1;

use crate::derive::Party;

#[macro_export]
macro_rules! tokens {
    (over $under:ident($below:ty); $($variant:ident => $name:literal,)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Token {
            $under($below),
            $($variant,)*
        }

        impl Token {
            pub const OWN: &'static [Token] = &[$(Token::$variant,)*];

            pub fn name(self) -> &'static str {
                match self {
                    Token::$under(t) => t.name(),
                    $(Token::$variant => $name,)*
                }
            }
        }

        impl From<$below> for Token {
            fn from(t: $below) -> Token {
                Token::$under(t)
            }
        }
    };
}

tokens! {
    over Canon(k1::Token);
    TermsUtf8 => "E_TERMS_UTF8",
    TermsBlock => "E_TERMS_BLOCK",
    TermsFences => "E_TERMS_FENCES",
    TermsUnclosed => "E_TERMS_UNCLOSED",
    Terms => "E_TERMS",
    TermsMissing => "E_TERMS_MISSING",
    TermsClosed => "E_TERMS_CLOSED",
    TermsV => "E_TERMS_V",
    TermsChain => "E_TERMS_CHAIN",
    TermsLogic => "E_TERMS_LOGIC",
    TermsToken => "E_TERMS_TOKEN",
    TermsServing => "E_TERMS_SERVING",
    TermsServingPayout => "E_TERMS_SERVING_PAYOUT",
    TermsServingFund => "E_TERMS_SERVING_FUND",
    TermsPaying => "E_TERMS_PAYING",
    TermsPayingFund => "E_TERMS_PAYING_FUND",
    TermsFee => "E_TERMS_FEE",
    TermsPeriod => "E_TERMS_PERIOD",
    TermsAdvance => "E_TERMS_ADVANCE",
    TermsDue => "E_TERMS_DUE",
    TermsDepositPeriods => "E_TERMS_DEPOSIT_PERIODS",
    TermsDepositExtra => "E_TERMS_DEPOSIT_EXTRA",
    TermsDeposit => "E_TERMS_DEPOSIT",
    TermsBond => "E_TERMS_BOND",
    TermsNotice => "E_TERMS_NOTICE",
    TermsRow => "E_TERMS_ROW",
    TermsResponse => "E_TERMS_RESPONSE",
    TermsFollowUp => "E_TERMS_FOLLOWUP",
    TermsClaims => "E_TERMS_CLAIMS",
    TermsDupClass => "E_TERMS_DUP_CLASS",
    TermsCandidates => "E_TERMS_CANDIDATES",
    TermsDupJudge => "E_TERMS_DUP_JUDGE",
    TermsDupGuild => "E_TERMS_DUP_GUILD",
    TermsAnnexes => "E_TERMS_ANNEXES",
    TermsDupAnnex => "E_TERMS_DUP_ANNEX",
    TermsRefs => "E_TERMS_REFS",
    TermsNonce => "E_TERMS_NONCE",
    TermsExpiry => "E_TERMS_EXPIRY",
    TermsCompliance => "E_TERMS_COMPLIANCE",
    Claim => "E_CLAIM",
    ClaimMissing => "E_CLAIM_MISSING",
    ClaimClosed => "E_CLAIM_CLOSED",
    ClaimClaimant => "E_CLAIM_CLAIMANT",
    ClaimWindow => "E_CLAIM_WINDOW",
    ClaimClass => "E_CLAIM_CLASS",
    ClaimLadder => "E_CLAIM_LADDER",
    ClaimRung => "E_CLAIM_RUNG",
    ClaimNoJudge => "E_CLAIM_NOJUDGE",
    ClaimTitle => "E_CLAIM_TITLE",
    Rung => "E_RUNG",
    RungMissing => "E_RUNG_MISSING",
    RungClosed => "E_RUNG_CLOSED",
    RungUnpaid => "E_RUNG_UNPAID",
    RungNotice => "E_RUNG_NOTICE",
    RungPeriods => "E_RUNG_PERIODS",
    RungEscrow => "E_RUNG_ESCROW",
    RungPrepaid => "E_RUNG_PREPAID",
    RungFixed => "E_RUNG_FIXED",
    RungBearer => "E_RUNG_BEARER",
    RungNote => "E_RUNG_NOTE",
    RungSide => "E_RUNG_SIDE",
    LadderFirst => "E_LADDER_FIRST",
    LadderEmpty => "E_LADDER_EMPTY",
    Candidate => "E_CANDIDATE",
    CandidateForm => "E_CANDIDATE_FORM",
    CandidateMissing => "E_CANDIDATE_MISSING",
    CandidateClosed => "E_CANDIDATE_CLOSED",
    CandidateAddress => "E_CANDIDATE_ADDRESS",
    CandidateAmanah => "E_CANDIDATE_AMANAH",
    CandidateQuote => "E_CANDIDATE_QUOTE",
    CandidateToken => "E_CANDIDATE_TOKEN",
    QuoteLen => "E_QUOTE_LEN",
    QuoteField => "E_QUOTE_FIELD",
    QuoteFeed => "E_QUOTE_FEED",
    Annex => "E_ANNEX",
    AnnexMissing => "E_ANNEX_MISSING",
    AnnexClosed => "E_ANNEX_CLOSED",
    AnnexName => "E_ANNEX_NAME",
    AnnexHash => "E_ANNEX_HASH",
    Ref => "E_REF",
    RefMissing => "E_REF_MISSING",
    RefClosed => "E_REF_CLOSED",
    RefKind => "E_REF_KIND",
    RefChain => "E_REF_CHAIN",
    RefAddress => "E_REF_ADDRESS",
    RefId => "E_REF_ID",
    RefPromise => "E_REF_PROMISE",
    OfferNoCandidate => "E_OFFER_NO_CANDIDATE",
    ContractPick => "E_CONTRACT_PICK",
    ContractPaying => "E_CONTRACT_PAYING",
    ContractFund => "E_CONTRACT_FUND",
    ContractNamed => "E_CONTRACT_NAMED",
    ContractCap => "E_CONTRACT_CAP",
    ActionType => "E_ACTION_TYPE",
    ActionRung => "E_ACTION_RUNG",
    ActionParty => "E_ACTION_PARTY",
    EscrowCandidate => "E_ESCROW_CANDIDATE",
    Overflow => "E_OVERFLOW",
    SigForm => "E_SIG_FORM",
    SigV => "E_SIG_V",
    SigRange => "E_SIG_RANGE",
    SigHighS => "E_SIG_HIGH_S",
    SigRecover => "E_SIG_RECOVER",
    SigSigner => "E_SIG_SIGNER",
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fault<T = Token> {
    pub token: T,
    pub index: Option<usize>,
    pub field: Option<usize>,
    pub key: Option<String>,
    pub side: Option<Party>,
    pub inner: Option<Box<Fault<T>>>,
}

impl<T> Fault<T> {
    pub fn new(token: T) -> Fault<T> {
        Fault { token, index: None, field: None, key: None, side: None, inner: None }
    }

    pub fn at(token: T, index: usize) -> Fault<T> {
        Fault { index: Some(index), ..Fault::new(token) }
    }

    pub fn field(token: T, field: usize) -> Fault<T> {
        Fault { field: Some(field), ..Fault::new(token) }
    }

    pub fn with_index(self, index: usize) -> Fault<T> {
        Fault { index: Some(index), ..self }
    }

    pub fn with_inner(self, inner: Fault<T>) -> Fault<T> {
        Fault { inner: Some(Box::new(inner)), ..self }
    }

    pub fn lift<U: From<T>>(self) -> Fault<U> {
        Fault { token: U::from(self.token), index: self.index, field: self.field, key: self.key, side: self.side, inner: self.inner.map(|f| Box::new(f.lift())) }
    }

    pub fn to_value(&self, name: fn(&T) -> &'static str) -> k1::Value {
        let mut m = vec![("ok".to_string(), k1::Value::Bool(false))];
        m.extend(self.members(name));
        k1::Value::Obj(m)
    }

    fn members(&self, name: fn(&T) -> &'static str) -> Vec<(String, k1::Value)> {
        let mut m = vec![("token".to_string(), k1::Value::Str(name(&self.token).to_string()))];
        if let Some(i) = self.index {
            m.push(("index".to_string(), k1::Value::Int(i as u64)));
        }
        if let Some(f) = self.field {
            m.push(("field".to_string(), k1::Value::Int(f as u64)));
        }
        if let Some(k) = &self.key {
            m.push(("key".to_string(), k1::Value::Str(k.clone())));
        }
        if let Some(s) = self.side {
            m.push(("side".to_string(), k1::Value::Str(s.name().to_string())));
        }
        if let Some(f) = &self.inner {
            m.push(("inner".to_string(), k1::Value::Obj(f.members(name))));
        }
        m
    }
}

impl Fault<Token> {
    pub fn answer(&self) -> k1::Value {
        self.to_value(|t| t.name())
    }
}
