use miknah_literals::literals::DOCUMENT_EXT;
use miknah_literals::misuse::Lang;

use crate::read::Kind;

pub const NAME_CHARS: usize = 40;

pub fn cleaned(name: &str) -> String {
    let apart = |c: char| c.is_whitespace() || c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let joined = name.split(apart).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    let cut: String = joined.trim_matches('-').chars().take(NAME_CHARS).collect();
    cut.trim_end_matches('-').to_string()
}

fn word(kind: Kind, l: Lang) -> &'static str {
    match (kind, l) {
        (Kind::Draft, Lang::Zh) => "草案",
        (Kind::Offer, Lang::Zh) => "要约",
        (Kind::Pack, Lang::Zh) => "合同包",
        (Kind::Amendment, Lang::Zh) => "修正案",
        (Kind::Draft, Lang::En) => "Draft",
        (Kind::Offer, Lang::En) => "Offer",
        (Kind::Pack, Lang::En) => "Contract package",
        (Kind::Amendment, Lang::En) => "Amendment",
    }
}

fn named(kind: Kind, l: Lang, parts: &[&str]) -> String {
    let rest: Vec<String> = parts.iter().map(|p| cleaned(p)).filter(|p| !p.is_empty()).collect();
    format!("{}.{DOCUMENT_EXT}", std::iter::once(word(kind, l).to_string()).chain(rest).collect::<Vec<_>>().join("-"))
}

pub fn draft(l: Lang, name: &str, mark: &str) -> String {
    named(Kind::Draft, l, &[name, mark])
}

pub fn offer(l: Lang, name: &str, mark: &str, resigned_on: &str) -> String {
    named(Kind::Offer, l, &[name, mark, resigned_on])
}

pub fn pack(l: Lang, name: &str) -> String {
    named(Kind::Pack, l, &[name])
}

pub fn amendment(l: Lang, name: &str, seq: u64, both: bool) -> String {
    let signed = match (both, l) {
        (false, _) => "",
        (true, Lang::Zh) => "双签",
        (true, Lang::En) => "signed",
    };
    named(Kind::Amendment, l, &[name, &seq.to_string(), signed])
}
