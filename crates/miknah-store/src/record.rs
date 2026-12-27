use miknah_literals::json::{In, Out};
use miknah_seal::envelope::Doc;

use crate::doc;
use crate::fault::{Fault, R};
use crate::seam::{self, Box_};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Template,
    Annex,
    Draft,
    Offer,
    OfferReceived,
    Contract,
    Label,
    Amendment,
    Claim,
    Proposal,
    TxReceipt,
    NoticeRead,
    CasePost,
    EvidenceOutbox,
}

impl Kind {
    pub const ALL: [Kind; 14] = [
        Kind::Template,
        Kind::Annex,
        Kind::Draft,
        Kind::Offer,
        Kind::OfferReceived,
        Kind::Contract,
        Kind::Label,
        Kind::Amendment,
        Kind::Claim,
        Kind::Proposal,
        Kind::TxReceipt,
        Kind::NoticeRead,
        Kind::CasePost,
        Kind::EvidenceOutbox,
    ];

    pub const fn doc(self) -> Doc {
        match self {
            Kind::Template => Doc::Template,
            Kind::Annex => Doc::Annex,
            Kind::Draft => Doc::Draft,
            Kind::Offer => Doc::Offer,
            Kind::OfferReceived => Doc::OfferReceived,
            Kind::Contract => Doc::Contract,
            Kind::Label => Doc::Label,
            Kind::Amendment => Doc::Amendment,
            Kind::Claim => Doc::Claim,
            Kind::Proposal => Doc::Proposal,
            Kind::TxReceipt => Doc::TxReceipt,
            Kind::NoticeRead => Doc::NoticeRead,
            Kind::CasePost => Doc::CasePost,
            Kind::EvidenceOutbox => Doc::EvidenceOutbox,
        }
    }

    pub fn word(self) -> &'static str {
        self.doc().tag().rsplit('/').next().unwrap_or_default()
    }

    pub const fn on_disk(self) -> &'static str {
        match self {
            Kind::Template => "template",
            Kind::Annex => "annex",
            Kind::Draft => "draft",
            Kind::Offer => "offer",
            Kind::OfferReceived => "received",
            Kind::Contract => "contract",
            Kind::Label => "label",
            Kind::Amendment => "amendment",
            Kind::Claim => "claim",
            Kind::Proposal => "proposal",
            Kind::TxReceipt => "tx",
            Kind::NoticeRead => "read",
            Kind::CasePost => "post",
            Kind::EvidenceOutbox => "outbox",
        }
    }

    pub const fn home(self) -> Box_ {
        match self {
            Kind::Template | Kind::Draft | Kind::Offer | Kind::OfferReceived => Box_::Templates,
            Kind::Annex => Box_::Annexes,
            Kind::Contract => Box_::Packs,
            Kind::Label | Kind::Amendment | Kind::Claim | Kind::Proposal | Kind::TxReceipt | Kind::NoticeRead | Kind::EvidenceOutbox => Box_::Contracts,
            Kind::CasePost => Box_::Cases,
        }
    }

    pub fn from_word(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == s)
    }

    pub fn need(s: &str) -> R<Kind> {
        Kind::from_word(s).ok_or_else(|| Fault::Kind(format!("不在十四类闭集里:{s:?}")))
    }
}

pub const SALT_HEX: usize = 32;
const AT_HEX: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: String,
    pub bytes: u64,
    pub digest: String,
}

impl Part {
    pub fn of(name: &str, bytes: &[u8]) -> Part {
        Part { name: name.to_string(), bytes: bytes.len() as u64, digest: crate::archive::hex(&miknah::cryptox::sha256(bytes)) }
    }

    pub fn holds(&self, bytes: &[u8]) -> bool {
        *self == Part::of(&self.name, bytes)
    }
}

fn hex_ok(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub fn part_file(name: &str, at: &str, word: &str) -> String {
    format!("{name}.{at}.{word}")
}

pub fn part_of_file(file: &str) -> Option<(&str, &str)> {
    let (rest, word) = file.rsplit_once('.')?;
    let (name, at) = rest.rsplit_once('.')?;
    (hex_ok(at, AT_HEX) && seam::name_ok(name)).then_some((name, word))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub id: String,
    pub kind: Kind,
    pub created: u64,
    pub updated: u64,
    pub writer: String,
    pub fields: Vec<(String, String)>,
    pub salt: String,
    pub parts: Vec<Part>,
}

impl Record {
    pub fn seal(&self) -> Vec<u8> {
        let mut fields = self.fields.clone();
        fields.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        let mut parts = self.parts.clone();
        parts.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
        doc::seal(
            seam::V_RECORD,
            vec![
                ("createdAt", Out::N(self.created)),
                (
                    "fields",
                    Out::A(
                        fields
                            .into_iter()
                            .map(|(k, v)| Out::O(vec![("k", Out::S(k)), ("v", Out::S(v))]))
                            .collect(),
                    ),
                ),
                ("id", Out::S(self.id.clone())),
                ("kind", Out::S(self.kind.word().to_string())),
                (
                    "parts",
                    Out::A(
                        parts
                            .into_iter()
                            .map(|p| Out::O(vec![("bytes", Out::N(p.bytes)), ("digest", Out::S(p.digest)), ("name", Out::S(p.name))]))
                            .collect(),
                    ),
                ),
                ("salt", Out::S(self.salt.clone())),
                ("updatedAt", Out::N(self.updated)),
                ("writer", Out::S(self.writer.clone())),
            ],
        )
    }

    pub fn open(bytes: &[u8]) -> R<Record> {
        let v = doc::open(seam::V_RECORD, bytes)?;
        let kind = Kind::need(&doc::need_str(&v, "kind")?)?;
        let id = doc::need_str(&v, "id")?;
        seam::need_name("记录号", &id)?;
        let mut fields = Vec::new();
        for f in doc::need_arr(&v, "fields")? {
            fields.push((doc::need_str(f, "k")?, doc::need_str(f, "v")?));
        }
        let salt = doc::need_str(&v, "salt")?;
        if !hex_ok(&salt, SALT_HEX) {
            return Err(Fault::Form(format!("记录的盐不是{SALT_HEX}位小写十六进制")));
        }
        let mut parts: Vec<Part> = Vec::new();
        for p in doc::need_arr(&v, "parts")? {
            let name = doc::need_str(p, "name")?;
            seam::need_name("零件名", &name)?;
            let digest = doc::need_str(p, "digest")?;
            if !seam::token_ok(&digest) || parts.iter().any(|h| h.name == name) {
                return Err(Fault::Form(format!("记录头里 {name} 那一件的摘要不成形,或同名记了两件")));
            }
            parts.push(Part { name, bytes: doc::need_u64(p, "bytes")?, digest });
        }
        Ok(Record {
            id,
            kind,
            created: doc::need_u64(&v, "createdAt")?,
            updated: doc::need_u64(&v, "updatedAt")?,
            writer: doc::need_str(&v, "writer")?,
            fields,
            salt,
            parts,
        })
    }

    pub fn row(&self) -> Out {
        Out::O(vec![
            ("createdAt", Out::N(self.created)),
            ("id", Out::S(self.id.clone())),
            ("kind", Out::S(self.kind.word().to_string())),
            ("parts", Out::N(self.parts.len() as u64)),
            ("updatedAt", Out::N(self.updated)),
            ("writer", Out::S(self.writer.clone())),
        ])
    }

    pub fn part(&self, name: &str) -> Option<&Part> {
        self.parts.iter().find(|p| p.name == name)
    }

    pub fn file_of(&self, p: &Part) -> String {
        let said = format!("{}\n{}\n{}", self.salt, p.name, p.digest);
        let at = crate::archive::hex(&miknah::cryptox::sha256(said.as_bytes()));
        part_file(&p.name, &at[..AT_HEX], self.kind.on_disk())
    }

    pub fn field(&self, k: &str) -> Option<&str> {
        self.fields.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
}

pub fn newest_first_by<T, W, I>(rows: &mut [T], when: W, tie: I)
where
    W: Fn(&T) -> u64,
    I: Fn(&T) -> &[u8],
{
    rows.sort_by(|a, b| when(b).cmp(&when(a)).then(tie(a).cmp(tie(b))));
}


pub fn newest_first(rows: &mut [Record]) {
    newest_first_by(rows, |r| r.updated, |r| r.id.as_bytes());
}

pub fn candidates_newest_first(rows: &mut [(String, String, String, u64)]) {
    newest_first_by(rows, |r| r.3, |r| r.1.as_bytes());
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub kind: String,
    pub address: String,
    pub label: String,
    pub added_at: u64,
    pub seen: String,
    pub from: Option<From>,
    pub chain: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct From {
    pub bundle: String,
    pub site: String,
}

pub const FROM: &str = "from";
pub const ON_CHAIN: &str = "chainId";

pub fn candidate_rows_seen(v: &In) -> R<Vec<Candidate>> {
    let four = candidate_rows(v)?;
    let entries = doc::need_arr(v, "entries")?;
    let mut out = Vec::with_capacity(four.len());
    for (e, (kind, address, label, added_at)) in entries.iter().zip(four) {
        let seen = match e.get("seen") {
            None => String::new(),
            Some(In::Str(s)) => s.clone(),
            Some(other) => {
                return Err(crate::fault::Fault::Form(format!("候选表上 {address} 那一行的 seen 要是串,档上是 {other:?}")));
            }
        };
        let from = match e.get(FROM) {
            Some(f @ In::Obj(_)) => match (f.get("bundle"), f.get("site")) {
                (Some(In::Str(bundle)), Some(In::Str(site))) => Some(From { bundle: bundle.clone(), site: site.clone() }),
                _ => None,
            },
            _ => None,
        };
        let chain = match e.get(ON_CHAIN) {
            Some(In::Int(n)) => u64::try_from(*n).ok(),
            _ => None,
        };
        out.push(Candidate { kind, address, label, added_at, seen, from, chain });
    }
    Ok(out)
}

pub fn candidate_rows(v: &In) -> R<Vec<(String, String, String, u64)>> {
    let mut out = Vec::new();
    for (i, e) in doc::need_arr(v, "entries")?.iter().enumerate() {
        let row = (
            doc::need_str(e, "kind")?,
            doc::need_str(e, "address")?,
            doc::need_str(e, "label")?,
            doc::need_u64(e, "addedAt")?,
        );
        crate::seam::need_address(&row.1).map_err(|_| {
            crate::fault::Fault::Name(format!(
                "候选表第 {i} 行的 address 是 {:?},它不合地址的形",
                row.1
            ))
        })?;
        out.push(row);
    }
    Ok(out)
}
