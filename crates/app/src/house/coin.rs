use crate::house::i18n::{Key, Lang};

pub fn home(s: &miknah_vault::settings::Settings) -> u64 {
    miknah_vault::chains::home_chain(s)
}

pub fn chain_name(chain: u64, named: Option<&str>) -> String {
    chain_name_in(crate::lang::lang(), chain, named)
}

pub fn chain_name_in(lang: Lang, chain: u64, named: Option<&str>) -> String {
    let known = crate::deploy::KNOWN.iter().find(|d| d.chain_id == chain).map(|d| d.label).or_else(|| (chain == miknah_literals::factory::ARBITRUM.chain_id).then_some(Key::ChainArbitrumOne));
    match (known, named.map(str::trim).filter(|n| !n.is_empty())) {
        (Some(k), _) => crate::house::i18n::get(lang, k).0,
        (None, Some(n)) => n.to_string(),
        (None, None) => crate::house::i18n::filln_in(lang, Key::ChainNumbered, &[&chain.to_string()]),
    }
}

pub fn words(lang: Lang) -> &'static miknah_literals::units::Words<'static> {
    if lang == Lang::En { &miknah_vault::tokens::EN } else { &miknah_vault::tokens::ZH }
}

pub fn figure(raw: &str, decimals: Option<u8>) -> String {
    miknah_literals::units::figure(raw, decimals, miknah_literals::units::Form::Full, words(crate::lang::lang()))
}

pub fn amount(raw: &str, decimals: Option<u8>, name: &str) -> String {
    miknah_literals::units::amount(raw, decimals, name, miknah_literals::units::Form::Full, words(crate::lang::lang()))
}

pub fn figure_tip(lang: Lang, raw: &str, decimals: Option<u64>) -> miknah_ui::layer::Amount {
    let (shown, whole) = miknah_literals::units::pair(raw, decimals.and_then(|d| u8::try_from(d).ok()), None, words(lang));
    miknah_ui::layer::Amount::new(shown, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_whose_decimals_nobody_could_read_says_it_is_in_the_smallest_unit() {
        let was = crate::lang::lang();
        for (lang, unit) in [(Lang::Zh, "最小单位"), (Lang::En, "smallest units")] {
            crate::lang::set(lang);
            let whole = format!("300000000 {unit}");
            assert_eq!((figure("300000000", None), amount("300000000", None, "X")), (whole.clone(), format!("{whole} \u{b7} X")), "victim: one who reads a sum a million times what it is");
            assert_eq!(figure_tip(lang, "300000000", None).shown, whole);
            assert_eq!(amount("300000000", Some(6), "USDC"), "300 USDC");
        }
        crate::lang::set(was);
    }

    #[test]
    fn a_chain_goes_by_one_name_on_every_page_and_never_by_the_word_the_table_keeps_it_under() {
        for lang in [Lang::Zh, Lang::En] {
            let of = |chain: u64, kept: &str| chain_name_in(lang, chain, Some(kept));
            assert_eq!(of(42_161, "arbitrum"), "Arbitrum One", "victim: one offered a chain called by a word out of a table");
            let three = [(11_155_111, "sepolia"), (11_155_420, "op-sepolia"), (84_532, "base-sepolia")].map(|(c, n)| of(c, n));
            let sep = if lang == Lang::Zh { "、" } else { ", " };
            assert_eq!(crate::house::i18n::get(lang, Key::ChainSepoliaFull).0, three.join(sep), "victim: one who picks a network in the first run and then cannot find it by that name");
            assert_eq!(of(777, "我的链"), "我的链");
        }
    }
}
