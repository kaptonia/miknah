use super::card_sheets::Card;
use super::*;
use crate::house::parts::Said;
use miknah_literals::json::In;
use miknah_store::settings::TokenRow;
use crate::window::own::{GasTail, OwnChainPress};

impl Win {
    pub(in crate::window) fn house_section(&mut self, ui: &mut egui::Ui, sec: crate::nav::Own, _now: f64) {
        match sec {
            crate::nav::Own::Company => self.set_company(ui),
            crate::nav::Own::Tokens => self.set_tokens(ui),
            crate::nav::Own::Zikaron => self.set_zikaron(ui),
        }
    }

    fn set_tokens(&mut self, ui: &mut egui::Ui) {
        let rows = miknah_vault::tokens::shared(&self.shell.desk.data);
        let live = self.shell.unlocked();
        let mut open = None;
        for chain in self.shell.settings.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>() {
            let here: Vec<&TokenRow> = rows.iter().filter(|r| r.chain == chain).collect();
            card::section(ui, &self.house_chain_name(chain), "", |ui| {
                card::form(ui, |ui, f| {
                    if here.is_empty() {
                        let _ = f.info(ui, t(Key::SetSecTokens), card::Show::Empty(t(Key::SetTokensNone)));
                    }
                    for r in &here {
                        f.key(("token", chain, &r.address));
                        if f.row(ui, &r.label, "", card::Value::NavWith(kind_word(r))).clicked() {
                            open = Some(Card::TokenView { chain, address: r.address.clone(), used: self.token_used(chain, &r.address) });
                        }
                    }
                    f.key(("token-add", chain));
                    if f.go(ui, t(Key::SetTokensAdd), "", live, "").clicked() {
                        open = Some(Card::TokenAdd { chain, address: String::new(), label: String::new(), decimals: String::new() });
                    }
                });
            });
        }
        if open.is_some() {
            self.card_open(open);
        }
    }

    fn token_used(&self, chain: u64, address: &str) -> Result<Vec<String>, Said> {
        let d = &self.shell.desk;
        let session = d.session.fork().map_err(|e| crate::house::said_of(&e))?;
        let c = crate::house::refresh::ctx_of(session, &d.data, &d.addr, d.seat(), d.pace_now())?;
        miknah_cli::settings::using(&c, chain, address).map_err(|f| Said::bad(f.token(), f.detail()))
    }

    fn set_zikaron(&mut self, ui: &mut egui::Ui) {
        let Some(ours) = self.shell.ours() else { return };
        let live = self.shell.unlocked();
        if ours.zk_link && self.shell.desk.held.zikaron.is_none() && !self.shell.tasks.in_flight(crate::task::Kind::Funds) {
            self.step(Step::ZkRead, &[]);
        }
        let seen = self.shell.desk.held.zikaron.clone().filter(|_| ours.zk_link);
        let text = |v: &In, k: &str| v.get(k).and_then(In::as_str).unwrap_or_default().to_string();
        let layer = seen.as_ref().and_then(|r| r.as_ref().ok()).map(|v| text(v, "layer")).filter(|l| !l.is_empty());
        let absent = seen.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.get("absent")).filter(|a| a.get("name").is_some()).map(|a| (text(a, "name"), text(a, "detail")));
        let off = t(Key::SetZkNotLinked);
        let note = match (&seen, &layer, &absent) {
            (Some(_), Some(l), _) => format!("{} \u{b7} {}{}", t(Key::SetZkLinked), t(Key::SetZkVia), layer_word(l)),
            (Some(Err(s)), _, _) => format!("{off} \u{b7} {}", crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail)),
            (Some(Ok(_)), None, Some((n, _))) => absent_word(n).map_or_else(|| off.to_string(), |w| format!("{off} \u{b7} {w}")),
            _ if !ours.zk_link => off.to_string(),
            _ => String::new(),
        };
        let (mut flip, mut change) = (false, false);
        stagger(ui, 0, |ui| {
            card::form(ui, |ui, f| {
                flip = f.switch(ui, t(Key::SetZkLink), &note, ours.zk_link, live);
            });
        });
        let at = seen.as_ref().and_then(|r| r.as_ref().ok()).map(|v| text(v, "at")).unwrap_or_default();
        stagger(ui, 1, |ui| {
            card::form(ui, |ui, f| {
                let k = key::Key::new(t(Key::ExChange), Role::Secondary).enabled(ours.zk_link && live).why(if ours.zk_link { "" } else { t(Key::ZkLinkFirst) });
                change = if ours.zk_dir.is_empty() { f.act(ui, t(Key::SetZkDir), t(Key::SetZkAuto), k) } else { f.act_path(ui, t(Key::SetZkDir), &ours.zk_dir, k) }.clicked();
            });
        });
        stagger(ui, 2, |ui| {
            card::form(ui, |ui, f| {
                let state = |w: String| vec![(t(Key::SetZkState), Val::Text(w))];
                let rows = match (&seen, &layer) {
                    (Some(Ok(v)), Some(l)) => {
                        let kits = match v.get("count") {
                            Some(In::Int(n)) => n.to_string(),
                            _ => String::new(),
                        };
                        let mut rows = vec![(t(Key::SetZkDir), Val::mono(at.clone())), (t(Key::SetZkBy), Val::Text(layer_word(l).to_string())), (t(Key::SetZkKits), Val::Text(kits))];
                        rows.extend(absent.as_ref().and_then(|(n, _)| absent_word(n)).map(|w| (t(Key::SetZkState), Val::Text(w.to_string()))));
                        rows
                    }
                    (Some(Err(s)), _) => state(crate::house::refusal::line(crate::lang::lang(), &s.name, &s.detail)),
                    _ => state(absent.as_ref().and_then(|(n, _)| absent_word(n)).unwrap_or(off).to_string()),
                };
                let (detail, widest) = detail_rows_of(ui, &rows);
                let copied = f.details(ui, "set-zk-detail", t(Key::ToastDetail), &detail, widest);
                tell_copied(ui.ctx(), copied);
            });
        });
        if flip {
            self.step(Step::ZkLink, &[("on", if ours.zk_link { "false" } else { "true" })]);
        }
        if change {
            self.card_open(Some(Card::Zikaron { dir: if ours.zk_dir.is_empty() { at } else { ours.zk_dir.clone() } }));
        }
    }

    pub(in crate::window) fn house_primary_how(&self, primary: Option<&crate::identity::Row>) -> Option<(String, String)> {
        let p = primary?;
        let (cur, _) = self.shell.identities.as_ref()?.now()?;
        if !p.id.eq_ignore_ascii_case(&cur.id) {
            return None;
        }
        let how = match self.shell.primary.as_ref()?.1 {
            crate::keybox::PrimaryKind::Words => t(Key::IdPrimaryByWords),
            crate::keybox::PrimaryKind::KeyFile => t(Key::IdPrimaryByFile),
        };
        Some((how.to_string(), String::new()))
    }

    pub(in crate::window) fn house_notify(&mut self, ui: &mut egui::Ui, now: f64) {
        let stored = if self.shell.refresh_every == 0 { String::new() } else { self.shell.refresh_every.to_string() };
        let check = |x: &str| if crate::house::general::every_parse(x).is_some() { Ok(()) } else { Err(t(Key::U3EveryMustBeNumber)) };
        let key_w = key::size_of(ui, &key::Key::new(t(Key::ReadNetSave), Role::Secondary)).x.max(92.0);
        let words = card::SettingWords { save: t(Key::ReadNetSave), saved: t(Key::SettingSaved), unit: t(Key::SetEverySecs), hint: t(Key::SetEveryOff), key_w };
        let mut save = None;
        let edit = &mut self.hx.every;
        stagger(ui, 0, |ui| {
            card::form(ui, |ui, f| {
                save = f.setting(ui, t(Key::SetRefresh), edit, &stored, 110.0, words, check);
            });
        });
        let data = self.shell.desk.data.clone();
        let others = *self.shell.desk.held.others.get_or_insert_with(|| crate::house::ours::others_on(&data));
        let mut flip = false;
        stagger(ui, 1, |ui| {
            card::form(ui, |ui, f| {
                f.key("notify-others");
                flip = f.switch(ui, t(Key::SetNotifyOthers), "", others, true);
            });
        });
        self.post_rows(ui);
        if flip {
            self.step(Step::SetNotifyOthers, &[("v", if others { "off" } else { "on" })]);
        }
        if let Some(x) = save
            && !matches!(self.act(Action::SetRefreshEvery { typed: x }, now), Applied::Trouble(_))
        {
            self.hx.every.land();
        }
    }

    pub(in crate::window) fn house_version_rows(&self) -> Vec<(String, kv::Val)> {
        use miknah_literals::constants as k;
        vec![
            (t(Key::AboutCodeHash).to_string(), kv::Val::mono(k::PROXY_CODE_HASH)),
            (t(Key::AboutStandard).to_string(), kv::Val::mono(miknah::tokens::SPEC)),
            (t(Key::AboutLaws).to_string(), kv::Val::mono(crate::house::seam::laws())),
            (t(Key::AboutFormat).to_string(), kv::Val::mono(miknah_store::seam::V_RECORD)),
        ]
    }

    pub(in crate::window) fn house_chain_name(&self, chain: u64) -> String {
        self.shell.house_chain_named(chain)
    }

    pub(in crate::window) fn house_chain_online(&self, chain: u64) -> Option<(String, PillTone, bool)> {
        use crate::house::shell::Table;
        let o = self.shell.desk.sh.on(chain)?;
        let bad = |w: Key| Some((t(w).to_string(), PillTone::Bad, false));
        if o.nodes == 0 || o.failed.is_some() || matches!(o.table, Table::WrongChain | Table::Bad | Table::Unreadable) {
            return if o.nodes == 0 && o.read_at.is_none() && self.shell.desk.sh.read_at().is_none() { None } else { bad(Key::BadgeDown) };
        }
        match o.agreement.as_deref() {
            Some("agreed") => Some((t(Key::SyncAgreed).to_string(), PillTone::Ok, true)),
            Some(_) => Some((t(Key::SyncSingle).to_string(), PillTone::Warn, true)),
            None => None,
        }
    }

    pub(in crate::window) fn house_chain_contracts(&self, chain: u64) -> Vec<(String, String)> {
        if miknah_vault::chains::is_wallet(&self.shell.settings, chain) {
            return Vec::new();
        }
        self.own_chain_contracts().into_iter().filter(|(_, at)| [miknah_literals::constants::LOGIC, miknah_literals::constants::judge_registry()].iter().any(|k| k.eq_ignore_ascii_case(at))).collect()
    }

    pub(in crate::window) fn house_chain_more(&self, ui: &mut egui::Ui, f: &mut card::Form, chain: u64) -> Option<OwnChainPress> {
        use miknah_vault::chains::Kept;
        let lines: Vec<crate::ethbridge::Line> = self.net_flows(chain).into_iter().map(|v| crate::ethbridge::Line { id: v.id, head: v.head, sub: v.sub, mark: v.mark, keys: v.keys.iter().rev().map(|k| crate::ethbridge::LineKey { word: k.word.clone(), primary: k.primary, why: k.why.clone() }).collect() }).collect();
        let mut press = crate::window::ethbridge::flow_lines(ui, f, chain, &lines).map(|(row, k)| OwnChainPress::Flow(chain, row, lines[row].keys.len() - 1 - k));
        if let Err(k) = crate::action::chain::removable(&self.shell, chain)
            && !matches!(k, Kept::Only | Kept::Unread | Kept::TestMode)
            && let Some(w) = crate::action::chain::kept_word(k)
        {
            let there = self.shell.desk.held.purse.flows().iter().any(|r| !crate::house::purse::on_net(r) && [r.flow.from, r.flow.to].contains(&chain));
            if (matches!(k, Kept::Former | Kept::Approved) || k == Kept::Flowing && there) {
                if f.act(ui, &w, "", key::Key::new(t(Key::ZrWallet), Role::Secondary)).clicked() {
                    press = Some(OwnChainPress::Wallet);
                }
            } else {
                f.note(ui, &w);
            }
        }
        press
    }

    fn net_flows(&self, chain: u64) -> Vec<crate::house::purse::FlowView> {
        self.shell.desk.held.purse.flows().iter().filter(|r| crate::house::purse::on_net(r) && r.flow.from == chain).map(|r| self.shell.flow_view(r)).collect()
    }

    pub(in crate::window) fn house_chain_pressed(&mut self, p: OwnChainPress) {
        use super::card_sheets::Card;
        match p {
            OwnChainPress::Bridge(from, to) => self.card_open(Some(Card::EthBridge(Box::new(super::wallet_sheets::CrossForm::eth(from, to))))),
            OwnChainPress::Wallet => self.house_go(Some(HPage::Wallet)),
            OwnChainPress::Flow(chain, row, k) => {
                let go = self.net_flows(chain).get(row).and_then(|v| v.keys.get(k)).map(|k| k.go.clone());
                if let Some(go) = go {
                    self.flow_pressed(go);
                }
            }
        }
    }

    pub(in crate::window) fn house_gas_tail(&self, chain: u64) -> Option<GasTail> {
        let home = self.home_chains();
        if self.shell.settings.test_mode() {
            return None;
        }
        let to = super::wallet_sheets::eth_targets(&home, chain).into_iter().find(|to| self.eth_why(chain, *to).is_none()).or_else(|| super::wallet_sheets::eth_to(&home, chain))?;
        let why = self.eth_why(chain, to);
        Some(GasTail { word: t(super::wallet_sheets::eth_word(&home, chain)).to_string(), lit: why.is_none(), why: why.unwrap_or_default(), press: OwnChainPress::Bridge(chain, to) })
    }

    pub(in crate::window) fn house_global_rows(&self, ui: &mut egui::Ui, f: &mut card::Form) -> Option<OwnChainPress> {
        let _ = (ui, f);
        None
    }
}

pub(super) fn kind_word(r: &TokenRow) -> &'static str {
    t(if miknah_vault::tokens::builtin(r) { Key::SetTokensBuiltin } else { Key::SetTokensCustom })
}

fn layer_word(l: &str) -> &'static str {
    t(match l {
        "manual" => Key::SetZkLayerManual,
        "pointer" => Key::SetZkLayerPointer,
        _ => Key::SetZkLayerDefault,
    })
}

fn absent_word(name: &str) -> Option<&'static str> {
    match name {
        "E_ZK_POINTER_STALE" => Some(t(Key::SetZkAbsentEZKPOINTERSTALE)),
        "E_ZK_NO_KITS" => Some(t(Key::SetZkAbsentEZKNOKITS)),
        _ => None,
    }
}
