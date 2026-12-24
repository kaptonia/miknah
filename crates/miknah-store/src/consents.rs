use miknah_literals::json::Out;

use crate::doc;
use crate::fault::{Fault, R};
use crate::record::Kind;
use crate::seam;
use crate::settings::need_bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    pub chain: u64,
    pub digest: String,
    pub at: u64,
    pub own: bool,
    pub document: Option<(Kind, String)>,
    pub acknowledged: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Consents {
    pub rows: Vec<Consent>,
}

fn of(r: &Consent, chain: u64, digest: &str) -> bool {
    (r.chain == chain) && r.digest == digest
}

fn digest_ok(d: &str) -> bool {
    d.strip_prefix("0x").is_some_and(seam::token_ok)
}

impl Consents {
    pub fn find(&self, chain: u64, digest: &str) -> Option<&Consent> {
        self.rows.iter().find(|r| of(r, chain, digest))
    }

    pub fn put(&mut self, row: Consent) {
        match self.rows.iter_mut().find(|r| of(r, row.chain, &row.digest)) {
            Some(held) => *held = row,
            None => self.rows.push(row),
        }
    }

    pub fn seal(&self) -> Vec<u8> {
        let mut rows: Vec<&Consent> = self.rows.iter().collect();
        rows.sort_by(|a, b| (a.chain, &a.digest).cmp(&(b.chain, &b.digest)));
        let row = |c: &Consent| {
            let mut m = vec![
                ("acknowledged", Out::B(c.acknowledged)),
                ("at", Out::N(c.at)),
                ("chainId", Out::N(c.chain)),
                ("digest", Out::S(c.digest.clone())),
                ("own", Out::B(c.own)),
            ];
            if let Some((kind, id)) = &c.document {
                m.push(("document", Out::O(vec![("id", Out::S(id.clone())), ("kind", Out::S(kind.word().to_string()))])));
            }
            Out::O(m)
        };
        doc::seal(seam::V_CONSENTS, vec![("rows", Out::A(rows.into_iter().map(row).collect()))])
    }

    pub fn open(bytes: &[u8]) -> R<Consents> {
        let v = doc::open(seam::V_CONSENTS, bytes)?;
        let mut out = Consents::default();
        for r in doc::need_arr(&v, "rows")? {
            let digest = doc::need_str(r, "digest")?;
            if !digest_ok(&digest) {
                return Err(Fault::Form(format!("登记的摘要不是 0x 加六十四位小写十六进制:{digest:?}")));
            }
            let chain = doc::need_u64(r, "chainId")?;
            if out.find(chain, &digest).is_some() {
                return Err(Fault::Form(format!("同一条登记记了两行:{chain} {digest}")));
            }
            let document = match r.get("document") {
                None => None,
                Some(_) => {
                    let d = doc::need_obj(r, "document")?;
                    let id = doc::need_str(d, "id")?;
                    seam::need_name("记录号", &id)?;
                    Some((Kind::need(&doc::need_str(d, "kind")?)?, id))
                }
            };
            out.rows.push(Consent { chain, digest, at: doc::need_u64(r, "at")?, own: need_bool(r, "own")?, document, acknowledged: need_bool(r, "acknowledged")? });
        }
        Ok(out)
    }
}
