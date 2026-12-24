#![forbid(unsafe_code)]

use miknah_literals::misuse::Misuse;
use std::process::ExitCode;

use miknah_literals::json::{Out, write};
use miknah_zikaron as a4;
use a4::fault::{Absent, Fault};
use a4::seam;

#[allow(dead_code)]
const EXIT_OK: u8 = 0;
const EXIT_MISUSE: u8 = 2;

fn main() -> ExitCode {
    let Some(args) = argv() else {
        return misuse(&Misuse::not_text());
    };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry("mkz", miknah_zikaron::mark::FEATURE, args.first().map(String::as_str).unwrap_or(""));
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

fn print(v: &Out) {
    write_out(&write(v));
}


fn misuse(m: &Misuse) -> ExitCode {
    m.say("mkz");
    ExitCode::from(EXIT_MISUSE)
}


fn write_out(bytes: &[u8]) {
    use std::io::Write;
    let out = std::io::stdout();
    let mut h = out.lock();
    if h.write_all(bytes).is_err() || h.flush().is_err() {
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
    Ok(Flags { pairs: miknah_literals::schema::read_pairs(args.get(1..).unwrap_or_default())? })
}

mod register {
    use miknah_literals::schema::{Arg, Verb};
    #[allow(unused_imports)]
    use miknah_literals::schema::{T_ARR, T_BOOL, T_INT, T_PATH, T_STR};

    const C_SHEET: &str = "courtevidence/1 · 清单判定与 manifest(b)(miknah-evidence)";

    pub const COMMON: &[&str] = &["E_ZK_IO"];

    pub const ALL: &[Verb] = &[
        Verb::new(
            "status",
            &[Arg::opt("--home", T_PATH), Arg::opt("--machine", T_PATH)],
            &["E_ZK_INDEX_FORM", "E_ZK_INDEX_SHAPE"],
            &[],
        ),
        Verb::new(
            "kits",
            &[Arg::opt("--home", T_PATH), Arg::opt("--machine", T_PATH)],
            &["E_ZK_INDEX_FORM", "E_ZK_INDEX_SHAPE"],
            &[],
        ),
        Verb::new(
            "pack",
            &[
                Arg::opt("--home", T_PATH),
                Arg::opt("--kit", T_STR),
                Arg::opt("--machine", T_PATH),
                Arg::opt("--file", T_PATH),
                Arg::opt("--media-type", T_STR),
                Arg::opt("--party", T_STR),
                Arg::opt("--subject-file", T_PATH),
                Arg::opt("--note", T_STR),
            ],
            &["E_ZK_INDEX_FORM", "E_ZK_INDEX_SHAPE", "E_ZK_NO_SUCH_KIT", "E_ZK_PACK"],
            &[C_SHEET],
        ),
        Verb::new(
            "held",
            &[Arg::need("--manifest-file", T_PATH), Arg::need("--origins-file", T_PATH)],
            &["E_EVIDENCE_CHANGED", "E_EVIDENCE_LIST", "E_ZK_PACK"],
            &[],
        ),
        Verb::plain("schema", &[]),
    ];
}

fn known(verb: &str) -> bool {
    register::ALL.iter().any(|v| v.verb == verb)
}

fn run(args: &[String]) -> Result<Out, Misuse> {
    let verb = args.first().ok_or_else(|| Misuse::verb(None))?.as_str();
    if !known(verb) {
        return Err(Misuse::verb(Some(verb)));
    }
    let f = flags(args)?;
    miknah_literals::schema::form_gate(register::ALL, verb, &f.pairs)?;
    match verb {
        "schema" => {
            let mut rows = miknah_literals::schema::out_rows(miknah_literals::schema::register(
                &miknah_literals::schema::version("mkz"),
                register::ALL,
                register::COMMON,
            ));
            rows.push(("ok", Out::B(true)));
            Ok(Out::O(rows))
        }
        "status" => Ok(status(&f)?),
        "kits" => Ok(kits(&f)?),
        "pack" => Ok(pack(&f)?),
        "held" => held(&f),
        _ => Err(Misuse::verb(Some(verb))),
    }
}

fn refuse(e: &Fault) -> Out {
    Out::O(vec![
        ("detail", Out::S(e.detail())),
        ("ok", Out::B(false)),
        ("token", Out::S(e.name().to_string())),
    ])
}

fn absent_rows(a: &Absent) -> Vec<(&'static str, Out)> {
    vec![
        ("absent", Out::S(a.name().to_string())),
        ("detail", Out::S(a.detail())),
    ]
}

fn home(f: &Flags) -> Result<String, Out> {
    f.one("--home").map_or_else(|| a4::place::base().map_err(|e| refuse(&e)), |h| Ok(h.to_string()))
}

fn manual(f: &Flags) -> Option<String> {
    f.one("--machine").map(str::to_string)
}

fn status(f: &Flags) -> Result<Out, Misuse> {
    let home = match home(f) {
        Ok(h) => h,
        Err(said) => return Ok(said),
    };
    let m = manual(f);
    match a4::survey(&home, m.as_deref()) {
        Err(e) => match e.absent() {
            Some(a) => {
                let mut rows = absent_rows(a);
                rows.push(("connected", Out::B(false)));
                if let Some(at) = a.at() {
                    rows.push(("at", Out::S(at.to_string())));
                }
                rows.push(("ok", Out::B(true)));
                rows.sort_by(|x, y| x.0.cmp(y.0));
                Ok(Out::O(rows))
            }
            None => Ok(refuse(&e)),
        },
        Ok(s) => {
            let mut rows = vec![
                ("at", Out::S(s.link.at.clone())),
                ("connected", Out::B(true)),
                ("count", Out::N(s.kits.len() as u64)),
                ("layer", Out::S(s.link.layer.name().to_string())),
                ("ok", Out::B(true)),
            ];
            if let Some(a) = &s.absent {
                rows.extend(absent_rows(a));
            }
            rows.sort_by(|x, y| x.0.cmp(y.0));
            Ok(Out::O(rows))
        }
    }
}

fn kits(f: &Flags) -> Result<Out, Misuse> {
    let home = match home(f) {
        Ok(h) => h,
        Err(said) => return Ok(said),
    };
    let m = manual(f);
    match a4::survey(&home, m.as_deref()) {
        Err(e) => match e.absent() {
            Some(a) => {
                let mut rows = absent_rows(a);
                rows.push(("connected", Out::B(false)));
                rows.push(("kits", Out::A(Vec::new())));
                rows.push(("ok", Out::B(true)));
                rows.sort_by(|x, y| x.0.cmp(y.0));
                Ok(Out::O(rows))
            }
            None => Ok(refuse(&e)),
        },
        Ok(s) => {
            let list: Vec<Out> = s
                .kits
                .iter()
                .map(|k| {
                    Out::O(vec![
                        ("contents", Out::N(k.contents.len() as u64)),
                        ("created", Out::N(k.created)),
                        ("id", Out::S(k.id.clone())),
                        ("link", Out::S(k.link.clone())),
                        ("noteMd", Out::S(k.note_md.clone())),
                        ("path", Out::S(k.path.clone())),
                        ("root", Out::S(k.root.clone())),
                    ])
                })
                .collect();
            let mut rows = vec![
                ("at", Out::S(s.link.at.clone())),
                ("connected", Out::B(true)),
                ("kits", Out::A(list)),
                ("layer", Out::S(s.link.layer.name().to_string())),
                ("ok", Out::B(true)),
            ];
            if let Some(a) = &s.absent {
                rows.extend(absent_rows(a));
            }
            rows.sort_by(|x, y| x.0.cmp(y.0));
            Ok(Out::O(rows))
        }
    }
}

fn pack(f: &Flags) -> Result<Out, Misuse> {
    let home = match home(f) {
        Ok(h) => h,
        Err(said) => return Ok(said),
    };
    let media = f.one("--media-type").unwrap_or(seam::MEDIA_DEFAULT).to_string();
    let party = f.one("--party").unwrap_or("").to_string();
    let subject_ref = match f.one("--subject-file") {
        None => miknah_galeed::Value::Null,
        Some(at) => {
            let bytes = std::fs::read(at).map_err(|_| Misuse::unreadable(at, miknah_literals::misuse::UNREADABLE))?;
            miknah_galeed::canon::read_open(&bytes).ok_or_else(|| Misuse::unreadable(at, miknah_literals::misuse::NOT_JSON))?
        }
    };
    let note = f.one("--note").map(str::to_string);
    let loose = f.one("--file").map(std::path::Path::new);

    let kit = match f.one("--kit") {
        None => None,
        Some(id) => match a4::survey(&home, manual(f).as_deref()).and_then(|s| s.absent.clone().map_or(Ok(()), |a| Err(a.into())).and_then(|()| a4::index::pick(&s.kits, id).cloned())) {
            Ok(k) => Some(k),
            Err(e) => return Ok(refuse(&e)),
        },
    };
    if kit.is_none() && loose.is_none() {
        return Err(Misuse::missing("--kit"));
    }
    let got = match a4::pack::gathered(kit.as_ref(), loose, &media) {
        Ok(g) => g,
        Err(e) => return Ok(refuse(&e)),
    };
    let (_m, bytes, digest) = match a4::pack::manifest(subject_ref, &party, got.files.clone(), note) {
        Ok(x) => x,
        Err(t) => return Ok(Out::O(vec![("ok", Out::B(false)), ("token", Out::S(t.name().to_string()))])),
    };
    let items: Vec<Out> = got
        .files
        .iter()
        .map(|x| {
            Out::O(vec![
                ("bytes", Out::N(x.bytes())),
                ("mediaType", Out::S(x.media_type().to_string())),
                ("name", Out::S(x.name().to_string())),
                ("sha256", Out::S(x.sha256().to_string())),
                ("was", Out::S(got.origins.was_of(x.name()).unwrap_or(x.name()).to_string())),
            ])
        })
        .collect();
    let twice = got.already.iter().map(|a| Out::O(vec![("name", Out::S(a.name.clone())), ("was", Out::S(a.was.clone()))])).collect();
    Ok(Out::O(vec![
        ("already", Out::A(twice)),
        ("files", Out::A(items)),
        ("fromKit", Out::N(got.from_kit as u64)),
        ("links", Out::A(got.links.into_iter().map(Out::S).collect())),
        ("manifest", Out::S(hex_of(&digest))),
        ("ok", Out::B(true)),
        ("origins", got.origins.face()),
        ("sheet", Out::S(String::from_utf8_lossy(&bytes).into_owned())),
    ]))
}

fn held(f: &Flags) -> Result<Out, Misuse> {
    let read = |k: &str| {
        let at = f.need(k)?;
        std::fs::read(&at).map_err(|_| Misuse::unreadable(&at, miknah_literals::misuse::UNREADABLE))
    };
    let (manifest, origins) = (read("--manifest-file")?, read("--origins-file")?);
    let origins = miknah_literals::json::read(&origins).ok().and_then(|v| a4::origins::Origins::read(&v)).ok_or_else(|| Misuse::bad("--origins-file", "", miknah_literals::misuse::NOT_JSON))?;
    Ok(match a4::origins::held(&origins, &manifest) {
        Ok(h) => Out::O(vec![("files", Out::N(h.files().len() as u64)), ("ok", Out::B(true))]),
        Err((token, detail)) => Out::O(vec![("detail", Out::S(detail)), ("ok", Out::B(false)), ("token", Out::S(token))]),
    })
}

fn hex_of(b: &[u8; 32]) -> String {
    let mut s = String::with_capacity(2 + 64);
    s.push_str("0x");
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}
