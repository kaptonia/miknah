use std::cell::RefCell;
use std::collections::BTreeMap;

use miknah_casepost::host::{Host, Known, Said, Store, Want};
use miknah_casepost::letter::{self, Line, Type};
use miknah_casepost::member::Members;
use miknah_casepost::outbox::{self, File, Outbox, Sealed, Staged, FROM_EVIDENCE};
use miknah_casepost::post;
use miknah_casepost::transcript::{self, Paper, Params, Person};
use miknah_claims::evidence as made;
use miknah_claims::outbox::Post;
use miknah_claims::recipient::Key;
use miknah_claims::seal;
use miknah_literals::misuse::{lang, Lang};
use miknah_standard::order::hex_of;

use super::facts::{self, Facts};
use super::host::{bound, fault, set_in, Home, Voice};
use super::ops::Case;
use crate::book::Opening;
use crate::fault::{Fault, R};
use crate::home::Ctx;

pub const TRANSCRIPT: &str = "transcript.html";

pub const E_PICK_LINE: &str = "E_MSG_PICK_LINE";

pub fn hand(c: &Ctx, o: &Opening, digest: &[u8; 32], bytes: &[u8], messages: u64) -> R<()> {
    let v = Voice::of(c)?;
    stage(c, &v, o, digest, bytes, messages)?;
    deliver(c, &v, Some(digest))
}

fn stage(c: &Ctx, h: &Home<'_>, o: &Opening, digest: &[u8; 32], bytes: &[u8], messages: u64) -> R<()> {
    let me = c.who()?;
    let (at, manifest) = (&o.contract, hex_of(digest));
    let id = outbox::record_id(&at.instance, &manifest);
    if outbox::list(h, &me).map_err(fault)?.iter().all(|s| s.id != id) {
        outbox::stage(h, &me, &at.instance, at.chain, &hex_of(&at.deal.id), bytes, &outbox::Origins::default(), &[], None, FROM_EVIDENCE, c.now).map_err(fault)?;
        if messages > 0 {
            outbox::count(h, &me, &id, messages).map_err(fault)?;
        }
    }
    Ok(())
}

pub fn set_up(c: &Ctx) -> bool {
    set_in(c).is_ok_and(|s| s.is_some_and(|s| s.on))
}

pub struct Posted {
    pub staged: Staged,
    pub judge: Option<String>,
}

impl Posted {
    pub fn as_post(&self) -> Post<'_> {
        Post { staged: &self.staged, judge: self.judge.as_deref() }
    }
}

pub fn staged(c: &Ctx, me: &str) -> Vec<Staged> {
    Home::of(c).ok().and_then(|h| outbox::list(&h, me).ok()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub chain: u64,
    pub instance: String,
    pub manifest: String,
    pub id: String,
    pub messages: u64,
    pub at: miknah_claims::outbox::At,
    pub was: bool,
}

pub fn placed(c: &Ctx) -> R<Vec<Placed>> {
    let me = c.who()?;
    let one = |r: &Staged| {
        let f = facts::known(&c.data, &me, r.chain, &r.instance);
        Placed { chain: r.chain, instance: r.instance.clone(), manifest: r.manifest.to_ascii_lowercase(), id: r.id.clone(), messages: r.messages, at: super::rows::at_of(r, f.as_ref()), was: !r.was_judge.is_empty() }
    };
    Ok(staged(c, &me).iter().filter(|r| !super::rows::waits(r)).map(one).collect())
}

pub fn posted(c: &Ctx, o: &Opening, digest: &[u8; 32]) -> R<Option<Posted>> {
    if !set_up(c) {
        return Ok(None);
    }
    let me = c.who()?;
    let id = outbox::record_id(&o.contract.instance, &hex_of(digest));
    let Some(one) = staged(c, &me).into_iter().find(|s| s.id == id) else { return Ok(None) };
    let known = facts::known(&c.data, &me, o.contract.chain, &o.contract.instance);
    let seat = miknah_claims::outbox::seated(&o.live).map(|s| s.judge);
    let f = match known.filter(|f| seat.as_deref().unwrap_or_default().eq_ignore_ascii_case(&f.judge)) {
        Some(f) => f,
        None => facts::of_opening(c, o, facts::stamp())?,
    };
    Ok(Some(Posted { staged: one, judge: Some(f.judge_now).filter(|j| !j.is_empty()) }))
}

struct Sealer<'h, 'a> {
    h: &'h Home<'a>,
    begun: u64,
    keys: RefCell<BTreeMap<(u64, String), Key>>,
}

impl Sealer<'_, '_> {
    fn facts(&self, owner: &str, s: &Staged) -> Known<Facts> {
        if let Some(f) = facts::known(self.h.data, owner, s.chain, &s.instance).filter(|f| f.read >= self.begun) {
            return Known::Is(f);
        }
        let Some(case) = letter::Case::new(s.chain, &s.instance, &s.case_id) else { return Known::NotYet };
        match self.h.facts_now(owner, &case) {
            Ok(f) => Known::Is(f),
            Err(e) => Known::No(e),
        }
    }

    fn on_chain(&self, owner: &str, s: &Staged) -> Result<bool, Said> {
        self.h.within(owner, |c| {
            let said = |e: Fault| facts::unread(&e);
            let mut o = crate::book::open(c, s.chain, &s.instance).map_err(said)?;
            let digest = miknah_standard::order::b32_of("清单", &s.manifest).map_err(|e| said(e.into()))?;
            crate::evidence::committed(c, &mut o, &digest).map(|tx| tx.is_some()).map_err(said)
        })
    }
}

impl Outbox for Sealer<'_, '_> {
    fn phase(&self, _owner: &str, _s: &Staged) -> Known<u64> {
        Known::Is(3)
    }

    fn committed(&self, owner: &str, s: &Staged, _mine: &[String]) -> Known<bool> {
        if s.state == outbox::ON {
            return Known::Is(true);
        }
        self.on_chain(owner, s).map_or_else(Known::No, Known::Is)
    }

    fn reading(&self, owner: &str, s: &Staged) -> Known<(Members, String)> {
        match self.facts(owner, s) {
            Known::Is(f) => match f.members() {
                Ok(m) => Known::Is((m, f.judge_now)),
                Err(e) => Known::No(e),
            },
            Known::NotYet => Known::NotYet,
            Known::No(e) => Known::No(e),
        }
    }

    fn originals(&self, s: &Staged) -> Option<Vec<File>> {
        let owner = self.h.locals.iter().map(|(o, _)| o.clone()).find(|o| self.h.fields(o, miknah_casepost::host::Shelf::Outbox, &s.id).is_ok_and(|f| f.is_some()))?;
        self.h.within(&owner, |c| crate::evidence::originals(c, s.chain, &s.instance, &s.manifest_bytes).map_err(|e| facts::unread(&e))).ok().flatten()
    }

    fn seal(&self, owner: &str, s: &Staged, files: &[File], judge: &str) -> Sealed {
        let at = (s.chain, judge.to_string());
        let held = self.keys.borrow().get(&at).cloned();
        let key = match held {
            Some(k) => k,
            None => {
                let got = self.h.within(owner, |c| crate::evidence::recipient_of(c, s.chain, judge).map_err(|e| facts::unread(&e)));
                let k = got.unwrap_or_else(|(n, d)| Err((miknah_claims::recipient::No::Unread, format!("{n}: {d}"))));
                self.keys.borrow_mut().insert(at, k.clone());
                k
            }
        };
        let to = match key {
            Ok(b) => b,
            Err((no, _)) => return Sealed::No { why: no.why(), name: no.word().to_string() },
        };
        let files: Vec<made::File> = files.iter().map(|(name, _, bytes)| made::File { name: name.clone(), was: name.clone(), bytes: bytes.clone() }).collect();
        match seal::sealed(&to, &s.manifest_bytes, &files) {
            Ok(parts) => Sealed::Parts(parts),
            Err((name, _)) => Sealed::No { why: outbox::WHY_RESELECT, name },
        }
    }

    fn mine(&self, owner: &str) -> Vec<String> {
        miknah_vault::store::keys_of(self.h.data, owner).unwrap_or_else(|_| vec![owner.to_string()])
    }
}

fn settled(s: &Staged) -> bool {
    matches!(s.state.as_str(), outbox::DELIVERED | outbox::RECEIVED)
}

fn due(h: &Home<'_>, owner: &str, s: &Staged) -> bool {
    let f = facts::known(h.data, owner, s.chain, &s.instance);
    match &f {
        Some(f) if settled(s) => f.stands() && !f.over && !f.judge_now.eq_ignore_ascii_case(&s.judge),
        Some(f) => !(f.over && !f.stands()),
        None => !settled(s),
    }
}

pub fn carry(h: &Voice<'_>, owner: &str) -> usize {
    carry_only(h, owner, |_| true)
}

pub fn carry_only(h: &Voice<'_>, owner: &str, which: impl Fn(&Staged) -> bool) -> usize {
    let h: &Home<'_> = h;
    let Some(set) = h.set().filter(|s| s.on) else { return 0 };
    let Ok(all) = outbox::list(h, owner) else { return 0 };
    let ob = Sealer { h, begun: facts::stamp(), keys: RefCell::new(BTreeMap::new()) };
    let at = outbox::stations(set.inbox, set.files);
    let mut moved = 0;
    for mut s in all.into_iter().filter(|s| which(s) && due(h, owner, s)) {
        if miknah_casepost::halt::on() {
            break;
        }
        let was = (s.state.clone(), s.why.clone(), s.why_name.clone(), s.judge.clone());
        if let Err(e) = outbox::tick(h, h, &ob, &at, owner, &mut s, h.now()) {
            s.why_name = e.0;
            let _ = outbox::save(h, owner, &s);
        }
        moved += usize::from(was != (s.state.clone(), s.why.clone(), s.why_name.clone(), s.judge.clone()));
    }
    moved
}

fn deliver(c: &Ctx, h: &Voice<'_>, digest: Option<&[u8; 32]>) -> R<()> {
    if !set_up(c) {
        return Ok(());
    }
    if c.is_lent() {
        facts::ring();
        return Ok(());
    }
    super::host::reach(c)?;
    let me = c.who()?;
    super::ops::card_out(h, &me);
    if bound(h, &me) {
        let want = digest.map(|d| hex_of(d));
        carry_only(h, &me, |s| want.as_deref().is_none_or(|w: &str| w.eq_ignore_ascii_case(&s.manifest)));
    }
    Ok(())
}

pub fn seated_anew(c: &Ctx, chain: u64, instance: &str) {
    if set_up(c) && !c.is_lent() && facts::read(c, chain, instance).is_ok() {
        let _ = Voice::of(c).and_then(|v| deliver(c, &v, None));
    }
    if c.is_lent() {
        wake(c, chain, instance);
    }
}

pub fn wake(c: &Ctx, chain: u64, instance: &str) {
    let Ok(me) = c.who() else { return };
    let Some(case) = facts::known(&c.data, &me, chain, instance).and_then(|f| f.case()) else { return };
    facts::ask(&me, &Want::Case(case));
    facts::ring();
}

fn said(zh: &str, en: &str) -> String {
    if lang() == Lang::En { en } else { zh }.to_string()
}

pub fn seat_say(seat: &str) -> String {
    match seat {
        "serving" => said("服务方", "Provider"),
        "paying" => said("付款方", "Payer"),
        super::JUDGE => said("判官", "Judge"),
        _ => String::new(),
    }
}

pub fn line_say(l: &Line) -> String {
    if *l == Line::Group { said("全体", "Everyone") } else { said("判官", "Judge") }
}

fn words(line: &Line, title: &str) -> Vec<(String, String)> {
    vec![
        ("title".into(), format!("{} · {title}", said("消息誊本", "Message transcript"))),
        ("line".into(), line_say(line)),
        ("made".into(), said("截至", "As of")),
        ("bytes".into(), said("字节", "bytes")),
        ("sha256".into(), "SHA-256".into()),
        ("foot".into(), said("本页由页内所附的签名原件生成;改动任何一字,核对即不通过。", "This page is made from the signed originals it carries; changing any character makes the check fail.")),
    ]
}

pub struct Picked {
    pub ids: Vec<String>,
    pub transcript: Vec<u8>,
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn ids_of(given: &str) -> R<Vec<String>> {
    let mut ids: Vec<String> = Vec::new();
    for id in given.split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() { Err(Fault::Arg("要 --messages".into())) } else { Ok(ids) }
}

fn packed(i: usize, name: &str) -> String {
    let plain = !name.is_empty() && name.bytes().all(|b| b.is_ascii_graphic() && !b"/\\:*?\"<>|".contains(&b)) && !name.starts_with('.');
    if plain {
        return name.to_string();
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty() && e.len() <= 8 && e.bytes().all(|c| c.is_ascii_alphanumeric()));
    ext.map_or_else(|| format!("file-{}", i + 1), |e| format!("file-{}.{e}", i + 1))
}

pub fn picked(x: &Case<'_>, ids: &[String]) -> R<Picked> {
    super::host::reach(x.c)?;
    let h = x.home()?;
    let book = x.book()?;
    let none = |id: &str| Fault::down("M1", post::E_NO_MESSAGE, id);
    let rows: Vec<&post::Stored> = ids.iter().map(|i| book.entry(i).ok_or_else(|| none(i))).collect::<R<_>>()?;
    let pairs = super::hidden::pairs(&book, Some(&x.facts));
    if let Some(e) = rows.iter().find(|e| pairs.stand(&e.letter.id_hex()).is_some()) {
        return Err(Fault::down("M1", post::E_NOT_FILE, e.letter.id_hex()));
    }
    if rows.iter().any(|e| e.line != rows[0].line) {
        return Err(Fault::down("M1", E_PICK_LINE, ""));
    }
    let mut me = None;
    let members = x.facts.members().map_err(fault)?;
    let (mut letters, mut keys, mut files) = (Vec::new(), Vec::new(), Vec::new());
    for e in &rows {
        let id = e.letter.id_hex();
        let l = letter::read(&e.letter).ok_or_else(|| none(&id))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(Fault::down("M1", post::E_NOT_FILE, id));
        }
        if let (Some(b), Some(k)) = (l.blobs.first(), e.keys.first()) {
            if me.is_none() {
                me = Some(h.me(&x.me)?);
            }
            let Some(mine) = &me else { continue };
            let plain = miknah_casepost::book::get_file(b, k, &[], &mine.comm, x.c.now).map_err(|r| fault((r.name.to_string(), format!("{} · {}", b.name, r.detail))))?;
            files.push((b.name.clone(), plain));
        }
        letters.push(e.letter.clone());
        keys.push(e.letter.pubkey);
    }
    let made = rows.iter().map(|e| e.letter.created_at).max().unwrap_or(0);
    let bindings = post::bindings_of(&keys, made);
    let people = members.parties.iter().chain(&members.judges).map(|m| Person { address: m.address.clone(), role: seat_say(&post::role_word(&members, &m.address)), label: String::new() });
    let former = keys.iter().filter_map(|k| bindings.iter().filter_map(miknah_casepost::key::read).find(|b| b.key == *k)).map(|b| b.address).filter(|a| members.roles_of(a).is_empty());
    let mut people: Vec<Person> = people.collect();
    for a in former {
        if !people.iter().any(|p| p.address == a) {
            people.push(Person { role: seat_say(x.facts.seat_of(&a)), address: a, label: String::new() });
        }
    }
    let zone_minutes = i32::try_from(miknah_contracts::when::offset_at(made) / 60).unwrap_or(0);
    let title = Some(x.facts.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| x.case.title.clone());
    let paper = Paper { params: Params { zone_minutes, made, line: rows[0].line.word(), by: x.me.clone(), people, words: words(&rows[0].line, &title) }, letters, bindings };
    let html = transcript::render(&paper).map_err(|r| fault((r.name.to_string(), r.detail)))?;
    transcript::verify(&html, None).map_err(|r| fault((r.name.to_string(), r.detail)))?;
    let named = files.into_iter().enumerate().map(|(i, (n, b))| (packed(i, &n), b)).collect();
    Ok(Picked { ids: ids.to_vec(), transcript: html.into_bytes(), files: named })
}

pub fn same_group(html: &[u8], ids: &[String], mine: &[String]) -> Option<String> {
    let p = transcript::read(std::str::from_utf8(html).ok()?).ok()?;
    let by = mine.iter().any(|k| k.eq_ignore_ascii_case(&p.params.by));
    let held: Vec<String> = p.letters.iter().map(|l| l.id_hex()).collect();
    (by && held.iter().all(|i| ids.contains(i)) && ids.iter().all(|i| held.contains(i))).then_some(p.params.by)
}
