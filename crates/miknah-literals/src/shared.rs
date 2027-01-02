use crate::check::Collision;
use crate::literals as lit;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    CommonStandard,
    SameFunctionName,
    SameWordInEachLaw,
    AnotherFamilysLaw,
    DiskNameWithNoProduct,
}

impl Why {
    pub const fn name(self) -> &'static str {
        match self {
            Why::CommonStandard => "common-standard",
            Why::SameFunctionName => "same-function-name",
            Why::SameWordInEachLaw => "same-word-in-each-law",
            Why::AnotherFamilysLaw => "another-familys-law",
            Why::DiskNameWithNoProduct => "disk-name-with-no-product",
        }
    }
}

pub const SHARED: &[(&str, Why)] = &[
    (lit::TYPE_EIP712_DOMAIN, Why::CommonStandard),
    (lit::EIP712_DIGEST_PREFIX, Why::CommonStandard),
    (lit::DOMAIN_VERSION, Why::CommonStandard),
    (lit::PROXY_INITCODE_PREFIX, Why::CommonStandard),
    (lit::PROXY_INITCODE_SUFFIX, Why::CommonStandard),
    (lit::TERMS_FENCE_CLOSE, Why::CommonStandard),
    ("accept", Why::SameFunctionName),
    ("advance", Why::SameFunctionName),
    ("commit", Why::SameFunctionName),
    ("consent", Why::SameFunctionName),
    ("deploy", Why::SameFunctionName),
    ("init", Why::SameFunctionName),
    ("redraw", Why::SameFunctionName),
    ("resign", Why::SameFunctionName),
    ("rule", Why::SameFunctionName),
    ("setPayout", Why::SameFunctionName),
    ("settle", Why::SameFunctionName),
    ("sweep", Why::SameFunctionName),
    ("withdraw", Why::SameFunctionName),
    ("Released", Why::SameWordInEachLaw),
    ("paid", Why::SameWordInEachLaw),
    (lit::DOSSIER_INDEX_FILE, Why::SameWordInEachLaw),
    (lit::DOC_CHELEK_PROPOSAL, Why::AnotherFamilysLaw),
    (lit::COMPANY_VIEWS[0], Why::AnotherFamilysLaw),
    (lit::COMPANY_VIEWS[1], Why::AnotherFamilysLaw),
    (lit::COMPANY_VIEWS[2], Why::AnotherFamilysLaw),
    (lit::COMPANY_VIEWS[3], Why::AnotherFamilysLaw),
    (".lock", Why::DiskNameWithNoProduct),
    (".writer-mark", Why::DiskNameWithNoProduct),
    (".mirror", Why::DiskNameWithNoProduct),
    ("notify.log", Why::DiskNameWithNoProduct),
    ("real-notify", Why::DiskNameWithNoProduct),
];

pub fn why(literal: &str) -> Option<Why> {
    SHARED.iter().find(|(l, _)| *l == literal).map(|(_, w)| *w)
}

pub fn split(own: &str, collisions: Vec<Collision>) -> (Vec<Collision>, Vec<(Collision, Why)>) {
    let mut red = Vec::new();
    let mut listed = Vec::new();
    for c in collisions.into_iter().filter(|c| c.families.iter().any(|f| f == own)) {
        match why(&c.literal) {
            Some(w) => listed.push((c, w)),
            None => red.push(c),
        }
    }
    (red, listed)
}

pub fn self_check() -> Result<(), &'static str> {
    let own = crate::registry::literals();
    for (i, (l, _)) in SHARED.iter().enumerate() {
        if !own.contains(l) {
            return Err("E_SHARED_STALE");
        }
        if SHARED.iter().skip(i + 1).any(|(m, _)| m == l) {
            return Err("E_SHARED_TWICE");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(literal: &str, families: &[&str]) -> Collision {
        Collision { literal: literal.to_string(), families: families.iter().map(|f| f.to_string()).collect() }
    }

    #[test]
    fn the_list_names_only_words_this_family_registers_and_each_once() {
        assert_eq!(self_check(), Ok(()));
    }

    #[test]
    fn a_word_off_the_list_is_red_and_two_other_families_words_are_not_ours_to_judge() {
        let (red, listed) = split("miknah", vec![hit("settle", &["miknah", "eravon"]), hit("miknah.terms/1", &["miknah", "eravon"]), hit("x/1", &["eravon", "galeed"])]);
        assert_eq!(red.iter().map(|c| c.literal.as_str()).collect::<Vec<_>>(), vec!["miknah.terms/1"], "victim: one whose document another product of the family takes for its own");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].1, Why::SameFunctionName);
    }
}
