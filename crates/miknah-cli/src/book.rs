use std::path::Path;

use miknah_chain::{view, Net};
use miknah_file::refusal::{Spot, Theirs};
use miknah_galeed::hash::{hex_encode, sha256};
use miknah_galeed::Value;
use miknah_link::compose as link;
use miknah_link::pack::{pack, Pack};
use miknah_link::payload::{payload, Payload};
use miknah_literals::constants as k7;
use miknah_literals::json::{In, Out};
use miknah_literals::misuse::lang;
use miknah_scan::scan::{self, Moment, Opened};
use miknah_standard::chain::{live, Asked, Live, Standing};
use miknah_standard::order::{bytes_of, decode_init, hex_of, Deal};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;
use miknah_terms::compose::{self, Cells, Parties};
use miknah_terms::derive::Party;
use miknah_terms::doc::Terms;

use crate::answer::s;
use crate::fault::{present, Fault, Rows, R};
use crate::home::Ctx;
use crate::send::field;

pub use miknah_store::parts::{AMENDMENT as ENVELOPE, PACK, PAYLOAD, REBUILT, RECEIPT, RELEASE_OFFER, SETTLE_OFFER, TEMPLATE};
use miknah_store::parts::ANNEX as ANNEX_BYTES;

pub const PENDING: &str = "pending";

pub const E_CONTRACT_NONE: &str = "E_CONTRACT_NONE";
pub const E_CONTRACT_NO_PACK: &str = "E_CONTRACT_NO_PACK";

pub fn fields(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect()
}

pub fn fresh_id(head: &str) -> R<String> {
    let b = miknah_os::random(6).map_err(|e| Fault::Io(e.to_string()))?;
    Ok(format!("{head}{}", hex_of(&b).trim_start_matches("0x")))
}

pub fn paper_id(head: &str, terms_hash: &[u8; 32]) -> String {
    format!("{head}{}", hex_of(&terms_hash[..12]).trim_start_matches("0x"))
}

pub fn contract_record(chain: u64, instance: &str) -> String {
    format!("{chain}-{}", instance.to_ascii_lowercase().trim_start_matches("0x"))
}

pub fn list(c: &Ctx, kind: Kind) -> R<Vec<Record>> {
    Ok(c.read()?.list(&c.who()?, kind.home())?.into_iter().filter(|r| r.kind == kind).collect())
}

pub fn get(c: &Ctx, kind: Kind, id: &str) -> R<Record> {
    match c.read()?.get(&c.who()?, kind.home(), id) {
        Ok(r) if r.kind == kind => Ok(r),
        Ok(_) | Err(miknah_store::fault::Fault::Missing(_) | miknah_store::fault::Fault::Name(_)) => Err(Fault::Missing(format!("本机没有这一份:{id}"))),
        Err(e) => Err(e.into()),
    }
}

pub fn part(c: &Ctx, b: Box_, id: &str, name: &str) -> R<Vec<u8>> {
    Ok(c.read()?.part(&c.who()?, b, id, name)?)
}

pub fn put(c: &Ctx, kind: Kind, id: &str, f: &[(String, String)], parts: &[(String, Vec<u8>)]) -> R<Record> {
    Ok(c.write()?.put(&c.who()?, kind, id, f, parts, c.now)?)
}

pub fn change(c: &Ctx, kind: Kind, id: &str, cells: &[(&str, Option<&str>)]) -> R<Record> {
    Ok(c.write()?.change_fields(&c.who()?, kind, id, c.now, |f| {
        for (k, v) in cells {
            f.retain(|(n, _)| n != k);
            f.extend(v.map(|v| ((*k).to_string(), v.to_string())));
        }
    })?)
}

pub const ANNEX_FILE: &str = "file";

pub const CAME: &str = "came";

pub fn keep_annex(c: &Ctx, bytes: &[u8], author: Party) -> R<String> {
    annex_put(c, bytes, &[(CAME, if author == c.party { "" } else { "true" })])
}

pub fn annex_came(c: &Ctx, sha: &str) -> bool {
    get(c, Kind::Annex, sha.trim_start_matches("0x")).is_ok_and(|r| crate::send::field(&r, CAME).is_some())
}

pub fn keep_annex_of(c: &Ctx, bytes: &[u8], file: &str) -> R<String> {
    annex_put(c, bytes, &[(ANNEX_FILE, file)])
}

fn annex_put(c: &Ctx, bytes: &[u8], held: &[(&str, &str)]) -> R<String> {
    let id = miknah_store::annex::id_of(bytes);
    if c.read()?.get(&c.who()?, Box_::Annexes, &id).is_err() {
        put(c, Kind::Annex, &id, &fields(held), &[(ANNEX_BYTES.to_string(), bytes.to_vec())])?;
    }
    Ok(format!("0x{id}"))
}

pub fn annex_kept(c: &Ctx, sha: &str) -> R<(u64, String)> {
    let r = c.read()?.get(&c.who()?, Box_::Annexes, sha.trim_start_matches("0x"))?;
    Ok((r.part(ANNEX_BYTES).map_or(0, |p| p.bytes), crate::send::field(&r, ANNEX_FILE).unwrap_or_default().to_string()))
}

pub fn annex_bytes(c: &Ctx, sha: &str) -> R<Vec<u8>> {
    let id = sha.trim_start_matches("0x");
    let b = part(c, Box_::Annexes, id, ANNEX_BYTES)?;
    miknah_store::annex::same(id, &b)?;
    Ok(b)
}

pub fn read_file(path: &str, cap: u64) -> R<Vec<u8>> {
    use miknah_file::refusal::Refusal;
    miknah_file::read::measured(Path::new(path), cap).map_err(|r| match r {
        Refusal::Unreadable(why) => Fault::Io(why),
        r => r.into(),
    })
}

pub struct Paper {
    pub bytes: Vec<u8>,
    pub payload: Payload,
}

pub fn paper_of(bytes: Vec<u8>) -> R<Paper> {
    let payload = payload(&bytes)?;
    Ok(Paper { bytes, payload })
}

pub fn title(document: &[u8]) -> String {
    compose::title_of(document).unwrap_or_default()
}

static LEARNED: std::sync::Mutex<std::collections::BTreeMap<(u64, String), u8>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

pub fn learn(chain: u64, token: &str, decimals: u8) {
    LEARNED.lock().unwrap_or_else(|e| e.into_inner()).insert((chain, token.to_ascii_lowercase()), decimals);
}

pub fn learned(chain: u64, token: &str) -> Option<u8> {
    LEARNED.lock().unwrap_or_else(|e| e.into_inner()).get(&(chain, token.to_ascii_lowercase())).copied()
}

pub fn coin(chain: u64, token: &str, data: &str) -> (String, Option<u8>) {
    let rows = miknah_vault::tokens::list(data);
    let name = miknah_vault::tokens::label_of(&rows, chain, token).unwrap_or_else(|| miknah_literals::units::short(token));
    (name, miknah_vault::tokens::decimals_of(&rows, chain, token, None).or_else(|| learned(chain, token)))
}

pub fn coin_of(c: &Ctx, chain: u64, token: &str) -> (String, Option<u8>) {
    let (name, d) = coin(chain, token, &c.data);
    (name, d.or_else(|| c.decimals(chain, token).ok()))
}

pub fn sum_said(c: &Ctx, chain: u64, token: &str, sum: &miknah_terms::u256::U256) -> String {
    raw_said(c, chain, token, &sum.to_dec())
}

pub fn raw_said(c: &Ctx, chain: u64, token: &str, raw: &str) -> String {
    use miknah_literals::misuse::{lang, Lang};
    if token.is_empty() {
        return miknah_literals::constants::ether(raw);
    }
    let (name, d) = coin_of(c, chain, token);
    let words = if lang() == Lang::En { &miknah_vault::tokens::EN } else { &miknah_vault::tokens::ZH };
    miknah_literals::units::amount(raw, d, &name, miknah_literals::units::Form::Full, words)
}

const UNLIMITED_DIGITS: usize = 77;

pub fn unlimited(raw: &str) -> bool {
    raw.len() >= UNLIMITED_DIGITS
}

pub fn allowance_said(c: &Ctx, chain: u64, token: &str, sum: &miknah_terms::u256::U256) -> String {
    use miknah_literals::misuse::{lang, Lang};
    if !unlimited(&sum.to_dec()) {
        return sum_said(c, chain, token, sum);
    }
    let (name, _) = coin_of(c, chain, token);
    let words = miknah_vault::lang::both_of(|| miknah_vault::lang::t(miknah_vault::lang::Key::WlUnlimited));
    if lang() == Lang::En { format!("{} {name}", words.en.to_lowercase()) } else { format!("{name} {}", words.zh) }
}

pub fn same_but_number(a: &Payload, b: &Payload) -> bool {
    let rest = |p: &Payload| match &p.terms.block {
        Value::Obj(m) => m.iter().filter(|(k, _)| !matches!(k.as_str(), "nonce" | "expiry")).cloned().collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    a.chain_id == b.chain_id && rest(a) == rest(b) && compose::prose_of(&a.document) == compose::prose_of(&b.document)
}

pub struct Written {
    pub document: Vec<u8>,
    pub enclosures: Vec<Vec<u8>>,
    pub terms: Terms,
}

impl Written {
    pub fn paper(&self, sig: Option<&str>) -> R<Paper> {
        let bytes = link::payload_bytes(&self.document, sig, &self.enclosures)?;
        miknah_file::read::judge(&bytes)?;
        paper_of(bytes)
    }
}

pub type Classes = [(miknah_terms::doc::ClaimType, Vec<u8>)];

fn class_kept<'a>(was: &'a Classes, i: usize, now: &miknah_terms::doc::ClaimType) -> Option<&'a Vec<u8>> {
    let (then, bytes) = was.get(i)?;
    let same = miknah_terms::doc::ClaimType { class_hash: now.class_hash.clone(), ..then.clone() } == *now;
    same.then_some(bytes)
}

fn class_bytes(c: &Ctx, cells: &Cells, was: &Classes) -> R<Vec<Vec<u8>>> {
    let types = compose::claim_types(cells)?;
    let (chain, token) = (cell_int(cells, "chainId"), compose::text_in(cells, "token").unwrap_or_default());
    let (name, decimals) = coin(chain, token, &c.data);
    Ok(types.iter().enumerate().map(|(i, t)| class_kept(was, i, t).cloned().unwrap_or_else(|| miknah_file::class::document(i, t, lang(), miknah_file::class::Coin { name: &name, decimals }).into_bytes())).collect())
}

fn hashes(files: &[Vec<u8>]) -> Vec<String> {
    files.iter().map(|b| hex_encode(&sha256(b))).collect()
}

pub fn class_hashes(c: &Ctx, cells: &Cells) -> Vec<String> {
    class_bytes(c, cells, &[]).map(|b| hashes(&b)).unwrap_or_default()
}

const AROUND: u64 = 2_048;

pub fn weighs(bytes: usize) -> u64 {
    (bytes as u64 * 4).div_ceil(3) + 3
}

pub fn weight(c: &Ctx, cells: &Cells) -> u64 {
    let classes: u64 = class_bytes(c, cells, &[]).unwrap_or_default().iter().map(|b| weighs(b.len())).sum();
    let annexes: u64 = annexes(cells).iter().map(|(_, sha)| annex_size(c, sha).map_or(0, |n| weighs(usize::try_from(n).unwrap_or(usize::MAX)))).sum();
    let numbers = miknah_galeed::canon::canonical(&compose::value(cells)).map_or(0, |b| b.len() as u64);
    AROUND + classes + annexes + numbers
}

pub fn annex_size(c: &Ctx, sha: &str) -> R<u64> {
    Ok(annex_kept(c, sha)?.0)
}

pub fn write(c: &Ctx, cells: &Cells, p: &Parties, candidates: bool, nonce: u64, expiry: u64, was: &Classes) -> R<Written> {
    let classes = class_bytes(c, cells, was)?;
    let document = compose::document(cells, p, &hashes(&classes), candidates, nonce, expiry)?;
    let mut enclosures = classes;
    for a in annexes(cells) {
        enclosures.push(annex_bytes(c, &a.1)?);
    }
    let terms = miknah_terms::doc::terms(&document)?;
    Ok(Written { document, enclosures, terms })
}

pub fn cell_int(cells: &Cells, name: &str) -> u64 {
    miknah_draft::cells::int(cells, name)
}

pub fn annexes(cells: &Cells) -> Vec<(String, String)> {
    miknah_draft::annex::rows(cells)
}

pub struct Landing {
    spot: Spot,
    me: Party,
    by: Party,
}

impl Landing {
    pub fn free(&self) -> R<()> {
        if std::fs::symlink_metadata(self.spot.at()).is_ok() {
            return Err(Fault::of_paper(miknah_file::refusal::Refusal::Exists(self.spot.clone()), self.me, self.by));
        }
        Ok(())
    }

    pub fn save(&self, bytes: &[u8]) -> R<Rows> {
        miknah_file::documents::save(&self.spot, bytes).map_err(|r| Fault::of_paper(r, self.me, self.by))?;
        let mut m = weighed(bytes);
        m.insert(1, ("file", s(self.spot.at().display().to_string())));
        Ok(m)
    }
}

pub fn landing(c: &Ctx, by: Party, out: &str, name: &str, one: bool) -> R<Landing> {
    let on = |spot| Landing { spot, me: c.party, by };
    let at = std::path::absolute(out).map_err(|e| Fault::Io(format!("{out}: {e}")))?;
    let folder = at.is_dir() || out.ends_with(std::path::MAIN_SEPARATOR) || !one || at.extension().is_none();
    if !folder {
        return Ok(on(Spot::Own(at)));
    }
    std::fs::create_dir_all(&at).map_err(|e| Fault::named("E_APP_WRITE", format!("{}: {e}", at.display())))?;
    Ok(on(if by == c.party { Spot::Own(at.join(name)) } else { Spot::Theirs { dir: at, name: Theirs::of(name) } }))
}

pub fn weighed(bytes: &[u8]) -> Rows {
    vec![("bytes", Out::N(bytes.len() as u64)), ("sha256", s(hex_encode(&sha256(bytes))))]
}

pub fn candidate_rows(t: &Terms) -> Out {
    let row = |c: &miknah_terms::doc::Candidate| {
        let q = &c.quote;
        Out::O(vec![
            ("address", s(c.who.address())),
            ("amanahHash", s(&c.amanah_hash)),
            ("kind", s(if matches!(c.who, miknah_terms::doc::Who::Judge(_)) { "judge" } else { "guild" })),
            ("quote", out_of(&q.to_value())),
            ("quoteHash", s(hex_of(&q.hash()))),
        ])
    };
    Out::A(t.candidates.iter().map(row).collect())
}

pub fn out_of(v: &Value) -> Out {
    match v {
        Value::Null => Out::Null,
        Value::Bool(b) => Out::B(*b),
        Value::Int(n) => Out::N(*n),
        Value::Str(x) => s(x),
        Value::Arr(a) => Out::A(a.iter().map(out_of).collect()),
        Value::Obj(m) => Out::O(m.iter().map(|(k, v)| (known(k), out_of(v))).collect()),
    }
}

fn value_in(v: &In) -> Option<Value> {
    Some(match v {
        In::Null => Value::Null,
        In::Bool(b) => Value::Bool(*b),
        In::Int(n) => Value::Int(u64::try_from(*n).ok()?),
        In::Str(x) => Value::Str(x.clone()),
        In::Arr(a) => Value::Arr(a.iter().map(value_in).collect::<Option<_>>()?),
        In::Obj(m) => Value::Obj(m.iter().map(|(k, v)| Some((k.clone(), value_in(v)?))).collect::<Option<_>>()?),
    })
}

pub fn typed_json(b: &[u8]) -> Result<Value, &'static str> {
    value_in(&miknah_literals::json::read(b)?).ok_or("E_JSON_NEGATIVE")
}

fn known(k: &str) -> &'static str {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    static NAMES: Mutex<BTreeMap<String, &'static str>> = Mutex::new(BTreeMap::new());
    let mut held = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(n) = held.get(k) {
        return n;
    }
    let n: &'static str = Box::leak(k.to_string().into_boxed_str());
    held.insert(k.to_string(), n);
    n
}

#[derive(Clone)]
pub struct Contract {
    pub chain: u64,
    pub instance: String,
    pub deal: Deal,
    pub pack: Option<Pack>,
    pub pack_bytes: Option<Vec<u8>>,
    pub record: Option<Record>,
}

fn kept(c: &Ctx, chain: u64, instance: &str) -> R<Option<Contract>> {
    let id = contract_record(chain, instance);
    let Some(r) = present(get(c, Kind::Contract, &id))? else { return Ok(None) };
    if r.part(PACK).is_some() {
        let bytes = part(c, Box_::Packs, &id, PACK)?;
        let k = pack(&bytes)?;
        let deal = Deal::of_contract(&k.contract())?;
        return Ok(Some(Contract { chain, instance: deal.instance.clone(), deal, pack: Some(k), pack_bytes: Some(bytes), record: Some(r) }));
    }
    let v = miknah_literals::json::read(&part(c, Box_::Packs, &id, REBUILT)?).map_err(|e| Fault::State(e.to_string()))?;
    let init = decode_init(&bytes_of("激活的调用", v.get("init").and_then(In::as_str).unwrap_or_default())?)?;
    let deal = Deal::of(chain, init.terms, &init.quote)?;
    Ok(Some(Contract { chain, instance: deal.instance.clone(), deal, pack: None, pack_bytes: None, record: Some(r) }))
}

pub fn all_kept(c: &Ctx) -> R<Vec<Contract>> {
    let mut out = Vec::new();
    for r in list(c, Kind::Contract)? {
        let (Some(chain), Some(instance)) = (field(&r, "chainId").and_then(|n| n.parse().ok()), field(&r, "instance")) else { continue };
        out.extend(kept(c, chain, instance)?);
    }
    Ok(out)
}

pub fn keep_pack(c: &Ctx, bytes: &[u8], more: &[(&str, &str)]) -> R<Contract> {
    let k = pack(bytes)?;
    let deal = Deal::of_contract(&k.contract())?;
    let id = contract_record(deal.chain, &deal.instance);
    let (chain, cid) = (deal.chain.to_string(), hex_of(&deal.id));
    let was = present(get(c, Kind::Contract, &id))?.map(|r| r.fields).unwrap_or_default();
    let mut f = fields(&[("chainId", &chain), ("contractId", &cid), ("instance", &deal.instance)]);
    f.extend(more.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())));
    for (k, v) in was {
        if f.iter().all(|(n, _)| *n != k) {
            f.push((k, v));
        }
    }
    let r = put(c, Kind::Contract, &id, &f, &[(PACK.to_string(), bytes.to_vec())])?;
    Ok(Contract { chain: deal.chain, instance: deal.instance.clone(), deal, pack: Some(k), pack_bytes: Some(bytes.to_vec()), record: Some(r) })
}

pub fn paired(p: &Payload, paying_key: &str, paying_fund: &str, pick: u64, sig: &str) -> R<Vec<u8>> {
    Ok(miknah_contracts::pack::paired(p, paying_key, paying_fund, pick, sig)?)
}

pub struct Opening {
    pub contract: Contract,
    pub net: Net,
    pub at: u64,
    pub live: Live,
    pub opened: Option<Opened>,
    pub events: Vec<Moment>,
}

fn own_paper(c: &Ctx, terms_hash: &[u8; 32]) -> R<Option<(Record, Payload)>> {
    let (kind, head) = if c.party == Party::Serving { (Kind::Offer, "o-") } else { (Kind::OfferReceived, "r-") };
    let Some(r) = present(get(c, kind, &paper_id(head, terms_hash)))? else { return Ok(None) };
    let p = payload(&part(c, r.kind.home(), &r.id, PAYLOAD)?)?;
    Ok(Some((r, p)))
}

pub struct Named {
    pub title: String,
    pub token: String,
    pub period: u64,
}

pub fn paper_held(c: &Ctx, k: Option<&Contract>, terms_hash: &[u8; 32]) -> R<Option<Named>> {
    let of = |p: &Payload| Named { title: title(&p.document), token: p.terms.token.clone(), period: p.terms.period };
    if let Some(p) = k.and_then(|k| k.pack.as_ref()) {
        return Ok(Some(of(&p.payload)));
    }
    Ok(own_paper(c, terms_hash)?.map(|(_, p)| of(&p)))
}

pub fn title_held(c: &Ctx, k: Option<&Contract>, terms_hash: &[u8; 32]) -> R<Option<String>> {
    Ok(paper_held(c, k, terms_hash)?.map(|p| p.title))
}

fn from_own_offer(c: &Ctx, o: &Opened, payer: (&str, &str)) -> R<Option<Vec<u8>>> {
    let Some((r, p)) = own_paper(c, &o.terms_hash)? else { return Ok(None) };
    let own = crate::offers::stored_receipt(c, &r)?.filter(|x| x.pick == o.pick && x.paying_key.eq_ignore_ascii_case(payer.0) && x.paying_fund.eq_ignore_ascii_case(payer.1));
    Ok(paired(&p, payer.0, payer.1, o.pick, own.as_ref().map_or("", |x| x.sig.as_str())).ok())
}

pub fn pack_as_signed(k: &Contract, init: &miknah_standard::order::Init) -> R<Option<Vec<u8>>> {
    let (Some(held), Some(bytes)) = (&k.pack, &k.pack_bytes) else { return Ok(None) };
    Ok(Some(miknah_contracts::pack::as_signed(held, bytes, init)?))
}

pub fn locate(c: &Ctx, net: &Net, instance: &str, at: u64) -> R<(Contract, Opened, Vec<Moment>)> {
    let (o, events) = scan::activated(net, instance, at).map_err(|f| if matches!(f, miknah_scan::fault::Fault::Form(_)) { Fault::named(E_CONTRACT_NONE, "这个地址上没有激活过的合同") } else { f.into() })?;
    let keys = scan::record_keys(net, &c.keys_on(net.chain())?, at)?;
    let mine = match c.party {
        Party::Serving => &o.serving,
        Party::Paying => &o.paying,
    };
    if !keys.iter().any(|k| k.eq_ignore_ascii_case(mine)) {
        return Err(Fault::named(E_CONTRACT_NONE, "这份合同的这一席不是本席的钥"));
    }
    if let Some(bytes) = from_own_offer(c, &o, (&o.paying, &o.paying))? {
        let k = pack(&bytes)?;
        let deal = Deal::of_contract(&k.contract())?;
        if deal.id == o.contract_id {
            return Ok((Contract { chain: net.chain(), instance: deal.instance.clone(), deal, pack: Some(k), pack_bytes: Some(bytes), record: None }, o, events));
        }
    }
    let built = scan::rebuild(net, &o, at)?;
    if let Some(bytes) = from_own_offer(c, &o, (&built.deal.terms.paying_key, &built.deal.terms.paying_fund))? {
        let k = pack(&bytes)?;
        return Ok((Contract { chain: net.chain(), instance: built.deal.instance.clone(), deal: built.deal, pack: Some(k), pack_bytes: Some(bytes), record: None }, o, events));
    }
    Ok((Contract { chain: net.chain(), instance: built.deal.instance.clone(), deal: built.deal, pack: None, pack_bytes: None, record: None }, o, events))
}

fn pending(c: &Ctx, k: &Contract) -> Rows {
    let Ok(who) = c.who() else { return Vec::new() };
    let name = contract_record(k.chain, &k.instance);
    let Ok(rows) = crate::send::open_sends(c, &who, k.chain) else { return Vec::new() };
    let nonce = |r: &Record| field(r, "nonce").and_then(|n| n.parse::<u64>().ok());
    let Some(r) = rows.iter().filter(|r| field(r, "contract") == Some(name.as_str())).max_by_key(|r| nonce(r)) else { return Vec::new() };
    let mut m = vec![("tx", s(format!("0x{}", r.id))), ("what", s(field(r, "what").unwrap_or_default()))];
    m.extend(nonce(r).map(|n| ("nonce", Out::N(n))));
    vec![(PENDING, Out::O(m))]
}

pub fn open(c: &Ctx, chain: u64, instance: &str) -> R<Opening> {
    let instance = instance.to_ascii_lowercase();
    open_now(c, c.net(chain)?, &instance)
}

pub fn open_now(c: &Ctx, net: Net, instance: &str) -> R<Opening> {
    let (chain, at) = (net.chain(), view::height(&net)?.0);
    let o = open_at(c, net, at, instance)?;
    let mut stood = c.stood.borrow_mut();
    stood.retain(|(x, _)| *x != chain);
    stood.push((chain, at));
    drop(stood);
    Ok(o)
}

pub fn open_at(c: &Ctx, net: Net, at: u64, instance: &str) -> R<Opening> {
    let chain = net.chain();
    let held = kept(c, chain, instance)?;
    match (Asked { net: &net, at }.standing(instance)?, &held) {
        (Standing::Ours, _) => {}
        (Standing::Absent, Some(k)) => {
            return Err(Fault::named("E_CONTRACT_PENDING", "合同尚未上链").with(pending(c, k)));
        }
        (Standing::Absent, None) => return Err(Fault::down("A1", "E_A1_CODEHASH", "这个地址上没有合约;请勿向它付款或签名")),
        (Standing::Other(got), _) => return Err(Fault::down("A1", "E_A1_CODEHASH", format!("该合约不是标准合约(代码哈希 {got});请勿向该合约付款或签名"))),
    }
    let (mut contract, opened, mut events) = match held {
        Some(k) => (k, None, Vec::new()),
        None => {
            let (k, o, e) = locate(c, &net, instance, at)?;
            (k, Some(o), e)
        }
    };
    if !contract.deal.quote.direct() && contract.deal.frozen.is_none() {
        if events.is_empty() {
            events = scan::own_events(&net, instance, since(&contract, &net), at)?;
        }
        if let Ok(o) = scan::opened_at(&events, instance) {
            contract.deal.frozen = scan::frozen_in(&events, &o.tx)?;
        }
    }
    let live = live(&net, &contract.deal, at)?;
    if live.status.phase == 0 {
        return Err(Fault::named("E_CONTRACT_PENDING", "合同尚未上链").with(pending(c, &contract)));
    }
    let _ = c.decimals(chain, &contract.deal.offer().token);
    Ok(Opening { contract, net, at, live, opened, events })
}

pub fn since(k: &Contract, net: &Net) -> u64 {
    k.record.as_ref().and_then(|r| field(r, "block")).and_then(|b| b.parse().ok()).unwrap_or_else(|| net.standard_from())
}

impl Opening {
    pub fn events(&mut self) -> R<&[Moment]> {
        if self.events.is_empty() {
            self.events = scan::own_events(&self.net, &self.contract.instance, since(&self.contract, &self.net), self.at)?;
        }
        Ok(&self.events)
    }

    pub fn triple(&self) -> Rows {
        triple(self.contract.chain, &self.contract.deal)
    }

    pub fn need_pack(&self) -> R<&Pack> {
        self.contract.pack.as_ref().ok_or_else(|| Fault::named(E_CONTRACT_NO_PACK, "本机没有该合同的文件"))
    }

    pub fn tag(&self) -> Vec<(String, String)> {
        vec![("contract".into(), contract_record(self.contract.chain, &self.contract.instance))]
    }
}

pub fn triple(chain: u64, d: &Deal) -> Rows {
    vec![("chainId", Out::N(chain)), ("contractId", s(hex_of(&d.id))), ("instance", s(&d.instance))]
}

pub fn number_of(chain: u64, instance: &str) -> String {
    k7::order_number(chain, instance)
}

pub fn asked(c: &Ctx) -> R<Opening> {
    let chain = c.asked_chain.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
    let at = c.flags.need("--contract")?;
    open(c, chain, at)
}

macro_rules! numbers {
    ($chain:expr, $t:expr) => {
        vec![
            ("bond", s($t.bond.to_dec())),
            ("chainId", Out::N($chain)),
            ("depositExtra", s($t.deposit_extra.to_dec())),
            ("depositPeriods", Out::N($t.deposit_periods)),
            ("dueOffset", Out::N($t.due_offset)),
            ("expiry", Out::N($t.expiry)),
            ("fee", s($t.fee.to_dec())),
            ("followUpWindow", Out::N($t.follow_up_window)),
            ("inAdvance", Out::B($t.in_advance)),
            ("notice", Out::N($t.notice)),
            ("payingFund", s(&$t.paying_fund)),
            ("payingKey", s(&$t.paying_key)),
            ("period", Out::N($t.period)),
            ("responseWindow", Out::N($t.response_window)),
            ("servingFund", s(&$t.serving_fund)),
            ("servingKey", s(&$t.serving_key)),
            ("servingPayout", s(&$t.serving_payout)),
            ("servingRowBy", s(if $t.serving_row_by == 0 { Party::Paying } else { Party::Serving }.name())),
            ("termsHash", s(hex_of(&$t.terms_hash))),
            ("token", s(&$t.token)),
        ]
    };
}

fn rung_row(r: &miknah_terms::doc::Rung) -> Out {
    Out::O(vec![
        ("escrowBps", Out::N(r.escrow_bps)),
        ("feeBearer", Out::N(r.fee_bearer)),
        ("fixed", s(r.fixed.to_dec())),
        ("noticeBps", Out::N(r.notice_bps)),
        ("periods", Out::N(r.periods)),
        ("prepaidBps", Out::N(r.prepaid_bps)),
        ("unpaidBps", Out::N(r.unpaid_bps)),
    ])
}

fn type_facts(types: &[miknah_terms::doc::ClaimType]) -> Out {
    let row = |(i, x): (usize, &miknah_terms::doc::ClaimType)| {
        Out::O(vec![
            ("claimWindow", Out::N(x.claim_window)),
            ("claimant", s(if x.claimant == 0 { Party::Serving } else { Party::Paying }.name())),
            ("classHash", s(&x.class_hash)),
            ("ladder", Out::A(x.ladder.iter().map(rung_row).collect())),
            ("noJudgeRung", Out::N(x.no_judge_rung)),
            ("type", Out::N(i as u64 + 1)),
        ])
    };
    Out::A(types.iter().enumerate().map(row).collect())
}

fn annex_facts(p: &Payload) -> Out {
    let bytes = p.enclosures.iter().skip(p.terms.claim_types.len());
    Out::A(p.terms.annexes.iter().zip(bytes).map(|(a, b)| Out::O(vec![("bytes", Out::N(b.len() as u64)), ("sha256", s(&a.sha256))])).collect())
}

pub fn facts(p: &Payload) -> Rows {
    let t = &p.terms;
    let refs = t.refs.iter().map(|r| Out::O(vec![("address", s(&r.address)), ("chainId", Out::N(r.chain_id)), ("promiseHash", s(&r.promise_hash))]));
    let mut terms = numbers!(t.chain_id, t);
    terms.push(("refs", Out::A(refs.collect())));
    vec![("annexes", annex_facts(p)), ("terms", Out::O(terms)), ("types", type_facts(&t.claim_types))]
}

pub fn facts_without_words(d: &Deal) -> Rows {
    vec![("terms", Out::O(numbers!(d.chain, d.offer()))), ("types", type_facts(&d.offer().claim_types))]
}

pub fn term_words(p: &Payload) -> Rows {
    let t = &p.terms;
    let body = compose::prose_of(&p.document);
    let types = t.claim_types.iter().map(|x| {
        Out::O(vec![
            ("notes", Out::A(x.ladder.iter().map(|r| crate::answer::maybe(r.note.clone())).collect())),
            ("title", crate::answer::maybe(x.title.clone())),
        ])
    });
    let mut m = vec![
        ("annexNames", crate::answer::strs(t.annexes.iter().map(|a| &a.name))),
        ("body", s(body.as_str())),
        ("claimTypes", Out::A(types.collect())),
        ("classes", Out::A(p.enclosures.iter().take(t.claim_types.len()).map(|b| s(String::from_utf8_lossy(b))).collect())),
        ("title", s(title(&p.document))),
    ];
    if !t.refs.is_empty() {
        m.push(("refs", Out::A(t.refs.iter().map(|r| Out::O(vec![("id", s(&r.id)), ("kind", s(&r.kind))])).collect())));
    }
    if let Some((_, v)) = miknah_terms::form::as_obj(&t.block).and_then(|m| m.iter().find(|(k, _)| k == "compliance_md")) {
        m.push(("compliance", out_of(v)));
    }
    m
}

pub fn written_by(r: &Record, me: Party) -> Party {
    field(r, "by").and_then(Party::of).unwrap_or(me)
}

pub fn author(c: &Ctx, terms_hash: &[u8; 32]) -> R<Party> {
    if c.party == Party::Paying {
        return Ok(Party::Serving);
    }
    Ok(present(get(c, Kind::Offer, &paper_id("o-", terms_hash)))?.map_or(Party::Serving, |r| crate::offers::author(&r)))
}

pub fn with_words(c: &Ctx, author: Party, p: &Payload) -> Rows {
    crate::theirs::said(c.party, author, term_words(p))
}

pub fn judged_ok() -> Out {
    Out::O(vec![("ok", Out::B(true))])
}
