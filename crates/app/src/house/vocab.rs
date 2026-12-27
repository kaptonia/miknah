use miknah_literals::json::Out;

pub const BLANK: &str = "";

pub fn closed() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("first.step", crate::nav::Step::ALL.iter().map(|s| s.name()).collect()),
        ("gate.card", crate::house::gatecard::Card::ALL.iter().map(|c| c.name()).collect()),
        ("flight.kind", crate::task::Kind::ALL.iter().map(|k| k.as_str()).collect()),
        ("refresh.cause", crate::house::refresh::Cause::ALL.iter().map(|c| c.name()).collect()),
        ("said.tone", crate::house::parts::Tone::ALL.iter().map(|t| t.word()).collect()),
        ("page", std::iter::once(crate::house::seam::PAGE_HOME).chain(crate::house::parts::Page::ALL.iter().map(|p| p.name())).collect()),
    ]
}

pub fn schema_rows() -> Vec<(&'static str, Out)> {
    let words = |v: &[&'static str]| Out::A(v.iter().map(|w| Out::S((*w).to_string())).collect());
    vec![("closed", Out::O(closed().into_iter().map(|(k, v)| (k, words(&v))).collect()))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_member_has_its_own_word() {
        for (path, v) in closed() {
            let mut seen = std::collections::BTreeSet::new();
            assert!(v.iter().all(|w| !w.is_empty() && seen.insert(*w)), "{path}: {v:?}");
        }
    }
}
