use miknah_galeed::hash::{hex_encode, sha256};

pub const E_MOVED: &str = "E_TERM_FIGURES_MOVED";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    rows: Vec<(&'static str, String)>,
}

impl Figures {
    pub fn of(rows: Vec<(&'static str, String)>) -> Figures {
        Figures { rows }
    }

    pub fn rows(&self) -> &[(&'static str, String)] {
        &self.rows
    }

    pub fn digest(&self) -> String {
        let said: String = self.rows.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        hex_encode(&sha256(said.as_bytes()))
    }

    pub fn same(&self, seen: &str) -> bool {
        seen.eq_ignore_ascii_case(&self.digest())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_digest_moves_with_any_figure_and_with_nothing_else() {
        let of = |dues: &str, standby: &str| Figures::of(vec![("dues", dues.into()), ("standby", standby.into())]);
        let one = of("100", "5");
        assert!(one.same(&one.digest().to_ascii_uppercase().replace("0X", "0x")));
        for other in [of("101", "5"), of("100", "0"), of("5", "100"), of("100\nstandby=5", "")] {
            assert!(!other.same(&one.digest()), "victim: one who agreed to a hundred and pays another sum: {other:?}");
        }
    }
}
