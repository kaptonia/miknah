use miknah_galeed as k1;
use miknah_terms::doc::Members;
use miknah_terms::sig::is_slot;
use miknah_terms::token::{Fault, Token as Terms};

pub fn read<T: From<Terms>>(b: &[u8]) -> Result<k1::Value, Fault<T>> {
    k1::canon::accept(b).map_err(|t| Fault::new(T::from(Terms::Canon(t))))
}

pub fn slot(m: &Members<'_>, key: &str) -> Option<String> {
    m.text(key).filter(|s| is_slot(s)).map(str::to_string)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inline {
    pub bytes: Vec<u8>,
    pub uri: Option<String>,
}

pub fn inline<T: Copy>(v: &k1::Value, optional: &[&str], form: T, differs: T) -> Result<Inline, Fault<T>> {
    let m = Members::table(v, &["hash", "inline_md"], optional, [form; 3])?;
    let hash = m.hex32("hash").ok_or(Fault::new(form))?;
    let text = m.text("inline_md").ok_or(Fault::new(form))?;
    let uri = m.optional_text("uri", form)?;
    if k1::hash::hex_encode(&k1::hash::sha256(text.as_bytes())) != hash {
        return Err(Fault::new(differs));
    }
    Ok(Inline { bytes: text.as_bytes().to_vec(), uri })
}
