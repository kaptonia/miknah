use crate::lang::Key;

pub fn size_say(n: u64) -> String {
    size_said(crate::lang::lang(), n)
}

pub fn size_said(lang: crate::house::i18n::Lang, n: u64) -> String {
    let f = |k: Key, x: &str| crate::house::i18n::filln_in(lang, k, &[x]);
    let one = |x: u64, unit: u64| {
        let tenths = (x * 10 + unit / 2) / unit;
        if tenths % 10 == 0 { (tenths / 10).to_string() } else { format!("{}.{}", tenths / 10, tenths % 10) }
    };
    if n < 1000 {
        f(Key::SizeBytes, &n.to_string())
    } else if (n + 500) / 1000 < 1000 {
        f(Key::SizeKb, &((n + 500) / 1000).to_string())
    } else if n < 999_950_000 {
        f(Key::SizeMb, &one(n, 1_000_000))
    } else {
        f(Key::SizeGb, &one(n, 1_000_000_000))
    }
}

pub fn date_of(secs: Option<u64>) -> String {
    secs.map(miknah_contracts::when::day).unwrap_or_default()
}

pub fn thousands(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
