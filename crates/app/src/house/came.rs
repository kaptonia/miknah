use std::path::Path;

use miknah_file::read::{Document, Kind as Sort};
use miknah_file::refusal::Refusal;
use miknah_import::came::{self, Came, Here, No, To};
use miknah_literals::json::In;
use miknah_terms::derive::Party;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{self, At, Sheet};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{answer, number, text};
use crate::house::parts::{Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Debug)]
pub struct Told {
    pub sort: Sort,
    pub title: String,
    pub who: Option<String>,
    pub chain: u64,
    pub token: String,
    pub fee: String,
    pub period: u64,
    pub expiry: Option<u64>,
    pub hash: String,
    pub annexes: Vec<(String, u64)>,
    pub contract: Option<String>,
    pub seq: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Now {
    Waiting,
    Had,
    No,
    Done,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    pub told: Option<Told>,
    pub to: Result<To, No>,
    pub id: String,
    pub now: Now,
}

#[derive(Clone, Debug, Default)]
pub struct Held {
    pub rows: Vec<Row>,
    pub open: Option<usize>,
    pub all: usize,
    pub reading: bool,
}

impl Row {
    pub fn went(&self) -> Option<At> {
        match self.to {
            _ if !matches!(self.now, Now::Done | Now::Had) => None,
            Ok(To::Draft) => Some(At::Draft(self.id.clone())),
            Ok(To::Offer) => Some(At::Offer(self.id.clone())),
            _ => None,
        }
    }

    pub fn contract(&self) -> Option<(crate::house::term::Of, Option<u64>)> {
        let x = self.told.as_ref().filter(|_| matches!(self.now, Now::Done | Now::Had))?;
        let of = crate::house::term::Of::new(x.chain, x.contract.as_deref()?);
        match x.sort {
            Sort::Pack => Some((of, None)),
            Sort::Amendment => Some((of, Some(x.seq))),
            _ => None,
        }
    }

    fn lost(path: &str, s: &Said) -> Row {
        let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
        Row { path: path.to_string(), name, bytes: std::fs::metadata(path).map_or(0, |m| m.len()), told: None, to: Err(No::Stranger), id: String::new(), now: Now::Failed(docs::refused_line(s)) }
    }

    fn read(c: &miknah_cli::home::Ctx, seat: Seat, path: &str) -> Row {
        let name = Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
        let mut row = Row { path: path.to_string(), name, bytes: std::fs::metadata(path).map_or(0, |m| m.len()), told: None, to: Err(No::Stranger), id: String::new(), now: Now::No };
        let d = match came::file(Path::new(path)) {
            Ok((d, _)) => d,
            Err(no) => {
                row.to = Err(as_seen(path, no));
                return row;
            }
        };
        let party = if seat == Seat::Serving { Party::Serving } else { Party::Paying };
        let keys = c.keys().unwrap_or_default();
        row.told = Some(told(&d, party));
        row.to = came::route(&d, &Here { party, keys: &keys });
        if let (Ok(to), Some(p)) = (&row.to, d.payload()) {
            use miknah_store::record::Kind as Paper;
            let (head, kind) = match to {
                To::Draft => ("d-", Paper::Draft),
                _ => ("r-", Paper::OfferReceived),
            };
            row.id = miknah_cli::book::paper_id(head, &p.terms.terms_hash);
            let had = match &d {
                Document::Pack(k) => miknah_cli::book::get(c, Paper::Contract, &miknah_cli::book::contract_record(k.chain_id(), &k.bound.instance)).is_ok(),
                _ => miknah_cli::book::get(c, kind, &row.id).is_ok(),
            };
            row.now = if had { Now::Had } else { Now::Waiting };
        } else if row.to.is_ok() {
            row.now = Now::Waiting;
        }
        row
    }
}

fn told(d: &Document, party: Party) -> Told {
    let who = came::other_side(d, party);
    match d.payload() {
        Some(p) => {
            let t = &p.terms;
            let first = t.claim_types.len();
            Told {
                sort: d.kind(),
                title: miknah_cli::book::title(&p.document),
                who,
                chain: t.chain_id,
                token: t.token.clone(),
                fee: t.fee.to_dec(),
                period: t.period,
                expiry: (d.kind() == Sort::Offer).then_some(t.expiry),
                hash: miknah_galeed::hash::hex_encode(&t.terms_hash),
                annexes: t.annexes.iter().enumerate().map(|(i, a)| (a.name.clone(), p.enclosures.get(first + i).map_or(0, |b| b.len() as u64))).collect(),
                contract: if let Document::Pack(k) = d { Some(k.bound.instance.clone()) } else { None },
                seq: 0,
            }
        }
        None => {
            let (chain, at, seq) = if let Document::Amendment(e) = d { (e.amendment.chain_id, e.amendment.instance.clone(), e.amendment.seq) } else { (0, String::new(), 0) };
            Told { sort: d.kind(), title: String::new(), who, chain, token: String::new(), fee: String::new(), period: 0, expiry: None, hash: String::new(), annexes: Vec::new(), contract: Some(at), seq }
        }
    }
}

fn as_seen(path: &str, no: No) -> No {
    use miknah_link::token::Token as L;
    let No::Refused(Refusal::Link { fault, place: None }) = &no else { return no };
    let named = || std::fs::read(path).is_ok_and(|b| b.windows(7).any(|w| w == b"miknah."));
    if matches!(fault.token, L::Terms(miknah_terms::token::Token::Canon(_))) && !named() { No::Refused(Refusal::NotOurs) } else { no }
}

pub fn no_words(no: &No, party: Seat) -> (String, String) {
    let short = |a: &str| miknah_contracts::table::short(a);
    match no {
        No::Refused(r) => refusal_words(r),
        No::Backup => (t(Key::ImBackup), t(Key::ToastByCommandLine)),
        No::OtherSeat(Sort::Draft, _) => (t(Key::ImIsDraft), t(Key::ImSeatServing)),
        No::OtherSeat(Sort::Offer, _) => (t(Key::ImIsOffer), t(Key::ImSeatPaying)),
        No::OtherSeat(..) => (t(Key::ImOtherSeat), t(if party == Seat::Serving { Key::ImSeatPaying } else { Key::ImSeatServing })),
        No::Names(Sort::Draft, a) => (crate::fill!(Key::ImDraftNames; short(a)), t(Key::ImSwitchFirst)),
        No::Names(_, a) => (crate::fill!(Key::ImOfferNames; short(a)), t(Key::ImSwitchFirst)),
        No::NotParty(_) => (t(Key::ImNotParty), t(Key::ImSwitchFirst)),
        No::ContractLink => (t(Key::HereContractLink), String::new()),
        No::Stranger => (t(Key::ImStranger), t(Key::ImWholeText)),
    }
}

pub fn refusal_words(r: &Refusal) -> (String, String) {
    use miknah_file::refusal::Place;
    use miknah_link::token::Token as L;
    let again = || t(Key::ImAskAgain);
    match r {
        Refusal::Link { fault, place } => match (place, fault.token) {
            (Some(Place::Annex(_, name)), L::LinkEnclosures) => (crate::fill!(Key::ImAnnexGone; name.text()), again()),
            (Some(Place::Annex(_, name)), _) => (crate::fill!(Key::ImAnnexOff; name.text()), again()),
            (Some(Place::Class(i)), _) => (crate::fill!(Key::ImClassOff; (i + 1).to_string()), again()),
            (None, L::LinkSig | L::ReceiptSig) => (t(Key::ImSigBad), again()),
            (None, L::LinkDoc | L::LinkStage) => (t(Key::ImTermsOff), t(Key::ImAskFix)),
            (None, L::LinkMismatch | L::LinkHash | L::LinkTerms | L::PackMismatch | L::PackId | L::PackBind | L::PackInstance | L::BindTerms | L::BindInstance | L::BindDraft) => (t(Key::ImMixed), again()),
            _ => (t(Key::ImBroken), again()),
        },
        Refusal::Amendment(_) => (t(Key::ImTermsOff), t(Key::ImAskFix)),
        Refusal::TooLarge { .. } => (t(Key::ImTooBig), t(Key::ImFewer)),
        Refusal::OtherStandard => (t(Key::ImOtherVersion), t(Key::ImBothUpdate)),
        Refusal::Newer => (t(Key::ImNewer), t(Key::ImUpdate)),
        Refusal::Instead("backup") => (t(Key::ImBackup), t(Key::ToastByCommandLine)),
        Refusal::Instead(_) => (t(Key::ImTravelsAsText), t(Key::ImPasteText)),
        Refusal::ByFile => (t(Key::ImTravelsAsFile), t(Key::ImAskFile)),
        Refusal::NotOurs | Refusal::NotRegular => (t(Key::ImNotOurs), t(Key::ImChooseOurs)),
        _ => (crate::house::refusal::line(crate::lang::lang(), r.token(), &r.detail()), String::new()),
    }
}

impl Shell {
    pub(crate) fn came(&mut self) -> &mut Held {
        &mut self.docs().came
    }

    pub(crate) fn doc_import(&mut self, files: Vec<String>) -> crate::house::act::Said {
        let mut files = files;
        if files.is_empty() {
            return Err("doc-import 少了 file".into());
        }
        if files.len() > came::AT_ONCE {
            docs::note(self, crate::fill!(Key::ImMost; came::AT_ONCE.to_string()), String::new());
            files.truncate(came::AT_ONCE);
        }
        let seat = self.desk.seat();
        let one = files.len() == 1;
        let why = self.write_why(crate::house::shell::Write::Local);
        if let Some(why) = why.filter(|_| one) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        let (Ok(session), Ok(again)) = (self.desk.session.fork(), self.desk.session.fork()) else { return Err(t(Key::PinLockedTitle)) };
        let (data, me, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.pace_now());
        if !one {
            *self.came() = Held { reading: true, ..Held::default() };
            arrive(self, At::Imports);
        }
        let ask = |to: To, path: &str| self.asks(to.verb(), &vec![(to.flag(), path.to_string())]);
        let asks: Vec<(To, miknah_cli::door::Request)> = if one { To::ALL.into_iter().filter(|x| *x != To::Receipt).map(|x| (x, ask(x, &files[0]))).collect() } else { Vec::new() };
        let started = self.house_spawn(Kind::Deal, Site::Page, one, move || {
            let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now);
            let c = match c {
                Ok(c) => c,
                Err(s) => return Landed::Came(me, files.iter().map(|f| Row::lost(f, &s)).collect()),
            };
            let rows: Vec<Row> = files.iter().map(|f| Row::read(&c, seat, f)).collect();
            if !one {
                return Landed::Came(me, rows);
            }
            let row = rows.into_iter().next().expect("one file was given");
            let body = row.to.as_ref().ok().and_then(|to| asks.iter().find(|(x, _)| x == to)).map(|(_, req)| miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session: again }).unwrap_or_default());
            Landed::One(me, Box::new(row), body)
        });
        Ok(if started { "导入" } else { "忙" }.into())
    }

    pub(crate) fn import_run(&mut self) -> crate::house::act::Said {
        if let Some(why) = self.write_why(crate::house::shell::Write::Local) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        let todo: Vec<(usize, To, String)> = self.came().rows.iter().enumerate().filter(|(_, r)| r.now == Now::Waiting).filter_map(|(i, r)| Some((i, *r.to.as_ref().ok()?, r.path.clone()))).collect();
        if todo.is_empty() {
            return Ok("没有要导入的".into());
        }
        self.came().all = todo.len();
        let mut asked = Vec::new();
        for (i, to, path) in todo {
            let session = self.desk.session.fork().map_err(|_| t(Key::PinLockedTitle))?;
            asked.push((i, self.asks(to.verb(), &vec![(to.flag(), path)]), session));
        }
        let me = self.desk.addr.clone();
        let started = self.house_spawn(Kind::Deal, Site::Page, true, move || {
            let got = asked.into_iter().map(|(i, req, session)| {
                let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
                miknah_cli::stop::one_done();
                (i, answer(&body))
            });
            Landed::Ran(me, got.collect())
        });
        Ok(if started { "导入" } else { "忙" }.into())
    }

    fn release_in(&mut self, r: miknah_link::action::Release, said: &str) -> crate::house::act::Said {
        let own = r.by == if self.desk.seat() == Seat::Serving { Party::Serving } else { Party::Paying };
        if own {
            self.desk.held.said = Some(Said::bad("E_TEXT_OWN", ""));
            return Err(crate::house::refusal::line(crate::lang::lang(), "E_TEXT_OWN", ""));
        }
        self.desk.held.done += 1;
        let of = crate::house::term::Of::new(r.chain_id, &r.instance);
        self.contract_page_of(crate::house::term::At::Contract(of.clone()));
        self.text_kept(&of, said.trim(), miknah_cli::settles::release_received);
        self.term_sheet(crate::house::term::Sheet::Release { of, theirs: Some(said.trim().to_string()) });
        Ok("放行".into())
    }

    fn settle_in(&mut self, x: miknah_link::action::Settle, said: &str) -> crate::house::act::Said {
        if x.by == crate::house::deals::party(self.desk.seat()) {
            self.desk.held.said = Some(Said::bad("E_TEXT_OWN", ""));
            return Err(crate::house::refusal::line(crate::lang::lang(), "E_TEXT_OWN", ""));
        }
        self.desk.held.done += 1;
        let of = crate::house::term::Of::new(x.chain_id, &x.instance);
        self.contract_page_of(crate::house::term::At::Contract(of.clone()));
        self.term_sheet(crate::house::term::Sheet::Accept { of, text: said.trim().to_string() });
        Ok("和解".into())
    }

    pub(crate) fn settle_kept(&mut self, of: &crate::house::term::Of, text: &str) {
        self.text_kept(of, text, |c, text| miknah_cli::settles::received(c, text).map(|_| ()));
    }

    fn text_kept(&mut self, of: &crate::house::term::Of, text: &str, keep: impl FnOnce(&miknah_cli::home::Ctx, &str) -> miknah_cli::fault::R<()>) {
        if self.term().settled_in.as_deref() == Some(text) || self.write_why(crate::house::shell::Write::Local).is_some() {
            return;
        }
        let Ok(session) = self.desk.session.fork() else { return };
        self.term().settled_in = Some(text.to_string());
        let kept = crate::house::refresh::ctx_of(session, &self.desk.data, &self.desk.addr, self.desk.seat(), self.desk.pace_now()).and_then(|c| keep(&c, text).map_err(|f| Said::bad(f.token(), f.detail())));
        match kept {
            Ok(_) => drop(self.term_look(of)),
            Err(s) => self.desk.sh.toast(Toast::refused(&s)),
        }
    }

    pub(crate) fn text_in(&mut self, said: &str) -> crate::house::act::Said {
        match came::text(said) {
            Ok(Came::Release(r)) => self.release_in(r, said),
            Ok(Came::Settle(x)) => self.settle_in(x, said),
            Ok(Came::Receipt(r)) => {
                if self.spent_receipt(&r)? {
                    return Ok("回执".into());
                }
                if self.desk.seat() == Seat::Paying {
                    self.desk.held.said = Some(Said::bad("E_RECEIPT_NO_OFFER", ""));
                    return Err(t(Key::ImStranger));
                }
                self.deal(Act::with(Step::TextIn, &[]), "receipt-paste", vec![("receipt", said.trim().to_string())], Some(docs::SHEET_RECEIPT), None)
            }
            Err(No::ContractLink) => {
                self.desk.held.done += 1;
                self.contract_link(said)
            }
            Err(no) => {
                let torn = matches!(&no, No::Refused(r) if !matches!(r, Refusal::Newer | Refusal::ByFile | Refusal::OtherStandard));
                let (head, next) = no_words(if torn { &No::Stranger } else { &no }, self.desk.seat());
                self.desk.held.said = Some(Said::bad("", if next.is_empty() { head.clone() } else { format!("{head} \u{b7} {next}") }));
                Err(head)
            }
        }
    }

    fn spent_receipt(&mut self, r: &miknah_link::receipt::Receipt) -> Result<bool, String> {
        let session = self.desk.session.fork().map_err(|_| t(Key::PinLockedTitle))?;
        let (data, me, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.pace_now());
        let c = crate::house::refresh::ctx_of(session, &data, &me, self.desk.seat(), now).map_err(|s| s.detail)?;
        let kept = miknah_cli::book::all_kept(&c).unwrap_or_default();
        let held = kept.iter().find(|k| k.pack.as_ref().is_some_and(|p| p.receipt.terms_hash == r.terms_hash && p.receipt.pick == r.pick && p.receipt.paying_key.eq_ignore_ascii_case(&r.paying_key)));
        let Some(k) = held else { return Ok(false) };
        self.desk.held.done += 1;
        let title = miknah_cli::contracts::title_of(k);
        self.docs().sheet = Some(Sheet::RcptView { instance: k.instance.clone(), chain: k.chain, paying: r.paying_key.clone(), title });
        Ok(true)
    }
}

pub(crate) fn listed(sh: &mut Shell, me: &str, rows: Vec<Row>) {
    if docs::mine(sh, me) {
        *sh.came() = Held { rows, ..Held::default() };
    }
}

pub(crate) fn ran(sh: &mut Shell, me: &str, got: Vec<(usize, Result<In, Said>)>) {
    if !docs::mine(sh, me) {
        return;
    }
    let (mut done, mut over) = (0, None);
    let me_as = crate::house::deals::party(sh.desk.seat());
    for (i, r) in got {
        let Some(row) = sh.came().rows.get_mut(i) else { continue };
        row.now = match r {
            Ok(v) => {
                over = over.or_else(|| crate::house::term::replaced_in(&v, me_as));
                done += 1;
                Now::Done
            }
            Err(s) => Now::Failed(docs::refused_line(&s)),
        };
    }
    docs::note(sh, crate::fill!(Key::ImDoneN; done.to_string()), over.unwrap_or_default());
    sh.papers_read();
}

pub(crate) fn one_in(sh: &mut Shell, me: &str, row: Row, body: Option<String>) {
    if !docs::mine(sh, me) {
        return;
    }
    let seat = sh.desk.seat();
    let to = match &row.to {
        Ok(to) => *to,
        Err(No::Refused(r)) => {
            sh.docs().sheet = Some(Sheet::ImportBad { name: row.name.clone(), bytes: row.bytes, refused: r.clone() });
            return;
        }
        Err(no) => {
            let (why, next) = no_words(no, seat);
            sh.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::fill!(Key::ImCannot; row.name), next: format!("{why} \u{b7} {next}"), detail: None });
            return;
        }
    };
    let got = match answer(&body.unwrap_or_default()) {
        Ok(v) => v,
        Err(s) => {
            sh.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::fill!(Key::ImCannot; row.name), next: docs::refused_line(&s), detail: Some(format!("{} \u{b7} {}", s.name, s.detail)) });
            return;
        }
    };
    let had = row.now == Now::Had;
    let title = row.told.as_ref().map(|x| x.title.clone()).unwrap_or_default();
    let head = match (to, had) {
        (To::Draft, false) => t(Key::ImGotDraft),
        (To::Draft, true) => t(Key::ImHadDraft),
        (To::Offer, false) => t(Key::ImGotOffer),
        (To::Offer, true) => t(Key::ImHadOffer),
        (To::Contract, false) => crate::fill!(Key::ImGotContract; title),
        (To::Contract, true) => t(Key::ImHadContract),
        _ => crate::fill!(Key::ImGotAmend; number(&got, "seq").to_string()),
    };
    docs::note(sh, head, crate::house::term::replaced_in(&got, crate::house::deals::party(seat)).unwrap_or_default());
    sh.papers().seg = if matches!(to, To::Draft | To::Offer) { 2 } else { sh.papers().seg };
    match to {
        To::Draft => arrive(sh, At::Draft(text(&got, "id"))),
        To::Offer => arrive(sh, At::Offer(text(&got, "id"))),
        To::Amendment => {
            let k = crate::house::term::Of::new(number(&got, "chainId"), &text(&got, "instance"));
            sh.contracts_read();
            sh.contract_page_of(crate::house::term::At::Amend(k, number(&got, "seq")));
        }
        To::Contract => {
            let k = crate::house::term::Of::new(number(&got, "chainId"), &text(&got, "instance"));
            sh.contracts_read();
            sh.contract_open(k, crate::house::term::Tab::Overview);
        }
        _ => {}
    }
    sh.papers_read();
}

fn arrive(sh: &mut Shell, at: At) {
    land(sh);
    sh.doc_go(at);
}

fn land(sh: &mut Shell) {
    sh.desk.goto = Some(Some(crate::house::parts::Page::Papers));
    let _ = crate::house::act::apply(sh, Act::with(Step::Page, &[("to", crate::house::seam::PAGE_PAPERS)]));
    sh.term_back(true);
}
