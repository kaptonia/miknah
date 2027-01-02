use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use miknah_cli::post::evidence::Placed;
use miknah_cli::post::ops::{self, Case, Letter};
use miknah_cli::post::verbs::{self, Station, Talk, View};
use miknah_literals::json::Out;
use miknah_store::settings::PostSet;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{mine, Args};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::answer;
use crate::house::parts::{Said, Tone};
use crate::house::shell::Toast;
use crate::house::term::Of;
use crate::shell::Shell;
use crate::task::Kind;

pub mod held;
pub mod listen;
pub mod motion;
pub mod out;
pub mod words;

use held::Outgoing;

pub const SHEET_EVIDENCE: &str = "msg-evidence";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub key: String,
    pub words: Outgoing,
    pub file: Option<(String, u64)>,
    pub at: u64,
    pub id: Option<String>,
}

#[derive(Clone)]
pub struct Shown {
    pub of: Of,
    pub line: String,
    pub view: Arc<View>,
}

#[derive(Clone, Default)]
pub struct Mail {
    pub set: Option<PostSet>,
    pub since: Option<u64>,
    pub company: bool,
    pub talks: Vec<Talk>,
    pub places: Vec<Placed>,
}

impl Mail {
    pub fn new_ones(&self) -> usize {
        self.talks.iter().filter(|t| t.thread.unread > 0 && !t.thread.muted).count()
    }

    pub fn unread_in(&self, of: &Of) -> usize {
        let mine = |t: &&Talk| t.thread.chain == of.chain && t.thread.instance.eq_ignore_ascii_case(&of.contract);
        usize::try_from(self.talks.iter().filter(mine).map(|t| t.thread.unread).sum::<u64>()).unwrap_or(usize::MAX)
    }

    pub fn muted(&self, of: &Of) -> bool {
        self.talks.iter().any(|t| t.thread.chain == of.chain && t.thread.instance.eq_ignore_ascii_case(&of.contract) && t.thread.muted)
    }

    pub fn place(&self, chain: u64, instance: &str, manifest: &str) -> Option<&Placed> {
        self.places.iter().find(|p| p.chain == chain && p.instance.eq_ignore_ascii_case(instance) && p.manifest.eq_ignore_ascii_case(manifest))
    }
}

#[derive(Clone)]
pub enum Got {
    Mail(u64, Result<Arc<Mail>, Said>),
    View(u64, Of, String, Result<Arc<View>, Said>),
    States(Of, Result<Vec<(String, String)>, Said>),
    Entered(String, String),
    Sent(Pressed, Result<String, Said>, Option<Said>),
    Acted(Act, String),
    Quote(String, String),
    Stations(Vec<Station>),
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub mail: Option<Result<Arc<Mail>, Said>>,
    pub mail_gen: Option<u64>,
    pub line: BTreeMap<Of, String>,
    pub shown: Option<Shown>,
    pub lost: Option<(Of, String, Said)>,
    pub view_gen: Option<(Of, String, u64)>,
    pub states: BTreeMap<String, String>,
    pub states_at: Option<(Of, u64)>,
    pub picking: bool,
    pub picked: Vec<String>,
    pub pressed: Vec<Pressed>,
    pub sends: VecDeque<(Pressed, Option<String>)>,
    pub acts: VecDeque<(Act, Kind, String, Args)>,
    pub unsent: Vec<Outgoing>,
    pub looked: BTreeSet<(Of, String)>,
    pub resending: Option<(String, String)>,
    pub fetching: BTreeSet<String>,
    pub setting_up: bool,
    pub lock: Option<(u64, u64)>,
    pub stations: BTreeMap<String, (&'static str, u64)>,
    pub talks_open: bool,
    pub stations_due: bool,
    pub quote: Option<(String, Result<miknah_literals::json::In, Said>)>,
    pub motion: motion::Motion,
    pub seg: usize,
    pub q: String,
}

const STATES_EVERY_MS: u64 = 60_000;

impl Held {
    pub fn mail(&self) -> Option<&Mail> {
        self.mail.as_ref()?.as_ref().ok().map(|m| &**m)
    }

    pub fn line_of(&self, of: &Of) -> String {
        self.line.get(of).cloned().unwrap_or_else(|| miknah_cli::post::ALL.to_string())
    }

    pub fn rows(&self, of: &Of, line: &str) -> Vec<Out> {
        let mut rows: Vec<Out> = self.shown.as_ref().filter(|s| s.of == *of && s.line == line).map(|s| s.view.rows.iter().cloned().map(Out::O).collect()).unwrap_or_default();
        let here = |p: &&Pressed| p.words.of == *of && p.words.line == line && !self.picking;
        for p in self.pressed.iter().filter(here) {
            if p.id.as_ref().is_none_or(|id| !rows.iter().any(|m| out::text(m, "id") == *id)) {
                rows.push(pressed_row(p, &self.me));
            }
        }
        rows
    }
}

fn pressed_row(p: &Pressed, me: &str) -> Out {
    let s = |v: &str| Out::S(v.to_string());
    let to = Out::A(vec![Out::O(vec![("state", s("sending"))])]);
    let mut m = vec![
        ("at", Out::N(p.at)),
        ("delivery", Out::O(vec![("sending", Out::B(true)), ("to", to)])),
        ("from", Out::O(vec![("address", s(me)), ("me", Out::B(true))])),
        ("gotAt", Out::N(p.at)),
        ("id", s(&p.key)),
        ("kind", s(if p.file.is_some() { "file" } else { "text" })),
        ("seq", Out::N(0)),
        ("text", s(&p.words.text)),
        ("unread", Out::B(false)),
    ];
    let of = miknah_cli::post::hidden::of_kind(p.file.is_some());
    m.extend(p.words.hidden.then(|| ("hidden", Out::O(vec![("content", Out::B(true)), ("fingerprint", s("")), ("of", s(of.word()))]))));
    m.extend(p.file.as_ref().map(|(name, bytes)| ("file", Out::O(vec![("bytes", Out::N(*bytes)), ("name", s(name))]))));
    Out::O(m)
}

fn said(f: &miknah_cli::fault::Fault) -> Said {
    Said::bad(f.token(), f.detail())
}

fn mail_of(c: &miknah_cli::home::Ctx) -> Result<Mail, Said> {
    let set = miknah_cli::post::host::set_in(c).map_err(|f| said(&f))?;
    let me = c.who().map_err(|f| said(&f))?;
    let company = ops::company(c).map_err(|f| said(&f))?;
    if set.is_none() {
        return Ok(Mail { company, ..Mail::default() });
    }
    let h = miknah_cli::post::host::Home::of(c).map_err(|f| said(&f))?;
    let mine = miknah_casepost::post::mine_of(&h, &me);
    let since = if mine.since > 0 { Some(mine.since) } else { mine.published.iter().map(|(_, t)| *t).min() };
    Ok(Mail { set, since, company, talks: verbs::talks(c).map_err(|f| said(&f))?, places: miknah_cli::post::evidence::placed(c).map_err(|f| said(&f))? })
}

impl Shell {
    pub(crate) fn post(&mut self) -> &mut Held {
        if self.desk.held.post.me != self.desk.addr {
            self.desk.held.post = Held { me: self.desk.addr.clone(), lock: self.desk.held.post.lock, ..Held::default() };
        }
        &mut self.desk.held.post
    }

    fn post_ctx(&self) -> Option<impl FnOnce() -> Result<miknah_cli::home::Ctx, Said> + Send + 'static + use<>> {
        let session = self.desk.session.fork().ok()?;
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        Some(move || crate::house::refresh::ctx_of(session, &data, &me, seat, now))
    }

    fn mail_read(&mut self) -> bool {
        let at = listen::generation();
        if self.house_in_flight(Kind::PostRead) || self.post().mail_gen == Some(at) {
            return false;
        }
        let Some(ctx) = self.post_ctx() else { return false };
        let me = self.desk.addr.clone();
        let started = self.house_spawn(Kind::PostRead, Site::Page, false, move || Landed::Post(me, Box::new(Got::Mail(at, ctx().and_then(|c| mail_of(&c)).map(Arc::new)))));
        if started {
            self.post().mail_gen = Some(at);
        }
        started
    }

    pub(crate) fn mail_again(&mut self) {
        self.post().mail_gen = None;
    }

    pub(crate) fn post_view(&mut self, of: &Of, line: &str) {
        let at = listen::generation();
        let key = (of.clone(), line.to_string(), at);
        if self.house_in_flight(Kind::PostRead) || self.post().view_gen.as_ref() == Some(&key) {
            return;
        }
        let Some(ctx) = self.post_ctx() else { return };
        let (me, k, l) = (self.desk.addr.clone(), of.clone(), line.to_string());
        let started = self.house_spawn(Kind::PostRead, Site::Page, false, move || {
            let got = ctx().and_then(|c| verbs::view(&c, k.chain, &k.contract, &l).map_err(|f| said(&f))).map(Arc::new);
            Landed::Post(me, Box::new(Got::View(at, k, l, got)))
        });
        if started {
            self.post().view_gen = Some(key);
        }
    }

    pub(crate) fn post_states(&mut self, of: &Of) {
        let now = miknah_watch::clock::beat();
        let fresh = self.post().states_at.as_ref().is_some_and(|(k, at)| k == of && now.saturating_sub(*at) < STATES_EVERY_MS);
        if fresh || self.house_in_flight(Kind::PostLook) {
            return;
        }
        let Some(ctx) = self.post_ctx() else { return };
        let (me, k) = (self.desk.addr.clone(), of.clone());
        let started = self.house_spawn(Kind::PostLook, Site::Page, false, move || {
            let got = ctx().and_then(|c| verbs::members_say(&c, k.chain, &k.contract).map_err(|f| said(&f)));
            Landed::Post(me, Box::new(Got::States(k, got)))
        });
        if started {
            self.post().states_at = Some((of.clone(), now));
        }
    }

    pub(crate) fn stations_look(&mut self) {
        if !self.post().stations_due || self.house_in_flight(Kind::PostLook) {
            return;
        }
        let Some(set) = self.post().mail().map(|m| m.set.clone().unwrap_or_else(miknah_cli::post::host::defaults)) else { return };
        let Some(ctx) = self.post_ctx() else { return };
        let me = self.desk.addr.clone();
        let started = self.house_spawn(Kind::PostLook, Site::Page, false, move || {
            let Ok(c) = ctx() else { return Landed::Post(me, Box::new(Got::Stations(Vec::new()))) };
            let c = &c;
            let all = std::thread::scope(|s| {
                let runs: Vec<_> = set.inbox.iter().map(|u| (true, u)).chain(set.files.iter().map(|u| (false, u))).map(|(relay, u)| c.fork().map(|c| s.spawn(move || verbs::checked(&c, relay, u).ok()))).collect();
                runs.into_iter().filter_map(|r| r.ok()?.join().ok().flatten()).collect()
            });
            Landed::Post(me, Box::new(Got::Stations(all)))
        });
        if started {
            self.post().stations_due = false;
        }
    }

    pub(crate) fn post_press(&mut self, of: &Of, line: &str, text: &str, file: Option<&str>, hidden: bool) -> crate::house::act::Said {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let words = Outgoing { of: of.clone(), line: line.to_string(), text: text.trim().to_string(), hidden };
        let at = self.desk.pace_now();
        held::hold(&self.desk.data, &self.desk.addr, at, &words).map_err(|(n, d)| format!("{n}: {d}"))?;
        let key = format!("pressed-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let file_of = |p: &str| (std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), weighs(p));
        let p = Pressed { key: key.clone(), words, file: file.map(file_of), at, id: None };
        let h = self.post();
        h.motion.enters(&key);
        h.pressed.push(p.clone());
        h.sends.push_back((p, file.map(str::to_string)));
        self.post_next();
        Ok(key)
    }

    fn post_next(&mut self) {
        if self.house_in_flight(Kind::Post) || self.post().sends.is_empty() {
            return;
        }
        let Some(ctx) = self.post_ctx() else { return };
        let Some((p, file)) = self.post().sends.pop_front() else { return };
        let (me, data) = (self.desk.addr.clone(), self.desk.data.clone());
        let going = held::Going::on(&me, &p.words);
        self.house_spawn(Kind::Post, Site::Page, true, move || {
            let _going = going;
            let entered = |o: &miknah_casepost::post::Out| {
                held::let_go(&data, &me, p.at, &p.words);
                crate::task::land_part(crate::task::Done::House(Box::new(Landed::Post(me.clone(), Box::new(Got::Entered(p.key.clone(), o.id.clone()))))));
            };
            let got = ctx().and_then(|c| {
                let x = Case::fresh(&c, p.words.of.chain, &p.words.of.contract).map_err(|f| said(&f))?;
                x.line(&p.words.line).map_err(|f| said(&f))?;
                let l = Letter { line: &p.words.line, text: &p.words.text, file: file.as_deref(), hidden: p.words.hidden, queue: false };
                ops::send_by(miknah_cli::post::host::Voice::of(&c).map_err(|f| said(&f))?, &x, &l, &entered).map(|(o, lost)| (o.id, lost.map(|f| said(&f)))).map_err(|f| said(&f))
            });
            let (got, lost) = match got {
                Ok((id, lost)) => (Ok(id), lost),
                Err(s) => {
                    held::let_go(&data, &me, p.at, &p.words);
                    (Err(s), None)
                }
            };
            Landed::Post(me, Box::new(Got::Sent(p, got, lost)))
        });
    }

    pub(crate) fn post_act(&mut self, a: &Act, kind: Kind, verb: &str, args: Args) -> crate::house::act::Said {
        if self.house_in_flight(kind) && kind != Kind::PostLook {
            self.post().acts.push_back((a.clone(), kind, verb.to_string(), args));
            return Ok(a.step.name().to_string());
        }
        let session = self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
        let req = self.asks(verb, &args);
        let (me, act, quote) = (self.desk.addr.clone(), a.clone(), kind == Kind::PostLook);
        let key = crate::house::docs::plan_key(verb, &args);
        let started = self.house_spawn(kind, Site::Page, !quote && a.step != Step::MsgRead, move || {
            let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            Landed::Post(me, Box::new(if quote { Got::Quote(key, body) } else { Got::Acted(act, body) }))
        });
        Ok(if started { a.step.name() } else { "忙" }.to_string())
    }

    pub(crate) fn post_stop(&mut self) {
        self.desk.post_listener = None;
    }

    pub(crate) fn post_turn(&mut self) {
        if !self.unlocked() || self.desk.addr.is_empty() || self.lock_waits() {
            return;
        }
        self.mail_read();
        self.post_next();
        let at = self.desk.held.post.acts.iter().position(|(_, k, ..)| !self.house_in_flight(*k));
        if let Some((a, kind, verb, args)) = at.and_then(|i| self.post().acts.remove(i)) {
            let _ = self.post_act(&a, kind, &verb, args);
        }
        let Some(mail) = self.desk.held.post.mail().filter(|_| self.desk.held.post.me == self.desk.addr) else { return };
        let set = mail.set.clone().filter(|s| s.on);
        let may = self.writer() == Some(miknah_store::lock::Mode::Writer);
        let wanted = set.filter(|_| may).map(|set| listen::Wanted { data: self.desk.data.clone(), set });
        if self.desk.post_listener.as_ref().map(|l| &l.wanted) == wanted.as_ref() {
            return;
        }
        self.desk.post_listener = None;
        let (Some(wanted), Ok(session)) = (wanted, self.desk.session.fork()) else { return };
        self.desk.post_listener = Some(listen::Listener::start(session, wanted, self.desk.clock, self.tasks.waker()));
    }

    pub(crate) fn mail_locked(&mut self) {
        if self.desk.post_listener.is_some() {
            listen::locked(self.desk.pace_now());
        }
        self.post_stop();
        self.desk.held.post = Held::default();
        miknah_cli::post::facts::forget();
    }

    pub(crate) fn mail_unlocked(&mut self) {
        let lock = listen::unlocked().map(|at| (at, self.desk.pace_now()));
        self.desk.held.post = Held { me: self.desk.addr.clone(), lock, ..Held::default() };
    }

    pub(crate) fn words_back(&mut self, of: &Of, line: &str) -> Option<Outgoing> {
        let (data, me) = (self.desk.data.clone(), self.desk.addr.clone());
        let h = self.post();
        let at = h.unsent.iter().position(|o| o.of == *of && o.line == line);
        if let Some(i) = at {
            return Some(h.unsent.remove(i));
        }
        if h.pressed.iter().any(|p| p.words.of == *of) || !h.looked.insert((of.clone(), line.to_string())) {
            return None;
        }
        let mut back = held::left(&data, &me, of, line).into_iter();
        let first = back.next();
        h.unsent.extend(back);
        first
    }

    pub(crate) fn chat_go(&mut self, of: &Of, line: &str) {
        self.post().line.insert(of.clone(), line.to_string());
        self.contract_open(of.clone(), crate::house::term::Tab::Messages);
    }
}

pub(crate) fn weighs(file: &str) -> u64 {
    std::fs::metadata(file).map_or(0, |m| m.len())
}

fn refused(sh: &mut Shell, s: &Said) {
    sh.desk.sh.toast(Toast::refused(s));
}

fn viewed(sh: &mut Shell, of: Of, line: String, got: Result<Arc<View>, Said>) {
    let h = sh.post();
    match got {
        Ok(view) => {
            let was: Option<Vec<Out>> = h.shown.as_ref().filter(|s| s.of == of && s.line == line).map(|s| s.view.rows.iter().cloned().map(Out::O).collect());
            let now: Vec<Out> = view.rows.iter().cloned().map(Out::O).collect();
            h.motion.after(was.as_deref(), &now);
            h.motion.already(&h.pressed.iter().filter_map(|p| p.id.clone()).collect::<Vec<_>>());
            h.pressed.retain(|p| p.id.as_ref().is_none_or(|id| !now.iter().any(|m| out::text(m, "id") == *id)));
            h.lost = None;
            h.shown = Some(Shown { of, line, view });
        }
        Err(s) => {
            if h.shown.as_ref().is_none_or(|x| x.of != of) {
                h.lost = Some((of, line, s));
            }
        }
    }
}

fn resent(sh: &mut Shell, body: &str) {
    let asked = sh.post().resending.take();
    let to = asked.map(|(_, to)| to).unwrap_or_default();
    let v = miknah_literals::json::read(body.as_bytes()).ok();
    let text = crate::house::papers::text;
    let row = v.as_ref().and_then(|v| crate::house::papers::rows(v, "to").iter().find(|r| to.is_empty() || text(r, "address").eq_ignore_ascii_case(&to)).cloned());
    let again = row.as_ref().map(|r| (text(r, "state"), text(r, "why"), text(r, "seat")));
    let place = v.as_ref().and_then(|v| crate::house::papers::rows(v, "outbox").first().cloned());
    let words = match (&again, &place) {
        (Some((st, ..)), _) if matches!(st.as_str(), "delivered" | "received") => None,
        (Some((st, why, seat)), _) => words::delivery(st, why, seat).map(|s| s.words),
        (None, Some(p)) => miknah_claims::outbox::At::heard(&text(p, "state"), &text(p, "why"), &text(p, "whyName")).and_then(|at| words::evidence(at, false)).filter(|w| w.hard).map(|w| w.words),
        (None, None) => answer(body).err().map(|s| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail)),
    };
    let toast = match words {
        None => Toast { tone: Tone::Ok, head: t(Key::MsgResent), next: String::new(), detail: None },
        Some(w) => Toast { tone: Tone::Bad, head: w, next: String::new(), detail: None },
    };
    sh.desk.sh.toast(toast);
}

fn acted(sh: &mut Shell, a: &Act, body: &str) {
    listen::bump();
    let got = answer(body);
    let v = got.as_ref().ok();
    if v.is_some() {
        let feature = if matches!(a.step, Step::SetMessages | Step::SetInboxAdd | Step::SetInboxRemove | Step::SetFilesAdd | Step::SetFilesRemove) { miknah_literals::trace::Feature::G1 } else { miknah_cli::post::mark::FEATURE };
        sh.desk.tr.push(a.step, feature, "ok".into());
    }
    match a.step {
        Step::MsgResend => {
            sh.docs().evidence.asked.clear();
            return resent(sh, body);
        }
        Step::MsgFetch => {
            sh.post().fetching.remove(a.opt("message").unwrap_or_default());
        }
        Step::SetMessages | Step::SetInboxAdd | Step::SetInboxRemove | Step::SetFilesAdd | Step::SetFilesRemove => {
            let h = sh.post();
            (h.setting_up, h.stations_due, h.states_at) = (false, true, None);
        }
        _ => {}
    }
    match (a.step, v) {
        (Step::MsgReceiving, Some(v)) => {
            sh.post().states_at = None;
            if !matches!(v.get("told"), Some(miknah_literals::json::In::Bool(true))) {
                let done = t(if a.opt("on") == Some("true") { Key::MsgSelfReopened } else { Key::MsgSelfClosed });
                sh.desk.sh.toast(Toast { tone: Tone::Bad, head: format!("{done} \u{b7} {}", t(Key::ErrEMSGUNSENT)), next: t(Key::ErrEMSGUNSENTNext), detail: None });
            }
        }
        (Step::MsgExport, Some(v)) => {
            sh.desk.held.done += 1;
            let n = crate::house::papers::number(v, "messages");
            crate::house::docs::note(sh, words::counted(n, Key::MsgOutOne, Key::MsgOutDone), crate::house::papers::text(v, "file"));
        }
        (_, Some(_)) => {}
        (Step::MsgExport, None) => sh.desk.held.said = got.err(),
        (_, None) => {
            if let Err(s) = &got {
                refused(sh, s);
            }
        }
    }
}

pub(crate) fn evidence_in(sh: &mut Shell, a: &Act, refused: Option<Said>) {
    listen::bump();
    if let Some(s) = refused {
        if s.name == miknah_cli::stop::E_SEND_STOPPED {
            sh.stopped_said(&s);
        } else {
            sh.desk.held.said = Some(s);
        }
        return;
    }
    sh.desk.held.done += 1;
    let h = sh.post();
    (h.picking, h.quote) = (false, None);
    h.picked.clear();
    if let (Some(chain), Some(at)) = (a.opt("chain").and_then(|c| c.parse().ok()), a.opt("contract")) {
        let of = Of::new(chain, at);
        h.line.insert(of.clone(), miknah_cli::post::JUDGE.to_string());
        sh.term_look(&of);
    }
    crate::house::docs::note(sh, t(Key::CmSent), String::new());
}

pub(crate) fn landed(sh: &mut Shell, me: &str, got: Got) {
    if !mine(sh, me) {
        return;
    }
    match got {
        Got::Mail(_, got) => {
            let h = sh.post();
            if got.is_ok() || h.mail.is_none() {
                h.mail = Some(got);
            }
        }
        Got::View(_, of, line, got) => viewed(sh, of, line, got),
        Got::States(of, got) => {
            if let Ok(all) = got && sh.post().states_at.as_ref().is_some_and(|(k, _)| *k == of) {
                let h = sh.post();
                for (a, w) in all {
                    if w != "unreachable" || !h.states.contains_key(&a) {
                        h.states.insert(a, w);
                    }
                }
            }
        }
        Got::Entered(key, id) => {
            let h = sh.post();
            if let Some(p) = h.pressed.iter_mut().find(|p| p.key == key) {
                p.id = Some(id);
            }
        }
        Got::Sent(p, got, lost) => {
            listen::bump();
            if let Err(s) = &got {
                sh.post().pressed.retain(|x| x.key != p.key);
                if !p.words.text.is_empty() {
                    sh.post().unsent.push(p.words.clone());
                }
                refused(sh, s);
            }
            if let Some(s) = &lost {
                refused(sh, s);
            }
            sh.post_next();
        }
        Got::Acted(a, body) => acted(sh, &a, &body),
        Got::Quote(key, body) => sh.post().quote = Some((key, answer(&body))),
        Got::Stations(all) => {
            let at = crate::house::desk::wall_now();
            sh.post().stations.extend(all.into_iter().map(|s| (s.url, (s.state, at))));
        }
    }
}
