use miknah_cli::funds::Glance;
use miknah_fundset::ways::{self, Ways};
use miknah_literals::json::{read, In};
use miknah_vault::chains as cs;

use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::i18n::{self, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Said, Tone};
use crate::house::queue::Asked;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Debug)]
pub struct Ours {
    pub me: String,
    pub ways: Result<Ways, Said>,
    pub zk_link: bool,
    pub zk_dir: String,
    pub company: crate::house::company::Mode,
}

impl Ours {
    fn read(data: &str, seat: Seat, me: &str) -> Ours {
        let held = miknah_vault::store::read_identity(data, me).unwrap_or_default();
        let ways = ways::read(data, seat.store(), me).map_err(|f| Said::bad(f.name(), f.detail()));
        Ours { me: me.to_string(), ways, zk_link: held.zikaron_on(), company: crate::house::company::Mode::read(&held), zk_dir: held.zikaron_dir }
    }
}

#[derive(Clone, Debug)]
pub struct Fund {
    pub chain: u64,
    pub got: Result<Glance, Said>,
}

#[derive(Clone, Debug)]
pub struct Allow {
    pub chain: u64,
    pub token: String,
    pub seen: Option<Result<In, Said>>,
    pub fee: Option<String>,
    pub calls: Option<(String, Result<Vec<Call>, Said>)>,
    pub asked: crate::house::docs::Asked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub to: String,
    pub data: String,
    pub uri: String,
    pub binds: bool,
}

const APPROVE_GAS: u64 = 60_000;

fn fee_on(net: &miknah_chain::Net, me: &str, gas: u64) -> Option<u128> {
    let more = miknah_standard::order::addr_of("发送者", me).map_or(0, |from| miknah_chain::send::new_state(net, &from));
    Some(miknah_chain::send::suggested_fees(net).ok()?.at_gas(gas.saturating_add(more)))
}

fn calls_in(v: &In, binds: bool) -> Vec<Call> {
    let text = |x: &In, k: &str| x.get(k).and_then(In::as_str).unwrap_or_default().to_string();
    let one = |c: &In, uri: &str| Call { to: text(c, "to"), data: text(c, "data"), uri: uri.to_string(), binds };
    match (v.get("call"), v.get("qr")) {
        (Some(In::Arr(calls)), Some(In::Arr(qrs))) => calls.iter().zip(qrs).map(|(c, q)| one(c, q.as_str().unwrap_or_default())).collect(),
        (Some(c), Some(q)) => vec![one(c, q.as_str().unwrap_or_default())],
        _ => Vec::new(),
    }
}

#[derive(Clone, Debug)]
pub struct Checked {
    pub cells: Vec<String>,
    pub body: Result<In, Said>,
    pub rows: Option<In>,
}

#[derive(Clone, Default)]
pub struct Held {
    pub ours: Option<Ours>,
    pub funds: Option<Vec<Fund>>,
    pub funds_due: bool,
    pub allow: Option<Allow>,
    pub zikaron: Option<Result<In, Said>>,
    pub chains: Option<Vec<(u64, Result<(), cs::Kept>)>>,
    pub checked: Option<Checked>,
    pub said: Option<Said>,
    pub done: u64,
    pub others: Option<bool>,
    pub cands: crate::house::cands::Held,
    pub papers: crate::house::papers::Held,
    pub docs: crate::house::docs::Held,
    pub term: crate::house::term::Held,
    pub deals: crate::house::deals::Held,
    pub book: Option<crate::house::addrbook::Book>,
    pub leaves: crate::house::leaves::Held,
    pub post: crate::house::post::Held,
    pub keys: crate::house::keys::Held,
    pub purse: crate::house::purse::Held,
    pub company: crate::house::company::Held,
    pub export: crate::house::export::Held,
    pub home: crate::house::home::Held,
}

pub fn args_of(cells: &[String]) -> Vec<(&'static str, String)> {
    let at = |i: usize| cells.get(i).map(|c| c.trim().to_string()).unwrap_or_default();
    let known = at(cs::CELL_CHAIN).parse::<u64>().ok().and_then(miknah_literals::constants::network_of).is_some();
    let wallet = cells.len() == cs::WALLET_CELLS;
    let mut out = vec![("chain", at(cs::CELL_CHAIN)), ("nodes", at(cs::CELL_NODES))];
    if !known {
        out.push(("label", at(cs::CELL_NAME)));
        if wallet {
            out.extend([("chain-kind", miknah_cli::deskops::chain::WALLET.to_string()), ("coins", at(cs::CELL_COINS))]);
        } else {
            out.extend([("from-block", at(cs::CELL_FROM)), ("token", at(cs::CELL_TOKEN))]);
        }
    }
    out.retain(|(_, v)| !v.is_empty());
    out
}

pub fn others_on(data: &str) -> bool {
    miknah_vault::store::read_global(data).is_ok_and(|g| !g.others_off)
}

pub fn verb_of(step: Step) -> Option<&'static str> {
    Some(match step {
        Step::FundSet => "fund-set",
        Step::PayoutSet => "payout-set",
        Step::FundAllow => "fund-allow",
        Step::TokenAdd => "settings-token-add",
        Step::TokenRemove => "settings-token-remove",
        Step::TokenDecimals => "settings-token-decimals",
        Step::CoMode => "settings-company",
        Step::CoTime => "settings-time-check",
        Step::ZkLink => "settings-zikaron-link",
        Step::ZkDir => "settings-zikaron",
        Step::ZkRead => "zikaron-status",
        Step::ChainsRead => "chain-list",
        Step::SetChainHome => "chain-home",
        Step::ChainRemove => "chain-remove",
        Step::CandAdd => "candidate-add",
        Step::CandRename => "candidate-rename",
        Step::CandRemove => "candidate-remove",
        Step::NoteHandle => "note-handle",
        _ => return None,
    })
}

const fn reads(step: Step) -> bool {
    matches!(step, Step::ZkRead | Step::ChainsRead)
}

const fn kind_of(step: Step) -> Kind {
    match step {
        Step::FundAllow => Kind::QueueAct,
        Step::ZkRead | Step::ChainsRead => Kind::Funds,
        Step::ChainRemove | Step::CoMode => Kind::ChainCheck,
        _ => Kind::Settings,
    }
}

pub const SHEET: &str = "own-card";

pub fn contract_word(name: &str) -> Option<String> {
    let at = miknah_standard::present::five().into_iter().find(|p| p.name == name)?.address;
    let i = cs::fixed().iter().position(|a| a.eq_ignore_ascii_case(at))?;
    Some(i18n::t(crate::action::chain::LABELS[i]))
}

const LAID: [&str; 5] = ["verifier", "panelBook", "term", "bench", "standard"];

impl Checked {
    fn rows_at(&self, k: &str) -> Option<&In> {
        self.rows.as_ref().and_then(|v| v.get(k))
    }

    pub fn stands(&self, cells: &[String]) -> bool {
        let n = cs::CELLS.min(cells.len());
        self.cells.len() >= n && self.cells[..n] == cells[..n]
    }

    pub fn lacks(&self) -> Option<Vec<Option<String>>> {
        use miknah_cli::deskops::chain::{Lack, CONTRACT_WORDS, TOKEN_WORD};
        let rows = self.rows_at("contracts")?.as_arr().filter(|r| !r.is_empty())?;
        let said = |word: &str, l: Lack| {
            i18n::t(match l {
                Lack::NoCode => Key::CheckNoContract,
                Lack::NotPinned => Key::ChainOtherCode,
                Lack::NotToken => Key::ChainNotToken,
                Lack::NoDecimals => Key::ChainNoDecimals,
                Lack::Down if word == TOKEN_WORD => Key::ChainNoDecimals,
                Lack::Down => Key::SyncNextTransport,
            })
        };
        let of = |word: &str| {
            let r = rows.iter().find(|r| r.get("contract").and_then(In::as_str) == Some(word))?;
            Some(said(word, Lack::of_word(r.get("lack")?.as_str()?)?))
        };
        Some(CONTRACT_WORDS.iter().copied().chain([TOKEN_WORD]).map(of).collect())
    }

    pub fn deployable(&self) -> bool {
        let rows = self.rows_at("contracts").and_then(In::as_arr).unwrap_or(&[]);
        let text = |r: &In, k: &str| r.get(k).and_then(In::as_str).unwrap_or_default().to_string();
        let lacking: Vec<&In> = rows.iter().filter(|r| r.get("ok") != Some(&In::Bool(true))).collect();
        !lacking.is_empty() && lacking.iter().all(|r| text(r, "lack") == "no-code" && LAID.contains(&text(r, "contract").as_str()))
    }

    pub fn most(&self) -> Option<String> {
        self.rows_at("most").and_then(In::as_str).map(str::to_string)
    }

    pub fn gas_fits(&self) -> Option<bool> {
        self.rows_at("txGasCap").filter(|g| matches!(g, In::Int(_)))?;
        Some(!self.body.as_ref().is_err_and(|s| s.name == miknah_cli::deskops::chain::E_CHAIN_GAS_CAP))
    }

    pub fn wallet(&self) -> Option<miknah_cli::deskops::chain::WalletCheck> {
        self.rows_at("wallet").and_then(miknah_cli::deskops::chain::WalletCheck::read)
    }

    pub fn told(&self) -> Option<String> {
        use miknah_standard::present::Unfound as U;
        let s = self.body.as_ref().err()?;
        match s.name.as_str() {
            miknah_cli::deskops::chain::E_CONTRACT_CHECK => None,
            miknah_cli::deskops::chain::E_CHAIN_START_UNFOUND => {
                let cause = self.rows_at("cause").and_then(In::as_str).and_then(U::of_token);
                Some(match cause {
                    Some(U::Head) => i18n::t(Key::ChainStartHead),
                    Some(U::NoCode) => i18n::t(Key::ChainStartNoCode),
                    Some(U::OtherCode) => i18n::t(Key::ChainStartOther),
                    Some(U::OneNode) => i18n::t(Key::ChainStartOne),
                    Some(U::Disagree(b)) => crate::fill!(Key::ChainStartDisagree; b.to_string()),
                    Some(U::NoHistory(b)) => crate::fill!(Key::ChainStartNoHistory; b.to_string()),
                    None => crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail),
                })
            }
            _ => Some(worded(s)),
        }
    }
}

impl Shell {
    pub(crate) fn chain_deploy(&mut self, cells: Vec<String>) -> bool {
        let mut args = args_of(&cells);
        args.extend([("deploy", "true".to_string()), ("send", "true".to_string())]);
        let req = self.asks("chain-add", &args);
        let Ok(session) = self.desk.session.fork() else { return false };
        self.house_spawn(Kind::ChainCheck, Site::Sheet(SHEET), true, move || {
            Landed::Chain(crate::action::chain::Then::Add, cells, miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default())
        })
    }

    pub(crate) fn ours(&mut self) -> Option<Ours> {
        let me = self.desk.addr.clone();
        if me.is_empty() || !self.unlocked() {
            return None;
        }
        if self.desk.held.ours.as_ref().is_none_or(|o| o.me != me) {
            self.desk.held.ours = Some(Ours::read(&self.desk.data, self.desk.seat(), &me));
        }
        self.desk.held.ours.clone()
    }

    pub(crate) fn asks(&self, verb: &str, args: &[(&'static str, String)]) -> miknah_cli::door::Request {
        let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        Asked { data: &self.desk.data, seat: self.desk.seat(), me: &self.desk.addr, now: self.desk.pace_now() }.request(verb, &given)
    }

    pub(crate) fn own_step(&mut self, step: Step, args: Vec<(&'static str, String)>) -> crate::house::act::Said {
        let verb = verb_of(step).ok_or_else(|| step.name().to_string())?;
        let writes = !reads(step);
        let chain = args.iter().find(|(k, _)| *k == "chain").and_then(|(_, v)| v.parse::<u64>().ok());
        let site = if step == Step::FundAllow { crate::house::shell::Write::Chain(chain.unwrap_or_default()) } else { crate::house::shell::Write::Local };
        if let Some(why) = self.write_why(site).filter(|_| writes) {
            self.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
            return Err(why);
        }
        if step == Step::FundAllow && self.acts_for(chain) {
            let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
            return self.propose(crate::house::act::Act::with(step, &given), verb, args, Some(SHEET), chain, false);
        }
        let session = self.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
        let req = self.asks(verb, &args);
        self.desk.held.said = None;
        let started = self.house_spawn(kind_of(step), if writes { Site::Sheet(SHEET) } else { Site::Page }, writes, move || {
            Landed::Own(step, args, miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default())
        });
        Ok(if started { step.name() } else { "忙" }.to_string())
    }

    pub(crate) fn fund_open(&mut self, chain: u64, token: &str) -> bool {
        self.desk.held.allow = Some(Allow { chain, token: token.to_string(), seen: None, fee: None, calls: None, asked: Default::default() });
        self.desk.held.said = None;
        self.fund_look(chain, token)
    }

    pub(crate) fn fund_look_again(&mut self) {
        if let Some(a) = self.desk.held.allow.clone().filter(|a| a.asked.key() == a.token && a.asked.wants(&a.token)) {
            self.fund_look(a.chain, &a.token);
        }
    }

    fn fund_look(&mut self, chain: u64, token: &str) -> bool {
        let (Ok(session), Ok(again)) = (self.desk.session.fork(), self.desk.session.fork()) else { return false };
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let args = vec![("chain", chain.to_string()), ("token", token.to_string())];
        let req = self.asks("fund-show", &args);
        let (token, key) = (token.to_string(), token.to_string());
        let started = self.house_spawn(Kind::Funds, Site::Page, false, move || {
            let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
            let fee = crate::house::refresh::ctx_of(again, &data, &me, seat, now).ok().and_then(|c| c.net(chain).ok()).and_then(|n| fee_on(&n, &me, APPROVE_GAS)).map(|w| w.to_string());
            Landed::Allow(chain, token, body, fee)
        });
        if let Some(a) = self.desk.held.allow.as_mut().filter(|_| started) {
            a.asked.sent(&key);
        }
        started
    }

    pub(crate) fn fund_calls(&mut self, args: Vec<(&'static str, String)>) -> bool {
        let Some(a) = self.desk.held.allow.clone() else { return false };
        let bound = matches!(a.seen, Some(Ok(ref v)) if matches!(v.get("bound"), Some(In::Bool(true))));
        let Ok(session) = self.desk.session.fork() else { return false };
        let Ok(again) = self.desk.session.fork() else { return false };
        let amount = args.iter().find(|(k, _)| *k == "amount-text").map(|(_, v)| v.clone()).unwrap_or_default();
        let bind = (!bound).then(|| self.asks("fund-bind", &[("chain", a.chain.to_string())]));
        let allow = self.asks("fund-allow", &args);
        self.desk.held.said = None;
        self.house_spawn(Kind::Funds, Site::Sheet(SHEET), false, move || {
            let ask = |req: &miknah_cli::door::Request, session| {
                let body = miknah_cli::deskwire::run_for_desktop(req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
                match crate::house::refusal::of_answer(crate::lang::lang(), &body) {
                    Some(s) => Err(s),
                    None => read(body.as_bytes()).map_err(|_| Said::bad("E_OUTCOME_LOST", "")),
                }
            };
            let got = bind.as_ref().map_or(Ok(Vec::new()), |b| ask(b, session).map(|v| calls_in(&v, true))).and_then(|mut all| {
                let v = ask(&allow, again)?;
                let text = |k: &str| v.get(k).and_then(In::as_str).unwrap_or_default().to_string();
                if text("was") != text("allowance") {
                    all.extend(calls_in(&v, false));
                }
                Ok(all)
            });
            Landed::Calls(amount, got)
        })
    }

    pub(crate) fn funds_forget(&mut self, gone: bool) {
        self.desk.held.funds_due = true;
        self.purse_forget();
        if gone {
            (self.desk.held.funds, self.desk.held.zikaron, self.desk.held.chains) = (None, None, None);
        }
    }

    pub(crate) fn funds_want(&mut self) -> bool {
        let Some(ours) = self.ours() else { return false };
        let set = ours.company.on && !ours.company.at.is_empty() || ours.ways.as_ref().is_ok_and(|w| w.fund.set().is_some());
        let read = |c: &u64| self.desk.held.funds.as_ref().is_some_and(|all| all.iter().any(|f| f.chain == *c));
        self.desk.held.funds.is_none() || self.desk.held.funds_due || set && !self.traded().iter().all(read)
    }

    fn traded(&self) -> Vec<u64> {
        cs::trade_chains(&self.settings).into_iter().filter(|c| self.settings.chain(*c).is_some_and(|c| !c.nodes.is_empty())).collect()
    }

    pub(crate) fn funds_read(&mut self) {
        let Some(ours) = self.ours() else { return };
        let set = ours.company.on && !ours.company.at.is_empty() || ours.ways.as_ref().is_ok_and(|w| w.fund.set().is_some());
        let chains = self.traded();
        self.desk.held.funds_due = false;
        if !set || chains.is_empty() {
            self.desk.held.funds = Some(Vec::new());
            return;
        }
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let Ok(session) = self.desk.session.fork() else { return };
        self.house_spawn(Kind::Funds, Site::Page, false, move || {
            let c = crate::house::refresh::ctx_of(session, &data, &me, seat, now);
            let one = |chain: u64| match &c {
                Ok(c) => miknah_cli::funds::glance(c, chain).map_err(|f| Said::bad(f.token(), f.detail())),
                Err(s) => Err(s.clone()),
            };
            Landed::Funds(me, chains.into_iter().map(|chain| Fund { chain, got: one(chain) }).collect())
        });
    }

    pub(crate) fn chain_checked(&mut self, then: crate::action::chain::Then, cells: Vec<String>, body: &str) {
        use crate::action::chain::Then;
        let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
        if let Some(s) = refused.as_ref().filter(|s| s.name == miknah_cli::stop::E_SEND_STOPPED) {
            self.stopped_said(s);
            self.desk.flush();
            return;
        }
        let got = read(body.as_bytes()).ok();
        let added = got.as_ref().and_then(|v| v.get("added")).is_some_and(|x| matches!(x, In::Bool(true)));
        let laid = got.as_ref().and_then(|v| v.get("deployed")).and_then(In::as_arr).map_or(0, <[In]>::len);
        if laid > 0 {
            self.desk.sh.toast(Toast { tone: Tone::Note, head: crate::fill!(Key::ChainDeploySent; laid.to_string()), next: String::new(), detail: None });
        }
        let chain = cells.get(cs::CELL_CHAIN).and_then(|c| c.trim().parse::<u64>().ok()).unwrap_or_default();
        self.desk.held.checked = Some(Checked { cells, body: refused.clone().map_or_else(|| got.clone().ok_or_else(|| Said::bad("E_OUTCOME_LOST", "")), Err), rows: got });
        self.settings_written();
        if !added && !(then == Then::Home && refused.is_none()) {
            self.desk.flush();
            return;
        }
        if then == Then::Home {
            self.wizard_chain(chain);
        }
        self.desk.held.chains = None;
        self.endpoints_landed();
    }

    fn wizard_chain(&mut self, chain: u64) {
        let Some(r) = cs::record(&self.settings, chain) else { return };
        let ground = cs::Ground::On(chain);
        let laid = miknah_vault::onboard::found_row(&self.desk.data, &self.desk.addr, ground, false, Some((r.chain, r.measured)));
        if let Err(e) = laid {
            self.desk.sh.toast(Toast::refused(&Said::bad(e.name(), e.detail())));
            return;
        }
        self.settings_written();
        self.desk.wiz_chain = Some(ground);
        self.desk.wiz_custom = false;
        self.desk.wiz_test = false;
        self.desk.wiz_chain_done = true;
    }
}

fn number(v: &In, k: &str) -> u64 {
    match v.get(k) {
        Some(In::Int(n)) => (*n).max(0).unsigned_abs(),
        _ => 0,
    }
}

fn told(sh: &Shell, step: Step, args: &[(&'static str, String)], v: &In) -> Option<Toast> {
    let arg = |k: &str| args.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let text = |k: &str| v.get(k).and_then(In::as_str).unwrap_or_default().to_string();
    let on = |k: &str| matches!(v.get(k), Some(In::Bool(true)));
    let short = miknah_contracts::table::short;
    let note = |head: String| Some(Toast { tone: Tone::Note, head, next: String::new(), detail: None });
    match step {
        Step::FundSet if on("own") => note(i18n::t(Key::WlOwnOnSaid)),
        Step::FundSet if text("fund").is_empty() => Some(Toast { tone: Tone::Note, head: i18n::t(Key::WlOwnOffBare), next: i18n::t(Key::WlOwnOffBareNext), detail: None }),
        Step::FundSet => note(i18n::t(Key::WlOwnOffSaid)),
        Step::PayoutSet if on("payoutOwn") => note(i18n::t(Key::WlPayoutOwnOn)),
        Step::PayoutSet if text("payout").is_empty() => None,
        Step::PayoutSet if arg("payout").is_empty() => note(crate::fill!(Key::WlPayoutNow; short(&text("payout")))),
        Step::PayoutSet => note(crate::fill!(Key::WlPayoutChanged; short(&text("payout")))),
        Step::FundAllow => {
            let token = text("token");
            let chain = number(v, "chainId");
            let (name, decimals) = miknah_cli::book::coin(chain, &token, &sh.desk.data);
            let raw = text("allowance");
            let shown = decimals.map_or_else(|| raw.clone(), |d| miknah_literals::units::units_text(&raw, d, true));
            note(crate::fill!(Key::WlAllowanceNow; shown, name))
        }
        Step::TokenAdd => note(crate::fill!(Key::SetTokenAdded; text("label"))),
        Step::TokenRemove => note(crate::fill!(Key::SetTokenRemoved; text("label"))),
        Step::TokenDecimals => note(i18n::t(Key::SetTokenDecimalsSet)),
        Step::ZkDir => note(i18n::t(Key::ZkDirSaid)),
        Step::CoMode => note(i18n::t(if on("on") { Key::CompanyOnSaid } else { Key::CompanyOffSaid })),
        Step::CandAdd => note(i18n::t(if arg("kind") == "guild" { Key::CandsAddedGuild } else { Key::CandsAddedJudge })),
        Step::CandRename => note(i18n::t(Key::CandsRenamed)),
        Step::CandRemove => note(i18n::t(Key::CandsRemoved)),
        Step::SetChainHome => note(crate::fill!(Key::ChainHomeSet; sh.house_chain_named(number(v, "chainId")))),
        _ => None,
    }
}

pub(crate) fn allow_landed(sh: &mut Shell, chain: u64, token: &str, body: &str, fee: Option<String>) {
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    let got = refused.map_or_else(|| read(body.as_bytes()).map_err(|_| Said::bad("E_OUTCOME_LOST", "")), Err);
    if let Some(a) = sh.desk.held.allow.as_mut().filter(|a| a.chain == chain && a.token.eq_ignore_ascii_case(token)) {
        a.asked.came(got.as_ref().is_err_and(Said::unread));
        a.seen = Some(got);
        a.fee = fee;
    }
}

fn on_sheet(step: Step, args: &[(&'static str, String)]) -> bool {
    match step {
        Step::FundSet => args.iter().any(|(k, _)| *k == "fund"),
        Step::PayoutSet => args.iter().any(|(k, _)| *k == "payout"),
        Step::CandAdd | Step::CandRename | Step::CandRemove | Step::FundAllow | Step::TokenAdd | Step::TokenRemove | Step::TokenDecimals | Step::ZkDir => true,
        Step::CoMode => args.iter().any(|(k, _)| *k == "company"),
        _ => false,
    }
}

pub fn worded(s: &Said) -> String {
    let kept = (s.name == miknah_cli::deskops::chain::E_CHAIN_KEPT).then(|| crate::action::chain::kept_of(&s.detail).and_then(crate::action::chain::kept_word)).flatten();
    kept.unwrap_or_else(|| crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail))
}

pub(crate) fn landed(sh: &mut Shell, step: Step, args: Vec<(&'static str, String)>, body: &str) {
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    let got = read(body.as_bytes()).ok();
    let answer = || refused.clone().map_or_else(|| got.clone().ok_or_else(|| Said::bad("E_OUTCOME_LOST", "")), Err);
    match step {
        Step::NoteHandle => match answer() {
            Ok(_) => {
                let key = args.iter().find(|(k, _)| *k == "reminder").map(|(_, v)| v.clone()).unwrap_or_default();
                sh.note_handled(&key);
                sh.desk.tr.push(step, miknah_home::mark::FEATURE, "ok".into());
            }
            Err(s) => sh.desk.sh.toast(Toast { head: worded(&s), ..Toast::refused(&s) }),
        },
        Step::ZkRead => sh.desk.held.zikaron = Some(answer()),
        Step::ChainsRead => sh.desk.held.chains = Some(got.as_ref().filter(|_| refused.is_none()).map(left_rows).unwrap_or_default()),
        _ => {
            sh.desk.held.ours = None;
            sh.settings_written();
            let now = answer();
            match &now {
                Ok(v) => {
                    sh.desk.held.done += 1;
                    if let Some(t) = told(sh, step, &args, v) {
                        sh.desk.sh.toast(t);
                    }
                }
                Err(s) if s.name == miknah_cli::stop::E_SEND_STOPPED => sh.stopped_said(s),
                Err(s) if on_sheet(step, &args) => sh.desk.held.said = Some(s.clone()),
                Err(s) => sh.desk.sh.toast(Toast { head: worded(s), ..Toast::refused(s) }),
            }
            if crate::house::cands::DONE.contains(&step) && now.is_ok() {
                if step == Step::CandRemove {
                    sh.cand_open(None);
                }
                sh.cands_listed();
                if step != Step::CandRename {
                    sh.cands_read(false);
                }
            }
            match step {
                Step::ZkLink | Step::ZkDir => sh.desk.held.zikaron = None,
                Step::CoMode if now.is_ok() => crate::house::company::moved(sh),
                Step::FundSet | Step::PayoutSet | Step::FundAllow | Step::TokenAdd | Step::TokenRemove => sh.desk.held.funds = None,
                Step::SetChainHome | Step::ChainRemove => {
                    sh.desk.held.chains = None;
                    sh.endpoints_landed();
                }
                _ => {}
            }
            if step == Step::FundAllow {
                sh.queue_read();
            }
            if let (Step::FundSet | Step::PayoutSet, Ok(v)) = (step, &now) {
                sh.resign_after(step == Step::PayoutSet, crate::house::papers::number(v, "resignsPending"));
            }
            sh.desk.tr.push(step, miknah_fundset::mark::FEATURE, now.map_or_else(|s| format!("{} · {}", s.name, s.detail), |_| "ok".into()));
        }
    }
    sh.desk.flush();
}

fn left_rows(v: &In) -> Vec<(u64, Result<(), cs::Kept>)> {
    let rows = v.get("chains").and_then(In::as_arr).unwrap_or(&[]);
    let kept = |r: &In| {
        let word = r.get("kept").and_then(In::as_str)?;
        crate::action::chain::kept_of(&format!("{word} {}", number(r, "keptCount")))
    };
    rows.iter().map(|r| (number(r, "chainId"), kept(r).map_or(Ok(()), Err))).collect()
}
