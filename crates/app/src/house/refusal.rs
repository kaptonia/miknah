use crate::house::i18n::{get, Key, Lang};

const IN_THE_WINDOW: [(&str, Key); 5] = [
    ("E_HOME_UNREACHABLE", Key::HereHomeAway),
    ("E_DELETE_UNBACKED", Key::FaultWhatDeleteUnbacked),
    ("E_LINK_IS_CONTRACT", Key::HereContractLink),
    ("E_FILE_OTHER_KIND", Key::HereOtherDocument),
    ("E_TEXT_KIND", Key::HereOtherText),
];

pub fn what(lang: Lang, name: &str) -> Option<String> {
    let named = miknah_cli::said::headed(name);
    if let Some((_, k)) = IN_THE_WINDOW.iter().find(|(n, _)| *n == named) {
        return Some(get(lang, *k).0);
    }
    miknah_cli::said::words(name).or_else(|| miknah_cli::said::words(&named)).map(|(zh, en)| if lang == Lang::Zh { zh } else { en }.to_string())
}

pub fn line(lang: Lang, name: &str, detail: &str) -> String {
    what(lang, name).unwrap_or_else(|| said(lang, name, detail))
}

pub fn said(lang: Lang, name: &str, detail: &str) -> String {
    if lang == Lang::Zh || !detail.chars().any(han) {
        return if detail.is_empty() { name } else { detail }.to_string();
    }
    what(lang, name).unwrap_or_else(|| name.to_string())
}

pub fn of_answer(lang: Lang, body: &str) -> Option<crate::house::parts::Said> {
    use miknah_literals::json::{read_raw, Raw};
    let v = read_raw(body.as_bytes()).ok()?;
    if v.get("ok") == Some(&Raw::Bool(true)) {
        return None;
    }
    let text = |k: &str| match v.get(k) {
        Some(Raw::Str(s)) => Some(s.to_string()),
        _ => None,
    };
    if let Some(m) = v.get("misused") {
        let said = if lang == Lang::Zh { m.get("zh") } else { m.get("en") };
        let words = match said {
            Some(Raw::Str(s)) => s.to_string(),
            _ => body.to_string(),
        };
        return Some(crate::house::parts::Said::bad("E_ARGS", words));
    }
    let name = text("downToken").or_else(|| text("token")).unwrap_or_else(|| "E_OUTCOME_LOST".to_string());
    let detail = text("detail").unwrap_or_else(|| body.to_string());
    Some(crate::house::parts::Said::bad(&name, detail))
}

fn han(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{303f}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_is_said_in_the_windows_language_whatever_language_it_came_in() {
        for lang in [Lang::Zh, Lang::En] {
            let w = line(lang, "E_NONCE_GAP", "账户下一个序号是 3");
            assert_eq!(w.chars().any(han), lang == Lang::Zh, "{w}");
        }
        assert_eq!(line(Lang::En, "NO_HOME", "x"), line(Lang::En, "E_NO_HOME", "x"), "a family name and its headed form say the same");
        assert_eq!(line(Lang::En, "E_NEVER_HEARD", "没有这个名"), "E_NEVER_HEARD", "victim: an English reader handed a Chinese sentence");
    }

    #[test]
    fn no_sentence_in_the_window_sends_a_person_to_a_command() {
        for n in miknah_cli::said::names() {
            for lang in [Lang::Zh, Lang::En] {
                let w = what(lang, n).unwrap_or_default();
                let verb = miknah_cli::verbs_own::BOOK.iter().find(|r| r.verb.contains('-') && w.contains(r.verb));
                assert!(verb.is_none() && !w.contains("--") && !w.contains("动词"), "victim: one told in the window to type a command he has never seen: {n}: {w}");
            }
        }
    }

    #[test]
    fn an_answer_that_refused_gives_its_inner_name() {
        assert_eq!(of_answer(Lang::Zh, r#"{"ok":true}"#), None);
        let s = of_answer(Lang::Zh, r#"{"detail":"d","downToken":"E_NONCE_GAP","ok":false,"token":"E_V_DOWN"}"#).expect("refused");
        assert_eq!((s.name.as_str(), s.detail.as_str()), ("E_NONCE_GAP", "d"));
    }
}
