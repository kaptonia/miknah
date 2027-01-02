#![windows_subsystem = "windows"]

#![forbid(unsafe_code)]

use miknah_literals::misuse::Misuse;
use std::process::ExitCode;

use app::house::drive::{self, Run};
use app::house::i18n::{self, Lang};
use app::house::seam;
use miknah_literals::json::{Out, write};
use miknah_ui::report;

const EXIT_MISUSE: u8 = 2;
const FILE_BOUND: u64 = 16 * 1024 * 1024;

fn main() -> ExitCode {
    if (!stderr_unread() || window_route(argv().as_deref()))
        && let Some(code) = app::window::refuse_data()
    {
        return ExitCode::from(u8::try_from(code).unwrap_or(EXIT_MISUSE));
    }
    miknah_ui::trace::install(miknah_literals::trace::mark_code);
    app::cli_port::install();
    let console = app::house::platform::console();
    let Some(args) = argv() else {
        return misuse(&Misuse::not_text());
    };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry("miknah-app", app::house::mark::FEATURE, args.first().map(String::as_str).unwrap_or(""));
    app::own::update_host_taken();
    if args.is_empty() || args[0].starts_with("--") {
        return if launched_as_window() || !console { gui(&args) } else { misuse(&Misuse::verb(None)) };
    }
    if args[0] == seam::V_WINDOW {
        return gui(&args[1..]);
    }
    match run(&args) {
        Ok(v) => {
            print(&v);
            ExitCode::from(miknah_literals::schema::exit_of(&v))
        }
        Err(m) => misuse(&m),
    }
}

fn argv() -> Option<Vec<String>> {
    std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect()
}

fn window_route(args: Option<&[String]>) -> bool {
    match args {
        Some(a) if a.is_empty() || a[0].starts_with("--") => launched_as_window() || !app::house::platform::console(),
        Some(a) => a[0] == seam::V_WINDOW,
        None => false,
    }
}

#[cfg(unix)]
fn stderr_unread() -> bool {
    use std::os::fd::AsFd;
    app::platform::unread(std::io::stderr().as_fd())
}

#[cfg(not(unix))]
fn stderr_unread() -> bool {
    false
}

fn launched_as_window() -> bool {
    std::env::var(seam::ENV_LAUNCH).is_ok_and(|v| v == seam::V_WINDOW)
}

fn print(v: &Out) {
    write_out(&write(v));
}


fn misuse(m: &Misuse) -> ExitCode {
    m.say("miknah-app");
    ExitCode::from(EXIT_MISUSE)
}


fn write_out(bytes: &[u8]) {
    use std::io::Write;
    let out = std::io::stdout();
    let mut h = out.lock();
    if h.write_all(&miknah_literals::echo::scrub(bytes)).is_err() || h.flush().is_err() {
        std::process::exit(EXIT_MISUSE as i32);
    }
}

struct Flags {
    pairs: Vec<(String, String)>,
}

impl Flags {
    fn one(&self, k: &str) -> Option<&str> {
        self.pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
    fn need(&self, k: &str) -> Result<String, Misuse> {
        self.one(k).map(str::to_string).ok_or_else(|| Misuse::missing(k))
    }
}

fn flags(args: &[String]) -> Result<Flags, Misuse> {
    Ok(Flags { pairs: miknah_literals::schema::read_pairs(args)? })
}

fn read_bounded(path: &str) -> Result<Vec<u8>, Misuse> {
    let m = std::fs::metadata(path).map_err(|_| Misuse::unreadable(path, miknah_literals::misuse::UNREADABLE))?;
    if !m.is_file() || m.len() > FILE_BOUND {
        return Err(Misuse::unreadable(path, miknah_literals::misuse::TOO_BIG));
    }
    std::fs::read(path).map_err(|_| Misuse::unreadable(path, miknah_literals::misuse::UNREADABLE))
}

mod register {
    use miknah_literals::schema::{Arg, Verb};
    #[allow(unused_imports)]
    use miknah_literals::schema::{T_ARR, T_BOOL, T_INT, T_PATH, T_STR};

    use app::house::seam;

    pub const COMMON: &[&str] = &["E_APP_IO"];

    pub const ALL: &[Verb] = &[
        Verb::plain(seam::V_SCHEMA, &[]),
        Verb::plain(seam::V_FORM, &[]),
        Verb::plain(seam::V_SKIN, &[]),
        Verb::new(seam::V_I18N, &[Arg::opt("--lang", T_STR)], &["E_APP_I18N"], &[]),
        Verb::new(
            seam::V_DRIVE,
            &[
                Arg::need("--data", T_PATH),
                Arg::need("--script", T_PATH),
                Arg::opt("--lang", T_STR),
                Arg::opt("--budget-ms", T_INT),
                Arg::opt("--now", T_INT),
                Arg::opt("--passcode", T_STR),
                Arg::opt("--zone-offset", T_STR),
            ],
            &["E_APP_SCRIPT"],
            &[],
        ),
        Verb::new(seam::V_BUNDLE, &[Arg::need("--at", T_PATH), Arg::opt("--from", T_PATH)], &["E_APP_IO"], &[]),
        Verb::window(seam::V_WINDOW, &[Arg::opt("--data", T_PATH), Arg::opt("--lang", T_STR), Arg::opt(seam::OPEN, T_STR)], &["E_APP_NO_DATA"], &[]),
    ];
}

fn known(verb: &str) -> bool {
    register::ALL.iter().any(|v| v.verb == verb)
}

fn run(args: &[String]) -> Result<Out, Misuse> {
    let verb = args[0].as_str();
    if !known(verb) {
        return Err(Misuse::verb(Some(verb)));
    }
    let f = flags(&args[1..])?;
    miknah_literals::schema::form_gate(register::ALL, verb, &f.pairs)?;
    match verb {
        seam::V_SCHEMA => {
            let mut rows = miknah_literals::schema::out_rows(miknah_literals::schema::register(
                &miknah_literals::schema::version("miknah-app"),
                register::ALL,
                register::COMMON,
            ));
            rows.push(("ok", Out::B(true)));
            rows.extend(app::house::vocab::schema_rows());
            for (k, v) in rows.iter_mut() {
                if *k != "register" {
                    continue;
                }
                if let Out::A(verbs) = v {
                    for row in verbs.iter_mut() {
                        if let Out::O(m) = row {
                            if m.iter().any(|(k, x)| *k == "verb" && matches!(x, Out::S(n) if n == seam::V_DRIVE)) {
                                m.push(("steps", Out::A(app::house::action::Action::ALL.iter().map(|x| Out::S(x.name().to_string())).collect())));
                            }
                        }
                    }
                }
            }
            Ok(Out::O(rows))
        }
        seam::V_FORM => Ok(app::window::form_answer()),
        seam::V_SKIN => Ok(skin_answer()),
        seam::V_I18N => i18n_answer(&f),
        seam::V_DRIVE => drive_answer(&f),
        seam::V_BUNDLE => bundle_answer(&f),
        _ => Err(Misuse::verb(Some(verb))),
    }
}

fn bundle_answer(f: &Flags) -> Result<Out, Misuse> {
    let at = f.need("--at")?;
    let from = match f.one("--from") {
        Some(p) => std::path::PathBuf::from(p),
        None => std::env::current_exe().map_err(|_| Misuse::missing("--from"))?,
    };
    Ok(match app::house::bundle::lay_out(&at, &from) {
        Err(e) => refuse("E_APP_IO", e),
        Ok(l) => Out::O(vec![("app", Out::S(l.app)), ("bundleId", Out::S(miknah_literals::literals::BUNDLE_ID.to_string())), ("cli", Out::S(l.cli)), ("executable", Out::S(l.exe)), ("ok", Out::B(true)), ("plist", Out::S(l.plist)), ("scheme", Out::S(miknah_literals::literals::URL_SCHEME.to_string()))]),
    })
}

fn watch(budget_ms: u64) -> Result<(), String> {
    drive::watch(budget_ms, |said| {
        let v = refuse("E_APP_SCRIPT", said);
        print(&v);
        std::process::exit(i32::from(miknah_literals::schema::exit_of(&v)));
    })
}

fn refuse(token: &'static str, detail: String) -> Out {
    miknah_cli::answer::refuse(&miknah_cli::fault::Fault::named(token, detail))
}

fn skin_answer() -> Out {
    let hex = |c: u32| Out::S(format!("#{c:06x}"));
    let keys: Vec<Out> = report::key_rows()
        .into_iter()
        .map(|(name, fill, text, line)| {
            Out::O(vec![
                ("fill", hex(fill)),
                ("line", hex(line)),
                ("role", Out::S(name.to_string())),
                ("text", hex(text)),
            ])
        })
        .collect();
    let found = miknah_ui::fonts::find();
    let faces: Vec<Out> = miknah_ui::fonts::Role::ALL
        .iter()
        .map(|r| {
            let mut m = vec![("role", Out::S(r.as_str().to_string()))];
            match found.face(*r) {
                Some(f) => {
                    m.push(("file", Out::S(f.file.to_string())));
                    m.push(("index", Out::N(f.index as u64)));
                    m.push(("place", Out::S(f.place.as_str().to_string())));
                    m.push(("path", Out::S(f.path.as_ref().map(|x| x.display().to_string()).unwrap_or_default())));
                    m.push((
                        "licence",
                        Out::S(f.licence().unwrap_or("system").to_string()),
                    ));
                }
                None => m.push(("file", Out::S(String::new()))),
            }
            m.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(m)
        })
        .collect();
    let mut looks: Vec<(&'static str, Out)> = Vec::new();
    for l in report::LOOKS {
        let mut rows: Vec<(&'static str, Out)> = report::token_rows()
            .into_iter()
            .filter(|(look, ..)| *look == l)
            .map(|(_, name, rgb, a)| {
                let mut cell = vec![("hex", hex(rgb))];
                if a < 255 {
                    cell.push(("alpha", Out::N(a as u64)));
                }
                cell.sort_by(|x, y| x.0.cmp(y.0));
                (name, Out::O(cell))
            })
            .collect();
        rows.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        rows.push(("distinct", Out::N(report::look_distinct(l) as u64)));
        rows.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        looks.push((l, Out::O(rows)));
    }
    Out::O(vec![
        ("fonts", Out::A(faces)),
        ("keys", Out::A(keys)),
        ("looks", Out::O(looks)),
        ("ok", Out::B(true)),
    ])
}

fn i18n_answer(f: &Flags) -> Result<Out, Misuse> {
    let lang = f.one("--lang").map(|l| i18n::lang_of(l).ok_or_else(|| bad_lang(l))).transpose()?;
    let trouble = app::lang::trouble();
    let mut m = vec![("checked", Out::B(app::lang::empty_is_named())), ("count", Out::N(app::lang::TABLE.len() as u64)), ("ok", Out::B(trouble.is_empty() && app::lang::empty_is_named())), ("trouble", Out::A(trouble.into_iter().map(Out::S).collect()))];
    if let Some(lang) = lang {
        let words = app::lang::TABLE.iter().map(|(k, zh, en)| Out::O(vec![("key", Out::S(format!("{k:?}"))), ("text", Out::S(if lang == Lang::Zh { zh } else { en }.to_string()))]));
        m.push(("words", Out::A(words.collect())));
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Ok(Out::O(m))
}

fn zone_probe(f: &Flags) -> Result<(), Misuse> {
    let Some(v) = f.one("--zone-offset") else { return Ok(()) };
    let p = if v == "unread" {
        miknah_contracts::when::Probe::Unread
    } else {
        miknah_contracts::when::Probe::Offset(v.parse::<i64>().map_err(|_| Misuse::bad("--zone-offset", v, miknah_literals::misuse::said("要是秒数(东为正)或 unread", "seconds (east positive) or unread")))?)
    };
    miknah_contracts::when::inject(p);
    Ok(())
}

fn drive_answer(f: &Flags) -> Result<Out, Misuse> {
    let (data, script) = (f.need("--data")?, f.need("--script")?);
    miknah_os::own::links_go_in(&std::path::Path::new(&data).with_file_name("cli-links"));
    let lang = f.one("--lang").map_or(Ok(Lang::Zh), |l| i18n::lang_of(l).ok_or_else(|| bad_lang(l)))?;
    let whole = |k: &str, unset: u64| f.one(k).map_or(Ok(unset), |s| s.parse::<u64>().map_err(|_| Misuse::not_int(k, s)));
    let (budget_ms, now) = (whole("--budget-ms", 4000)?, whole("--now", 0)?);
    let bytes = read_bounded(&script)?;
    zone_probe(f)?;
    if let Err(e) = watch(budget_ms) {
        return Ok(refuse("E_APP_SCRIPT", e));
    }
    let r = Run { data: &data, lang, budget_ms, now, passcode: f.one("--passcode").map(str::to_string) };
    Ok(match drive::run(&bytes, &r) {
        Ok(d) => drive::rows(&d),
        Err(e) => refuse("E_APP_SCRIPT", e),
    })
}

fn gui(args: &[String]) -> ExitCode {
    let f = match flags(args) {
        Ok(f) => f,
        Err(m) => return misuse(&m),
    };
    if let Err(m) = miknah_literals::schema::form_gate(register::ALL, seam::V_WINDOW, &f.pairs) {
        return misuse(&m);
    }
    let data = f.one("--data").map(str::to_string);
    if let Some(l) = f.one("--lang") {
        match i18n::lang_of(l) {
            Some(x) => {
                i18n::set(x);
                app::lang::set(x);
            }
            None => return misuse(&bad_lang(l)),
        }
    }
    if let Some(data) = &data {
        if let Err(e) = app::records::bind(data) {
            app::house::platform::alert(e.said());
            let out = refuse("E_APP_NO_DATA", format!("{} · {}", e.said(), e.tail()));
            print(&out);
            return ExitCode::from(miknah_literals::schema::exit_of(&out));
        }
    }
    let given = f.one(seam::OPEN).map(app::house::openurl::Arrived::of);
    if let Ok(root) = app::house::data()
        && !app::house::openurl::hold_door(&root)
        && let Some(a) = &given
        && app::house::openurl::leave(&root, a).is_ok()
    {
        return ExitCode::SUCCESS;
    }
    if let Some(a) = given {
        app::house::openurl::arrive(a);
    }
    if let Err(e) = app::house::openurl::arm() {
        app::house::platform::alert(&e);
    }
    ExitCode::from(u8::try_from(app::window::run()).unwrap_or(EXIT_MISUSE))
}

fn bad_lang(given: &str) -> Misuse {
    Misuse::bad("--lang", given, miknah_literals::misuse::said("要是 zh 或 en", "zh or en"))
}
