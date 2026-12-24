use miknah_literals::literals as lit;
use miknah_literals::seam::with_prefix;
use miknah_terms::form;

use crate::b64;
use crate::token::{Fault, Token};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Receipt,
    Settle,
    Release,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Receipt, Kind::Settle, Kind::Release];

    pub const fn name(self) -> &'static str {
        match self {
            Kind::Receipt => "receipt",
            Kind::Settle => "settle",
            Kind::Release => "release",
        }
    }
}

pub const PREFIXES: [(&str, Kind); 5] = [
    (lit::PREFIX_RECEIPT, Kind::Receipt),
    (lit::PREFIX_SETTLE, Kind::Settle),
    (lit::PREFIX_SETTLE_SCHEME, Kind::Settle),
    (lit::PREFIX_RELEASE, Kind::Release),
    (lit::PREFIX_RELEASE_SCHEME, Kind::Release),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carried {
    pub prefix: &'static str,
    pub kind: Kind,
    pub bytes: Vec<u8>,
}

pub fn decode(text: &[u8]) -> Result<Carried, Fault> {
    let heads = |prefix: &str| match text.get(..prefix.len()) {
        head => head == Some(prefix.as_bytes()),
    };
    let (prefix, kind) = PREFIXES.into_iter().find(|(p, _)| heads(p)).ok_or(Fault::new(Token::TextPrefix))?;
    Ok(Carried { prefix, kind, bytes: b64::spelled(&text[prefix.len()..]).map_err(Fault::new)? })
}

pub fn encode(prefix: &str, bytes: &[u8]) -> String {
    with_prefix(prefix, &form::b64url_encode(bytes))
}
