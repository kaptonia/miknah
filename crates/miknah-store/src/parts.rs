pub const TEMPLATE: &str = "template.json";
pub const ANNEX: &str = "bytes";
pub const PAYLOAD: &str = "payload.json";
pub const RECEIPT: &str = "receipt.json";
pub const PACK: &str = "pack.json";
pub const REBUILT: &str = "rebuilt.json";
pub const AMENDMENT: &str = "amendment.json";
pub const SETTLE_OFFER: &str = "settle-offer.txt";
pub const RELEASE_OFFER: &str = "release-offer.txt";

pub fn evidence_list(nth: std::num::NonZeroU32) -> String {
    format!("evidence-{nth}.json")
}

pub fn evidence_item(nth: std::num::NonZeroU32, item: u32) -> String {
    format!("evidence-{nth}-{item}")
}
