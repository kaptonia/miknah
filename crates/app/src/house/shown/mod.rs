pub mod figure;
pub mod said;

pub fn lasts(secs: u64) -> String {
    use crate::house::i18n::{t, Key};
    let of = |n: u64, one: Key, many: Key| if n == 1 { t(one) } else { crate::fill!(many; n.to_string()) };
    match secs {
        s if s.is_multiple_of(86_400) => of(s / 86_400, Key::LastsDay, Key::LastsDays),
        s if s.is_multiple_of(3_600) => of(s / 3_600, Key::LastsHour, Key::LastsHours),
        s => of(s.div_ceil(60), Key::LastsMinute, Key::MinutesN),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_day_is_not_said_as_one_days() {
        miknah_vault::testing::fresh();
        let of = |l: crate::lang::Lang, secs: u64| {
            crate::lang::set(l);
            super::lasts(secs)
        };
        let en = |s| of(crate::lang::Lang::En, s);
        assert_eq!([en(86_400), en(172_800), en(3_600), en(7_200), en(60), en(90)], ["1 day", "2 days", "1 hour", "2 hours", "1 minute", "2 min"], "victim: one who reads “1 days” in the terms he is about to sign");
        assert_eq!(of(crate::lang::Lang::Zh, 86_400), "1 天");
    }
}
