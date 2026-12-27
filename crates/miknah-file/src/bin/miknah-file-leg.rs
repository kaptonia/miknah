#![forbid(unsafe_code)]

use miknah_file::{class, documents, media, open, texts, Refusal, Spot};
use miknah_literals::json::{write, Out};
use miknah_literals::misuse::{Lang, Misuse};
use std::path::Path;
use std::process::ExitCode;

const EXIT_MISUSE: u8 = 2;
const NAME: &str = "miknah-file-leg";

type Said = Result<Vec<(&'static str, Out)>, Refusal>;

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect();
    let Some(args) = args else { return misuse(&Misuse::not_text()) };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry(NAME, miknah_file::mark::FEATURE, args.first().map_or("", String::as_str));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match words.as_slice() {
        ["read", file] => read(file),
        ["text", pasted] => texts::read(pasted).map(|t| vec![("kind", text(t.kind().name()))]),
        ["media", file] => bytes(file).map(|b| media::of(&b)).map(|m| vec![("extension", text(m.extension())), ("opens", Out::B(m.opens()))]),
        ["classes", lang @ ("zh" | "en"), file] => classes(if *lang == "zh" { Lang::Zh } else { Lang::En }, file),
        ["export", file, dir] => export(file, dir),
        ["save", from, to] => bytes(from).and_then(|b| documents::save(&Spot::Own(Path::new(to).to_path_buf()), &b)).map(|()| vec![]),
        _ => return misuse(&Misuse::verb(words.first().copied())),
    };
    let answer = match said {
        Ok(mut m) => {
            m.push(("ok", Out::B(true)));
            m
        }
        Err(r) => vec![("detail", text(r.detail())), ("ok", Out::B(false)), ("token", text(r.token()))],
    };
    println!("{}", String::from_utf8_lossy(&write(&Out::O(answer))));
    ExitCode::SUCCESS
}

fn misuse(m: &Misuse) -> ExitCode {
    m.say(NAME);
    ExitCode::from(EXIT_MISUSE)
}

fn text(s: impl Into<String>) -> Out {
    Out::S(s.into())
}

fn bytes(file: &str) -> Result<Vec<u8>, Refusal> {
    std::fs::read(file).map_err(|e| Refusal::Unreadable(format!("{file}: {e}")))
}

fn read(file: &str) -> Said {
    let o = open(Path::new(file))?;
    Ok(vec![("bytes", Out::N(o.bytes.len() as u64)), ("kind", text(o.document.kind().word()))])
}

fn classes(l: Lang, file: &str) -> Said {
    let o = open(Path::new(file))?;
    let types = o.document.payload().map(|p| p.terms.claim_types.clone()).unwrap_or_default();
    let coin = class::Coin { name: "USDC", decimals: Some(6) };
    Ok(vec![("classes", Out::A(types.iter().enumerate().map(|(i, c)| text(class::document(i, c, l, coin))).collect()))])
}

fn export(file: &str, dir: &str) -> Said {
    let o = open(Path::new(file))?;
    let files = match o.document.payload() {
        Some(p) => documents::export(p, Path::new(dir))?,
        None => vec![],
    };
    Ok(vec![("files", Out::A(files.into_iter().map(|(f, _)| Out::O(vec![("name", text(f.name)), ("sha256", text(f.sha256))])).collect()))])
}
