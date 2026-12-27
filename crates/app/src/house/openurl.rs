use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arrived {
    Url(String),
    File(String),
}

impl Arrived {
    pub fn of(given: &str) -> Arrived {
        let g = given.trim();
        if g.get(..SCHEME.len()).is_some_and(|h| h.eq_ignore_ascii_case(SCHEME)) {
            return Arrived::Url(g.to_string());
        }
        let path = g.strip_prefix("file://").map_or_else(|| g.to_string(), unescaped);
        Arrived::File(std::path::absolute(&path).map_or(path, |p| p.display().to_string()))
    }

    pub const fn word(&self) -> &'static str {
        match self {
            Arrived::Url(_) => "url",
            Arrived::File(_) => "file",
        }
    }

    pub fn what(&self) -> &str {
        match self {
            Arrived::Url(w) | Arrived::File(w) => w,
        }
    }

    fn note(&self) -> String {
        format!("{}\n{}", self.word(), self.what())
    }

    fn read(note: &str) -> Option<Arrived> {
        let (word, what) = note.split_once('\n')?;
        let what = what.trim().to_string();
        match word {
            _ if what.is_empty() => None,
            "url" => Some(Arrived::Url(what)),
            "file" => Some(Arrived::File(what)),
            _ => None,
        }
    }
}

const SCHEME: &str = "miknah:";

fn unescaped(text: &str) -> String {
    let b = text.strip_prefix("localhost").unwrap_or(text).as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

static INBOX: Mutex<Vec<Arrived>> = Mutex::new(Vec::new());

pub const fn delivery() -> &'static str {
    crate::house::platform::LINK_DELIVERY
}

static WAKE: Mutex<Option<Box<dyn Fn() + Send + Sync>>> = Mutex::new(None);

pub fn on_arrival(f: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(Box::new(f));
    }
}

pub fn waiting() -> usize {
    INBOX.lock().map(|q| q.len()).unwrap_or(0)
}

pub fn push(url: String) {
    arrive(Arrived::of(&url));
}

pub fn arrive(a: Arrived) {
    if let Ok(mut q) = INBOX.lock() {
        q.push(a);
    }
    if let Ok(w) = WAKE.lock()
        && let Some(f) = w.as_ref()
    {
        f();
    }
}

fn door_dir(root: &str) -> std::path::PathBuf {
    std::path::Path::new(root).join("link-door")
}

static DOOR: Mutex<Option<miknah_os::LockFile>> = Mutex::new(None);

pub fn hold_door(root: &str) -> bool {
    let dir = door_dir(root);
    if std::fs::create_dir_all(&dir).is_err() {
        return true;
    }
    let mut o = miknah_os::Options::new();
    o.read(true).write(true).create(true);
    let Ok(f) = miknah_os::LockFile::open(miknah_os::owner_only(&mut o), &dir.join("open.lock")) else { return true };
    if !miknah_os::lock_now(f.file()) {
        return false;
    }
    let watch = crate::task::start_named("link-door", move || loop {
        for a in take_left(&dir) {
            arrive(a);
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    });
    if watch.is_ok()
        && let Ok(mut d) = DOOR.lock()
    {
        *d = Some(f);
    }
    true
}

pub fn leave(root: &str, a: &Arrived) -> std::io::Result<()> {
    let dir = door_dir(root);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let name = format!("{at:030}-{}", std::process::id());
    let part = dir.join(format!("{name}.part"));
    std::fs::write(&part, a.note().as_bytes())?;
    miknah_os::replace(&part, &dir.join(format!("{name}.url")))
}

fn take_left(dir: &std::path::Path) -> Vec<Arrived> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut left: Vec<std::path::PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "url")).collect();
    left.sort();
    let mut out = Vec::new();
    for p in left {
        if let Ok(s) = std::fs::read_to_string(&p) {
            let _ = std::fs::remove_file(&p);
            out.extend(Arrived::read(&s));
        }
    }
    out
}

pub fn drain() -> Vec<Arrived> {
    match INBOX.lock() {
        Ok(mut q) => std::mem::take(&mut *q),
        Err(_) => Vec::new(),
    }
}

pub fn arm() -> Result<(), String> {
    crate::house::platform::arm_links()
}

#[cfg(test)]
pub(crate) static INBOX_ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_comes_is_told_apart_and_handed_over_in_order_once() {
        let _alone = INBOX_ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let url = Arrived::of(" miknah://open?e=AAAA ");
        assert_eq!(url, Arrived::Url("miknah://open?e=AAAA".into()));
        let whole = |p: &str| Arrived::File(std::path::absolute(p).expect("a path").display().to_string());
        assert_eq!(Arrived::of("/srv/me/x.miknah"), whole("/srv/me/x.miknah"));
        assert_eq!(Arrived::of("file:///srv/%E5%90%88%E5%90%8C%20a.miknah"), whole("/srv/\u{5408}\u{540c} a.miknah"), "victim: one whose file has a Chinese name and does not open");
        assert!(matches!(Arrived::of("x.miknah"), Arrived::File(p) if std::path::Path::new(&p).is_absolute()), "the window that takes it runs in another folder");
        push("miknah://open?e=AAAA".into());
        arrive(Arrived::File("/x.miknah".into()));
        let got = drain();
        assert_eq!(got, vec![url, Arrived::File("/x.miknah".into())]);
        assert!(drain().is_empty());
    }

    fn root(tag: &str) -> std::path::PathBuf {
        let r = std::env::temp_dir().join(format!("miknah-door-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).expect("a root");
        r
    }

    #[test]
    fn the_door_is_held_by_the_first_and_found_held_by_the_next() {
        let r = root("held");
        assert!(hold_door(&r.display().to_string()), "the first holds the door");
        assert!(!hold_door(&r.display().to_string()), "the next finds it held");
    }

    #[test]
    fn what_is_left_at_the_door_comes_out_in_order_once_and_whole() {
        let r = root("left");
        let at = r.display().to_string();
        std::fs::create_dir_all(door_dir(&at)).expect("door");
        let (a, b) = (Arrived::Url("miknah://open?e=FIRST".into()), Arrived::File("/two\u{4e2d}.miknah".into()));
        leave(&at, &a).expect("one left");
        leave(&at, &b).expect("another left");
        std::fs::write(door_dir(&at).join("9-1.part"), b"url\nmiknah://open?e=HALF").expect("half written");
        std::fs::write(door_dir(&at).join("0.url"), b"what\nis this").expect("a word not known");
        assert_eq!(take_left(&door_dir(&at)), vec![a, b]);
        assert!(take_left(&door_dir(&at)).is_empty(), "taken once");
        assert!(door_dir(&at).join("9-1.part").exists(), "one still being written is not read");
    }
}
