use crate::house::parts::Said;
use crate::house::shell::Seat;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRow {
    pub address: String,
    pub label: String,
    pub primary: bool,
    pub current: bool,
    pub kind: String,
}

pub fn keys(data: &str, seat: Seat) -> Result<Vec<KeyRow>, Said> {
    let v = miknah_vault::vault::read(data).map_err(|e| crate::house::said_of(&e))?;
    let active = miknah_vault::accounts::active(data, seat.store()).map_err(|e| crate::house::said_of(&e))?;
    Ok(miknah_vault::accounts::list(&v, seat.store())
        .into_iter()
        .map(|i| KeyRow { address: i.address.clone(), label: i.label.clone(), primary: i.primary, current: active.as_deref().is_some_and(|a| a.eq_ignore_ascii_case(&i.address)), kind: i.kind.word().to_string() })
        .collect())
}

pub fn zone_of(stored: &str) -> miknah_contracts::when::Zone {
    miknah_contracts::when::Zone::parse(stored).unwrap_or(miknah_contracts::when::BORN)
}

pub fn node_typed(spec: &str) -> Result<crate::chainx::Endpoint, String> {
    miknah_vault::store::node_typed(spec)
}
