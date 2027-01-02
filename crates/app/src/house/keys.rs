use std::sync::{Arc, Mutex};

use miknah_cli::consents::Seen;
use miknah_cli::door::Request;
use miknah_cli::renew::{Cause, View};
use miknah_cli::rotate::Checklist;
use miknah_literals::json::{read, In};

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{note, Args, Asked as Again};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{number, rows, text};
use crate::house::parts::{Said, Tone};
use crate::house::queue::Asked;
use crate::house::shell::{Seat, Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "keys-card";

pub const WATCH_SECS: u64 = 30;

#[derive(Clone, Debug)]
pub struct Regs {
    pub seat: Seat,
    pub chain: u64,
    pub got: Result<Seen, Said>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Former {
    pub seat: Seat,
    pub key: String,
    pub on: Vec<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Watched {
    pub regs: Vec<Regs>,
    pub former: Vec<Former>,
    pub unfinished: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Listed {
    pub keys: Vec<(Seat, String)>,
    pub begun: bool,
    pub waits: bool,
    pub l: Checklist,
}

static SO_FAR: Mutex<Option<(String, Arc<Checklist>)>> = Mutex::new(None);

pub(crate) fn so_far(me: &str) -> Option<Arc<Checklist>> {
    SO_FAR.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|(k, _)| k == me).map(|(_, l)| l.clone())
}

fn told_so_far(now: Option<(String, Arc<Checklist>)>) {
    *SO_FAR.lock().unwrap_or_else(|e| e.into_inner()) = now;
}

type Wake = Option<Arc<dyn Fn() + Send + Sync>>;

fn listed(c: &miknah_cli::home::Ctx, me: &str, wake: &Wake) -> miknah_cli::fault::R<Listed> {
    let (all, waits) = miknah_cli::rotate::sides(c)?;
    let mut seen = |l: &Checklist| {
        told_so_far(Some((me.to_string(), Arc::new(l.clone()))));
        if let Some(w) = wake {
            w();
        }
    };
    let l = miknah_cli::rotate::list::listed(&all, None, &mut seen);
    told_so_far(None);
    let l = l?;
    Ok(Listed { keys: all.iter().map(|x| Ok((Seat::of_store(x.seat), x.c.who()?))).collect::<miknah_cli::fault::R<_>>()?, begun: miknah_cli::rotate::started(&all), waits, l })
}

#[derive(Clone, Debug)]
pub enum Got {
    Watch(Watched),
    List(Result<Arc<Listed>, Said>),
    Updates(Cause, Result<Arc<View>, Said>),
    Autos(Vec<String>),
}

#[derive(Clone, Debug, Default)]
pub struct Updates {
    pub cause: Option<Cause>,
    pub got: Option<Result<Arc<View>, Said>>,
    pub asked: Again,
    pub register: bool,
    pub ask: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Held {
    pub me: String,
    pub watch: Option<Watched>,
    pub watched_at: Option<u64>,
    pub told: Vec<String>,
    pub list: Option<Result<Arc<Listed>, Said>>,
    pub asked: Again,
    pub done: Option<In>,
    pub stopped: Option<Said>,
    pub going: bool,
    pub allowed: Vec<usize>,
    pub updates: Updates,
    pub after: Option<(bool, u64)>,
    pub autos_due: bool,
}

impl Held {
    pub fn strange(&self) -> usize {
        self.watch.as_ref().map_or(0, |w| w.regs.iter().filter_map(|r| r.got.as_ref().ok()).map(Seen::strange).sum())
    }

    pub fn unfinished(&self) -> bool {
        self.watch.as_ref().is_some_and(|w| w.unfinished)
    }
}

fn said(f: miknah_cli::fault::Fault) -> Said {
    Said::bad(f.token(), f.detail())
}

fn watch(c: &miknah_cli::home::Ctx) -> Watched {
    let mut out = Watched::default();
    let me = c.who().unwrap_or_default();
    out.unfinished = miknah_cli::rotate::open_here(c).is_ok_and(|h| !h.is_empty());
    let twin = miknah_vault::accounts::other_seat(&c.data, &me).and_then(|k| c.beside(miknah_cli::seam::other_seat(c.seat), &k).ok());
    for one in std::iter::once(c).chain(twin.as_ref()) {
        let seat = Seat::of_store(one.seat);
        for chain in miknah_cli::consents::home_chains(one).unwrap_or_default() {
            out.regs.push(Regs { seat, chain, got: miknah_cli::consents::on_chain(one, chain).map_err(said) });
        }
        let now = one.who().unwrap_or_default();
        let later = miknah_vault::store::read_identity(&one.data, &now).map(|t| t.former_on).unwrap_or_default();
        for key in one.keys().unwrap_or_default().into_iter().filter(|k| !k.eq_ignore_ascii_case(&now)) {
            let on = later.iter().filter(|(_, k)| k.eq_ignore_ascii_case(&key)).map(|(c, _)| *c).collect();
            out.former.push(Former { seat, key, on });
        }
    }
    out
}

pub fn is_keys(s: Step) -> bool {
    matches!(s, Step::KeyRotate | Step::KeySettle | Step::KeyAllow | Step::AllowZero | Step::OfferResign | Step::ConsentAccept)
}

impl Shell {
    pub(crate) fn cause_word(&self, w: &Cause) -> String {
        use miknah_cli::renew::Why;
        let who = || format!("{} {}", t(if w.guild { Key::CandsGuild } else { Key::PlCands }), crate::house::deals::judge_name(self, &w.address));
        match w.why {
            Why::Expiry => t(Key::UpExpiry),
            Why::Payout => t(Key::UpPayout),
            Why::Fund => t(Key::UpFund),
            Why::Key => t(Key::RoDone),
            Why::Quote => crate::fill!(Key::UpQuote; who()),
            Why::Covenant => crate::fill!(Key::UpCovenant; who()),
        }
    }

    pub(crate) fn keys(&mut self) -> &mut Held {
        if self.desk.held.keys.me != self.desk.addr {
            self.desk.held.keys = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.keys
    }

    fn keys_task(&mut self, kind: Kind, run: impl FnOnce(&miknah_cli::home::Ctx) -> Got + Send + 'static, lost: impl FnOnce(Said) -> Option<Got> + Send + 'static) -> bool {
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        self.house_spawn(kind, Site::Page, false, move || {
            let got = match crate::house::refresh::ctx_of(session, &data, &me, seat, now) {
                Ok(c) => Some(run(&c)),
                Err(s) => lost(s),
            };
            Landed::Keys(me, got.map(Box::new))
        })
    }

    pub(crate) fn keys_wait(&self) -> Option<u64> {
        if !self.unlocked() || self.desk.addr.is_empty() || self.home.is_none() {
            return None;
        }
        let h = &self.desk.held.keys;
        let at = h.watched_at.filter(|_| h.me == self.desk.addr);
        let now = miknah_watch::clock::beat() / 1_000;
        Some(at.map_or(0, |at| at.saturating_add(WATCH_SECS).saturating_sub(now)))
    }

    pub(crate) fn keys_turn(&mut self) {
        if self.keys_wait() == Some(0) && !self.house_in_flight(Kind::Watch) && !self.house_in_flight(Kind::Deal) && self.keys_task(Kind::Watch, |c| Got::Watch(watch(c)), |_| None) {
            self.keys().watched_at = Some(miknah_watch::clock::beat() / 1_000);
        }
        if self.keys().autos_due && !self.sending() && !self.house_in_flight(Kind::Renew) {
            self.keys().autos_due = false;
            if self.write_why(Write::Local).is_none() && self.desk.seat() == Seat::Serving {
                self.keys_task(Kind::Renew, |c| Got::Autos(miknah_cli::renew::automatic(c).map(|v| v.into_iter().map(|x| x.now).collect()).unwrap_or_default()), |_| None);
            }
        }
    }

    pub(crate) fn keys_watch_now(&mut self) {
        self.keys().watched_at = None;
    }

    pub(crate) fn autos_ask(&mut self) {
        self.keys().autos_due = true;
    }

    pub(crate) fn keys_look(&mut self) -> bool {
        const LIST: &str = "list";
        if !self.keys().asked.wants(LIST) {
            return false;
        }
        let (me, wake) = (self.desk.addr.clone(), self.tasks.waker());
        let started = self.keys_task(Kind::Keys, move |c| Got::List(listed(c, &me, &wake).map(Arc::new).map_err(said)), |s| Some(Got::List(Err(s))));
        if started {
            self.keys().asked.sent(LIST);
        }
        started
    }

    pub(crate) fn keys_look_again(&mut self) {
        let h = self.keys();
        h.asked.clear();
        h.list = None;
    }

    pub(crate) fn updates_look(&mut self, w: &Cause) -> bool {
        let key = w.kept();
        let h = self.keys();
        if h.updates.cause.as_ref() != Some(w) {
            h.updates = Updates { cause: Some(w.clone()), register: w.why == miknah_cli::renew::Why::Key, ..Updates::default() };
        }
        if !h.updates.asked.wants(&key) {
            return false;
        }
        let (w, back) = (w.clone(), w.clone());
        let started = self.keys_task(Kind::Keys, move |c| Got::Updates(w.clone(), miknah_cli::renew::view(c, &w).map(Arc::new).map_err(said)), move |s| Some(Got::Updates(back, Err(s))));
        if started {
            self.keys().updates.asked.sent(&key);
        }
        started
    }

    pub(crate) fn updates_ask(&mut self, w: &Cause) {
        self.keys().updates = Updates { cause: Some(w.clone()), ask: true, ..Updates::default() };
    }

    pub(crate) fn updates_again(&mut self) {
        self.keys().updates.asked.clear();
    }

    fn for_seat(&self, seat: Seat, key: &str, verb: &str, args: &[(&str, &str)]) -> Request {
        Asked { data: &self.desk.data, seat, me: key, now: self.desk.pace_now() }.request(verb, args)
    }

    fn deal_many(&mut self, act: Act, reqs: Vec<Request>, chain: Option<u64>, first: Option<crate::identity::Fresh>) -> crate::house::act::Said {
        if let Some(why) = self.write_why(chain.map_or(Write::Local, Write::Chain)) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        let forks = reqs.iter().map(|_| self.desk.session.fork()).collect::<Result<Vec<_>, _>>().map_err(|e| crate::house::said_of(&e).detail)?;
        let laying = self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
        self.desk.held.said = None;
        let (me, name) = (self.desk.addr.clone(), act.step.name());
        let started = self.house_spawn(Kind::Deal, Site::Sheet(SHEET), true, move || {
            if let Some(f) = first {
                if let Err(e) = miknah_vault::accounts::next_from(&laying, &me, &f) {
                    let refused = miknah_cli::deskwire::written(&miknah_cli::answer::refuse(&e.into()));
                    return Landed::Deal(me, act, refused);
                }
            }
            let mut last = String::new();
            for (req, session) in reqs.iter().zip(forks) {
                if let Err(e) = miknah_cli::stop::between() {
                    return Landed::Deal(me, act, miknah_cli::deskwire::written(&miknah_cli::answer::refuse(&e)));
                }
                last = miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
                if crate::house::refusal::of_answer(crate::lang::lang(), &last).is_some() {
                    break;
                }
            }
            Landed::Deal(me, act, last)
        });
        Ok(if started { name } else { "忙" }.to_string())
    }

    pub(crate) fn key_rotate(&mut self, a: &Act) -> crate::house::act::Said {
        let first = if a.opt("words") == Some("shown") { Some(self.new_words.as_ref().map(crate::identity::Fresh::twin).ok_or_else(|| "没有要核的新助记词".to_string())?) } else { None };
        let expire: Vec<(&str, &str)> = a.args.iter().filter(|(k, _)| k == "let-expire").map(|(_, v)| ("let-expire", v.as_str())).collect();
        let req = self.for_seat(self.desk.seat(), &self.desk.addr, "vault-rotate", &[&expire[..], &[("send", "true")]].concat());
        let said = self.deal_many(a.clone(), vec![req], None, first)?;
        let h = self.keys();
        (h.stopped, h.done, h.going) = (None, None, true);
        Ok(said)
    }

    pub(crate) fn key_settle(&mut self, a: &Act) -> crate::house::act::Said {
        self.keys().going = false;
        let Some(Ok(list)) = self.desk.held.keys.list.clone() else { return Err("没有读到清单".into()) };
        let mut reqs = Vec::new();
        for d in &list.l.due {
            let seat = Seat::of_store(d.seat);
            let key = list.keys.iter().find(|(s, _)| *s == seat).map(|(_, k)| k.clone()).unwrap_or_default();
            let mut args = vec![("contract", d.instance.clone()), ("chain", d.chain.to_string()), ("send", "true".to_string())];
            args.extend(d.does.nth().map(|(k, n)| (k, (n + 1).to_string())));
            args.extend(d.does.owed().map(|(who, _)| ("who", who.clone())));
            let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            reqs.push(self.for_seat(seat, &key, d.does.word(), &given));
        }
        self.deal_many(a.clone(), reqs, None, None)
    }

    pub(crate) fn key_allow(&mut self, a: &Act) -> crate::house::act::Said {
        let i: usize = a.arg("i")?.parse().map_err(|_| "第几项不是整数".to_string())?;
        let v = self.desk.held.keys.done.as_ref().ok_or_else(|| "没有换完的钥".to_string())?;
        let n = rows(v, "allowances").get(i).ok_or_else(|| "没有这一项".to_string())?;
        let (seat, chain) = (seat_word(&text(n, "seat")), number(n, "chainId"));
        let key = rows(v, "keys").iter().find(|k| seat_word(&text(k, "seat")) == seat).map(|k| text(k, "new")).unwrap_or_default();
        let req = self.for_seat(seat, &key, "fund-allow", &[("chain", &chain.to_string()), ("token", &text(n, "token")), ("amount", &text(n, "amount")), ("send", "true")]);
        self.deal_many(a.clone(), vec![req], Some(chain), None)
    }

    pub(crate) fn zero_rows(&self) -> Vec<(u64, String, String)> {
        let all = self.desk.held.funds.iter().flatten().filter_map(|f| f.got.as_ref().ok().map(|g| (f.chain, g)));
        all.flat_map(|(chain, g)| g.coins.iter().filter_map(move |x| x.held.as_ref().ok().filter(|h| h.allowance != "0").map(|h| (chain, x.token.clone(), h.allowance.clone())))).collect()
    }

    pub(crate) fn zero_unread(&self) -> Vec<(u64, Option<String>)> {
        let all = self.desk.held.funds.iter().flatten();
        all.flat_map(|f| match &f.got {
            Ok(g) => g.coins.iter().filter(|x| x.held.is_err()).map(|x| (f.chain, Some(x.token.clone()))).collect(),
            Err(_) => vec![(f.chain, None)],
        })
        .collect()
    }

    pub(crate) fn zero_split(&self) -> (Vec<(u64, String, String)>, Vec<(u64, String, String)>) {
        self.zero_rows().into_iter().partition(|(chain, ..)| self.acts_for(Some(*chain)))
    }

    pub(crate) fn allow_zero(&mut self, a: &Act) -> crate::house::act::Said {
        let (votes, reqs) = self.zero_split();
        if reqs.is_empty() && !votes.is_empty() {
            let all = votes.iter().map(|(chain, token, _)| vec![("chain", chain.to_string()), ("token", token.clone()), ("amount", "0".to_string())]).collect();
            return self.propose_all(a.clone(), "fund-allow", all, None, None, false);
        }
        let (seat, me) = (self.desk.seat(), self.desk.addr.clone());
        let reqs = reqs.iter().map(|(chain, token, _)| self.for_seat(seat, &me, "fund-allow", &[("chain", &chain.to_string()), ("token", token), ("amount", "0"), ("send", "true")])).collect();
        self.deal_many(a.clone(), reqs, None, None)
    }

    pub(crate) fn consent_accept(&mut self, a: &Act) -> crate::house::act::Said {
        let (chain, digest) = (a.arg("chain")?, a.arg("digest")?);
        let seat = a.opt("seat").map_or(self.desk.seat(), seat_word);
        let key = if seat == self.desk.seat() { self.desk.addr.clone() } else { miknah_vault::accounts::other_seat(&self.desk.data, &self.desk.addr).unwrap_or_default() };
        let req = self.for_seat(seat, &key, "consent-list", &[("chain", &chain), ("acknowledge", &digest)]);
        self.deal_many(a.clone(), vec![req], None, None)
    }

    pub(crate) fn offer_resign(&mut self, a: &Act) -> crate::house::act::Said {
        let mut args: Args = a.args.iter().filter_map(|(k, v)| ["id", "valid-days", "by", "fees-seen"].into_iter().find(|n| n == k).map(|n| (n, v.clone()))).collect();
        args.push(("send", "true".into()));
        if self.acts_for(None) {
            return self.propose(a.clone(), "offer-resign", args, Some(crate::house::company::SHEET), None, false);
        }
        let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let req = self.for_seat(self.desk.seat(), &self.desk.addr, "offer-resign", &given);
        self.deal_many(a.clone(), vec![req], None, None)
    }

    pub(crate) fn resign_after(&mut self, payout: bool, n: u64) {
        let serving = self.desk.seat() == Seat::Serving;
        self.keys().after = Some((payout, n)).filter(|(_, n)| *n > 0 && serving);
    }
}

pub fn seat_word(w: &str) -> Seat {
    if w == Seat::Paying.name() { Seat::Paying } else { Seat::Serving }
}

pub(crate) fn landed(sh: &mut Shell, me: &str, got: Option<Got>) {
    if !crate::house::docs::mine(sh, me) {
        return;
    }
    match got {
        None => {}
        Some(Got::Watch(w)) => {
            let fresh: Vec<String> = w.regs.iter().filter_map(|r| r.got.as_ref().ok()).flat_map(|s| s.rows.iter().filter(|r| r.strange()).map(|r| format!("{}{}", r.chain, r.digest))).collect();
            let h = sh.keys();
            let new = fresh.iter().any(|d| !h.told.contains(d));
            (h.told, h.watch) = (fresh, Some(w));
            sh.desk.rows_gen += 1;
            if new && sh.keys().strange() > 0 {
                sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(Key::CgAlarm), next: String::new(), detail: None });
            }
        }
        Some(Got::List(got)) => {
            let h = sh.keys();
            h.asked.came(got.as_ref().is_err_and(Said::unread));
            h.list = Some(got);
        }
        Some(Got::Updates(w, got)) => {
            let h = sh.keys();
            if h.updates.cause.as_ref() == Some(&w) {
                h.updates.asked.came(got.as_ref().is_err_and(Said::unread));
                h.updates.got = Some(got);
            }
        }
        Some(Got::Autos(made)) => {
            if !made.is_empty() {
                note(sh, crate::fill!(Key::UpAutoN; made.len().to_string()), String::new());
                sh.papers_read();
                sh.updates_again();
            }
        }
    }
}

pub(crate) fn dealt(sh: &mut Shell, a: &Act, body: &str) {
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    let v = read(body.as_bytes()).ok();
    if refused.as_ref().is_some_and(|s| s.name == miknah_cli::stop::E_SEND_STOPPED) {
        if let Some(s) = &refused {
            sh.stopped_said(s);
        }
    }
    sh.keys_watch_now();
    sh.keys().going = false;
    match a.step {
        Step::KeyRotate => rotated(sh, v, refused),
        Step::KeySettle => {
            sh.keys_look_again();
            sh.keys().stopped = refused.clone();
            if refused.is_none() {
                note(sh, t(Key::RoSettled), String::new());
            }
        }
        Step::KeyAllow => match refused {
            None => sh.keys().allowed.extend(a.opt("i").and_then(|i| i.parse::<usize>().ok())),
            Some(s) => sh.keys().stopped = Some(s),
        },
        Step::AllowZero => {
            sh.desk.held.funds = None;
            match refused {
                None => {
                    sh.desk.held.done += u64::from(a.opt("more").is_none());
                    note(sh, crate::fill!(Key::ZrDone; a.opt("n").unwrap_or_default()), String::new());
                }
                Some(s) => sh.desk.held.said = Some(s),
            }
        }
        Step::ConsentAccept => match refused {
            None => {
                note(sh, t(Key::CgAcceptedSay), String::new());
                if let (Some(w), Some(d)) = (sh.keys().watch.as_mut(), a.opt("digest")) {
                    w.regs.iter_mut().filter_map(|r| r.got.as_mut().ok()).flat_map(|s| s.rows.iter_mut()).filter(|r| r.digest == d).for_each(|r| r.acknowledged = true);
                }
            }
            Some(s) => sh.desk.sh.toast(Toast::refused(&s)),
        },
        Step::OfferResign => {
            sh.updates_again();
            sh.papers_read();
            let done = v.as_ref().map_or(0, |v| number(v, "done"));
            if done > 0 {
                sh.desk.held.done += 1;
                let k = if a.opt("by") == Some("consent") { Key::UpRegisteredN } else { Key::UpDoneN };
                note(sh, crate::fill!(k; done.to_string()), String::new());
            }
            if let Some(s) = refused {
                if done > 0 { sh.desk.sh.toast(Toast::refused(&s)) } else { sh.desk.held.said = Some(s) }
            }
        }
        _ => {}
    }
    sh.queue_read();
}

fn rotated(sh: &mut Shell, v: Option<In>, refused: Option<Said>) {
    sh.new_words = None;
    let done = v.filter(|v| !rows(v, "keys").is_empty() && v.get("byChain").is_some());
    let watch = sh.keys().watch.take();
    sh.house_door_landed();
    let h = sh.keys();
    h.watch = watch;
    h.asked.clear();
    h.list = None;
    h.stopped = refused.clone();
    match (done, &refused) {
        (Some(v), None) => {
            h.done = Some(v);
            note(sh, t(Key::RoDone), String::new());
        }
        (_, Some(s)) if s.name != miknah_cli::stop::E_SEND_STOPPED => {
            sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(Key::ToastResealUnfinished), next: t(Key::RoPressResume), detail: Some(format!("{} · {}", s.name, s.detail)) });
        }
        _ => {}
    }
    sh.papers_read();
}
