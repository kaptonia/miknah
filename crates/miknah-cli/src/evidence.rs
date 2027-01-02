use std::path::{Path, PathBuf};

use miknah_claims::evidence::{self, Ask, Evidence, File};
use miknah_claims::recipient::{self, Key};
use miknah_claims::{outbox, seal, Why};
use miknah_export::assemble;
use miknah_galeed::Value;
use miknah_literals::constants as k7;
use miknah_literals::json::Out;
use miknah_standard::gate::Act;
use miknah_standard::order::{addr_of, b32_of, hex_of};
use miknah_standard::proposal::{self, Original};
use miknah_store::parts::{evidence_item, evidence_list};
use miknah_store::record::{Kind, Record};
use miknah_store::seam::Box_;

use crate::answer::{ok, s, strs};
use crate::book::{self, Opening};
use crate::fault::{Fault, Rows, R};
use crate::home::Ctx;
use crate::send::{field, Sending, Sent, Then};
use crate::shared::Flags;

fn said(layer: &'static str, (name, detail): Why) -> Fault {
    match name.as_str() {
        evidence::E_NAME if !detail.is_empty() => Fault::Arg(format!("文件名「{detail}」里有清单不支持的字符(只支持 ASCII 可见字符),请改名后再提交")),
        evidence::E_NONE => Fault::named("E_EVIDENCE_NONE", if detail.is_empty() { "没有可以提交的文件".to_string() } else { format!("没有可以提交的文件;跟随不了的链接:{detail}") }),
        "E_EVIDENCE_LIST" => Fault::named("E_EVIDENCE_LIST", detail),
        "E_EVIDENCE_CHANGED" => Fault::named("E_EVIDENCE_CHANGED", detail),
        seal::E_WRITE => Fault::named(seal::E_WRITE, detail),
        n if n.starts_with("E_ZK") => Fault::down("A4", name, detail),
        _ => Fault::down(layer, name, detail),
    }
}

fn subject(o: &Opening, claim: Option<u64>) -> Value {
    let t = |x: &str| Value::Str(x.to_string());
    let mut m = vec![
        ("chainId".into(), Value::Int(o.contract.chain)),
        ("codeHash".into(), t(k7::PROXY_CODE_HASH)),
        ("contract".into(), t(&o.contract.instance)),
        ("id".into(), Value::Str(hex_of(&o.contract.deal.id))),
        ("kind".into(), t("evm")),
    ];
    m.extend(claim.map(|n| ("claim".to_string(), Value::Int(n))));
    Value::Obj(m)
}

pub fn claim_of(f: &Flags, o: &Opening) -> R<Option<u64>> {
    match f.place("--claim")? {
        Some(n) if n >= o.live.claims.len() as u64 => Err(Fault::down("A1", "E_SUIT_NONE", format!("没有第 {} 起索赔", n + 1))),
        n => Ok(n),
    }
}

const DOSSIER: &str = "dossier";
const GIVEN: &str = "given";
const SEALED: &str = "sealed";

fn shelf(o: &Opening) -> String {
    format!("{}-evidence", book::contract_record(o.contract.chain, &o.contract.instance))
}

fn held(c: &Ctx, o: &Opening) -> R<Option<Record>> {
    crate::fault::present(book::get(c, Kind::Claim, &shelf(o)))
}

fn nth(n: u32) -> std::num::NonZeroU32 {
    std::num::NonZeroU32::new(n).unwrap_or(std::num::NonZeroU32::MIN)
}

fn lists(r: &Record) -> impl Iterator<Item = u32> + '_ {
    (1..=u32::try_from(r.parts.len()).unwrap_or(0)).filter(|n| r.part(&evidence_list(nth(*n))).is_some())
}

fn one_kept(c: &Ctx, r: &Record, n: u32, bytes: Vec<u8>, digest: [u8; 32]) -> R<Evidence> {
    let part = |name: &str| book::part(c, Box_::Contracts, &r.id, name);
    let m = miknah_evidence::sheet::check(&bytes).map_err(|f| Fault::named("E_EVIDENCE_LIST", format!("{f:?}")))?;
    let files = if r.part(&evidence_item(nth(n), 0)).is_none() {
        Vec::new()
    } else {
        m.files.iter().enumerate().map(|(i, f)| Ok(File { name: f.name().to_string(), was: f.name().to_string(), bytes: part(&evidence_item(nth(n), i as u32))? })).collect::<R<Vec<_>>>()?
    };
    Ok(Evidence { digest, bytes, files, links: Vec::new(), same: Vec::new() })
}

fn stored_under(c: &Ctx, r: &Record, digest: &[u8; 32]) -> R<Option<Evidence>> {
    for n in lists(r) {
        let bytes = book::part(c, Box_::Contracts, &r.id, &evidence_list(nth(n)))?;
        if miknah_evidence::sheet::manifest(&bytes).is_ok_and(|d| d == *digest) {
            return one_kept(c, r, n, bytes, *digest).map(Some);
        }
    }
    Ok(None)
}

fn stored(c: &Ctx, o: &Opening, digest: &[u8; 32]) -> R<Option<Evidence>> {
    held(c, o)?.map_or(Ok(None), |r| stored_under(c, &r, digest))
}

pub fn kept_all(c: &Ctx, o: &Opening) -> R<Vec<Evidence>> {
    let Some(r) = held(c, o)? else { return Ok(Vec::new()) };
    let mut out: Vec<Evidence> = Vec::new();
    for n in lists(&r) {
        let bytes = book::part(c, Box_::Contracts, &r.id, &evidence_list(nth(n)))?;
        let Ok(digest) = miknah_evidence::sheet::manifest(&bytes) else { continue };
        if out.iter().all(|e| e.digest != digest) {
            out.push(one_kept(c, &r, n, bytes, digest)?);
        }
    }
    Ok(out)
}

pub fn originals(c: &Ctx, chain: u64, instance: &str, manifest: &[u8]) -> R<Option<Vec<miknah_casepost::outbox::File>>> {
    let Ok(digest) = miknah_evidence::sheet::manifest(manifest) else { return Ok(None) };
    let id = format!("{}-evidence", book::contract_record(chain, instance));
    let Some(r) = crate::fault::present(book::get(c, Kind::Claim, &id))? else { return Ok(None) };
    let got = stored_under(c, &r, &digest)?.filter(|e| !e.files.is_empty());
    Ok(got.map(|e| e.files.into_iter().map(|f| (f.name, evidence::MEDIA.to_string(), f.bytes)).collect()))
}

pub fn of_bytes(c: &Ctx, o: &Opening, claim: Option<u64>, files: Vec<(String, Vec<u8>)>) -> R<Evidence> {
    evidence::compile(Ask { subject: subject(o, claim), party: &c.party_on(o.contract.chain)?, dossier: files, kit: None, loose: &[], note: None }).map_err(|w| said("K6", w))
}

pub fn handed_on(c: &Ctx, o: &Opening, e: &Evidence, messages: u64, m: &mut Rows) {
    let done = crate::post::evidence::hand(c, o, &e.digest, &e.bytes, messages);
    if let Err(f) = done {
        let more = std::mem::take(m);
        *m = crate::answer::with_trouble(more, vec![pick_undelivered(&f)]);
    }
}

fn pick_undelivered(f: &Fault) -> String {
    let (zh, en) = ("证据已上链,但未排进送达,请用「导出密文包」交给判官", "The evidence is on chain, but its delivery could not be set up. Hand the judge an exported sealed package instead");
    format!("{}({})", if miknah_literals::misuse::lang() == miknah_literals::misuse::Lang::En { en } else { zh }, f.token())
}

pub fn keep(c: &Ctx, o: &Opening, e: &Evidence, mark: Option<&str>) -> R<()> {
    let had = stored(c, o, &e.digest)?;
    if had.is_some_and(|x| x.files.len() >= e.files.len()) && mark.is_none() {
        return Ok(());
    }
    let r = held(c, o)?;
    let n = (1..).find(|n| r.as_ref().is_none_or(|r| r.part(&evidence_list(nth(*n))).is_none())).unwrap_or(1);
    let mut parts: Vec<(String, Vec<u8>)> = e.files.iter().enumerate().map(|(i, f)| (evidence_item(nth(n), i as u32), f.bytes.clone())).collect();
    parts.push((evidence_list(nth(n)), e.bytes.clone()));
    let mut fields = r.map(|r| r.fields).unwrap_or_default();
    if let Some(mark) = mark {
        fields.retain(|(k, _)| k != DOSSIER);
        fields.push((DOSSIER.to_string(), format!("{mark} {}", hex_of(&e.digest))));
    }
    book::put(c, Kind::Claim, &shelf(o), &fields, &parts)?;
    Ok(())
}

fn last_dossier(c: &Ctx, o: &Opening, mark: &str) -> R<Option<Evidence>> {
    let Some(r) = held(c, o)? else { return Ok(None) };
    match field(&r, DOSSIER).and_then(|f| f.split_once(' ')) {
        Some((m, d)) if m == mark => stored(c, o, &b32_of("清单", d)?),
        _ => Ok(None),
    }
}

fn exports(r: &Record) -> impl Iterator<Item = (&str, &str)> {
    field(r, SEALED).unwrap_or_default().split(' ').filter_map(|x| x.split_once('='))
}

fn exported(c: &Ctx, o: &Opening, digest: &[u8; 32]) -> R<Option<String>> {
    let want = hex_of(digest);
    Ok(held(c, o)?.and_then(|r| exports(&r).find(|(d, _)| *d == want).map(|(_, j)| j.to_string())))
}

fn note_export(c: &Ctx, o: &Opening, digest: &[u8; 32], judge: &str) -> R<()> {
    let Some(r) = held(c, o)? else { return Ok(()) };
    let want = hex_of(digest);
    let mut all: Vec<String> = exports(&r).filter(|(d, _)| *d != want).map(|(d, j)| format!("{d}={j}")).collect();
    all.push(format!("{want}={judge}"));
    book::change(c, Kind::Claim, &r.id, &[(SEALED, Some(&all.join(" ")))])?;
    Ok(())
}

pub struct Folder {
    pub files: Vec<(String, Vec<u8>)>,
    pub mark: String,
    pub unfit: usize,
    pub missing: Vec<u64>,
}

pub fn dossier(c: &Ctx, o: &mut Opening) -> R<Folder> {
    let got = crate::export::whole(c, o, &crate::export::Asked { compliance: None, all: false })?;
    Ok(Folder { files: got.files, mark: got.mark, unfit: got.unfit, missing: got.missing })
}

struct Made {
    evidence: Evidence,
    mark: Option<String>,
    unfit: usize,
    missing: Vec<u64>,
}

impl From<Evidence> for Made {
    fn from(evidence: Evidence) -> Made {
        Made { evidence, mark: None, unfit: 0, missing: Vec::new() }
    }
}

fn kit(c: &Ctx, f: &Flags) -> R<Option<miknah_zikaron::index::Kit>> {
    let Some(k) = f.one("--kit") else { return Ok(None) };
    let (home, manual) = crate::vaultverbs::zikaron_dir(c, f)?;
    let got = miknah_zikaron::survey(&home, manual.as_deref())?;
    let named = got.kits.iter().find(|x| x.path == k || x.id == k).cloned();
    named.map(Some).ok_or_else(|| Fault::down("A4", "E_ZK_NO_SUCH_KIT", k))
}

fn gather(c: &Ctx, f: &Flags, o: &mut Opening, claim: Option<u64>) -> R<Option<Made>> {
    let mut loose: Vec<PathBuf> = Vec::new();
    if let Some(dir) = f.one("--manifest-dir") {
        if !Path::new(dir).is_dir() {
            return Err(Fault::Arg(format!("--manifest-dir 要是一个文件夹:{dir}")));
        }
        loose.push(PathBuf::from(dir));
    }
    loose.extend(f.many("--file").into_iter().map(PathBuf::from));
    let kit = kit(c, f)?;
    let with = f.on("--dossier");
    if loose.is_empty() && kit.is_none() && !with {
        return Ok(None);
    }
    let alone = with && loose.is_empty() && kit.is_none() && f.one("--note").is_none() && claim.is_none();
    if alone {
        let mark = assemble::mark_of(&o.live.clone(), o.events()?);
        if let Some(e) = last_dossier(c, o, &mark)?.filter(|e| !e.files.is_empty()) {
            return Ok(Some(e.into()));
        }
    }
    let folder = if with { Some(dossier(c, o)?) } else { None };
    let (dossier, mark, unfit, missing) = folder.map_or((Vec::new(), None, 0, Vec::new()), |x| (x.files, Some(x.mark), x.unfit, x.missing));
    let evidence = evidence::compile(Ask { subject: subject(o, claim), party: &c.party_on(o.contract.chain)?, dossier, kit: kit.as_ref(), loose: &loose, note: f.one("--note").map(str::to_string) }).map_err(|w| said("K6", w))?;
    Ok(Some(Made { evidence, mark: mark.filter(|_| alone), unfit, missing }))
}

fn named_for(f: &Flags, claim: Option<u64>) -> Option<u64> {
    claim.filter(|_| f.on("--dossier") || f.one("--file").is_some() )
}

pub fn given(c: &Ctx, f: &Flags, o: &mut Opening, claim: Option<u64>) -> R<Option<Evidence>> {
    crate::company::no_evidence(c)?;
    Ok(gather(c, f, o, named_for(f, claim))?.map(|m| m.evidence))
}

fn word(x: &str) -> String {
    if x.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._:=-".contains(&b)) { x.to_string() } else { format!("'{}'", x.replace('\'', "'\\''")) }
}

fn left_to_commit(run: &Sending<'_>, o: &Opening, how: &str, m: &mut Rows) {
    let next = format!("{}-commit --contract {} --chain {} {how} --send true", run.c.party.name(), o.contract.instance, o.contract.chain);
    m.retain(|(k, _)| !matches!(*k, "next" | "undone"));
    m.extend([("next", s(next)), ("undone", s("commit"))]);
}

fn given_again(f: &Flags, claim: Option<u64>) -> String {
    let mut out: Vec<String> = ["--manifest-dir", "--file", "--kit", "--note", "--dossier"].iter().flat_map(|k| f.many(k).into_iter().map(move |v| format!("{k} {}", word(&v)))).collect();
    out.extend(claim.map(|n| format!("--claim {}", n + 1)));
    out.join(" ")
}

pub fn after(run: &Sending<'_>, f: &Flags, o: &mut Opening, e: Option<Evidence>, sent: &Sent, claim: Option<u64>, m: Rows) -> R<Out> {
    let about = named_for(f, claim);
    let mut m = m;
    if matches!(sent, Sent::Landed(one) if one.blind() && claim.is_none()) && e.is_some() {
        left_to_commit(run, o, &given_again(f, None), &mut m);
        return Ok(crate::answer::undone(&[("commit".to_string(), Fault::down("A2", "E_CHAIN_UNREAD", "已上链,但索赔的编号没有读到;请先用 claim-show 看清是第几起,再提交证据并给 --claim"))], m));
    }
    if !matches!(sent, Sent::Landed(_)) || !f.on("--dossier") && about.is_none() {
        return then_commit(run, o, e, m);
    }
    let mut again = || -> R<Option<Evidence>> {
        let at = o.contract.instance.clone();
        *o = book::open_now(run.c, run.net.clone(), &at)?;
        let mark = assemble::mark_of(&o.live.clone(), o.events()?);
        let made = gather(run.c, f, o, about)?.map(|x| x.evidence);
        if let Some(e) = made.as_ref().filter(|_| f.on("--dossier")) {
            keep(run.c, o, e, None)?;
            book::change(run.c, Kind::Claim, &shelf(o), &[(GIVEN, Some(&format!("{mark} {}", hex_of(&e.digest))))])?;
        }
        Ok(made)
    };
    match again() {
        Ok(e) => then_commit(run, o, e, m),
        Err(x) => {
            left_to_commit(run, o, &given_again(f, about), &mut m);
            Ok(crate::answer::undone(&[("commit".to_string(), x)], m))
        }
    }
}

fn named(c: &Ctx, f: &Flags, o: &Opening) -> R<Evidence> {
    match (f.one("--manifest-file"), f.one("--manifest")) {
        (Some(p), _) => {
            let bytes = book::read_file(p, 1 << 24)?;
            let digest = miknah_evidence::sheet::manifest(&bytes).map_err(|f| Fault::named("E_EVIDENCE_LIST", format!("证据清单读不出:{f:?}")))?;
            Ok(match stored(c, o, &digest)? {
                Some(e) => e,
                None => Evidence { digest, bytes, files: Vec::new(), links: Vec::new(), same: Vec::new() },
            })
        }
        (_, Some(h)) => {
            let digest = b32_of("清单", h).map_err(|_| Fault::Arg("--manifest 要是一枚 32 字节的哈希".into()))?;
            stored(c, o, &digest)?.ok_or_else(|| Fault::named("E_EVIDENCE_LIST", "本机没有这一份清单"))
        }
        _ => Err(Fault::named("E_EVIDENCE_NONE", "没有可以提交的文件")),
    }
}

fn evidence_rows(e: &Evidence) -> Rows {
    let mut m = vec![("files", strs(e.files.iter().map(|f| &f.name))), ("manifest", s(hex_of(&e.digest)))];
    if !e.links.is_empty() {
        m.push(("links", strs(&e.links)));
    }
    if !e.same.is_empty() {
        m.push(("sameContent", strs(&e.same)));
    }
    m
}

fn made_rows(x: &Made) -> Rows {
    let mut m = evidence_rows(&x.evidence);
    if x.unfit > 0 {
        m.push(("unlistedEntries", Out::N(x.unfit as u64)));
    }
    if !x.missing.is_empty() {
        m.push(("missingAmendments", Out::A(x.missing.iter().map(|n| Out::N(*n)).collect())));
    }
    m
}

pub fn then_commit(run: &Sending<'_>, o: &Opening, e: Option<Evidence>, mut m: Rows) -> R<Out> {
    let Some(e) = e else { return Ok(ok(m)) };
    m.extend(evidence_rows(&e));
    if !run.c.flags.sends() {
        crate::fees::also(run, &mut m, miknah_standard::gate::Name::Commit, 1);
        return Ok(ok(m));
    }
    let kept = keep(run.c, o, &e, None);
    let how = format!("--manifest {}", hex_of(&e.digest));
    let got = kept.and_then(|()| run.whole(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), Then::Done));
    m.retain(|(k, _)| *k != "txs");
    m.push(("txs", run.txs()));
    match got {
        Ok(_) => {
            handed_on(run.c, o, &e, 0, &mut m);
            m.push(("outbox", outbox_rows(run.c, o, &e.digest).unwrap_or_else(|f| unsent_row(&f))));
            Ok(ok(m))
        }
        Err(f) => {
            left_to_commit(run, o, &how, &mut m);
            Ok(crate::answer::undone(&[("commit".to_string(), f)], m))
        }
    }
}

pub fn committed(c: &Ctx, o: &mut Opening, digest: &[u8; 32]) -> R<Option<String>> {
    let mine = c.keys_on(o.contract.chain)?;
    let by_me = |x: &&miknah_scan::scan::Moment| x.log.args.iter().any(|v| miknah_standard::order::who(v).is_ok_and(|a| mine.iter().any(|k| k.eq_ignore_ascii_case(&a))));
    Ok(o.events()?.iter().filter(|x| x.log.name == "Committed" && x.log.args.get(2).and_then(|v| v.word().ok()) == Some(*digest)).find(by_me).map(|x| x.tx.clone()))
}

pub fn recipient_of(c: &Ctx, chain: u64, judge: &str) -> R<Key> {
    crate::cands::with_kin(c, chain, |net, kin| miknah_chain::view::height(net).map(|(at, _)| recipient::read(net, kin, at, judge)).unwrap_or_else(|e| Err((recipient::No::Unread, format!("{}:{}", e.name(), e.detail())))))
}

pub fn unsent_row(f: &Fault) -> Out {
    Out::A(vec![Out::O(vec![("detail", s(f.detail())), ("state", s(outbox::NOT_SENT)), ("why", s(f.token()))])])
}

pub fn outbox_rows(c: &Ctx, o: &Opening, digest: &[u8; 32]) -> R<Out> {
    let posted = crate::post::evidence::posted(c, o, digest)?;
    let judge = outbox::seated(&o.live).map(|x| x.judge).filter(|_| !posted.as_ref().is_some_and(|p| p.as_post().at().sent()));
    let key = match judge {
        Some(j) => Some(recipient_of(c, o.contract.chain, &j)?),
        None => None,
    };
    Ok(outbox_row(o, digest, key.as_ref(), exported(c, o, digest)?.as_deref(), posted.as_ref()))
}

fn outbox_row(o: &Opening, digest: &[u8; 32], key: Option<&Key>, sealed: Option<&str>, posted: Option<&crate::post::evidence::Posted>) -> Out {
    let p = outbox::place(&o.live, key, sealed, posted.map(crate::post::evidence::Posted::as_post).as_ref());
    let mut m = vec![("manifest", s(hex_of(digest))), ("state", s(p.at.word()))];
    m.extend(p.judge.map(|j| ("judge", s(j))));
    m.extend(p.at.why().map(|w| ("why", s(w))));
    m.extend(p.at.why_name().map(|w| ("whyName", s(w))));
    m.extend(p.was.map(|w| ("was", s(w))));
    if let Some(x) = posted.map(|x| &x.staged) {
        m.extend([("id", s(&x.id)), ("letter", s(&x.letter)), ("sealed", Out::B(x.is_sealed()))]);
    }
    Out::A(vec![Out::O(m)])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub was: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct Survey {
    pub title: String,
    pub items: Vec<Item>,
    pub links: Vec<String>,
    pub manifest: Option<String>,
    pub judge: Option<String>,
    pub no_judge: bool,
    pub key: Option<Result<String, &'static str>>,
    pub already: Option<String>,
    pub claims: Vec<String>,
    pub fee: Option<String>,
}

const COMMIT_GAS: u64 = 150_000;

fn commit_fee(c: &Ctx, o: &Opening, manifest: Option<[u8; 32]>) -> Option<String> {
    let run = Sending::on(c, o.contract.chain).ok()?;
    let d = &o.contract.deal;
    let by_chain = || -> Option<u128> {
        let act = Act::Commit { manifest: manifest? };
        let deed = miknah_chain::send::Deed { to: addr_of("收件", &act.to(d)).ok()?, value: 0, data: act.data(d).ok()?, again: act.name().again(), pushes: 0, route: false };
        miknah_chain::send::price(&run.net, &addr_of("发送者", &run.who).ok()?, &deed, run.at().ok()?).ok().map(|p| p.fees.cap_wei())
    };
    if let Some(wei) = by_chain() {
        return Some(wei.to_string());
    }
    let gas = COMMIT_GAS.saturating_add(crate::fees::new_state(&run));
    miknah_chain::send::suggested_fees(&run.net).ok().map(|f| f.at_gas(gas).to_string())
}

fn items(e: &Evidence) -> Vec<Item> {
    e.files.iter().map(|f| Item { name: f.name.clone(), was: f.was.clone(), bytes: f.bytes.len() as u64, sha256: miknah_galeed::hash::hex_encode(&miknah_galeed::hash::sha256(&f.bytes)) }).collect()
}

pub fn key_word(k: Key) -> Result<String, &'static str> {
    k.map(|b| b.recipient().to_string()).map_err(|(no, _)| no.word())
}

pub fn survey(c: &Ctx, f: &Flags) -> R<Survey> {
    let mut o = book::asked(c)?;
    let claim = claim_of(f, &o)?;
    let made = match gather(c, f, &mut o, claim) {
        Err(e) if e.name() == "E_EVIDENCE_NONE" => None,
        got => got?,
    };
    let already = match &made {
        Some(m) => committed(c, &mut o, &m.evidence.digest)?,
        None => None,
    };
    let seated = outbox::seated(&o.live).map(|x| x.judge);
    let key = seated.as_deref().map(|j| recipient_of(c, o.contract.chain, j)).transpose()?.map(key_word);
    let types = &o.contract.deal.offer().claim_types;
    let titles = o.contract.pack.as_ref().map(|p| &p.payload.terms.claim_types);
    let named = |n: u64| usize::try_from(n).ok().and_then(|n| titles?.get(n)?.title.clone()).unwrap_or_default();
    let fee = if already.is_some() { None } else { commit_fee(c, &o, made.as_ref().map(|m| m.evidence.digest)) };
    Ok(Survey {
        fee,
        title: crate::contracts::title_of(&o.contract),
        items: made.as_ref().map(|m| items(&m.evidence)).unwrap_or_default(),
        links: made.as_ref().map(|m| m.evidence.links.clone()).unwrap_or_default(),
        manifest: made.as_ref().map(|m| hex_of(&m.evidence.digest)),
        no_judge: seated.is_none() && !o.live.status.pending_draw,
        judge: seated,
        key,
        already,
        claims: o.live.claims.iter().filter(|x| (x.ctype as usize) < types.len()).map(|x| named(x.ctype)).collect(),
    })
}

#[derive(Clone, Debug)]
pub struct Past {
    pub title: String,
    pub manifest: String,
    pub items: Vec<Item>,
    pub dossier: bool,
    pub note: String,
    pub claim: Option<u64>,
    pub tx: Option<String>,
    pub place: outbox::Place,
    pub no_judge: bool,
}

pub fn past(c: &Ctx, f: &Flags) -> R<Past> {
    let mut o = book::asked(c)?;
    let e = named(c, f, &o)?;
    let m = miknah_evidence::sheet::check(&e.bytes).map_err(|f| Fault::named("E_EVIDENCE_LIST", format!("{f:?}")))?;
    let tx = committed(c, &mut o, &e.digest)?;
    let key = outbox::seated(&o.live).map(|x| recipient_of(c, o.contract.chain, &x.judge)).transpose()?;
    let posted = crate::post::evidence::posted(c, &o, &e.digest)?;
    let place = outbox::place(&o.live, key.as_ref(), exported(c, &o, &e.digest)?.as_deref(), posted.as_ref().map(crate::post::evidence::Posted::as_post).as_ref());
    let claim = match m.subject_ref.get("claim") {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let listed = if e.files.is_empty() { m.files.iter().map(|f| Item { name: f.name().into(), was: f.name().into(), bytes: f.bytes(), sha256: f.sha256().into() }).collect() } else { items(&e) };
    let dossier = listed.iter().any(|x: &Item| x.name == miknah_literals::literals::DOSSIER_INDEX_FILE);
    Ok(Past { title: crate::contracts::title_of(&o.contract), manifest: hex_of(&e.digest), items: listed, dossier, note: m.note_md.unwrap_or_default(), claim, tx, place, no_judge: o.live.status.no_judge })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelved {
    pub manifest: String,
    pub files: usize,
    pub dossier: bool,
    pub claim: Option<u64>,
    pub current: bool,
    pub exported: Option<String>,
}

pub fn shelved(c: &Ctx, o: &Opening) -> R<Vec<Shelved>> {
    let Some(r) = held(c, o)? else { return Ok(Vec::new()) };
    let mark = assemble::mark_of(&o.live, &o.events);
    let last: Vec<String> = [DOSSIER, GIVEN].into_iter().filter_map(|k| field(&r, k)?.split_once(' ')).filter(|(m, _)| *m == mark).map(|(_, d)| d.to_string()).collect();
    let mut out: Vec<Shelved> = Vec::new();
    for n in lists(&r) {
        let bytes = book::part(c, Box_::Contracts, &r.id, &evidence_list(nth(n)))?;
        let (Ok(digest), Ok(m)) = (miknah_evidence::sheet::manifest(&bytes), miknah_evidence::sheet::check(&bytes)) else { continue };
        let manifest = hex_of(&digest);
        if out.iter().any(|x| x.manifest == manifest) {
            continue;
        }
        out.push(Shelved {
            files: m.files.len(),
            dossier: m.files.iter().any(|f| f.name() == miknah_literals::literals::DOSSIER_INDEX_FILE),
            claim: if let Some(Value::Int(n)) = m.subject_ref.get("claim") { Some(*n) } else { None },
            current: last.contains(&manifest),
            exported: exports(&r).find(|(d, _)| *d == manifest).map(|(_, j)| j.to_string()),
            manifest,
        });
    }
    Ok(out)
}

fn commit(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let made = match { let claim = claim_of(f, &o)?; gather(c, f, &mut o, claim)? } {
        Some(m) => m,
        None => named(c, f, &o)?.into(),
    };
    let e = &made.evidence;
    let mut m = o.triple();
    m.extend(made_rows(&made));
    m.extend(o.live.standing_seat().map(|x| ("judge", s(&x.judge))));
    if let Some(tx) = committed(c, &mut o, &e.digest)? {
        m.extend([("action", s("commit")), ("already", Out::B(true)), ("sent", Out::B(false)), ("txHash", s(tx))]);
        if c.flags.sends() {
            handed_on(c, &o, e, 0, &mut m);
        }
        m.push(("outbox", outbox_rows(c, &o, &e.digest)?));
        return Ok(ok(m));
    }
    let run = Sending::on(c, o.contract.chain)?;
    if c.flags.sends() || crate::company::exporting(c) {
        keep(c, &o, e, made.mark.as_deref())?;
    }
    c.papers.borrow_mut().push(Original { kind: proposal::EVIDENCE.into(), name: proposal::EVIDENCE_NAME.into(), bytes: e.bytes.clone() });
    let (rows, _) = run.single(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), "E_EVIDENCE_NONE", Then::Done)?;
    m.extend(rows);
    if c.flags.sends() {
        handed_on(c, &o, e, 0, &mut m);
    }
    let sent = !c.sent.borrow().is_empty();
    m.push(("outbox", outbox_rows(c, &o, &e.digest).or_else(|f| if sent { Ok(unsent_row(&f)) } else { Err(f) })?));
    Ok(ok(m))
}

pub fn dossier_stands(c: &Ctx, o: &mut Opening) -> R<bool> {
    let mark = assemble::mark_of(&o.live.clone(), o.events()?);
    last_dossier(c, o, &mark)?.map_or(Ok(false), |e| committed(c, o, &e.digest).map(|x| x.is_some()))
}

pub fn after_activation(run: &Sending<'_>, o: &mut Opening) -> R<Option<Out>> {
    let c = run.c;
    let owed = outbox::seated(&o.live).is_some_and(|x| !x.accepted);
    if !owed {
        return Ok(None);
    }
    if crate::company::stands_for(run, &o.contract.deal)?.is_some() {
        return Ok(Some(Out::A(vec![Out::O(vec![("detail", s("公司席的案卷先用 seal 导出密文包交给判官,清单哈希再以 commit --export-proposal 上链")), ("state", s(outbox::NOT_SENT)), ("why", s(crate::company::E_PROPOSES))])])));
    }
    let mark = assemble::mark_of(&o.live.clone(), o.events()?);
    let made: Made = match last_dossier(c, o, &mark)? {
        Some(e) => e.into(),
        None => {
            let x = dossier(c, o)?;
            let evidence = evidence::compile(Ask { subject: subject(o, None), party: &c.party_on(o.contract.chain)?, dossier: x.files, kit: None, loose: &[], note: None }).map_err(|w| said("K6", w))?;
            Made { evidence, mark: Some(x.mark), unfit: x.unfit, missing: x.missing }
        }
    };
    let e = &made.evidence;
    if committed(c, o, &e.digest)?.is_none() {
        keep(c, o, e, made.mark.as_deref())?;
        run.whole(&o.contract.deal, &Act::Commit { manifest: e.digest }, &o.tag(), Then::Done)?;
    }
    handed_on(c, o, e, 0, &mut Vec::new());
    outbox_rows(c, o, &e.digest).map(Some)
}

fn seal_verb(c: &Ctx, f: &Flags) -> R<Out> {
    let mut o = book::asked(c)?;
    let made = match { let claim = claim_of(f, &o)?; gather(c, f, &mut o, claim)? } {
        Some(m) => m,
        None => named(c, f, &o)?.into(),
    };
    let e = &made.evidence;
    if e.files.is_empty() {
        return Err(Fault::named("E_EVIDENCE_LIST", "本机没有这一份清单的原件,请连同文件一起给"));
    }
    let seated = outbox::seated(&o.live).ok_or_else(|| Fault::down("A1", "E_JUDGE_NONE", "此刻没有在任的判官"))?;
    let key = recipient_of(c, o.contract.chain, &seated.judge)?.map_err(|(no, detail)| {
        let name = if no == recipient::No::Unread { "E_CANDS_UNREACHABLE" } else { seal::E_RECIPIENT };
        Fault::down("K6", name, if detail.is_empty() { no.word().to_string() } else { format!("{} {detail}", no.word()) }).with(vec![("judge", s(&seated.judge)), ("why", s(no.word()))])
    })?;
    let all = seal::sealed(&key, &e.bytes, &e.files).map_err(|w| said("K6", w))?;
    let short = |x: &str| x.trim_start_matches("0x").get(..8).unwrap_or_default().to_string();
    let name = format!("miknah-{}-{}-{}", short(&o.contract.instance), short(&hex_of(&e.digest)), short(&seated.judge));
    let out = std::path::absolute(f.need("--out")?).map_err(|e| Fault::Io(e.to_string()))?;
    let before = exported(c, &o, &e.digest)?;
    keep(c, &o, e, made.mark.as_deref())?;
    let got = seal::export(&all, &out, &name).map_err(|w| said("K6", w))?;
    note_export(c, &o, &e.digest, &seated.judge)?;
    let on_chain = committed(c, &mut o, &e.digest)?;
    let mut m = o.triple();
    m.extend(made_rows(&made).into_iter().filter(|(k, _)| *k != "files"));
    m.extend([("committed", Out::B(on_chain.is_some())), ("dir", s(got.dir)), ("files", strs(got.files)), ("judge", Out::O(vec![("address", s(&seated.judge)), ("key", s(key.recipient()))])), ("outbox", outbox_row(&o, &e.digest, None, Some(&seated.judge), None))]);
    m.extend(before.filter(|j| *j != seated.judge).map(|j| ("was", s(j))));
    m.extend(on_chain.map(|tx| ("txHash", s(tx))));
    Ok(ok(m))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "commit" => commit(c, f),
        "seal" => seal_verb(c, f),
        _ => return None,
    })
}
