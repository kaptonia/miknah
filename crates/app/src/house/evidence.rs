use miknah_cli::evidence::{Past, Survey};
use miknah_literals::json::In;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::docs::{self, plan_key, Args, Sheet};
use crate::house::i18n::{t, Key};
use crate::house::landed::Landed;
use crate::house::papers::{rows, text};
use crate::house::parts::Said;
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Default)]
pub struct Held {
    pub asked: crate::house::docs::Asked,
    pub survey: Option<(String, Result<Box<Survey>, Said>)>,
    pub past: Option<(String, Result<Box<Past>, Said>)>,
    pub kits: Option<Result<Vec<miknah_zikaron::index::Kit>, Said>>,
}

impl Shell {
    pub(crate) fn survey(&mut self, args: &Args) -> bool {
        let key = plan_key("commit", args);
        if !self.docs().evidence.asked.wants(&key) {
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (req, me, k) = (self.asks("commit", args), self.desk.addr.clone(), key.clone());
        let started = self.house_spawn(Kind::Plan, Site::Page, false, move || {
            let got = miknah_cli::deskwire::looked(&req, miknah_cli::deskwire::Lent { session }, miknah_cli::evidence::survey);
            Landed::Survey(me, k, got.map(Box::new).map_err(|f| Said::bad(f.token(), f.detail())))
        });
        if started {
            self.docs().evidence.asked.sent(&key);
        }
        started
    }

    pub(crate) fn past(&mut self, chain: u64, contract: &str, manifest: &str) -> bool {
        let args: Args = vec![("chain", chain.to_string()), ("contract", contract.to_string()), ("manifest", manifest.to_string())];
        let key = plan_key("past", &args);
        if !self.docs().evidence.asked.wants(&key) {
            return false;
        }
        let Ok(session) = self.desk.session.fork() else { return false };
        let (req, me, k) = (self.asks("commit", &args), self.desk.addr.clone(), key.clone());
        let started = self.house_spawn(Kind::Plan, Site::Page, false, move || {
            let got = miknah_cli::deskwire::looked(&req, miknah_cli::deskwire::Lent { session }, miknah_cli::evidence::past);
            Landed::Past(me, k, got.map(Box::new).map_err(|f| Said::bad(f.token(), f.detail())))
        });
        if started {
            self.docs().evidence.asked.sent(&key);
        }
        started
    }

    pub(crate) fn evidence_open(&mut self, a: &Act) -> crate::house::act::Said {
        let (chain, contract) = (a.arg("chain")?, a.arg("contract")?.to_ascii_lowercase());
        let chain: u64 = chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?;
        let manifest = a.opt("manifest").unwrap_or_default().to_string();
        let sheet = match a.arg("form")?.as_str() {
            "commit" => Sheet::Commit { chain, contract, only: false, claim: a.opt("claim").and_then(|n| n.parse::<usize>().ok()).and_then(|n| n.checked_sub(1)) },
            "dossier" => Sheet::Commit { chain, contract, only: true, claim: None },
            "one" => Sheet::EvOpen { chain, contract, manifest },
            "delivery" => Sheet::Delivery { chain, contract, manifest },
            "seal" => Sheet::Seal { chain, contract, manifest },
            "paste" => Sheet::PasteText { text: String::new() },
            other => return Err(format!("没有这一种:{other}")),
        };
        self.docs().evidence.asked.clear();
        self.docs().sheet = Some(sheet);
        Ok("证据".into())
    }
}

fn landed(sh: &mut Shell, key: &str, lost: Option<&Said>) {
    let asked = &mut sh.docs().evidence.asked;
    if asked.key() == key {
        asked.came(lost.is_some_and(Said::unread));
    }
}

pub(crate) fn surveyed(sh: &mut Shell, me: &str, key: &str, got: Result<Box<Survey>, Said>) {
    if docs::mine(sh, me) {
        landed(sh, key, got.as_ref().err());
        sh.docs().evidence.survey = Some((key.to_string(), got));
    }
}

pub(crate) fn past_in(sh: &mut Shell, me: &str, key: &str, got: Result<Box<Past>, Said>) {
    if docs::mine(sh, me) {
        landed(sh, key, got.as_ref().err());
        sh.docs().evidence.past = Some((key.to_string(), got));
    }
}

pub(crate) fn sent_in(sh: &mut Shell, a: &Act, got: Option<&In>, refused: Option<Said>) {
    sh.docs().evidence.asked.clear();
    if let Some(s) = refused {
        if s.name == miknah_cli::stop::E_SEND_STOPPED {
            sh.stopped_said(&s);
        } else {
            sh.desk.held.said = Some(s);
        }
        return;
    }
    let Some(v) = got else { return };
    sh.desk.held.done += 1;
    if a.step == Step::EvidenceSeal {
        docs::note(sh, t(Key::DvExported), crate::fill!(Key::SlDoneAt; rows(v, "files").len().to_string(), text(v, "dir")));
        return;
    }
    docs::note(sh, t(Key::CmSent), String::new());
    let (chain, contract, manifest) = (a.opt("chain").and_then(|c| c.parse().ok()).unwrap_or_default(), a.opt("contract").unwrap_or_default().to_string(), text(v, "manifest"));
    sh.docs().sheet = Some(Sheet::Delivery { chain, contract, manifest });
}
