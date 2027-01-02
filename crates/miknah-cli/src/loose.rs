use miknah_file::read::{self, Document};
use miknah_galeed::hash::{hex_encode, sha256};
use miknah_literals::json::Out;
use miknah_literals::literals as lit;

use crate::answer::{ok, s, strs};
use crate::args::Args;
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::out::Answer;
use crate::shared::Flags;

fn flags(a: &Args) -> Flags {
    let argv: Vec<String> = std::env::args_os().skip(2).map(|x| x.to_string_lossy().into_owned()).collect();
    let all: Vec<String> = std::iter::once(a.verb().to_string()).chain(argv.iter().cloned()).collect();
    let f = Flags::read(&argv).unwrap_or_else(|m| crate::verbwire::misused(m, &all));
    crate::shared::shape(a.verb(), &f).unwrap_or_else(|m| crate::verbwire::misused(m, &all));
    f
}

fn answered(r: R<Out>) -> Answer {
    crate::verbwire::answer_of(&r.unwrap_or_else(|e| crate::answer::refuse(&e)))
}

fn judged(e: Option<&Fault>) -> Out {
    let mut m = vec![("ok", Out::B(e.is_none()))];
    if let Some(e) = e {
        m.push(("token", s(e.token())));
        if let Fault::Down { index: Some(i), .. } = e {
            m.push(("index", Out::N(*i)));
        }
    }
    Out::O(m)
}

pub fn file_read(a: &Args) -> Answer {
    let f = flags(a);
    answered(f.need("--file").and_then(read_one))
}

fn read_one(path: &str) -> R<Out> {
    let cap = miknah_literals::constants::PACK_MAX_BYTES;
    let bytes = crate::book::read_file(path, cap)?;
    let mut m = vec![("bytes", Out::N(bytes.len() as u64)), ("sha256", s(hex_encode(&sha256(&bytes))))];
    let d = match read::judge(&bytes) {
        Ok(d) => d,
        Err(r) => {
            let e = Fault::from(r);
            if matches!(&e, Fault::Named { name: "E_FILE_KIND" | "E_FILE_VERSION" | "E_FILE_TOO_LARGE", .. }) {
                return Err(e);
            }
            m.extend([("judged", judged(Some(&e))), ("kind", Out::Null)]);
            return Ok(ok(m));
        }
    };
    m.push(("kind", s(d.kind().word())));
    m.push(("judged", judged(None)));
    m.push(("standard", Out::B(true)));
    match &d {
        Document::Payload(p) => m.extend(parties(&p.terms, None)),
        Document::Pack(k) => m.extend(parties(&k.payload.terms, Some(&k.receipt))),
        Document::Amendment(e) => m.extend([("chainId", Out::N(e.amendment.chain_id)), ("instance", s(&e.amendment.instance)), ("seq", Out::N(e.amendment.seq))]),
    }
    Ok(ok(m))
}

fn parties(t: &miknah_terms::doc::Terms, r: Option<&miknah_link::receipt::Receipt>) -> crate::fault::Rows {
    let paying = r.map_or(t.paying_key.as_str(), |r| r.paying_key.as_str());
    let mut m = vec![
        ("candidates", strs(t.candidates.iter().map(|c| c.who.address()))),
        ("chainId", Out::N(t.chain_id)),
        ("expiry", Out::N(t.expiry)),
        ("serving", s(&t.serving_key)),
        ("termsHash", s(hex_encode(&t.terms_hash))),
    ];
    if !miknah_terms::form::is_zero_hex(paying) {
        m.push(("paying", s(paying)));
    }
    m
}

pub fn text_of(given: &str) -> R<String> {
    if std::fs::symlink_metadata(given).is_err() {
        return Ok(given.to_string());
    }
    let bytes = crate::book::read_file(given, miknah_literals::constants::FILE_MAX_BYTES)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn text_read(a: &Args) -> Answer {
    let f = flags(a);
    answered(f.need("--text").and_then(text_of).and_then(|t| text_one(&t)))
}

fn text_one(text: &str) -> R<Out> {
    let prefix = lit::TRANSPORT_PREFIXES.into_iter().find(|p| text.trim().starts_with(p));
    let got = match miknah_file::texts::read(text) {
        Ok(t) => t,
        Err(r) => {
            let e = Fault::from(r);
            if prefix.is_none() {
                return Err(e);
            }
            return Ok(ok(vec![("judged", judged(Some(&e))), ("kind", Out::Null), ("members", Out::Null), ("prefix", crate::answer::maybe(prefix.map(str::to_string)))]));
        }
    };
    use miknah_file::texts::Text;
    let members = match &got {
        Text::Receipt(r) => Out::O(vec![("payingFund", s(&r.paying_fund)), ("payingKey", s(&r.paying_key)), ("pick", Out::N(r.pick)), ("sig", s(&r.sig)), ("termsHash", s(&r.terms_hash))]),
        Text::Settle(x) => Out::O(vec![("amount", s(x.amount.to_dec())), ("by", s(x.by.name())), ("chainId", Out::N(x.chain_id)), ("claim", Out::N(x.claim + 1)), ("expiry", Out::N(x.expiry)), ("instance", s(&x.instance)), ("sig", s(&x.sig))]),
        Text::Release(x) => Out::O(vec![("by", s(x.by.name())), ("chainId", Out::N(x.chain_id)), ("instance", s(&x.instance)), ("sig", s(&x.sig))]),
    };
    Ok(ok(vec![("judged", judged(None)), ("kind", s(got.kind().name())), ("members", members), ("prefix", crate::answer::maybe(prefix.map(str::to_string)))]))
}

const LINK_TABS: [&str; 8] = ["overview", "periods", "amendments", "claims", "judge", "records", "fees", "messages"];
const LINK_MAX: usize = 256;

pub fn link_read(a: &Args) -> Answer {
    let f = flags(a);
    answered(f.need("--link").and_then(link_one))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub chain: u64,
    pub instance: String,
    pub seat: Option<String>,
    pub tab: &'static str,
}

pub fn link_one(link: &str) -> R<Out> {
    let p = place_of(link)?;
    Ok(ok(vec![("chainId", Out::N(p.chain)), ("instance", s(p.instance)), ("seat", crate::answer::maybe(p.seat)), ("tab", s(p.tab))]))
}

pub fn place_of(link: &str) -> R<Place> {
    let bad = |why: &str| Fault::named("E_CONTRACT_LINK_FORM", why.to_string());
    let link = link.trim();
    if link.len() > LINK_MAX || !link.is_ascii() {
        return Err(bad("至多 256 个字符"));
    }
    let query = link.strip_prefix(lit::PREFIX_CONTRACT).ok_or_else(|| bad("开头不是 miknah://contract?"))?;
    let (mut at, mut chain, mut seat, mut tab) = (None, None, None, None);
    for piece in query.split('&') {
        let (k, v) = piece.split_once('=').unwrap_or((piece, ""));
        let slot = match k {
            "i" => &mut at,
            "c" => &mut chain,
            "seat" => &mut seat,
            "tab" => &mut tab,
            _ => continue,
        };
        if slot.replace(v).is_some() {
            return Err(bad(&format!("{k} 给了不止一次")));
        }
    }
    let at = at.map(str::to_ascii_lowercase).filter(|a| miknah_galeed::hexform::is_hex20(a)).ok_or_else(|| bad("合同地址缺少或不成形"))?;
    let chain = chain.filter(|c| c.len() <= 20).and_then(miknah_terms::form::int_spelling).ok_or_else(|| bad("链号缺少或不成形"))?;
    if seat.is_some_and(|x| ![crate::verbs_own::SERVING, crate::verbs_own::PAYING].contains(&x)) {
        return Err(bad("seat 只有 serving 与 paying"));
    }
    let tab = tab.and_then(|t| LINK_TABS.into_iter().find(|x| *x == t)).unwrap_or(LINK_TABS[0]);
    Ok(Place { chain, instance: at, seat: seat.map(str::to_string), tab })
}

pub fn documents_export(a: &Args) -> Answer {
    answered(documents(&flags(a)))
}

fn documents(f: &Flags) -> R<Out> {
    let opened = read::open(std::path::Path::new(f.need("--file")?))?;
    let Some(p) = opened.document.payload() else {
        return Err(Fault::named("E_FILE_OTHER_KIND", opened.document.kind().word()));
    };
    let mut rows = vec![("termsHash", s(hex_encode(&p.terms.terms_hash)))];
    if let Some(instance) = f.one("--contract") {
        let c = Ctx::bare(f)?;
        let chain = c.asked_chain.ok_or_else(|| Fault::Arg("给 --contract 时要一并给 --chain".into()))?;
        let net = c.net(chain)?;
        let at = miknah_chain::view::height(&net)?.0;
        let instance = instance.to_ascii_lowercase();
        let (o, _) = miknah_scan::scan::activated(&net, &instance, at)?;
        if o.terms_hash != p.terms.terms_hash {
            return Err(Fault::named("E_DOCUMENTS_MISMATCH", format!("链上的条款摘要是 {}", hex_encode(&o.terms_hash))));
        }
        rows.push(("instance", s(instance)));
    }
    let out = std::path::absolute(f.need("--out")?).map_err(|e| Fault::Io(e.to_string()))?;
    let files = miknah_file::documents::export(p, &out)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let unmarked = files.iter().filter(|(_, at)| miknah_os::mark_received(at, now).is_err()).count();
    if unmarked > 0 {
        rows.push(("trouble", crate::answer::strs(vec![crate::said::line("E_FILE_UNMARKED").unwrap_or_default()])));
    }
    rows.push(("files", Out::A(files.iter().map(|(n, at)| Out::O(vec![("at", s(at.display().to_string())), ("bytes", Out::N(n.bytes.len() as u64)), ("name", s(&n.name)), ("sha256", s(&n.sha256))])).collect())));
    Ok(ok(rows))
}
