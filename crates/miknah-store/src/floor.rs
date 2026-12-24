use miknah_literals::json::Out;

use crate::doc;
use crate::fault::{Fault, R};
use crate::seam;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain: u64,
    pub block: u64,
    pub node: String,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Floors {
    pub rows: Vec<Row>,
}

impl Floors {
    pub fn put(&mut self, row: Row) {
        self.rows.retain(|r| r.chain != row.chain);
        self.rows.push(row);
    }

    pub fn seal(&self) -> Vec<u8> {
        let mut rows: Vec<&Row> = self.rows.iter().collect();
        rows.sort_by_key(|r| r.chain);
        let row = |r: &Row| Out::O(vec![("at", Out::N(r.at)), ("block", Out::N(r.block)), ("chainId", Out::N(r.chain)), ("node", Out::S(r.node.clone()))]);
        doc::seal(seam::V_READ_FLOOR, vec![("rows", Out::A(rows.into_iter().map(row).collect()))])
    }

    pub fn open(bytes: &[u8]) -> R<Floors> {
        let v = doc::open(seam::V_READ_FLOOR, bytes)?;
        let mut out = Floors::default();
        for r in doc::need_arr(&v, "rows")? {
            let row = Row { chain: doc::need_u64(r, "chainId")?, block: doc::need_u64(r, "block")?, node: doc::need_str(r, "node")?, at: doc::need_u64(r, "at")? };
            if out.rows.iter().any(|h| h.chain == row.chain) {
                return Err(Fault::Form(format!("一条链记了两行读下限:{}", row.chain)));
            }
            out.rows.push(row);
        }
        Ok(out)
    }
}
