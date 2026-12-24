#![forbid(unsafe_code)]

use miknah_literals::json::{read, write, Out};
use miknah_literals::misuse::Misuse;
use miknah_seal::envelope::{self, Doc, Expect, Ident, Owner};
use miknah_seal::names::{Logical, NameKey};
use miknah_store::fault::{Fault, R};
use miknah_store::record::{Kind, Record};
use miknah_store::{annex, archive, atomic, consents, floor, seam, settings, writer};
use std::process::ExitCode;

const EXIT_MISUSE: u8 = 2;
const NAME: &str = "miknah-store-leg";

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect();
    let Some(args) = args else { return misuse(&Misuse::not_text()) };
    miknah_literals::misuse::keep_arguments(&args);
    miknah_literals::trace::entry(NAME, miknah_store::mark::FEATURE, args.first().map_or("", String::as_str));
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let said = match run(&words) {
        None => return misuse(&Misuse::verb(words.first().copied())),
        Some(Ok(mut m)) => {
            m.push(("ok", Out::B(true)));
            Out::O(m)
        }
        Some(Err(f)) => Out::O(vec![("detail", Out::S(f.detail())), ("ok", Out::B(false)), ("token", Out::S(f.name().to_string()))]),
    };
    println!("{}", String::from_utf8_lossy(&write(&said)));
    ExitCode::SUCCESS
}

fn misuse(m: &Misuse) -> ExitCode {
    m.say(NAME);
    ExitCode::from(EXIT_MISUSE)
}

type Members = Vec<(&'static str, Out)>;

fn text(s: impl Into<String>) -> Out {
    Out::S(s.into())
}

fn number(s: &str) -> R<u64> {
    s.parse().map_err(|_| Fault::Form(format!("要一个非负整数:{s:?}")))
}

fn key(s: &str) -> R<[u8; 32]> {
    miknah::hexfmt::decode(s).and_then(|b| b.try_into().ok()).ok_or_else(|| Fault::Form("钥要 0x 加六十四位十六进制".into()))
}

fn doc_of(tag: &str) -> R<Doc> {
    Doc::from_tag(tag).ok_or_else(|| Fault::Kind(format!("没有这一种:{tag:?}")))
}

fn lossy(b: &[u8]) -> Out {
    text(String::from_utf8_lossy(b))
}

fn run(words: &[&str]) -> Option<R<Members>> {
    Some(match words {
        ["kinds"] => Ok(vec![("kinds", Out::A(Kind::ALL.iter().map(|k| Out::O(vec![("box", text(k.home().dir())), ("kind", text(k.word())), ("onDisk", text(k.on_disk())), ("tag", text(k.doc().tag())), ("version", Out::N(k.doc().version().into()))])).collect()))]),
        ["seal", k, tag, owner, at, file, out] => seal(k, tag, owner, at, file, out),
        ["open", k, tag, owner, at, file] => open(k, tag, owner, at, file),
        ["name", k, what, id] => name(k, what, id),
        ["put", at, file] => atomic::read_file(file).and_then(|b| atomic::write_atomic(at, &b)).map(|()| vec![]),
        ["sweep", dir] => atomic::sweep(dir).map(|n| vec![("swept", Out::N(n as u64))]),
        ["write", data, machine, who, now] => hold(data, machine, who, now),
        ["record", file] => atomic::read_file(file).and_then(|b| Record::open(&b)).map(|r| vec![("record", r.row())]),
        ["annex", file] => atomic::read_file(file).map(|b| vec![("id", text(annex::id_of(&b))), ("record", lossy(&annex::record(&b, &"0".repeat(miknah_store::record::SALT_HEX), 1, NAME).seal()))]),
        ["annex-same", id, file] => atomic::read_file(file).and_then(|b| annex::same(id, &b)).map(|()| vec![]),
        ["consent", file, chain, digest, at] => consent(file, chain, digest, at),
        ["floor", file, chain, block, node, at] => landed(file, chain, block, node, at),
        ["setting", file, value] => setting(file, value),
        ["export", data, now, out] => number(now).and_then(|n| archive::export(data, NAME, n)).and_then(|b| atomic::write_atomic(out, &b)).map(|()| vec![]),
        ["import", file, target] => atomic::read_file(file).and_then(|b| archive::import(&b, target, file)).map(|n| vec![("files", Out::N(n as u64))]),
        _ => return None,
    })
}

fn seal(k: &str, tag: &str, owner: &str, at: &str, file: &str, out: &str) -> R<Members> {
    let id = Ident { owner: whose(owner)?, doc: doc_of(tag)?, logical: at.to_string() };
    let mut nonce = [0u8; envelope::NONCE];
    writer::fill_random(&mut nonce)?;
    let sealed = envelope::envelope(&key(k)?, &id, &nonce, &atomic::read_file(file)?)?;
    atomic::write_atomic(out, &sealed)?;
    Ok(vec![])
}

fn whose(owner: &str) -> R<Owner> {
    Owner::parse(owner).ok_or_else(|| Fault::Form(format!("认不出的主人:{owner:?}")))
}

fn open(k: &str, tag: &str, owner: &str, at: &str, file: &str) -> R<Members> {
    let ex = Expect { owner: Some(whose(owner)?), doc: doc_of(tag)?, rel: Some(at.to_string()) };
    Ok(vec![("plain", lossy(&envelope::unseal(&key(k)?, &ex, &atomic::read_file(file)?, file, None)?))])
}

fn name(k: &str, what: &str, id: &str) -> R<Members> {
    let l = match seam::Box_::from_dir(what) {
        Some(seam::Box_::Templates) => Logical::Templates(id),
        Some(seam::Box_::Annexes) => Logical::Annexes(id),
        Some(seam::Box_::Contracts) => Logical::Contracts(id),
        Some(seam::Box_::Cases) => Logical::Cases(id),
        Some(seam::Box_::Packs) => Logical::Packs(id),
        None => return Err(Fault::Kind(format!("没有这一处收纳:{what:?}"))),
    };
    Ok(vec![("name", text(NameKey::new(key(k)?).name(l)))])
}

fn hold(data: &str, machine: &str, who: &str, now: &str) -> R<Members> {
    use std::io::Read;
    writer::machine_at(Some(machine.into()));
    writer::need_writer(data, who, number(now)?)?;
    println!("{}", String::from_utf8_lossy(&write(&Out::O(vec![("writing", Out::B(true))]))));
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    Ok(vec![])
}

fn held<T>(file: &str, of: impl Fn(&[u8]) -> R<T>, none: T) -> R<T> {
    match atomic::read_file(file) {
        Ok(b) => of(&b),
        Err(Fault::Missing(_)) => Ok(none),
        Err(e) => Err(e),
    }
}

fn consent(file: &str, chain: &str, digest: &str, at: &str) -> R<Members> {
    let mut c = held(file, consents::Consents::open, consents::Consents::default())?;
    c.put(consents::Consent { chain: number(chain)?, digest: digest.to_string(), at: number(at)?, own: true, document: None, acknowledged: false });
    atomic::write_atomic(file, &c.seal())?;
    Ok(vec![("rows", Out::N(consents::Consents::open(&c.seal())?.rows.len() as u64))])
}

fn landed(file: &str, chain: &str, block: &str, node: &str, at: &str) -> R<Members> {
    let mut f = held(file, floor::Floors::open, floor::Floors::default())?;
    f.put(floor::Row { chain: number(chain)?, block: number(block)?, node: node.to_string(), at: number(at)? });
    atomic::write_atomic(file, &f.seal())?;
    Ok(vec![("floors", lossy(&f.seal()))])
}

fn setting(file: &str, value: &str) -> R<Members> {
    let mut g = held(file, settings::Global::open, settings::Global::default())?;
    let v = read(value.as_bytes()).map_err(|e| Fault::Form(e.to_string()))?;
    if let Some(on) = v.get("notifyAll") {
        g.notify_all = matches!(on, miknah_literals::json::In::Bool(true));
    }
    if let Some(d) = v.get("exportDir").and_then(miknah_literals::json::In::as_str) {
        g.export_dir = d.to_string();
    }
    atomic::write_atomic(file, &g.seal())?;
    Ok(vec![("settings", lossy(&g.seal()))])
}
