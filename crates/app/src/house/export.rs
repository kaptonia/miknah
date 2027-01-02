use miknah_literals::json::{read, In, Out};

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{mine, note, Args};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{rows, text};
use crate::house::parts::{Page, Said, Tone};
use crate::house::shell::{Toast, Write};
use crate::house::term::Of;
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET: &str = "export-place";
pub const SHEET_DOCS: &str = "docs-out";
pub const SHEET_COMPLAIN: &str = "complain";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Dossier,
    Statement,
}

impl Tab {
    pub const fn name(self) -> &'static str {
        match self {
            Tab::Dossier => "dossier",
            Tab::Statement => "statement",
        }
    }

    pub fn of(s: &str) -> Option<Tab> {
        [Tab::Dossier, Tab::Statement].into_iter().find(|t| t.name() == s)
    }
}

pub type Drawn = std::sync::Arc<miknah_cli::export::Drawn>;

#[derive(Clone, Debug)]
pub struct Done {
    pub tab: Tab,
    pub of: Of,
    pub dir: String,
    pub got: Result<In, Box<(Said, In)>>,
    pub drawn: Option<Drawn>,
}

#[derive(Clone, Debug, Default)]
pub struct Held {
    pub me: String,
    pub tab: Tab,
    pub sel: Option<Of>,
    pub done: Vec<Done>,
    pub written: Option<(String, String)>,
}

impl Held {
    pub fn result(&self) -> Option<&Done> {
        let sel = self.sel.as_ref()?;
        self.done.iter().find(|d| d.tab == self.tab && d.of == *sel)
    }
}

pub fn drawn_of(rows: &miknah_cli::export::Drawn) -> bool {
    rows.iter().any(|p| !p.is_empty())
}

pub fn item_said(x: &In) -> String {
    let n = match x.get("row") {
        Some(In::Int(n)) => *n,
        _ => 0,
    };
    let numbered = |k: Key, n: i64| crate::fill!(k; n.to_string());
    match text(x, "item").as_str() {
        "code" => t(Key::ExICode),
        "row.tx" => numbered(Key::ExIRow, n + 1),
        "row.timestamp" => numbered(Key::ExIRowTime, n + 1),
        "row.kind" => numbered(Key::ExIRowKind, n + 1),
        "consent.offer" => t(Key::ExIOffer),
        "consent.contract" => t(Key::ExIContract),
        "amendment.registered" => numbered(Key::ExILink, n),
        "amendment.keys" => numbered(Key::ExILinkKeys, n),
        "amendment.consent" => numbered(if text(x, "side") == "paying" { Key::ExILinkPaying } else { Key::ExILinkServing }, n),
        "amendment.open" => t(Key::ExIOpen),
        "claim.filed" => numbered(Key::ExIClaim, n),
        "claim.outcome" => numbered(Key::ExIOutcome, n),
        "seat.seated" => numbered(Key::ExISeat, n),
        "seat.pick" => numbered(Key::ExISeatPick, n),
        "seat.claim" => numbered(Key::ExISeatClaim, n),
        "entry.anchored" => numbered(Key::ExIEntry, n),
        "entry.judge" => numbered(Key::ExIEntryJudge, n),
        "entry.amanah" => numbered(Key::ExIEntryWord, n),
        "terminal" => t(Key::DxEnd),
        "complete" => t(Key::ExIWhole),
        "init" => t(Key::ExIInit),
        other => other.to_string(),
    }
}

pub fn step_said(n: i64) -> Key {
    match n {
        1 => Key::EvIndex,
        2 => Key::ExStep2,
        3 => Key::NavOffers,
        4 => Key::ExStep4,
        5 => Key::ExStep5,
        6 => Key::ExStep6,
        7 => Key::ExStep7,
        8 => Key::ExStep8,
        9 => Key::CardClaim,
        10 => Key::ExStep10,
        11 => Key::ExStep11,
        _ => Key::CdRuling,
    }
}

impl Shell {
    pub(crate) fn exports(&mut self) -> &mut Held {
        if self.desk.held.export.me != self.desk.addr {
            self.desk.held.export = Held { me: self.desk.addr.clone(), ..Held::default() };
        }
        &mut self.desk.held.export
    }

    pub(crate) fn export_dir(&self) -> String {
        let kept = miknah_vault::store::read_global(&self.desk.data).map(|g| g.export_dir).unwrap_or_default();
        if !kept.is_empty() {
            return kept;
        }
        crate::house::company::downloads().unwrap_or_default()
    }

    pub(crate) fn export_of(&mut self, of: Of) {
        self.exports().sel = Some(of);
        self.desk.goto = Some(Some(Page::Export));
        self.go_page_now(Some(Page::Export));
        if self.deals().table.is_none() {
            self.contracts_read();
        }
    }

    pub(crate) fn export_run(&mut self, dir: String) -> crate::house::act::Said {
        let h = self.exports();
        let tab = h.tab;
        let of = h.sel.clone().ok_or_else(|| t(Key::ExNoPick))?;
        if let Some(why) = self.write_why(Write::Local) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        if dir != self.export_dir() {
            let d = dir.clone();
            crate::house::write_global(move |g| g.export_dir = d).map_err(|f| f.human().to_string())?;
        }
        let mut args: Args = of.args();
        args.extend([("tab", tab.name().to_string()), ("out", dir.clone())]);
        let req = self.asks("export", &args);
        let me = self.desk.addr.clone();
        let session = self.desk.session.fork().map_err(|_| t(Key::PinLockedTitle))?;
        self.exports().done.retain(|d| !(d.tab == tab && d.of == of));
        self.desk.held.said = None;
        let started = self.house_spawn(Kind::Export, Site::Sheet(SHEET), true, move || {
            let lent = miknah_cli::deskwire::Lent { session };
            let (body, drawn) = if tab == Tab::Dossier {
                match miknah_cli::deskwire::looked(&req, lent, miknah_cli::export::dossier_made) {
                    Ok((out, drawn)) => (miknah_cli::deskwire::written(&out), Some(std::sync::Arc::new(drawn)).filter(|d| drawn_of(d))),
                    Err(f) => (miknah_cli::deskwire::written(&miknah_cli::answer::refuse(&f)), None),
                }
            } else {
                (miknah_cli::deskwire::run_for_desktop(&req, lent).unwrap_or_default(), None)
            };
            Landed::Exported(me, Done { tab, of, dir, got: Ok(In::Null), drawn }, body)
        });
        Ok(if started { "导出" } else { "忙" }.to_string())
    }
}

pub(crate) fn landed(sh: &mut Shell, me: &str, mut done: Done, body: &str) {
    if !mine(sh, me) {
        return;
    }
    let v = read(body.as_bytes()).unwrap_or(In::Null);
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    if refused.is_none() {
        note(sh, t(if done.tab == Tab::Dossier { Key::ExDossierSaid } else { Key::ExDoneSheet }), done.dir.clone());
    }
    done.got = refused.map_or(Ok(v.clone()), |s| Err(Box::new((s, v))));
    sh.desk.held.done += 1;
    let h = sh.exports();
    h.done.retain(|d| !(d.tab == done.tab && d.of == done.of));
    h.done.push(done);
}

pub fn pieces(v: &In) -> Vec<(String, String)> {
    rows(v, "files").iter().map(|f| (text(f, "what"), text(f, "file"))).collect()
}

pub(crate) fn wrote(sh: &mut Shell, a: &Act, v: &In) {
    match a.step {
        Step::DocsSave => {
            sh.desk.held.done += 1;
            let n = rows(v, "files").len();
            note(sh, crate::fill!(Key::ExDocsDone; n.to_string()), crate::fill!(Key::ExDocsMatch; a.opt("out").unwrap_or_default().to_string()));
        }
        _ => sh.exports().written = Some((text(v, "guild"), text(v, "file"))),
    }
}

pub fn rows_of(h: &Held) -> Vec<(&'static str, Out)> {
    let s = |x: &str| Out::S(x.to_string());
    let Some(d) = h.result() else { return Vec::new() };
    let said = match &d.got {
        Ok(v) => Out::O(vec![("files", Out::A(pieces(v).iter().map(|(_, at)| s(at)).collect())), ("ok", Out::B(true))]),
        Err(e) => Out::O(vec![("name", s(&e.0.name)), ("ok", Out::B(false))]),
    };
    vec![("export", Out::O(vec![("result", said), ("tab", s(d.tab.name()))]))]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_thing_checked_is_said_in_words_of_its_own() {
        miknah_vault::testing::fresh();
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            crate::lang::set(lang);
            let mut all: Vec<String> = miknah_recheck::report::Name::ALL.iter().map(|n| item_said(&read(format!(r#"{{"item":"{}","row":3}}"#, n.word()).as_bytes()).expect("json"))).collect();
            assert!(all.iter().all(|w| !w.contains('.') && !w.contains('{')), "victim: one told that “amendment.keys” differs: {all:?}");
            all.sort_unstable();
            let n = all.len();
            all.dedup();
            assert_eq!(all.len(), n);
        }
        crate::lang::set(crate::lang::Lang::Zh);
        assert_eq!(item_said(&read(br#"{"item":"row.kind","row":0}"#).expect("json")), "第 1 笔交易的种类");
    }

    #[test]
    fn each_contract_and_each_kind_keeps_its_own_result() {
        let of = |n: u8| Of::new(1, &format!("0x{n:040x}"));
        let done = |tab, n| Done { tab, of: of(n), dir: String::new(), got: Ok(In::Null), drawn: None };
        let h = Held { sel: Some(of(1)), done: vec![done(Tab::Statement, 1), done(Tab::Dossier, 2)], ..Held::default() };
        assert!(h.result().is_none(), "victim: one shown another contract's result under the one he chose");
        assert!(Held { tab: Tab::Statement, ..h }.result().is_some());
    }
}
