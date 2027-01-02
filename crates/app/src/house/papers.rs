use std::collections::BTreeMap;

use miknah_draft::form::{Form, TypeForm};
use miknah_draft::{annex, bad::{Bad, Flaw}, cells as grid};
use miknah_literals::json::{read, In};
use miknah_store::record::Kind as Paper;
use miknah_terms::compose::{self, Cells};

use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Seat, Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "paper-card";

#[derive(Clone, Debug, Default)]
pub struct Lists {
    pub templates: Option<Result<In, Said>>,
    pub sent: Option<Result<In, Said>>,
    pub received: Option<Result<In, Said>>,
    pub offers: Vec<miknah_cli::offers::Seen>,
    pub local: Option<crate::house::home::Local>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub sha: String,
    pub bytes: u64,
    pub name: String,
    pub sort: Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Pdf,
    Png,
    Jpeg,
    Text,
    Other,
}

impl Sort {
    pub fn of(bytes: &[u8]) -> Sort {
        if bytes.starts_with(b"%PDF-") {
            Sort::Pdf
        } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Sort::Png
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Sort::Jpeg
        } else if std::str::from_utf8(bytes).is_ok_and(|s| !s.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))) {
            Sort::Text
        } else {
            Sort::Other
        }
    }

    pub const fn ending(self) -> Option<&'static str> {
        match self {
            Sort::Pdf => Some("pdf"),
            Sort::Png => Some("png"),
            Sort::Jpeg => Some("jpg"),
            Sort::Text => Some("txt"),
            Sort::Other => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sent {
    pub signed: bool,
    pub template: Option<String>,
    pub saved: bool,
    pub at: u64,
}

#[derive(Clone, Debug)]
pub struct Loaded {
    pub id: String,
    pub cells: Cells,
    pub sent: Option<Sent>,
    pub files: Vec<File>,
    pub weight: u64,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeEd {
    pub at: Option<usize>,
    pub form: TypeForm,
}

#[derive(Clone, Debug)]
pub struct Editor {
    pub held: Loaded,
    pub coin: String,
    pub decimals: Option<u8>,
    pub form: Form,
    pub now: Result<Cells, Bad>,
    pub dirty: bool,
    pub typed_at: f64,
    pub tried: Option<Form>,
    pub tab: usize,
    pub kind: Option<TypeEd>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub id: String,
    pub serving: String,
    pub bytes: u64,
    pub file: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Held {
    pub me: String,
    pub seg: usize,
    pub lists: Lists,
    pub ed: Option<Editor>,
    pub open: Option<(String, bool)>,
    pub lost: Option<Said>,
    pub kept: BTreeMap<String, Form>,
    pub made: Vec<Made>,
    pub title: String,
    pub saving: Vec<String>,
    pub waiting: std::collections::VecDeque<crate::house::act::Act>,
}

pub fn tongue() -> miknah_literals::misuse::Lang {
    if crate::lang::lang() == crate::lang::Lang::En { miknah_literals::misuse::Lang::En } else { miknah_literals::misuse::Lang::Zh }
}

pub fn coin_of(chain: u64, token: &str, data: &str) -> (String, Option<u8>) {
    if token.is_empty() { (String::new(), None) } else { miknah_cli::book::coin(chain, token, data) }
}

impl Editor {
    fn new(held: Loaded, data: &str, kept: Option<Form>) -> Editor {
        let token = compose::text_in(&held.cells, "token").unwrap_or_default();
        let (coin, decimals) = coin_of(grid::int(&held.cells, "chainId"), token, data);
        let form = kept.unwrap_or_else(|| Form::of(&held.cells, decimals));
        let mut e = Editor { now: Ok(held.cells.clone()), held, coin, decimals, form, dirty: false, typed_at: 0.0, tried: None, tab: 0, kind: None };
        e.weigh_up();
        e
    }

    pub fn weigh_up(&mut self) {
        self.dirty = !self.held.is_sent() && !self.form.changes(&self.held.cells, self.decimals).is_empty();
        self.now = if self.held.is_sent() { Ok(self.held.cells.clone()) } else { self.form.edited(&self.held.cells, self.decimals) };
    }

    pub fn cells(&self) -> &Cells {
        self.now.as_ref().unwrap_or(&self.held.cells)
    }

    pub fn chain(&self) -> u64 {
        grid::int(&self.held.cells, "chainId")
    }

    pub fn token(&self) -> &str {
        compose::text_in(&self.held.cells, "token").unwrap_or_default()
    }

    pub fn missing(&self, seat: Seat) -> Vec<&'static str> {
        let side = if seat == Seat::Serving { miknah_terms::derive::Party::Serving } else { miknah_terms::derive::Party::Paying };
        let mut out = grid::missing(self.cells(), side);
        out.retain(|m| *m != "servingKey");
        out
    }

    fn sets(&self) -> Vec<(&'static str, String)> {
        let ok = self.now.is_ok() && self.dirty;
        if !ok {
            return Vec::new();
        }
        self.form.changes(&self.held.cells, self.decimals).into_iter().map(|(k, v)| ("set", format!("{k}={v}"))).collect()
    }

    pub fn recoined(&self, to: Option<u8>) -> Vec<(&'static str, String)> {
        let mut c = self.cells().clone();
        let adv = self.form.in_advance;
        let types = compose::claim_types(&c).unwrap_or_default();
        let read = Form::of(&c, self.decimals);
        let again: Vec<miknah_galeed::Value> = types.iter().map(|t| TypeForm::of(t, self.decimals).value(adv, to)).collect();
        compose::lay(&mut c, "claimTypes", miknah_galeed::Value::Arr(again));
        let mut out: Vec<(&'static str, String)> = read.changes(&Vec::new(), to).into_iter().filter(|(k, v)| matches!(*k, "fee" | "bond" | "depositExtra") && !v.is_empty()).map(|(k, v)| ("set", format!("{k}={v}"))).collect();
        if let Some(v) = compose::cell(&c, "claimTypes").and_then(|v| miknah_galeed::canon::canonical(v).ok()) {
            out.push(("set", format!("claimTypes={}", String::from_utf8_lossy(&v))));
        }
        out
    }
}

impl Loaded {
    pub fn is_sent(&self) -> bool {
        self.sent.is_some()
    }

    fn read(c: &miknah_cli::home::Ctx, id: &str, draft: bool) -> Result<Loaded, Said> {
        use miknah_cli::{book, drafts, send::field};
        let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
        let r = book::get(c, if draft { Paper::Draft } else { Paper::Template }, id).map_err(said)?;
        let (cells, sent) = if draft {
            let p = drafts::payload_of(c, &r).map_err(said)?.payload;
            let mut cells = compose::cells_of(&p.document).map_err(|f| Said::bad(f.token.name(), ""))?;
            compose::lay(&mut cells, "servingKey", miknah_galeed::Value::Str(p.terms.serving_key.clone()));
            for b in p.enclosures.iter().skip(p.terms.claim_types.len()) {
                book::keep_annex(c, b, drafts::author(c, &r)).map_err(said)?;
            }
            let sent = Sent { signed: field(&r, "offer").is_some(), template: field(&r, drafts::TEMPLATE_OF).map(str::to_string), saved: field(&r, drafts::SAVED).is_some(), at: r.created };
            (cells, Some(sent))
        } else {
            (miknah_cli::templates::cells(c, id).map_err(said)?, None)
        };
        let files = annex::rows(&cells)
            .iter()
            .map(|(_, sha)| {
                let (bytes, name) = book::annex_kept(c, sha).unwrap_or_default();
                let sort = book::annex_bytes(c, sha).map_or(Sort::Other, |b| Sort::of(&b));
                File { sha: sha.clone(), bytes, name, sort }
            })
            .collect();
        Ok(Loaded { id: id.to_string(), weight: book::weight(c, &cells), files, cells, sent, at: r.updated.max(r.created) })
    }
}

pub fn fault_words(b: &Bad, cells: &Cells) -> String {
    let where_ = b.kind.map(|i| {
        let titles = compose::claim_types(cells).unwrap_or_default();
        let named = titles.get(i).and_then(|c| c.title.clone()).filter(|n| !n.trim().is_empty());
        crate::fill!(Key::FtOfType; named.unwrap_or_else(|| (i + 1).to_string()))
    });
    let label = t(match b.cell.as_str() {
        "fee" => Key::CardDues,
        "depositExtra" => Key::TpDepositExtra,
        "bond" => Key::TpBond,
        "period" => Key::CardPeriodLong,
        "dueOffset" => Key::TpDue,
        "notice" => Key::CardNotice,
        "depositPeriods" => Key::TpDepositPeriods,
        "responseWindow" => Key::TpRespWindow,
        "followUpWindow" => Key::TpFollowWindow,
        "payingKey" => Key::TpPayerAddr,
        "payingFund" => Key::TpPayerVault,
        "servingKey" => Key::TpProviderAddr,
        _ => Key::CardClaimType,
    });
    let said = match b.flaw() {
        Some(Flaw::Fee) => t(Key::FtFee),
        Some(Flaw::Period) => t(Key::FtPeriod),
        Some(Flaw::Deposit) => t(Key::FtDeposit),
        Some(Flaw::Bond) => t(Key::FtBond),
        Some(Flaw::Notice) => t(Key::FtNotice),
        Some(Flaw::Claims) => t(Key::FtClaims),
        Some(Flaw::SameType) => t(Key::TySame),
        Some(Flaw::Parties) => t(Key::FtParties),
        Some(Flaw::Ladder) => t(Key::FtLadder),
        Some(Flaw::NoJudge) => t(Key::FtNoJudge),
        Some(Flaw::FirstRung) => t(Key::FtFirst),
        Some(Flaw::EmptyRung) => t(Key::FtEmpty),
        Some(Flaw::Side) => t(Key::FtSide),
        Some(Flaw::Candidates) => t(Key::FtCands),
        Some(Flaw::AnnexName) => t(Key::TpAnnexBlank),
        Some(Flaw::SameAnnex) => t(Key::TpAnnexHeld),
        Some(Flaw::Annexes) => t(Key::TpAnnexMost),
        None => match b.cell.as_str() {
            "body" if compose::text_in(cells, "body").is_some_and(|s| s.len() as u64 > miknah_literals::constants::FILE_MAX_BYTES) => t(Key::FtBodyBig),
            "body" => t(Key::FtBodyFence),
            "payingKey" | "payingFund" | "servingKey" => crate::fill!(Key::FtAddress; label),
            "fee" | "bond" | "depositExtra" => crate::fill!(Key::FtAmount; label),
            _ => crate::fill!(Key::FtNumber; label),
        },
    };
    let at = b.rung.map(|r| crate::fill!(Key::TyAtRung; r.to_string())).unwrap_or_default();
    format!("{}{said}{at}", where_.unwrap_or_default())
}

pub fn lack_words(missing: &[&str]) -> Vec<String> {
    let word = |m: &&str| match *m {
        "title" => Key::GoodsName,
        "fee" => Key::CardDues,
        "body" => Key::TpBody,
        "candidates" => Key::TpJudges,
        "token" => Key::SetSecTokens,
        "claimTypes" => Key::CardClaimType,
        "servingKey" => Key::TpProviderAddr,
        _ => Key::TpPeriodTab,
    };
    let mut out: Vec<String> = Vec::new();
    for w in missing.iter().map(word).map(t) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

fn no_words(no: annex::No) -> Key {
    match no {
        annex::No::Full => Key::TpAnnexMost,
        annex::No::Held => Key::TpAnnexHeld,
        annex::No::ClassDocument => Key::TpAnnexClass,
        annex::No::TooLarge => Key::TpAnnexBig,
    }
}

fn free_name(held: &[(String, String)], want: &str) -> String {
    let taken = |n: &str| held.iter().any(|(x, _)| x == n);
    let mut n = want.replace('=', "-");
    let mut i = 2;
    while taken(&n) {
        n = format!("{} {i}", want.replace('=', "-"));
        i += 1;
    }
    n
}

#[derive(Clone, Debug)]
pub struct Back {
    pub step: Step,
    pub id: String,
    pub form: Option<Form>,
    pub body: String,
    pub loaded: Option<Result<Loaded, Said>>,
    pub refused: Vec<(String, String)>,
    pub took: usize,
}

type Args = Vec<(&'static str, String)>;

impl Shell {
    pub(crate) fn papers(&mut self) -> &mut Held {
        if self.desk.held.papers.me != self.desk.addr {
            self.desk.held.papers = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.papers
    }

    pub(crate) fn papers_read(&mut self) -> bool {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return false;
        }
        let serving = self.desk.seat() == Seat::Serving;
        let mine: [(&'static str, Args); 3] = if serving {
            [("template-list", vec![]), ("offer-list", vec![]), ("draft-list", vec![("tab", "in".into())])]
        } else {
            [("template-list", vec![]), ("draft-list", vec![("tab", "out".into())]), ("offer-list", vec![])]
        };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let mut asked = Vec::new();
        for (verb, args) in mine {
            let Ok(session) = self.desk.session.fork() else { return false };
            asked.push((verb, self.asks(verb, &args), session));
        }
        let Ok(own) = self.desk.session.fork() else { return false };
        self.house_spawn(Kind::Papers, Site::Page, false, move || {
            let c = crate::house::refresh::ctx_of(own, &data, &me, seat, now);
            let mut offers = Vec::new();
            let mut all = Vec::new();
            for (verb, req, session) in asked {
                all.push(Some(match &c {
                    Ok(c) if verb == "offer-list" => miknah_cli::offers::listed(c, &miknah_cli::shared::Flags::none()).map_err(|f| Said::bad(f.token(), f.detail())).and_then(|(out, seen)| {
                        offers = seen;
                        answer(&String::from_utf8_lossy(&miknah_literals::json::write(&out)))
                    }),
                    _ => answer(&miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default()),
                }));
            }
            let mut got = all.into_iter();
            let local = c.ok().and_then(|c| crate::house::home::Local::read(&c));
            Landed::Papers(me, Box::new(Lists { templates: got.next().flatten(), sent: got.next().flatten(), received: got.next().flatten(), offers, local }))
        })
    }

    pub(crate) fn paper_open(&mut self, id: &str, draft: bool) -> bool {
        self.paper_leave();
        let h = self.papers();
        h.open = Some((id.to_string(), draft));
        h.lost = None;
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let Ok(session) = self.desk.session.fork() else { return false };
        let id = id.to_string();
        self.house_spawn(Kind::Papers, Site::Page, false, move || {
            let loaded = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| Loaded::read(&c, &id, draft));
            Landed::Paper(me, Box::new(Back { step: Step::TplOpen, id, form: None, body: String::new(), loaded: Some(loaded), refused: Vec::new(), took: 0 }))
        })
    }

    pub(crate) fn paper_leave(&mut self) {
        let busy = self.tasks.in_flight(Kind::Paper);
        let _ = self.paper_flush();
        let h = self.papers();
        if let Some(e) = h.ed.take().filter(|e| e.dirty) {
            if busy && e.now.is_ok() {
                let args = std::iter::once(("id".to_string(), e.held.id.clone())).chain(e.sets().into_iter().map(|(k, v)| (k.to_string(), v))).collect();
                h.waiting.push_back(crate::house::act::Act { step: Step::TplSave, args });
            }
            h.kept.insert(e.held.id.clone(), e.form);
        }
        h.open = None;
    }

    pub(crate) fn paper_flush(&mut self) -> bool {
        let Some(e) = self.papers().ed.as_ref() else { return false };
        if !e.dirty || e.now.is_err() || e.tried.as_ref() == Some(&e.form) || self.tasks.in_flight(Kind::Paper) {
            return false;
        }
        self.paper_edit(Step::TplSave, Vec::new()).is_ok_and(|s| s != "忙")
    }

    fn may_write(&mut self) -> Result<(), String> {
        let Some(why) = self.write_why(Write::Local) else { return Ok(()) };
        self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
        Err(why)
    }

    pub(crate) fn paper_edit(&mut self, step: Step, more: Args) -> crate::house::act::Said {
        self.may_write()?;
        let e = self.papers().ed.as_mut().ok_or_else(|| "没有开着的模板".to_string())?;
        if e.held.is_sent() {
            return Err("已发出的草案不能改".into());
        }
        let (id, form) = (e.held.id.clone(), e.form.clone());
        let mut args = vec![("id", id.clone())];
        args.extend(e.sets());
        e.tried = Some(form.clone());
        args.extend(more);
        self.paper_run(step, "template-edit", args, id, Some(form))
    }

    pub(crate) fn paper_run(&mut self, step: Step, verb: &str, args: Args, id: String, form: Option<Form>) -> crate::house::act::Said {
        self.may_write()?;
        let fork = |s: &Shell| s.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail);
        let (session, again) = (fork(self)?, fork(self)?);
        let req = self.asks(verb, &args);
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        self.desk.held.said = None;
        let quiet = step == Step::TplSave;
        let started = self.house_spawn_paper(quiet, move || {
            let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            let edits = form.is_some();
            let loaded = edits.then(|| crate::house::refresh::ctx_of(again, &data, &me, seat, now).and_then(|c| Loaded::read(&c, &id, false)));
            Landed::Paper(me, Box::new(Back { step, id, form, body, loaded, refused: Vec::new(), took: 0 }))
        });
        Ok(if started { step.name() } else { "忙" }.to_string())
    }

    fn house_spawn_paper(&mut self, quiet: bool, f: impl FnOnce() -> Landed + Send + 'static) -> bool {
        if quiet && self.tasks.in_flight(Kind::Paper) {
            return false;
        }
        self.house_spawn(Kind::Paper, if quiet { Site::Page } else { Site::Sheet(SHEET) }, !quiet, f)
    }

    pub(crate) fn annex_add(&mut self, files: Vec<String>) -> crate::house::act::Said {
        self.may_write()?;
        let e = self.papers().ed.as_mut().ok_or_else(|| "没有开着的模板".to_string())?;
        if e.held.is_sent() {
            return Err("已发出的草案不能改".into());
        }
        let (id, form, sets) = (e.held.id.clone(), e.form.clone(), e.sets());
        e.tried = Some(form.clone());
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let mut sessions = Vec::new();
        for _ in 0..files.len() + 2 {
            sessions.push(self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?);
        }
        let asker = crate::house::queue::Asked { data: &data, seat, me: &me, now };
        let first = (!sets.is_empty()).then(|| {
            let given: Vec<(&str, &str)> = std::iter::once(("id", id.as_str())).chain(sets.iter().map(|(k, v)| (*k, v.as_str()))).collect();
            asker.request("template-edit", &given)
        });
        let (data, me) = (data.clone(), me.clone());
        let started = self.house_spawn_paper(false, move || {
            let run = |req: &miknah_cli::door::Request, s| miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session: s }).unwrap_or_default();
            let mut sessions = sessions.into_iter();
            let mut next = || sessions.next().ok_or_else(|| Said::bad("E_OUTCOME_LOST", ""));
            let (mut refused, mut took) = (Vec::new(), 0);
            let mut go = || -> Result<Loaded, Said> {
                let c = crate::house::refresh::ctx_of(next()?, &data, &me, seat, now)?;
                if let Some(req) = &first {
                    let body = run(req, next()?);
                    if let Some(s) = crate::house::refusal::of_answer(crate::lang::lang(), &body) {
                        return Err(s);
                    }
                }
                for path in &files {
                    let shown = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
                    let cells = miknah_cli::templates::cells(&c, &id).map_err(|f| Said::bad(f.token(), f.detail()))?;
                    match admitted(&c, &cells, path) {
                        Err(why) => refused.push((shown, why)),
                        Ok(()) => {
                            let named = format!("{}={path}", free_name(&annex::rows(&cells), &annex::name_of(&shown)));
                            let req = crate::house::queue::Asked { data: &data, seat, me: &me, now }.request("template-edit", &[("id", &id), ("annex", &named)]);
                            let Ok(s) = next() else { break };
                            match crate::house::refusal::of_answer(crate::lang::lang(), &run(&req, s)) {
                                Some(s) => refused.push((shown, crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail))),
                                None => took += 1,
                            }
                        }
                    }
                }
                Loaded::read(&c, &id, false)
            };
            let loaded = go();
            Landed::Paper(me.clone(), Box::new(Back { step: Step::AnnexAdd, id: id.clone(), form: Some(form), body: String::new(), loaded: Some(loaded), refused, took }))
        });
        Ok(if started { "附件" } else { "忙" }.to_string())
    }

    pub(crate) fn mark_received(&mut self, at: &std::path::Path) {
        if miknah_os::mark_received(at, self.desk.pace_now()).is_err() {
            let next = miknah_cli::said::line("E_FILE_UNMARKED").unwrap_or_default().to_string();
            self.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: next, next: String::new(), detail: None });
        }
    }

    pub(crate) fn annex_out(&mut self, sha: &str, to: Option<&str>) -> crate::house::act::Said {
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let e = self.papers().ed.as_ref().ok_or_else(|| "没有开着的模板".to_string())?;
        let f = e.held.files.iter().find(|f| f.sha.eq_ignore_ascii_case(sha)).cloned().ok_or_else(|| "没有这一件附件".to_string())?;
        let note = e.form.annexes.iter().find(|a| a.sha256.eq_ignore_ascii_case(sha)).map(|a| a.name.clone()).unwrap_or_default();
        let session = self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
        let said = |s: &Said| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail);
        let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now).map_err(|s| said(&s))?;
        let bytes = miknah_cli::book::annex_bytes(&c, &f.sha).map_err(|e| said(&Said::bad(e.token(), e.detail())))?;
        let file = if f.name.is_empty() { format!("{}.{}", miknah_file::names::cleaned(&note), f.sort.ending().unwrap_or("bin")) } else { miknah_file::names::cleaned(&f.name) };
        match to {
            Some(dir) => {
                let at = std::path::Path::new(dir).join(&file);
                miknah_file::documents::lay(&at, &bytes).map_err(|e| {
                    let e = miknah_cli::fault::Fault::from(e);
                    said(&Said::bad(e.token(), e.detail()))
                })?;
                if miknah_cli::book::annex_came(&c, &f.sha) {
                    self.mark_received(&at);
                }
                Ok(at.display().to_string())
            }
            None => {
                let ending = f.sort.ending().ok_or_else(|| "这一种文件不由本应用打开".to_string())?;
                let dir = std::env::temp_dir().join(format!("miknah-annex-{}", f.sha.trim_start_matches("0x").get(..12).unwrap_or_default()));
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let stem = std::path::Path::new(&file).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "annex".into());
                let at = dir.join(format!("{stem}.{ending}"));
                if std::fs::symlink_metadata(&at).is_ok() {
                    std::fs::remove_file(&at).map_err(|e| e.to_string())?;
                }
                std::fs::write(&at, &bytes).map_err(|e| e.to_string())?;
                if miknah_cli::book::annex_came(&c, &f.sha) {
                    self.mark_received(&at);
                }
                if miknah_os::open_folder(&at) { Ok(at.display().to_string()) } else { Err(t(Key::WlVaultNoApp)) }
            }
        }
    }
}

fn admitted(c: &miknah_cli::home::Ctx, cells: &Cells, path: &str) -> Result<(), String> {
    use miknah_cli::book;
    let line = |f: miknah_cli::fault::Fault| crate::house::refusal::line(crate::lang::lang(), f.token(), &f.detail());
    let bytes = book::read_file(path, miknah_literals::constants::FILE_MAX_BYTES).map_err(line)?;
    let sha = miknah_galeed::hash::hex_encode(&miknah_galeed::hash::sha256(&bytes));
    annex::admit(&annex::rows(cells), &book::class_hashes(c, cells), &sha, book::weight(c, cells) + book::weighs(bytes.len())).map_err(|no| t(no_words(no)))
}

pub fn answer(body: &str) -> Result<In, Said> {
    match crate::house::refusal::of_answer(crate::lang::lang(), body) {
        Some(s) => Err(s),
        None => read(body.as_bytes()).map_err(|_| Said::bad("E_OUTCOME_LOST", "")),
    }
}

fn note(sh: &mut Shell, head: String) {
    sh.desk.sh.toast(Toast { tone: Tone::Note, head, next: String::new(), detail: None });
}

pub fn text(v: &In, k: &str) -> String {
    v.get(k).and_then(In::as_str).unwrap_or_default().to_string()
}

pub fn number(v: &In, k: &str) -> u64 {
    match v.get(k) {
        Some(In::Int(n)) => (*n).max(0).unsigned_abs(),
        _ => 0,
    }
}

pub fn rows<'a>(v: &'a In, k: &str) -> &'a [In] {
    v.get(k).and_then(In::as_arr).unwrap_or(&[])
}

pub(crate) fn listed(sh: &mut Shell, me: &str, mut lists: Lists) {
    if me.eq_ignore_ascii_case(&sh.desk.addr) {
        if lists.local.is_some() {
            sh.home_held().local = lists.local.take();
        }
        sh.papers().lists = lists;
    }
}

fn loaded_into(sh: &mut Shell, l: Loaded, sent_form: Option<&Form>, tab: usize) {
    let data = sh.desk.data.clone();
    let h = sh.papers();
    let kept = h.kept.remove(&l.id);
    if let Some(e) = h.ed.as_mut().filter(|e| e.held.id == l.id) {
        let typed_since = sent_form.is_some_and(|f| *f != e.form);
        let was_coin = e.decimals;
        let fresh = Editor::new(l, &data, None);
        let moved = fresh.held.cells != e.held.cells;
        let form = if typed_since || !moved || e.now.is_err() {
            let mut f = e.form.clone();
            (f.chain, f.token) = (fresh.form.chain, fresh.form.token.clone());
            if sent_form.is_some_and(|s| s.annexes == f.annexes) {
                f.annexes.clone_from(&fresh.form.annexes);
            }
            f
        } else if was_coin == fresh.decimals && e.form.changes(&fresh.held.cells, fresh.decimals).is_empty() {
            let mut f = e.form.clone();
            (f.chain, f.token) = (fresh.form.chain, fresh.form.token.clone());
            f.annexes.clone_from(&fresh.form.annexes);
            f
        } else {
            fresh.form.clone()
        };
        let own = e.form.deposit_own;
        *e = Editor { form: Form { deposit_own: own, ..form }, tab: e.tab, kind: e.kind.take(), typed_at: e.typed_at, ..fresh };
        e.weigh_up();
        return;
    }
    let mut e = Editor::new(l, &data, kept);
    e.tab = tab;
    h.ed = Some(e);
}

pub(crate) fn landed(sh: &mut Shell, me: &str, b: Back) {
    if !me.eq_ignore_ascii_case(&sh.desk.addr) {
        return;
    }
    let wrote = b.step != Step::TplOpen;
    settle(sh, b);
    if let Some(next) = wrote.then(|| sh.papers().waiting.pop_front()).flatten() {
        let _ = crate::house::act::apply(sh, next);
    }
}

pub fn resigns(cells: &Cells) -> bool {
    matches!(compose::cell(cells, "autoResign"), Some(miknah_galeed::Value::Bool(true)))
}

fn settle(sh: &mut Shell, b: Back) {
    let refused = if b.body.is_empty() { None } else { crate::house::refusal::of_answer(crate::lang::lang(), &b.body) };
    let got = read(b.body.as_bytes()).ok();
    if let Some(s) = refused {
        let sheet = matches!(b.step, Step::TplRemove | Step::DraftMake);
        if sheet {
            sh.desk.held.said = Some(s.clone());
        } else {
            sh.desk.sh.toast(Toast::refused(&s));
        }
        if let (Some(e), Some(f)) = (sh.papers().ed.as_mut(), &b.form)
            && e.held.id == b.id && b.step != Step::TplSave && e.tried.as_ref() == Some(f)
        {
            e.tried = None;
        }
        return;
    }
    let was = sh.papers().ed.as_ref().is_some_and(|e| e.held.id == b.id && resigns(e.cells()));
    let still = sh.papers().open.as_ref().is_some_and(|(id, _)| *id == b.id);
    match b.loaded {
        Some(Ok(l)) if still => loaded_into(sh, l, b.form.as_ref(), 0),
        Some(Ok(_)) => {
            let h = sh.papers();
            if h.waiting.is_empty() {
                h.kept.remove(&b.id);
            }
        }
        Some(Err(s)) if still && b.step == Step::TplOpen => {
            sh.papers().lost = Some(s);
            return;
        }
        Some(Err(s)) => {
            sh.desk.sh.toast(Toast::refused(&s));
            return;
        }
        None if b.step == Step::TplSave => drop(sh.papers().kept.remove(&b.id)),
        None => {}
    }
    if !was && b.step == Step::TplSave && sh.papers().ed.as_ref().is_some_and(|e| e.held.id == b.id && resigns(e.cells())) {
        sh.autos_ask();
    }
    for (file, why) in &b.refused {
        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::fill!(Key::TpNoAdd; file), next: why.clone(), detail: None });
    }
    if b.took > 0 && b.refused.is_empty() {
        note(sh, crate::fill!(Key::TpAnnexAdded; b.took.to_string()));
    }
    sh.desk.held.done += u64::from(!matches!(b.step, Step::TplOpen | Step::TplSave));
    let made = got.as_ref().map(|v| text(v, "id")).unwrap_or_default();
    match b.step {
        Step::TplNew | Step::TplCopy => {
            note(sh, t(if b.step == Step::TplNew { Key::PpCreated } else { Key::TpDuplicated }));
            sh.papers().seg = 0;
            sh.paper_open(&made, false);
        }
        Step::TypeSave => {
            let fresh = sh.papers().ed.as_mut().and_then(|e| e.kind.take()).is_some_and(|k| k.at.is_none());
            note(sh, t(if fresh { Key::TyAdded } else { Key::SettingSaved }));
        }
        Step::TypeRemove => {
            if let Some(e) = sh.papers().ed.as_mut() {
                e.kind = None;
            }
            note(sh, t(Key::TyDeleted));
        }
        Step::TplRemove => {
            let h = sh.papers();
            (h.ed, h.open) = (None, None);
            h.kept.remove(&b.id);
            note(sh, t(Key::TpDeleted));
        }
        Step::DraftMake => {
            let files: Vec<Made> = got.as_ref().map(|v| rows(v, "files").iter().map(made_row).collect()).unwrap_or_default();
            let head = if files.len() > 1 { crate::fill!(Key::DrReadyN; files.len().to_string()) } else { t(Key::DrReady) };
            sh.papers().made = files;
            note(sh, head);
        }
        Step::DraftSave => {
            let files: Vec<Made> = got.as_ref().map(|v| rows(v, "files").iter().map(made_row).collect()).unwrap_or_default();
            for f in &files {
                if let Some(m) = sh.papers().made.iter_mut().find(|m| m.id == f.id) {
                    m.file.clone_from(&f.file);
                }
                if let Some(e) = sh.papers().ed.as_mut().filter(|e| e.held.id == f.id).and_then(|e| e.held.sent.as_mut()) {
                    e.saved = true;
                }
            }
            let left = sh.papers().saving.pop();
            match left {
                Some(rest) => {
                    let _ = sh.draft_save_next(&rest);
                }
                None => {
                    let file = files.first().and_then(|f| f.file.clone()).unwrap_or_default();
                    let n = sh.papers().made.len();
                    let head = if n > 1 { crate::fill!(Key::DrFileSaved; n.to_string()) } else { t(Key::TpDraftFileSaved) };
                    sh.desk.sh.toast(Toast { tone: Tone::Note, head, next: file, detail: None });
                }
            }
        }
        Step::TplFile => {
            let file = got.as_ref().and_then(|v| rows(v, "files").first().map(|f| text(f, "file"))).unwrap_or_default();
            sh.desk.sh.toast(Toast { tone: Tone::Note, head: t(Key::TpDraftFileSaved), next: file, detail: None });
        }
        _ => {}
    }
    if b.step != Step::TplOpen && !(b.step == Step::TplSave && still) {
        sh.papers_read();
    }
    sh.desk.tr.push(b.step, miknah_draft::mark::FEATURE, "ok".into());
    sh.desk.flush();
}

pub fn made_row(v: &In) -> Made {
    Made { id: text(v, "id"), serving: text(v, "serving"), bytes: number(v, "bytes"), file: v.get("file").and_then(In::as_str).map(str::to_string) }
}

impl Shell {
    pub(crate) fn draft_save(&mut self, ids: &[String], out: &str) -> crate::house::act::Said {
        let Some((first, rest)) = ids.split_first() else { return Err("没有要存的草案".into()) };
        self.papers().saving = rest.iter().rev().map(|id| format!("{id}\u{1f}{out}")).collect();
        self.paper_run(Step::DraftSave, "draft-export", vec![("id", first.clone()), ("out", out.to_string())], first.clone(), None)
    }

    fn draft_save_next(&mut self, one: &str) -> crate::house::act::Said {
        let (id, out) = one.split_once('\u{1f}').unwrap_or((one, ""));
        self.paper_run(Step::DraftSave, "draft-export", vec![("id", id.to_string()), ("out", out.to_string())], id.to_string(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_opened_by_what_it_holds_and_a_program_never_is() {
        assert_eq!([Sort::of(b"%PDF-1.7\n"), Sort::of("清单\n一".as_bytes()), Sort::of(b"\x89PNG\r\n\x1a\n.."), Sort::of(&[0xcf, 0xfa, 0xed, 0xfe]), Sort::of(b"MZ\x00\x01")], [Sort::Pdf, Sort::Text, Sort::Png, Sort::Other, Sort::Other]);
        assert_eq!(Sort::Other.ending(), None, "victim: one who opens an annex called list.pdf that is a program");
    }

    #[test]
    fn two_files_of_one_name_keep_two_names() {
        let held = vec![("清单".to_string(), "0xaa".to_string()), ("清单 2".to_string(), "0xbb".to_string())];
        assert_eq!((free_name(&held, "清单").as_str(), free_name(&held, "a=b").as_str()), ("清单 3", "a-b"), "victim: one whose first annex is gone because the second had the same name");
    }

    #[test]
    fn a_coin_of_other_decimals_keeps_the_amounts_people_typed() {
        let mut c = compose::blank(1, Some("0x1111111111111111111111111111111111111111"), &compose::ZH);
        for (k, v) in [("fee", "100000000"), ("bond", "2500000")] {
            compose::put(&mut c, k, v).expect(k);
        }
        let held = Loaded { id: "t".into(), cells: c, sent: None, files: vec![], weight: 0, at: 0 };
        let form = Form::of(&held.cells, Some(6));
        let e = Editor { now: Ok(held.cells.clone()), held, coin: "USDC".into(), decimals: Some(6), form, dirty: false, typed_at: 0.0, tried: None, tab: 0, kind: None };
        let got = e.recoined(Some(18));
        assert!(got.contains(&("set", "fee=100000000000000000000".into())) && got.contains(&("set", "bond=2500000000000000000".into())), "victim: one who changes the coin and asks for a trillionth of his fee: {got:?}");
    }

    #[test]
    fn every_refusal_a_sheet_can_meet_is_said_in_words() {
        let cells = compose::blank(1, None, &compose::ZH);
        for (token, _) in Flaw::ALL {
            let said = fault_words(&Bad { cell: "x".into(), token: Some(token.into()), kind: None, rung: None, why: String::new() }, &cells);
            assert!(!said.contains("E_") && !said.contains('{'), "{token}: {said}");
        }
        for cell in ["fee", "bond", "depositExtra", "dueOffset", "notice", "payingKey", "body"] {
            let said = fault_words(&Bad { cell: cell.into(), token: None, kind: None, rung: None, why: String::new() }, &cells);
            assert!(!said.contains("E_") && !said.contains('{'), "{cell}: {said}");
        }
    }
}
