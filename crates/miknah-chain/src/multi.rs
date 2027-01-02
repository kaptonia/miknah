use miknah_literals::constants::MULTICALL3;
use zikaron_anchor::node;
use zikaron_anchor::trouble::Code;
use zikaron_core::json::Value;

use crate::form::{row, text};
use crate::nodes::Net;
use crate::said::{of_trouble, Fault, R};
use crate::seam;
use crate::view::{self, book, Agreement, Read};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub to: String,
    pub data: Vec<u8>,
}

pub const CHUNK: usize = 100;

pub type Answers = Vec<Result<Vec<u8>, Vec<u8>>>;

fn word(n: usize) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&(n as u64).to_be_bytes());
    w
}

fn padded(b: &[u8]) -> Vec<u8> {
    let mut out = b.to_vec();
    out.resize(b.len().div_ceil(32) * 32, 0);
    out
}

fn encoded(asks: &[Ask]) -> R<String> {
    let mut rows: Vec<Vec<u8>> = Vec::with_capacity(asks.len());
    for a in asks {
        let to = crate::form::address(&a.to)?;
        rows.push([&[0u8; 12][..], &to, &word(1), &word(96), &word(a.data.len()), &padded(&a.data)].concat());
    }
    let mut at = asks.len() * 32;
    let mut heads = Vec::new();
    for r in &rows {
        heads.extend(word(at));
        at += r.len();
    }
    let selector = &miknah::cryptox::keccak256(b"aggregate3((address,bool,bytes)[])")[..4];
    Ok(miknah::hexfmt::encode(&[selector, &word(32), &word(asks.len()), &heads, &rows.concat()].concat()))
}

fn at(b: &[u8], i: usize) -> Option<usize> {
    let w = b.get(i..i.checked_add(32)?)?;
    w[..24].iter().all(|x| *x == 0).then(|| u64::from_be_bytes(w[24..].try_into().unwrap_or_default())).and_then(|n| usize::try_from(n).ok())
}

fn decoded(b: &[u8], want: usize) -> Option<Answers> {
    let base = at(b, 0)?;
    if at(b, base)? != want {
        return None;
    }
    let rows = base + 32;
    (0..want)
        .map(|i| {
            let row = rows.checked_add(at(b, rows + 32 * i)?)?;
            let ok = at(b, row)?;
            let data = row.checked_add(at(b, row + 32)?)?;
            let bytes = b.get(data + 32..(data + 32).checked_add(at(b, data)?)?)?.to_vec();
            match ok {
                1 => Some(Ok(bytes)),
                0 => Some(Err(bytes)),
                _ => None,
            }
        })
        .collect()
}

fn aggregator() -> R<&'static str> {
    MULTICALL3.get().copied().ok_or_else(|| Fault::Usage("合批合约的地址没有填".into()))
}

fn halves(code: Code) -> bool {
    matches!(code, Code::NodeTimeout | Code::AnswerTooLong | Code::AnswerNotJson | Code::Disagree | Code::ContractRefused | Code::GasTooLow | Code::NodeRefused | Code::ChainShape)
}

fn whole(net: &Net, asks: &[Ask], block: u64) -> Result<Read<Answers>, (Fault, bool)> {
    let bare = |f: Fault| (f, false);
    let data = encoded(asks).map_err(bare)?;
    let params = view::call_params(None, aggregator().map_err(bare)?, &data, block).map_err(bare)?;
    let r = match book::answer(net.chain(), seam::M_CALL, &params) {
        Some(known) => known.map_err(bare)?,
        None => node::ask_call(&net.serving().map_err(bare)?, seam::M_CALL, &params).map(view::reading_of).map_err(|(t, about)| (of_trouble(&t), about || halves(t.code)))?,
    };
    match miknah::hexfmt::decode(&r.as_text().map_err(bare)?).and_then(|b| decoded(&b, asks.len())) {
        Some(value) => Ok(Read { value, agreement: r.agreement, endpoints: r.endpoints }),
        None => Err(bare(Fault::Endpoint(format!("合批的答读不成({} 件)", asks.len())))),
    }
}

pub fn read_as_one(net: &Net, asks: &[Ask], at: u64) -> R<Read<Answers>> {
    crate::seam();
    whole(net, asks, at).map_err(|(f, _)| f)
}

pub fn read_as_one_by(net: &Net, who: &str, asks: &[Ask], at: u64) -> R<Answers> {
    crate::seam();
    view::off_the_book(seam::M_CALL)?;
    let code = miknah::hexfmt::encode(&view::code(net, aggregator()?, at)?.0);
    let Value::Arr(mut params) = view::call_params(None, who, &encoded(asks)?, at)? else { return Err(Fault::Usage("只读调用的参数该是一列".into())) };
    params.push(row(vec![(who, row(vec![("code", text(code))]))]));
    let r = node::ask_call(&net.serving()?, seam::M_CALL, &Value::Arr(params)).map(view::reading_of).map_err(|(t, _)| of_trouble(&t))?;
    miknah::hexfmt::decode(&r.as_text()?).and_then(|b| decoded(&b, asks.len())).ok_or_else(|| Fault::Endpoint(format!("合批的答读不成({} 件)", asks.len())))
}

fn part(net: &Net, asks: &[Ask], block: u64) -> R<Read<Answers>> {
    let failed = match whole(net, asks, block) {
        Ok(r) => return Ok(r),
        Err((f, halved)) if !halved || asks.len() < 2 => return Err(f),
        Err(_) => asks.split_at(asks.len() / 2),
    };
    let (a, b) = (part(net, failed.0, block)?, part(net, failed.1, block)?);
    Ok(join(a, b))
}

fn join(mut a: Read<Answers>, b: Read<Answers>) -> Read<Answers> {
    a.value.extend(b.value);
    if b.agreement == Agreement::Single {
        a.agreement = Agreement::Single;
    }
    a.endpoints = a.endpoints.min(b.endpoints);
    a
}

pub fn read(net: &Net, asks: &[Ask], at: u64) -> R<Read<Answers>> {
    crate::seam();
    ahead(net, std::slice::from_ref(&asks.to_vec()), at);
    let mut out: Option<Read<Answers>> = None;
    for chunk in asks.chunks(CHUNK) {
        let got = part(net, chunk, at)?;
        out = Some(match out {
            Some(a) => join(a, got),
            None => got,
        });
    }
    Ok(out.unwrap_or(Read { value: Vec::new(), agreement: Agreement::Agreed, endpoints: net.places() }))
}

pub fn ahead(net: &Net, sets: &[Vec<Ask>], at: u64) -> bool {
    let Ok(to) = aggregator() else { return false };
    let mut asks: Vec<(&'static str, zikaron_core::json::Value)> =
        sets.iter().flat_map(|s| s.chunks(CHUNK)).filter_map(|c| Some((seam::M_CALL, view::call_params(None, to, &encoded(c).ok()?, at).ok()?))).collect();
    if asks.len() == 1 {
        asks.push((seam::M_GET_BLOCK, crate::form::list(vec![crate::form::text(seam::quantity(at)), zikaron_core::json::Value::Bool(false)])));
    }
    view::ask_ahead(net, asks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_batch_is_laid_out_as_the_contract_reads_it() {
        let hex = encoded(&[Ask { to: format!("0x{}", "11".repeat(20)), data: vec![1, 2, 3, 4] }]).unwrap();
        let words: Vec<&str> = (0..8).map(|i| &hex[10 + 64 * i..74 + 64 * i]).collect();
        let small = |n: u64| format!("{n:064x}");
        assert_eq!(&hex[..10], "0x82ad56cb");
        assert_eq!(words[..4], [small(32), small(1), small(32), format!("{}{}", "0".repeat(24), "11".repeat(20))]);
        assert_eq!(words[4..], [small(1), small(96), small(4), format!("01020304{}", "0".repeat(56))][..]);
        assert_eq!(hex.len(), 10 + 64 * 8);
    }

    #[test]
    fn an_answer_with_another_count_or_a_torn_end_is_not_read() {
        let one = |ok: usize, b: &[u8]| [&word(ok)[..], &word(64), &word(b.len()), &padded(b)].concat();
        let rows = [one(1, &[7; 32]), one(0, &[8; 4])];
        let whole = [&word(32)[..], &word(2), &word(64), &word(64 + rows[0].len()), &rows.concat()].concat();
        assert_eq!(decoded(&whole, 2), Some(vec![Ok(vec![7; 32]), Err(vec![8; 4])]));
        assert_eq!(decoded(&whole, 3), None);
        assert_eq!(decoded(&whole[..whole.len() - 32], 2), None, "victim: one shown a figure cut from the next one's bytes");
        assert_eq!(decoded(&[0xff; 96], 1), None);
    }
}
