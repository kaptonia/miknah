use miknah_cli::company::E_PROPOSES;
use miknah_literals::json::{read, In, Out};

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{mine, note, Args};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{number, rows, text};
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Toast, Write};
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "company-card";

const GATE_TIME: &str = "time";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mode {
    pub on: bool,
    pub check: bool,
    pub at: Vec<(u64, String)>,
}

impl Mode {
    pub fn read(t: &miknah_store::settings::Identity) -> Mode {
        Mode { on: t.company_on(), check: t.time_check_on(), at: t.company.clone() }
    }

    pub fn on_chain(&self, chain: u64) -> Option<&str> {
        self.at.iter().find(|(c, _)| *c == chain).map(|(_, a)| a.as_str())
    }

    pub fn party(&self, chain: u64) -> Option<&str> {
        self.on_chain(chain).filter(|_| self.on)
    }
}

#[derive(Clone, Debug)]
pub struct Told {
    pub bound: u64,
    pub wallet: String,
    pub ledger: String,
}

#[derive(Clone, Debug)]
pub struct Seen {
    pub chain: u64,
    pub address: String,
    pub got: Result<Told, Said>,
}

#[derive(Clone, Debug)]
pub struct Wait {
    pub act: Act,
    pub verb: String,
    pub all: Vec<Args>,
    pub sheet: Option<&'static str>,
    pub chain: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Done {
    pub folder: String,
    pub others: Vec<String>,
    pub files: Vec<(String, String)>,
    pub item: Option<(String, u64)>,
    pub late: bool,
    pub title: String,
    pub next: bool,
}

#[derive(Clone, Debug)]
pub enum Sheet {
    Time { item: String, left: u64, bound: u64 },
    Done(Box<Done>),
}

#[derive(Clone, Default)]
pub struct Held {
    pub me: String,
    pub seen: Option<Vec<Seen>>,
    pub at: u64,
    pub owed: bool,
    pub again: bool,
    pub wait: Option<Wait>,
    pub sheet: Option<Sheet>,
    pub leaving: Option<(u64, Result<(usize, u64), Said>)>,
    pub left: crate::house::docs::Asked,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "company::Held({})", self.wait.is_some())
    }
}

pub fn takes(verb: &str) -> bool {
    matches!(
        verb,
        "fund-bind" | "fund-allow" | "pay" | "claim-file" | "claim-contest" | "claim-pay" | "claim-follow" | "settle-offer" | "settle" | "terminate" | "release-offer" | "release" | "amend-sign" | "receipt-sign" | "offer-sign" | "offer-resign" | "vault-rotate" | "commit"
    )
}

pub fn item_key(name: &str) -> Key {
    match name {
        "offerExpiry" => Key::CoOffer,
        "responseWindow" => Key::TpRespWindow,
        "followWindow" => Key::TpFollowWindow,
        "claimWindow" => Key::TpClaimWindow,
        "rulingWindow" => Key::CandsQRuling,
        "periodDue" => Key::CoPayBy,
        "termEnd" => Key::CoTermEnd,
        "settleExpiry" => Key::CoSettleBy,
        "acceptWindow" => Key::LapseOfferWindowName,
        _ => Key::CoLimit,
    }
}

pub fn file_key(name: &str) -> Key {
    match name {
        n if n.ends_with(".abi.json") => Key::CoAbi,
        "evidence.json" => Key::CoManifest,
        miknah_standard::proposal::PROPOSAL_NAME => Key::CoProposal,
        _ => Key::CoDoc,
    }
}

fn shortest(v: &In) -> Option<(String, u64)> {
    let time = v.get("time")?;
    let row = rows(time, "rows").iter().min_by_key(|r| number(r, "available"))?;
    Some((text(row, "item"), number(row, "available")))
}

impl Shell {
    pub(crate) fn company(&mut self) -> &mut Held {
        if self.desk.held.company.me != self.desk.addr {
            self.desk.held.company = Held { me: self.desk.addr.clone(), owed: true, ..Held::default() };
        }
        &mut self.desk.held.company
    }

    pub(crate) fn mode(&self) -> Mode {
        if !self.unlocked() || self.desk.addr.is_empty() {
            return Mode::default();
        }
        match &self.desk.held.ours {
            Some(o) if o.me == self.desk.addr => o.company.clone(),
            _ => miknah_vault::store::read_identity(&self.desk.data, &self.desk.addr).map(|t| Mode::read(&t)).unwrap_or_default(),
        }
    }

    pub(crate) fn acts_for(&self, chain: Option<u64>) -> bool {
        let m = self.mode();
        chain.map_or(m.on && !m.at.is_empty(), |c| m.party(c).is_some())
    }

    pub(crate) fn proposes(&self, act: &Act, verb: &str, args: &Args, chain: Option<u64>) -> bool {
        let on = chain.or_else(|| args.iter().find(|(k, _)| *k == "chain").and_then(|(_, v)| v.parse().ok()));
        if !takes(verb) || !self.acts_for(on) {
            return false;
        }
        let k = crate::house::term::Of::new(on.unwrap_or_default(), args.iter().find(|(k, _)| *k == "contract").map(|(_, v)| v.as_str()).unwrap_or_default());
        match self.desk.held.term.stands(&k) {
            Some(s) if !s.company => false,
            Some(s) if act.step == Step::Release => miknah_cli::company::release_votes(&s.at_now()),
            _ => true,
        }
    }

    fn proposal_dir(&self) -> Result<String, Said> {
        let kept = miknah_vault::store::read_global(&self.desk.data).map(|g| g.export_dir).unwrap_or_default();
        if !kept.is_empty() && std::path::Path::new(&kept).is_dir() {
            return Ok(kept);
        }
        downloads()
    }

    pub(crate) fn propose(&mut self, act: Act, verb: &str, args: Args, sheet: Option<&'static str>, chain: Option<u64>, late: bool) -> crate::house::act::Said {
        self.propose_all(act, verb, vec![args], sheet, chain, late)
    }

    pub(crate) fn propose_all(&mut self, act: Act, verb: &str, all: Vec<Args>, sheet: Option<&'static str>, chain: Option<u64>, late: bool) -> crate::house::act::Said {
        self.propose_after(None, Wait { act, verb: verb.to_string(), all, sheet, chain }, late)
    }

    pub(crate) fn propose_after(&mut self, first: Option<miknah_cli::door::Request>, w: Wait, late: bool) -> crate::house::act::Said {
        if let Some(why) = self.write_why(Write::Local) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        let dir = self.proposal_dir().map_err(|s| {
            self.desk.sh.toast(Toast::refused(&s));
            s.detail
        })?;
        let me = self.desk.addr.clone();
        let gate = (late || !self.mode().check).then(|| ("time-check", if late { "off" } else { "on" }.to_string()));
        let mut runs = Vec::new();
        if let Some(req) = first {
            runs.push((req, self.desk.session.fork().map_err(|_| t(Key::PinLockedTitle))?));
        }
        for args in &w.all {
            let keeps = |k: &str| k != "send" && (w.verb == "commit" || !matches!(k, "dossier" | "file" | "by"));
            let mut given: Args = args.iter().filter(|(k, _)| keeps(k)).cloned().collect();
            given.push(("export-proposal", dir.clone()));
            given.extend(gate.clone());
            runs.push((self.asks(&w.verb, &given), self.desk.session.fork().map_err(|_| t(Key::PinLockedTitle))?));
        }
        self.desk.held.said = None;
        let (act, name, sheet) = (w.act.clone(), w.act.step.name(), w.sheet);
        self.company().wait = Some(w);
        let started = self.house_spawn(Kind::Deal, sheet.map_or(Site::Page, Site::Sheet), true, move || {
            let mut bodies = Vec::new();
            for (req, session) in runs {
                bodies.push(miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default());
                if crate::house::papers::answer(bodies.last().map_or("", String::as_str)).is_err() {
                    break;
                }
            }
            Landed::Proposed(me, act, late, bodies)
        });
        Ok(if started { name } else { "忙" }.to_string())
    }

    pub(crate) fn propose_late(&mut self) -> crate::house::act::Said {
        let w = self.company().wait.clone().ok_or_else(|| t(Key::CoGone))?;
        self.propose_after(None, w, true)
    }

    pub(crate) fn company_look(&mut self, asked: bool) -> bool {
        let m = self.mode();
        if self.desk.addr.is_empty() || !self.unlocked() || m.at.is_empty() {
            self.company().owed = false;
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        self.company().again = asked;
        let started = self.house_spawn(Kind::Company, Site::Page, false, move || {
            let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now);
            let one = |chain: u64, address: &str| -> Result<Told, Said> {
                let c = c.as_ref().map_err(Clone::clone)?;
                miknah_cli::company::look(c, chain, address).map(|x| Told { bound: x.calendar_bound, wallet: x.wallet, ledger: x.ledger }).map_err(|f| Said::bad(f.token(), f.detail()))
            };
            let all = m.at.iter().map(|(chain, a)| Seen { chain: *chain, address: a.clone(), got: one(*chain, a) }).collect();
            Landed::Company(me, all)
        });
        if started {
            self.company().owed = false;
        }
        started
    }

    pub(crate) fn company_leaving(&mut self, chain: u64) -> bool {
        let Some(address) = self.mode().party(chain).map(str::to_string) else { return false };
        let key = format!("{chain}:{address}");
        if !self.company().left.wants(&key) || self.tasks.in_flight(Kind::Company) {
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let started = self.house_spawn(Kind::Company, Site::Page, false, move || {
            let got = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| {
                let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
                let net = c.net(chain).map_err(said)?;
                miknah_cli::company::leaving(&c, &net, &address).map(|l| (l.contracts.len(), l.waiting)).map_err(said)
            });
            Landed::Leaving(me, chain, got)
        });
        if started {
            self.company().left.sent(&key);
        }
        started
    }
}

pub fn downloads() -> Result<String, Said> {
    let d = crate::house::platform::downloads_dir(&crate::house::platform::system_home());
    if std::path::Path::new(&d).is_dir() { Ok(d) } else { Err(Said::bad("E_APP_NO_DOWNLOADS", crate::fill!(Key::ExNoDownloads; d))) }
}

pub(crate) fn seen_in(sh: &mut Shell, me: &str, all: Vec<Seen>) {
    if mine(sh, me) {
        let now = sh.desk.pace_now();
        let whole = all.iter().all(|s| s.got.is_ok());
        let h = sh.company();
        (h.seen, h.at) = (Some(all), now);
        if std::mem::take(&mut h.again) && whole {
            note(sh, t(Key::CompanyCheckedSaid), String::new());
        }
    }
}

pub(crate) fn leaving_in(sh: &mut Shell, me: &str, chain: u64, got: Result<(usize, u64), Said>) {
    if mine(sh, me) {
        sh.company().left.came(got.is_err());
        sh.company().leaving = Some((chain, got));
    }
}

fn folders(body: &str) -> Vec<String> {
    let v = read(body.as_bytes()).unwrap_or(In::Null);
    let each = rows(&v, "proposals").iter().filter_map(|x| x.get("proposal"));
    v.get("proposal").into_iter().chain(each).map(|p| text(p, "folder")).filter(|x| !x.is_empty()).collect()
}

pub(crate) fn proposed(sh: &mut Shell, me: &str, a: &Act, late: bool, bodies: &[String]) {
    if !mine(sh, me) {
        return;
    }
    let body = bodies.last().map_or("", String::as_str);
    let v = read(body.as_bytes()).unwrap_or(In::Null);
    if let Some(s) = crate::house::refusal::of_answer(crate::lang::lang(), body) {
        if !late && text(&v, "gate") == GATE_TIME && !sh.mode().check {
            if let Some((item, left)) = shortest(&v) {
                let bound = v.get("time").map_or(0, |x| number(x, "bound"));
                sh.company().sheet = Some(Sheet::Time { item, left, bound });
                return;
            }
        }
        let on_page = sh.company().wait.take().is_some_and(|w| w.sheet.is_none() && w.act.step != Step::CoSucceed);
        if s.name == E_PROPOSES || on_page {
            sh.desk.sh.toast(Toast::refused(&s));
        } else {
            sh.desk.held.said = Some(s);
        }
        return;
    }
    let mut others: Vec<String> = bodies.iter().flat_map(|b| folders(b)).collect();
    let folder = others.pop().unwrap_or_default();
    let listed: Vec<(String, String)> = std::fs::read_dir(&folder).map(|d| d.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>()).unwrap_or_default().into_iter().map(|n| (t(file_key(&n)), n)).collect();
    let mut files: Vec<(String, String)> = listed.into_iter().map(|(w, n)| (n, w)).collect();
    files.sort_by_key(|(n, _)| (n != miknah_standard::proposal::PROPOSAL_NAME, n.clone()));
    let k = crate::house::term::Of::new(a.opt("chain").and_then(|c| c.parse().ok()).unwrap_or_default(), a.opt("contract").unwrap_or_default());
    let title = sh.desk.held.term.stands(&k).map(|s| s.title.clone()).or_else(|| sh.docs().doc.as_ref().filter(|d| Some(d.at.id()) == a.opt("id").or(a.opt("draft"))).map(|d| d.title.clone())).unwrap_or_default();
    let enough = v.get("time").and_then(|x| x.get("enough")) == Some(&In::Bool(true));
    let done = Done { folder, others, files, item: shortest(&v), late: !enough, title, next: a.step == Step::ReceiptSign };
    sh.desk.held.done += 1;
    sh.desk.rows_gen += 1;
    let h = sh.company();
    h.wait = None;
    h.sheet = Some(Sheet::Done(Box::new(done)));
    if a.step == Step::AmendMake {
        let seq = number(&v, "seq");
        let h = sh.term();
        h.at.pop();
        h.at.push(crate::house::term::At::Amend(k.clone(), seq));
        h.form = None;
    }
    if a.step == Step::ClaimFile {
        crate::house::term::claims_shown(sh, &k);
    }
    if matches!(a.step, Step::FundBind | Step::FundAllow | Step::AllowZero) {
        sh.desk.held.funds_due = true;
    }
    sh.papers_read();
    if !k.contract.is_empty() {
        sh.term_turn(Some(k));
    }
}

pub(crate) fn moved(sh: &mut Shell) {
    let h = sh.company();
    (h.seen, h.leaving, h.owed) = (None, None, true);
    sh.funds_forget(true);
    sh.deals().table = None;
    sh.term().looks.clear();
    sh.contracts_read();
}

pub fn rows_of(h: &Held) -> Vec<(&'static str, Out)> {
    let Some(Sheet::Done(d)) = &h.sheet else { return Vec::new() };
    vec![("proposal", Out::S(d.folder.clone()))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_written_is_named_whether_one_chain_was_asked_or_two() {
        assert_eq!(folders(r#"{"ok":true,"proposal":{"folder":"/a"}}"#), ["/a"]);
        assert_eq!(folders(r#"{"ok":true,"proposals":[{"proposal":{"folder":"/a"}},{"proposal":{"folder":"/b"}}]}"#), ["/a", "/b"], "victim: one whose offers lie on two chains, shown an empty folder and no file to vote on");
    }

    #[test]
    fn what_the_company_votes_on_and_what_anyone_may_send_are_told_apart() {
        for v in ["pay", "claim-file", "settle", "receipt-sign", "offer-sign", "amend-sign", "terminate", "commit", "fund-allow"] {
            assert!(takes(v), "victim: one whose own key pays a company's debt: {v}");
        }
        for v in ["contract-activate", "amend-register", "redraw", "advance", "sweep", "contract-credit", "claim-advance", "contract-claim-once"] {
            assert!(!takes(v), "victim: a company asked to vote on what anyone may send: {v}");
        }
    }

    #[test]
    fn the_shortest_time_left_is_the_one_told() {
        let v = read(br#"{"time":{"rows":[{"item":"responseWindow","available":900},{"item":"offerExpiry","available":30}]}}"#).expect("json");
        assert_eq!(shortest(&v), Some(("offerExpiry".to_string(), 30)));
    }
}
