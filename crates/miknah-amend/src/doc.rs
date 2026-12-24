use miknah_galeed as k1;
use miknah_literals::literals as lit;
use miknah_link::table::read;
use miknah_terms::derive::{digest, hash32, hash_words, type_hash, word_int};
use miknah_terms::doc::{fenced, reference, Members, Reference};
use miknah_terms::form;
use miknah_terms::num::Signed;
use miknah_terms::u256::U256;

use crate::token::{up, Fault, Token};

const REQUIRED: [&str; 12] = ["v", "chainId", "instance", "prev", "seq", "items", "depositPeriods", "depositExtra", "bond", "notice", "refsAdd", "refsRemove"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Once { at: u64 },
    Base,
    Own { period: u64 },
}

impl Form {
    pub fn number(self) -> u64 {
        match self {
            Form::Once { .. } => 0,
            Form::Base => 1,
            Form::Own { .. } => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub amount: Signed,
    pub form: Form,
    pub title: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Amendment {
    pub hash: [u8; 32],
    pub chain_id: u64,
    pub instance: String,
    pub prev: [u8; 32],
    pub seq: u64,
    pub items: Vec<Item>,
    pub deposit_periods: u64,
    pub deposit_extra: Signed,
    pub bond: U256,
    pub notice: u64,
    pub refs_add: Vec<Reference>,
    pub refs_remove: Vec<u64>,
    pub note: Option<String>,
}

fn item(v: &k1::Value) -> Result<Item, Fault> {
    let m = Members::table(v, &["amount", "form"], &["period", "at", "title_md"], [Token::Item, Token::ItemMissing, Token::ItemClosed])?;
    let amount = m.sdec256("amount").filter(|a| !a.size().is_zero()).ok_or(Fault::new(Token::ItemAmount))?;
    let number = m.int_to("form", 2).ok_or(Fault::new(Token::ItemForm))?;
    let period = m.u32("period").filter(|n| *n >= 1);
    let misplaced = |key: &str, belongs: bool, read: Option<u64>| if belongs { read.is_none() } else { m.find(key).is_some() };
    if misplaced("period", number == 2, period) {
        return Err(Fault::new(Token::ItemPeriod));
    }
    let at = m.int("at");
    if misplaced("at", number == 0, at) {
        return Err(Fault::new(Token::ItemAt));
    }
    let title = m.optional_text("title_md", Token::ItemTitle)?;
    let form = match (number, period, at) {
        (0, _, Some(at)) => Form::Once { at },
        (2, Some(period), _) => Form::Own { period },
        _ => Form::Base,
    };
    if number == 2 && amount.is_negative() {
        return Err(Fault::new(Token::ItemSign));
    }
    Ok(Item { amount, form, title })
}

fn list<'a, E>(m: &Members<'a>, key: &str, token: Token, one: impl Fn(&'a k1::Value) -> Result<E, Fault>) -> Result<Vec<E>, Fault> {
    let elements = form::as_arr(m.get(key)).ok_or(Fault::new(token))?;
    elements.iter().enumerate().map(|(i, v)| one(v).map_err(|f| f.with_index(i))).collect()
}

fn rising(v: &k1::Value) -> Option<Vec<u64>> {
    let all = form::as_arr(v)?.iter().map(form::as_int).collect::<Option<Vec<u64>>>()?;
    (all.is_sorted_by(|a, b| a < b)).then_some(all)
}

pub fn amendment(b: &[u8]) -> Result<Amendment, Fault> {
    let block = read(&fenced(b, lit::AMENDMENT_FENCE_OPEN, [Token::AmendUtf8, Token::AmendBlock, Token::AmendFences, Token::AmendUnclosed])?)?;
    let m = Members::table(&block, &REQUIRED, &["note_md"], [Token::Amend, Token::AmendMissing, Token::AmendClosed])?;
    if m.text("v") != Some(lit::DOC_AMENDMENT) {
        return Err(Fault::new(Token::AmendV));
    }
    Ok(Amendment {
        hash: k1::hash::sha256(b),
        chain_id: m.int("chainId").ok_or(Fault::new(Token::AmendChain))?,
        instance: m.nonzero_hex20("instance").ok_or(Fault::new(Token::AmendInstance))?,
        prev: m.nonzero_hex32("prev").map(|h| hash32(&h)).ok_or(Fault::new(Token::AmendPrev))?,
        seq: m.u32("seq").filter(|n| *n >= 1).ok_or(Fault::new(Token::AmendSeq))?,
        items: list(&m, "items", Token::AmendItems, item)?,
        deposit_periods: m.u32("depositPeriods").ok_or(Fault::new(Token::AmendDepositPeriods))?,
        deposit_extra: m.sdec256("depositExtra").ok_or(Fault::new(Token::AmendDepositExtra))?,
        bond: m.dec256("bond").ok_or(Fault::new(Token::AmendBond))?,
        notice: m.u32("notice").filter(|n| *n >= 1).ok_or(Fault::new(Token::AmendNotice))?,
        refs_add: list(&m, "refsAdd", Token::AmendRefsAdd, |v| reference(v).map_err(up))?,
        refs_remove: rising(m.get("refsRemove")).ok_or(Fault::new(Token::AmendRefsRemove))?,
        note: m.optional_text("note_md", Token::AmendNote)?,
    })
}

impl Item {
    fn struct_hash(&self, item_type: [u8; 32]) -> [u8; 32] {
        let (period, at) = match self.form {
            Form::Once { at } => (0, at),
            Form::Base => (0, 0),
            Form::Own { period } => (period, 0),
        };
        hash_words(&[item_type, self.amount.word(), word_int(self.form.number()), word_int(period), word_int(at)])
    }
}

impl Amendment {
    pub fn struct_hash(&self) -> [u8; 32] {
        let item_type = type_hash(lit::TYPE_ITEM);
        let items: Vec<[u8; 32]> = self.items.iter().map(|i| i.struct_hash(item_type)).collect();
        hash_words(&[
            type_hash(lit::TYPE_AMENDMENT),
            self.prev,
            word_int(self.seq),
            hash_words(&items),
            word_int(self.deposit_periods),
            self.deposit_extra.word(),
            self.bond.to_be(),
            word_int(self.notice),
            self.hash,
        ])
    }

    pub fn digest(&self) -> [u8; 32] {
        digest(self.chain_id, &self.instance, &self.struct_hash())
    }
}
