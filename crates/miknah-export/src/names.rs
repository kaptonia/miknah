fn head(x: &str, n: usize) -> String {
    x.trim_start_matches("0x").chars().take(n).collect::<String>().to_ascii_lowercase()
}

pub fn dossier(contract_id: &str, now: u64) -> String {
    format!("dossier-{}-{now}", head(contract_id, 16))
}

pub fn statement(contract_id: &str, now: u64) -> String {
    format!("statement-{}-{now}", head(contract_id, 16))
}

pub fn complaint(instance: &str, now: u64) -> String {
    format!("complaint-{}-{now}.json", head(instance, 8))
}

pub const NOTES: u32 = 10_000;

pub fn fresh(under: &std::path::Path, stem: &str, exts: &[&str]) -> String {
    let taken = |s: &str| exts.iter().any(|e| std::fs::symlink_metadata(under.join(format!("{s}{e}"))).is_ok());
    let named = |n: u32| if n == 1 { stem.to_string() } else { format!("{stem}-{n}") };
    (1..NOTES).map(named).find(|s| !taken(s)).unwrap_or_else(|| stem.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_carry_the_head_of_the_id_and_the_moment() {
        assert_eq!(dossier("0x0123456789abcdef0011", 7), "dossier-0123456789abcdef-7");
        assert_eq!(statement("0x0123456789ABcdef0011", 7), "statement-0123456789abcdef-7");
        assert_eq!(complaint("0xabcd00000000", 9), "complaint-abcd0000-9.json");
    }

    #[test]
    fn two_exports_in_one_second_do_not_share_a_name() {
        let d = std::env::temp_dir().join(format!("miknah-names-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.zip"), b"x").unwrap();
        assert_eq!((fresh(&d, "a", &[".pdf", ".zip"]), fresh(&d, "b", &[".pdf"])), ("a-2".into(), "b".into()));
        let _ = std::fs::remove_dir_all(&d);
    }
}
