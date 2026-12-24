use std::path::PathBuf;

pub const PHRASE: &str = "test test test test test test test test test test test junk";
pub const SERVING: &str = "0xefdd9ca0e063bd6974d8fa944a747620fe7032e3";
pub const PAYING: &str = "0xf3fe7d5b8841e20caa44a093645381e1f076d40c";

static RUN: std::sync::OnceLock<crate::places::Places> = std::sync::OnceLock::new();

#[track_caller]
pub(crate) fn hold_for_run(p: crate::places::Places) {
    let held = RUN.get_or_init(|| p.clone());
    taken(true, Some(held), &p);
}

#[track_caller]
pub(crate) fn taken(took: bool, now: Option<&crate::places::Places>, asked: &crate::places::Places) {
    if let Some(why) = not_taken(took, now, asked) {
        panic!("{}: {why}", std::panic::Location::caller());
    }
}

pub fn not_taken(took: bool, now: Option<&crate::places::Places>, asked: &crate::places::Places) -> Option<String> {
    match now {
        _ if took => None,
        Some(n) if same(n, asked) => None,
        n => Some(format!("the data place {asked:?} was not taken: it is already {n:?} (read before it was set, or set by another test in this process)")),
    }
}

pub fn same(a: &crate::places::Places, b: &crate::places::Places) -> bool {
    a.key_account == b.key_account && a.machine_dir == b.machine_dir && a.user_home == b.user_home
}

#[track_caller]
pub(crate) fn not_the_product_place() {
    if let Some(why) = product_place_outside(miknah_os::data_dir().ok().as_deref(), &std::env::temp_dir()) {
        panic!("{}: {why}", std::panic::Location::caller());
    }
}

pub fn product_place_outside(place: Option<&std::path::Path>, temp: &std::path::Path) -> Option<String> {
    let place = place?;
    let under = |root: &std::path::Path| place.starts_with(root) || nearest(place).starts_with(nearest(root));
    (!under(temp)).then(|| format!("the data place was read before any was set, and the product's own place {} is outside the temporary directory {}; set miknah_vault::places first, or run with HOME under the temporary directory", place.display(), temp.display()))
}

fn nearest(p: &std::path::Path) -> PathBuf {
    let mut at = p.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(&at) {
            return rest.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        match (at.file_name().map(|f| f.to_os_string()), at.parent().map(std::path::Path::to_path_buf)) {
            (Some(name), Some(up)) => {
                rest.push(name);
                at = up;
            }
            _ => return p.to_path_buf(),
        }
    }
}

pub(crate) fn held() -> Option<&'static crate::places::Places> {
    RUN.get()
}

fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("miknah-vault-machine-{}", std::process::id()))
}

fn store_dir() -> PathBuf {
    std::env::temp_dir().join(format!("miknah-store-machine-{}", std::process::id()))
}

fn words_dir() -> PathBuf {
    std::env::temp_dir().join(format!("miknah-vault-words-{}", std::process::id()))
}

pub fn clear() {
    for d in [dir(), store_dir(), words_dir()] {
        let _ = std::fs::remove_dir_all(d);
    }
}

pub fn fresh() -> String {
    crate::glue::take_turn();
    crate::kdf::set_light(None);
    let ours = dir();
    hold_for_run(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(ours.clone()), user_home: None });
    miknah_store::writer::machine_at(Some(store_dir()));
    let d = crate::home::machine_dir().expect("the test machine directory");
    let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let under_tmp = d.starts_with(std::env::temp_dir()) || std::fs::canonicalize(d.parent().unwrap_or(&d)).is_ok_and(|p| p.starts_with(&tmp));
    let home_tmp = std::env::var_os(miknah_os::HOME_VAR).map(PathBuf::from).is_some_and(|h| d.starts_with(&h) && (h.starts_with(std::env::temp_dir()) || h.starts_with(&tmp)));
    assert!(d == ours || under_tmp || home_tmp, "the test machine directory {} is not under the temporary directory", d.display());
    let data = d.display().to_string();
    crate::keybox::lock();
    miknah_store::writer::let_go(&data);
    crate::tokens::forget(&data);
    crate::local::forget_labels();
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("the test machine directory");
    crate::records::bind(&data).expect("the run binds the test machine directory");
    data
}

pub const PIN: &str = "48261537";

pub fn landed() -> (String, crate::session::Session) {
    let data = fresh();
    crate::onboard::land(&data, crate::onboard::Mode::First, miknah_store::vault::Seat::Serving, "主钥", false, crate::onboard::Source::Words(PHRASE), PIN, None, None, 900).expect("a first run");
    let mut s = crate::session::Session::locked(&data);
    s.unlock(PIN).expect("opens");
    (data, s)
}

pub fn paper() -> crate::paper::Paper {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = words_dir();
    std::fs::create_dir_all(&dir).expect("a folder for the words");
    let at = dir.join(format!("{n}.txt"));
    let _ = std::fs::remove_file(&at);
    crate::paper::Paper::at(&at.display().to_string()).expect("a free name")
}

pub fn words_in(file: &str) -> String {
    let text = std::fs::read_to_string(file).expect("the words' file");
    let _ = std::fs::remove_file(file);
    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use crate::places::{Places, ACCOUNT};
    use std::path::PathBuf;

    fn at(dir: &str) -> Places {
        Places { key_account: ACCOUNT.to_string(), machine_dir: Some(PathBuf::from(dir)), user_home: None }
    }

    #[test]
    fn a_place_set_again_to_another_and_a_read_of_the_products_own_place_are_not_silent() {
        assert_eq!(super::not_taken(true, Some(&at("/t/a")), &at("/t/a")), None);
        assert_eq!(super::not_taken(false, Some(&at("/t/a")), &at("/t/a")), None, "the same place again is no change");
        assert!(super::not_taken(false, Some(&at("/t/a")), &at("/t/b")).is_some(), "victim: a test that set its own place and silently used another test's");
        let temp = std::env::temp_dir();
        assert_eq!(super::product_place_outside(Some(&temp.join("home/Library/Application Support/MIKNAH")), &temp), None);
        assert_eq!(super::product_place_outside(None, &temp), None, "no home: no place to land on");
        let real = PathBuf::from("/miknah-no-such-home/Library/Application Support/MIKNAH");
        assert!(super::product_place_outside(Some(&real), &temp).is_some(), "victim: one whose real key box a test opens with a test passcode");
    }
}
