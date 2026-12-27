pub const AT_ONCE: usize = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Empty,
    Good(String),
    NotAnAddress,
    SameAs(usize),
    Myself,
}

fn address(a: &str) -> Option<String> {
    let a = a.trim().to_ascii_lowercase();
    miknah_galeed::hexform::is_hex20(&a).then_some(a)
}

pub fn rows(typed: &[String], me: &str) -> Vec<Row> {
    let read: Vec<Option<String>> = typed.iter().map(|t| address(t)).collect();
    typed
        .iter()
        .enumerate()
        .map(|(i, t)| {
            if t.trim().is_empty() {
                return Row::Empty;
            }
            let Some(a) = &read[i] else { return Row::NotAnAddress };
            if let Some(j) = read[..i].iter().position(|x| x.as_ref() == Some(a)) {
                return Row::SameAs(j);
            }
            if a.eq_ignore_ascii_case(me) { Row::Myself } else { Row::Good(a.clone()) }
        })
        .collect()
}

pub fn ready(rows: &[Row]) -> Option<Vec<String>> {
    let good: Vec<String> = rows.iter().filter_map(|r| if let Row::Good(a) = r { Some(a.clone()) } else { None }).collect();
    let whole = rows.iter().all(|r| matches!(r, Row::Good(_) | Row::Empty));
    (whole && !good.is_empty()).then_some(good)
}

pub fn pasted(rows: &mut Vec<String>, at: usize) {
    let Some(text) = rows.get(at) else { return };
    let parts: Vec<String> = text.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|p| !p.is_empty()).map(str::to_string).collect();
    if parts.len() < 2 {
        return;
    }
    let room = AT_ONCE + 1 - rows.len();
    rows.splice(at..=at, parts.into_iter().take(room.max(1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(n: u8) -> String {
        format!("0x{}", format!("{n:02x}").repeat(20))
    }

    #[test]
    fn each_address_that_cannot_be_sent_to_says_why_and_nothing_goes_until_all_can() {
        let typed = [a(1), String::new(), "0x12".into(), format!(" {} ", a(1).to_uppercase().replace("0X", "0x")), a(9)];
        let got = rows(&typed, &a(9));
        assert_eq!(got, [Row::Good(a(1)), Row::Empty, Row::NotAnAddress, Row::SameAs(0), Row::Myself]);
        assert_eq!(ready(&got), None, "victim: one who sends five drafts and learns later that three never went");
        assert_eq!(ready(&rows(&[a(1), String::new(), a(2)], &a(9))), Some(vec![a(1), a(2)]));
        assert_eq!(ready(&rows(&[String::new()], &a(9))), None);
    }

    #[test]
    fn many_addresses_pasted_in_one_cell_become_one_each_and_never_more_than_can_go() {
        let mut v = vec![a(1), format!("{}\n{}, {};", a(2), a(3), a(4))];
        pasted(&mut v, 1);
        assert_eq!(v, [a(1), a(2), a(3), a(4)]);
        let mut v = vec![(1..=30).map(a).collect::<Vec<_>>().join(" ")];
        pasted(&mut v, 0);
        assert_eq!(v.len(), AT_ONCE);
        let mut v = vec![a(1)];
        pasted(&mut v, 0);
        assert_eq!(v, [a(1)]);
    }
}
