use miknah_amend::envelope::Envelope;
use miknah_chain::Net;
use miknah_galeed::hash::{hex_encode, sha256};
use miknah_galeed::Value;
use miknah_link::pack::Pack;
use miknah_literals::constants as k7;
use miknah_literals::literals as lit;
use miknah_recheck::rows::{instance_start, rows_of, Row};
use miknah_scan::scan::{self, Linked, Moment};
use miknah_standard::chain::Live;
use miknah_standard::order::{amount, hex_of, who, Deal};

use crate::{why, Why, E_NOT_WHOLE};

pub struct Contract<'a> {
    pub pack: &'a Pack,
    pub deal: &'a Deal,
    pub live: &'a Live,
    pub since: Option<u64>,
    pub envelopes: &'a [Envelope],
    pub sent: &'a [String],
}

#[derive(Clone, Debug)]
pub struct Assembled {
    pub files: Vec<(String, Vec<u8>)>,
    pub mark: String,
    pub unfit: usize,
    pub missing: Vec<u64>,
}

pub fn mark_of(l: &Live, events: &[Moment]) -> String {
    let anchored = events.iter().filter(|m| m.log.name == "Anchored").count();
    format!("{}:{anchored}:{}", l.head.seq, l.claims.len())
}

fn scanned(f: miknah_scan::fault::Fault) -> Why {
    why(&f.name(), f.detail())
}

fn text(s: impl Into<String>) -> Value {
    Value::Str(s.into())
}

fn obj(rows: Vec<(&str, Value)>) -> Value {
    Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn file_ref(name: &str, b: &[u8]) -> Vec<(&'static str, Value)> {
    vec![("name", text(name)), ("sha256", text(hex_encode(&sha256(b))))]
}

struct Entry {
    seat: usize,
    bytes: Vec<u8>,
}

fn fits(d: &Deal, v: &miknah_galeed::entry::Entry, seat: usize) -> bool {
    use miknah_galeed::body;
    let ruled = v.body_of_type(body::JUDGMENT);
    let Some(subject) = ruled.or_else(|| v.body_of_type(body::RESIGNATION)).and_then(|b| b.get("subjectRef")) else { return false };
    let is = |k: &str, want: &str| subject.get(k).and_then(Value::as_str) == Some(want);
    let int = |k: &str| match subject.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let seated = match subject.get("seat") {
        Some(_) => int("seat") == Some(seat as u64),
        None => ruled.is_none(),
    };
    seated && is("kind", "evm") && int("chainId") == Some(d.chain) && is("contract", &d.instance) && is("codeHash", k7::PROXY_CODE_HASH) && is("id", &hex_of(&d.id))
}

fn seat_of(d: &Deal, l: &Live, events: &[Moment], m: &Moment, v: Option<&miknah_galeed::entry::Entry>) -> usize {
    let said = v.and_then(|v| v.value.get("body")?.get("subjectRef")?.get("seat")).and_then(|n| match n {
        Value::Int(n) => usize::try_from(*n).ok(),
        _ => None,
    });
    let opened = events.iter().filter(|x| x.log.name == "Seated" && (x.block, x.log_index) < (m.block, m.log_index)).count().min(l.seats.len());
    let sender = m.log.at(0).ok().and_then(|x| who(x).ok()).unwrap_or_default();
    let standing = l.seats[..opened].iter().rposition(|s| s.terms_hash == d.offer().terms_hash && s.judge.eq_ignore_ascii_case(&sender));
    said.filter(|n| *n < l.seats.len()).or(standing).unwrap_or(opened.saturating_sub(1))
}

fn entries(d: &Deal, l: &Live, events: &[Moment]) -> (Vec<Entry>, Vec<Vec<u8>>) {
    let (mut kept, mut unfit): (Vec<Entry>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
    for m in events.iter().filter(|m| m.log.name == "Anchored") {
        let Some(bytes) = m.log.at(2).ok().and_then(|v| v.bytes().ok()).map(<[u8]>::to_vec) else { continue };
        let v = miknah_galeed::entry::accept(&bytes).ok();
        let seat = seat_of(d, l, events, m, v.as_ref());
        if v.is_some_and(|v| fits(d, &v, seat)) && kept.iter().all(|e| e.seat != seat) {
            kept.push(Entry { seat, bytes });
        } else {
            unfit.push(bytes);
        }
    }
    kept.sort_by_key(|e| e.seat);
    (kept, unfit)
}

fn links(net: &Net, c: &Contract<'_>, events: &[Moment], at: u64) -> Result<(Vec<(Vec<u8>, String, String)>, Vec<u64>), Why> {
    if c.live.head.seq == 0 {
        return Ok((Vec::new(), Vec::new()));
    }
    let o = scan::opened_at(events, &c.deal.instance).map_err(scanned)?;
    let built = scan::rebuild(net, &o, at).map_err(scanned)?;
    let keys = [c.deal.offer().serving_key.clone(), c.deal.terms.paying_key.clone()];
    let book = miknah_scan::succession::lines(net, &keys, at).map_err(scanned)?;
    let mut out = Vec::new();
    for l in &built.links {
        let Some(e) = c.envelopes.iter().find(|e| e.amendment.hash == l.amendment.hash) else { break };
        let place = events.iter().find(|m| m.log.name == "Registered" && m.tx == l.tx && m.log.at(0).ok().and_then(|n| n.small().ok()) == Some(l.amendment.seq)).map_or((l.block, 0), |m| (m.block, m.log_index));
        let slot = |s: &[u8]| if s.is_empty() { String::new() } else { hex_of(s) };
        let (bytes, _) = miknah_amend::compose::envelope_bytes(&e.document, Some(&slot(&l.serving)), Some(&slot(&l.paying))).map_err(|f| why(f.token.name(), format!("第 {} 份修正案", l.amendment.seq)))?;
        let key = |i: usize| miknah_scan::succession::current_at(&book, &keys[i].to_ascii_lowercase(), place);
        out.push((bytes, key(0), key(1)));
    }
    let missing = built.links.iter().skip(out.len()).map(|l: &Linked| l.amendment.seq).collect();
    Ok((out, missing))
}

fn claims(l: &Live) -> Value {
    let row = |(i, x): (usize, &miknah_standard::chain::Claim)| {
        let mut m = vec![("claim", Value::Int(i as u64)), ("claimType", Value::Int(x.ctype)), ("rung", Value::Int(x.rung))];
        let ended = usize::try_from(x.outcome).ok().and_then(|n| n.checked_sub(1)).and_then(|n| lit::CLAIM_OUTCOMES.get(n));
        m.extend(ended.filter(|_| x.step == 4).map(|w| ("outcome", text(*w))));
        obj(m)
    };
    Value::Arr(l.claims.iter().enumerate().map(row).collect())
}

fn seats(d: &Deal, l: &Live, entries: &[Entry]) -> Value {
    let picked = d.picked();
    let quote = hex_of(&picked.quote_hash);
    let types = &d.offer().claim_types;
    let row = |(i, x): (usize, &miknah_standard::chain::Seat)| {
        let mut m = vec![("seat", Value::Int(i as u64)), ("judge", text(x.judge.to_ascii_lowercase())), ("amanahHash", text(hex_of(&picked.amanah_hash))), ("quoteHash", text(quote.clone()))];
        let of = l.claims.iter().position(|c| x.terms_hash != d.offer().terms_hash && usize::try_from(c.ctype).ok().and_then(|n| types.get(n)).is_some_and(|t| t.class_hash.eq_ignore_ascii_case(&hex_of(&x.terms_hash))));
        m.extend(of.map(|n| ("claim", Value::Int(n as u64))));
        m.extend(entries.iter().find(|e| e.seat == i).map(|e| ("entryId", text(hex_encode(&sha256(&e.bytes))))));
        obj(m)
    };
    Value::Arr(l.seats.iter().enumerate().map(row).collect())
}

fn terminal(events: &[Moment]) -> Option<Value> {
    let m = events.iter().find(|m| m.log.name == "Closed")?;
    let paid = |i: usize| m.log.at(i).ok().and_then(|v| amount(v).ok()).map(|x| text(x.to_dec()));
    let name = lit::TERMINAL_NAMES.get(usize::try_from(m.log.at(0).ok()?.small().ok()?).ok()?)?;
    Some(obj(vec![("name", text(*name)), ("servingPaid", paid(1)?), ("payingPaid", paid(2)?), ("judgePaid", paid(3)?)]))
}

fn transactions(rows: &[Row]) -> Value {
    Value::Arr(rows.iter().map(|r| obj(vec![("kind", text(r.kind)), ("tx", text(r.tx.clone())), ("block", Value::Int(r.block)), ("timestamp", Value::Int(r.timestamp))])).collect())
}

pub fn assemble(net: &Net, c: &Contract<'_>, at: u64) -> Result<Assembled, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let canonical = |v: &Value| miknah_galeed::canon::canonical(v).map_err(|t| why(E_NOT_WHOLE, t.name()));
    let (d, l) = (c.deal, c.live);
    let amended: Vec<_> = c.envelopes.iter().map(|e| e.amendment.clone()).collect();
    let events = scan::history(net, d, &amended, instance_start(net, c.since), at).map_err(scanned)?;
    let own: Vec<Moment> = events.iter().filter(|m| m.emitter.eq_ignore_ascii_case(&d.instance)).cloned().collect();
    let named = miknah_file::documents::of(&c.pack.payload).map_err(|r| why(r.token(), r.detail()))?;
    let texts: Vec<Value> = named.iter().filter(|f| f.name != "terms.md").map(|f| obj(file_ref(&f.name, &f.bytes))).collect();
    let mut files: Vec<(String, Vec<u8>)> = named.into_iter().map(|f| (f.name, f.bytes)).collect();
    let payload = canonical(&c.pack.payload.value)?;
    let receipt = canonical(&c.pack.receipt.value)?;
    let (linked, missing) = links(net, c, &own, at)?;
    let (kept, unfit) = entries(d, l, &own);
    let link_ref = |(i, (b, s, p)): (usize, &(Vec<u8>, String, String))| obj([file_ref(&format!("amendment-{}.json", i + 1), b), vec![("servingKey", text(s.clone())), ("payingKey", text(p.clone()))]].concat());
    let references = obj(vec![
        ("payload", obj(file_ref("payload.json", &payload))),
        ("receipt", obj(file_ref("receipt.json", &receipt))),
        ("amendments", Value::Arr(linked.iter().enumerate().map(link_ref).collect())),
        ("entries", Value::Arr(kept.iter().enumerate().map(|(i, e)| obj(file_ref(&format!("entry-{i}.json"), &e.bytes))).collect())),
        ("texts", Value::Arr(texts)),
    ]);
    let rows = rows_of(net, d, &events, c.sent).map_err(|f| why(&f.name(), f.detail()))?;
    let mut index = vec![
        ("v", text(lit::DOC_DOSSIER)),
        ("chainId", Value::Int(d.chain)),
        ("instance", text(d.instance.clone())),
        ("contractId", text(hex_of(&d.id))),
        ("logic", text(c.pack.payload.logic.clone())),
        ("proxyCodeHash", text(c.pack.payload.proxy_code_hash.clone())),
        ("files", references),
        ("claims", claims(l)),
        ("seats", seats(d, l, &kept)),
        ("transactions", transactions(&rows)),
    ];
    index.extend(terminal(&own).map(|t| ("terminal", t)));
    files.extend([("payload.json".to_string(), payload), ("receipt.json".to_string(), receipt)]);
    files.extend(linked.into_iter().enumerate().map(|(i, (b, ..))| (format!("amendment-{}.json", i + 1), b)));
    files.extend(kept.into_iter().enumerate().map(|(i, e)| (format!("entry-{i}.json"), e.bytes)));
    files.extend(unfit.iter().enumerate().map(|(i, b)| (format!("unlisted-entry-{i}.json"), b.clone())));
    files.push((lit::DOSSIER_INDEX_FILE.to_string(), canonical(&obj(index))?));
    Ok(Assembled { files, mark: mark_of(l, &own), unfit: unfit.len(), missing })
}
