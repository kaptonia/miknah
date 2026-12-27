use std::io::Read;
use std::path::Path;

use miknah_amend::envelope::{envelope, Envelope};
use miknah_galeed::{canon, hash, Value};
use miknah_link::pack::{pack, Pack};
use miknah_link::payload::{self, Payload};
use miknah_link::token::{canon as canon_token, Fault, Token};
use miknah_link::{b64, table};
use miknah_literals::constants::{FILE_MAX_BYTES, LOGIC, PACK_MAX_BYTES};
use miknah_literals::literals as lit;
use miknah_terms::doc::{terms, Members};
use miknah_terms::form;

use crate::refusal::{Place, Refusal, Theirs};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Draft,
    Offer,
    Pack,
    Amendment,
}

impl Kind {
    pub const fn word(self) -> &'static str {
        match self {
            Kind::Draft => "draft",
            Kind::Offer => "offer",
            Kind::Pack => "pack",
            Kind::Amendment => "amendment",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Document {
    Payload(Box<Payload>),
    Pack(Box<Pack>),
    Amendment(Box<Envelope>),
}

impl Document {
    pub fn kind(&self) -> Kind {
        match self {
            Document::Payload(p) if p.terms.is_draft() => Kind::Draft,
            Document::Payload(_) => Kind::Offer,
            Document::Pack(_) => Kind::Pack,
            Document::Amendment(_) => Kind::Amendment,
        }
    }

    pub fn payload(&self) -> Option<&Payload> {
        match self {
            Document::Payload(p) => Some(p),
            Document::Pack(k) => Some(&k.payload),
            Document::Amendment(_) => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Opened {
    pub bytes: Vec<u8>,
    pub document: Document,
}

pub fn open(path: &Path) -> Result<Opened, Refusal> {
    let bytes = measured(path, PACK_MAX_BYTES)?;
    let document = judge(&bytes)?;
    Ok(Opened { bytes, document })
}

fn too_large(bytes: u64, cap: u64) -> Result<(), Refusal> {
    if bytes > cap {
        return Err(Refusal::TooLarge { bytes, cap });
    }
    Ok(())
}

pub fn measured(path: &Path, cap: u64) -> Result<Vec<u8>, Refusal> {
    let unreadable = |e: std::io::Error| Refusal::Unreadable(format!("{}: {e}", path.display()));
    let seen = std::fs::symlink_metadata(path).map_err(unreadable)?;
    if !seen.is_file() {
        return Err(Refusal::NotRegular);
    }
    too_large(seen.len(), cap)?;
    let file = std::fs::File::open(path).map_err(unreadable)?;
    let mut bytes = Vec::with_capacity(seen.len() as usize);
    file.take(cap + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    too_large(bytes.len() as u64, cap)?;
    Ok(bytes)
}

const BY_FILE: [&str; 3] = [lit::DOC_LINK, lit::DOC_PACK, lit::DOC_ENVELOPE];
const BY_TEXT: [(&str, &str); 3] = [(lit::DOC_RECEIPT, "receipt"), (lit::DOC_SETTLE, "settle"), (lit::DOC_RELEASE, "release")];

fn told(value: &Value) -> Result<&'static str, Refusal> {
    let v = Members::of(value).and_then(|m| m.text("v")).ok_or(Refusal::NotOurs)?;
    if let Some(doc) = BY_FILE.into_iter().find(|d| *d == v) {
        return Ok(doc);
    }
    if let Some((_, kind)) = BY_TEXT.into_iter().find(|(d, _)| *d == v) {
        return Err(Refusal::Instead(kind));
    }
    Err(if v.strip_prefix(lit::URL_SCHEME).is_some_and(|r| r.starts_with('.')) { Refusal::Newer } else { Refusal::NotOurs })
}

pub fn judge(bytes: &[u8]) -> Result<Document, Refusal> {
    too_large(bytes.len() as u64, PACK_MAX_BYTES)?;
    if bytes.starts_with(lit::BACKUP_MAGIC.as_bytes()) {
        return Err(Refusal::Instead("backup"));
    }
    if bytes.first() != Some(&b'{') {
        return Err(Refusal::NotOurs);
    }
    let value = canon::accept(bytes).map_err(|t| Refusal::from(Fault::new(canon_token(t))))?;
    let doc = told(&value)?;
    if doc != lit::DOC_PACK {
        too_large(bytes.len() as u64, FILE_MAX_BYTES)?;
    }
    let document = match doc {
        lit::DOC_PACK => {
            let inside = |f| named(f, Members::of(&value).map(|m| m.get("payload")));
            Document::Pack(Box::new(pack(bytes).map_err(inside)?))
        }
        lit::DOC_ENVELOPE => Document::Amendment(Box::new(envelope(bytes).map_err(Refusal::Amendment)?)),
        _ => Document::Payload(Box::new(payload::of_value(value.clone()).map_err(|f| named(f, Some(&value)))?)),
    };
    if document.payload().is_some_and(|p| !p.logic.eq_ignore_ascii_case(LOGIC)) {
        return Err(Refusal::OtherStandard);
    }
    Ok(document)
}

fn named(fault: Fault, payload: Option<&Value>) -> Refusal {
    let inner = fault.inner.as_deref().unwrap_or(&fault);
    let place = match inner.token {
        Token::LinkEnclosure => payload.zip(inner.index).and_then(|(p, i)| hashes(p)?.into_iter().nth(i)).map(|(place, _)| place),
        Token::LinkEnclosures => payload.and_then(absent),
        _ => None,
    };
    Refusal::Link { fault, place }
}

fn hashes(payload: &Value) -> Option<Vec<(Place, String)>> {
    let doc = table::inline(Members::of(payload)?.get("terms"), &["uri"], Token::LinkTerms, Token::LinkHash).ok()?;
    let t = terms(&doc.bytes).ok()?;
    let classes = t.claim_types.into_iter().enumerate().map(|(i, c)| (Place::Class(i), c.class_hash));
    let annexes = t.annexes.into_iter().enumerate().map(|(i, a)| (Place::Annex(i, Theirs::of(a.name)), a.sha256));
    Some(classes.chain(annexes).collect())
}

fn absent(payload: &Value) -> Option<Place> {
    let sent = form::as_arr(Members::of(payload)?.get("enclosures"))?;
    let brought: Vec<String> = sent.iter().filter_map(|e| b64::spelled(form::as_str(e)?.as_bytes()).ok()).map(|b| hash::hex_encode(&hash::sha256(&b))).collect();
    hashes(payload)?.into_iter().find(|(_, h)| !brought.contains(h)).map(|(place, _)| place)
}
