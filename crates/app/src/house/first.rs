use miknah_store::vault::Seat;
use miknah_vault as h2;

use crate::house::seam;
use crate::house::parts::Said;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Ready {
    pub seat: bool,
    pub chained: bool,
    pub tail: bool,
    pub payout: String,
    pub unread: Option<(String, String)>,
}

impl Ready {
    pub fn read(data: &str, seat: Seat, me: &str) -> Ready {
        if me.is_empty() {
            return Ready::default();
        }
        let (laid, unread) = match h2::onboard::seat_ready(data, seat) {
            Ok(b) => (b, None),
            Err(e) => (false, Some((e.name().to_string(), e.detail()))),
        };
        let payout = if laid && seat == Seat::Serving { h2::payout::effective(data, me).ok().map(|s| s.trim().to_string()).unwrap_or_default() } else { String::new() };
        let chained = laid && h2::store::home_settings(data, me).ok().flatten().is_none_or(|s| !s.chains.is_empty());
        Ready { seat: laid, chained, tail: !payout.is_empty(), payout, unread }
    }
}

#[derive(Clone)]
pub struct First {
    pub payout: String,
    pub again: String,
    pub own: bool,
    pub said: Option<Said>,
    pub shake: bool,
}

impl First {
    pub fn new(_data: &str) -> First {
        First {
            payout: String::new(),
            again: String::new(),
            own: true,
            said: None,
            shake: false,
        }
    }

    pub fn line(&self, lang: crate::house::i18n::Lang) -> String {
        self.said.as_ref().map(|s| crate::house::refusal::line(lang, &s.name, &s.detail)).unwrap_or_default()
    }

    pub fn says(&self) -> &str {
        self.said.as_ref().map(|s| s.detail.as_str()).unwrap_or_default()
    }

    pub fn take_shake(&mut self) -> bool {
        std::mem::take(&mut self.shake)
    }

    pub fn fail(&mut self, said: Said) {
        self.said = Some(said);
        self.shake = true;
    }

    pub fn set_payout(&mut self, v: &str) {
        self.payout = v.to_string();
    }

    pub fn set_again(&mut self, v: &str) {
        self.again = v.to_string();
    }

    pub fn set_own(&mut self, on: bool) {
        self.own = on;
    }

    pub fn ready(&self) -> bool {
        self.own || (!self.payout.trim().is_empty() && !self.again.trim().is_empty())
    }

    pub fn rows(&self) -> Vec<(&'static str, miknah_literals::json::Out)> {
        use miknah_literals::json::Out;
        let mut m = vec![
            ("payout", Out::S(self.payout.clone())),
            ("says", Out::S(self.says().to_string())),
        ];
        if self.own {
            m.push(("own", Out::B(true)));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        m
    }
}

pub fn ground_on(chosen: Option<h2::chains::Ground>, home: Option<&miknah_vault::settings::Settings>) -> h2::chains::Ground {
    chosen.or_else(|| home.filter(|h| !h.chains.is_empty()).map(|h| h2::chains::Ground::On(miknah_vault::store::chain_of(h)))).unwrap_or(h2::chains::Ground::Factory)
}

pub fn landing(data: &str, was: Option<&str>, asked: Option<u64>, test: Option<bool>) -> Result<h2::onboard::Landing, Said> {
    h2::onboard::landing_of(data, was, asked, test).map_err(|u| crate::house::said_of(&h2::onboard::unlanded(u)))
}

pub fn land_key(data: &str, me: &str, l: h2::onboard::Landing, now: u64) -> Result<usize, Said> {
    let s = h2::store::open_write(data, seam::WRITER, now).map_err(|e| Said::bad(e.name(), e.detail()))?;
    let (b, then) = h2::onboard::land_key(&s, data, me, l, now);
    b.own.map_err(|e| crate::house::said_of(&e))?;
    then.map_err(|e| crate::house::said_of(&e))?;
    let mut n = 1;
    for o in b.others {
        o.map_err(|e| crate::house::said_of(&e))?;
        n += 1;
    }
    Ok(n)
}

pub fn land_unplaced(data: &str, me: &str, now: u64) -> Result<(), Said> {
    let s = h2::store::open_write(data, seam::WRITER, now).map_err(|e| Said::bad(e.name(), e.detail()))?;
    h2::onboard::born_unplaced(&s, data, me, now).map_err(|e| crate::house::said_of(&e))
}

pub fn land_seat(data: &str, seat: Seat, me: &str, chain: h2::chains::Ground, now: u64) -> Result<h2::onboard::Born, Said> {
    h2::onboard::seat(data, laid(seat), me, chain, now).map_err(|e| crate::house::said_of(&e))
}

fn laid(seat: Seat) -> Seat {
    seat
}


pub fn land_payout(data: &str, me: &str, payout: &str, again: &str) -> Result<(), Said> {
    h2::payout::set(data, me, payout, again).map(|_| ()).map_err(|e| crate::house::said_of(&e))
}

pub fn land_payout_own(data: &str, me: &str) -> Result<(), Said> {
    h2::payout::set_own(data, me, true).map(|_| ()).map_err(|e| crate::house::said_of(&e))
}

#[cfg(test)]
mod tests {
    use super::{First, Ready};

    #[test]
    fn a_seat_without_a_key_or_settings_is_not_laid_out() {
        let none = miknah_vault::testing::fresh();
        assert_eq!(Ready::read(&none, miknah_store::vault::Seat::Serving, ""), Ready::default());
        assert_eq!(Ready::read(&none, miknah_store::vault::Seat::Paying, "0x0000000000000000000000000000000000000001"), Ready::default());
    }

    #[test]
    fn the_receive_address_is_refused_unless_typed_twice_alike() {
        let a = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
        let b = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAee";
        let got = super::land_payout("/nowhere", "0x0000000000000000000000000000000000000001", a, b);
        assert!(matches!(got, Err(ref s) if s.detail.contains("两次输入不一致")), "{:?}", got.err().map(|s| s.detail));
        let mut f = First::new("/nowhere");
        f.set_payout(a);
        f.set_again(a);
        assert_eq!((f.payout.as_str(), f.again.as_str()), (a, a), "the fields keep what was typed, case and all");
    }

    #[test]
    fn a_choice_of_network_stands_on_the_homes_own_network() {
        use miknah_vault::chains::Ground;
        let on_sepolia = miknah_vault::settings::Settings { chains: vec![miknah_vault::store::factory_record(&miknah_literals::constants::NETWORK_SEPOLIA)], ..Default::default() };
        let none_chosen = miknah_vault::settings::Settings::default();
        assert_eq!(super::ground_on(None, Some(&on_sepolia)), Ground::On(11_155_111));
        assert_eq!(super::ground_on(None, Some(&none_chosen)), Ground::Factory, "victim: a seat laid with no chain chosen standing on one chain where the wizard laid two");
        assert_eq!(super::ground_on(None, None), Ground::Factory);
        assert_eq!(super::ground_on(Some(Ground::On(1)), Some(&on_sepolia)), Ground::On(1), "what was chosen stands");
    }
}
