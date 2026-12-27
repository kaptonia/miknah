use miknah_galeed::Value;
use miknah_terms::compose::{self, Cells};
use miknah_terms::form;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub address: String,
    pub guild: bool,
    pub amanah: String,
    pub quote: String,
}

fn list(cells: &Cells) -> &[Value] {
    compose::cell(cells, "candidates").and_then(form::as_arr).unwrap_or(&[])
}

fn pick(v: &Value) -> Option<Pick> {
    let of = |k: &str| v.get(k).and_then(form::as_str).map(str::to_string);
    let guild = of("guild");
    Some(Pick { guild: guild.is_some(), address: guild.or_else(|| of("judge"))?, amanah: of("amanahHash").unwrap_or_default(), quote: of("quote").unwrap_or_default() })
}

pub fn all(cells: &Cells) -> Vec<Pick> {
    list(cells).iter().filter_map(pick).collect()
}

pub fn addresses(cells: &Cells) -> Vec<String> {
    all(cells).into_iter().map(|p| p.address).collect()
}

fn is(v: &Value, address: &str) -> bool {
    pick(v).is_some_and(|p| p.address.eq_ignore_ascii_case(address))
}

pub fn lay(cells: &mut Cells, one: Value) {
    let Some(p) = pick(&one) else { return };
    let mut rows = list(cells).to_vec();
    match rows.iter_mut().find(|v| is(v, &p.address)) {
        Some(at) => *at = one,
        None => rows.push(one),
    }
    compose::lay(cells, "candidates", Value::Arr(rows));
}

pub fn drop(cells: &mut Cells, address: &str) -> bool {
    let mut rows = list(cells).to_vec();
    let before = rows.len();
    rows.retain(|v| !is(v, address));
    let gone = rows.len() != before;
    compose::lay(cells, "candidates", Value::Arr(rows));
    gone
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taking_a_candidate_again_takes_its_present_quote_in_its_own_place() {
        let one = |kind: &str, a: &str, q: &str| Value::Obj(vec![("amanahHash".into(), Value::Str("0xaa".into())), (kind.into(), Value::Str(a.into())), ("quote".into(), Value::Str(q.into()))]);
        let mut c = Cells::new();
        lay(&mut c, one("judge", "0xa1", "old"));
        lay(&mut c, one("guild", "0xb2", "q"));
        lay(&mut c, one("judge", "0xA1", "new"));
        assert_eq!(all(&c).iter().map(|p| (p.guild, p.quote.as_str())).collect::<Vec<_>>(), [(false, "new"), (true, "q")], "victim: one whose offer lists the same judge twice and is refused by the law");
        assert!(drop(&mut c, "0xB2") && !drop(&mut c, "0xB2"));
        assert_eq!(addresses(&c), ["0xA1"]);
    }
}
