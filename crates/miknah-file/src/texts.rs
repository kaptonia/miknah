use miknah_link::action::{release, settle, Release, Settle};
use miknah_link::receipt::{receipt, Receipt};
use miknah_link::transport::{decode, Kind};
use miknah_literals::literals as lit;

use crate::refusal::Refusal;

#[derive(Clone, Debug)]
pub enum Text {
    Receipt(Receipt),
    Settle(Settle),
    Release(Release),
}

impl Text {
    pub const fn kind(&self) -> Kind {
        match self {
            Text::Receipt(_) => Kind::Receipt,
            Text::Settle(_) => Kind::Settle,
            Text::Release(_) => Kind::Release,
        }
    }
}

const SENT_AS_FILES: [&str; 7] = ["-offer:", "-draft:", "-pack:", "-amend:", "://open", "://import", "://amend"];

pub fn read(pasted: &str) -> Result<Text, Refusal> {
    let text = pasted.trim();
    if text.starts_with(lit::PREFIX_CONTRACT) {
        return Err(Refusal::IsContract);
    }
    if text.strip_prefix(lit::URL_SCHEME).is_some_and(|rest| SENT_AS_FILES.iter().any(|p| rest.starts_with(p))) {
        return Err(Refusal::ByFile);
    }
    let carried = decode(text.as_bytes())?;
    Ok(match carried.kind {
        Kind::Receipt => Text::Receipt(receipt(&carried.bytes)?),
        Kind::Settle => Text::Settle(settle(&carried.bytes)?),
        Kind::Release => Text::Release(release(&carried.bytes)?),
    })
}
