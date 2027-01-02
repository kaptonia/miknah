use super::*;

pub(super) fn task_key(k: crate::task::Kind) -> Key {
    k.doing(false, false)
}

pub(super) fn action_word(a: &Action) -> Option<Key> {
    let _ = a;
    None
}

pub(super) fn gate_word(gated: &[(crate::task::Kind, Key)]) -> Option<Key> {
    let _ = gated;
    None
}

pub(super) fn task_long(k: crate::task::Kind) -> bool {
    use crate::task::Kind;
    !matches!(k, Kind::Vault | Kind::Sync | Kind::Queue | Kind::Card | Kind::Path | Kind::Keep | Kind::Papers | Kind::Paper | Kind::Docs | Kind::Plan)
}

pub(super) fn held_amount(wei: u128, say: impl Fn(&str) -> String) -> miknah_ui::layer::Amount {
    let tip = crate::house::coin::figure_tip(crate::lang::lang(), &wei.to_string(), Some(u64::from(miknah_literals::constants::NATIVE_DECIMALS)));
    miknah_ui::layer::Amount::new(say(&tip.shown), say(&tip.whole))
}

pub(super) fn no_amount(words: impl Into<String>) -> miknah_ui::layer::Amount {
    let w = words.into();
    miknah_ui::layer::Amount::new(w.clone(), w)
}

const BUSY_BEAT: std::time::Duration = std::time::Duration::from_secs(1);

impl Win {
    pub(super) fn own_line_pressed(&mut self, now: f64) {
        if self.shell.desk.sh.queue.as_ref().is_some_and(|q| !q.waiting().is_empty()) {
            self.rail_to(Win::place_of(Some(crate::house::parts::Page::Queue)), now);
        }
    }

    pub(super) fn own_turn(&mut self, ctx: &egui::Context, now: f64) {
        self.update_turn(ctx, now);
        if !self.hx.woke {
            self.hx.woke = true;
            let wake = ctx.clone();
            crate::house::openurl::on_arrival(move || {
                wake.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                wake.send_viewport_cmd(egui::ViewportCommand::Focus);
                #[cfg(target_os = "linux")]
                wake.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                wake.request_repaint();
            });
        }
        self.shell.house_tick();
        if self.shell.house_busy() {
            ctx.request_repaint_after(if self.shell.desk.door_local.is_some() || self.shell.tasks.polled() { std::time::Duration::from_millis(100) } else { BUSY_BEAT });
        }
        if let Some(d) = self.shell.house_wake_in() {
            ctx.request_repaint_after(d);
        }
    }

    pub(super) fn own_update_go(&mut self, p: super::update::Press, now: f64, quiet: bool) {
        use super::update::Press as P;
        let a = match p {
            P::Check => Action::CheckUpdate,
            P::Fetch => Action::FetchUpdate,
            P::Open => Action::OpenUpdate,
            P::Cancel => Action::CancelUpdate,
            P::AutoCheck(on) => Action::SetUpdateCheck { on },
            P::AutoFetch(on) => Action::SetUpdateFetch { on },
            P::Small(on) => Action::SetUpdateSmall { on },
        };
        if quiet {
            let _ = apply(&mut self.shell, a);
        } else {
            let _ = self.act(a, now);
        }
    }

    pub(super) fn own_tag(&self, row: &crate::identity::Row) -> Option<&'static str> {
        let _ = row;
        None
    }
}

impl Win {

    pub(super) fn own_card_more(&self, seat: crate::roles::Role) -> Option<String> {
        let _ = seat;
        None
    }

}

impl Win {
    pub(super) fn own_book(&self) -> Option<crate::house::addrbook::Book> {
        self.shell.desk.held.book.clone()
    }

    pub(super) fn own_book_none_yet(&self, ui: &mut egui::Ui, n: usize) -> bool {
        let waits = n == 0 && self.shell.desk.held.book.as_ref().is_none_or(|b| b.entries.is_none());
        if waits {
            Self::home_skeleton(ui, 0);
        }
        waits
    }

    pub(super) fn own_book_party(&self) -> Option<String> {
        self.shell.desk.held.term.at.last().map(|a| a.of().contract.clone())
    }

    pub(super) fn own_book_write(&mut self, w: house::addrbook::BookWrite) {
        use crate::house::action::Action as Step;
        use house::addrbook::BookWrite as W;
        match w {
            W::Add { to, label } => self.step(Step::BookAdd, &[("to", to.as_str()), ("label", label.as_str())]),
            W::Readdress { was, to } => self.step(Step::BookReaddress, &[("was", was.as_str()), ("to", to.as_str())]),
            W::Rename { to, label } => self.step(Step::BookRename, &[("to", to.as_str()), ("label", label.as_str())]),
            W::Remove { to } => self.step(Step::BookRemove, &[("to", to.as_str())]),
            W::Party { instance, address, label } => self.step(Step::ContractLabel, &[("instance", instance.as_str()), ("to", address.as_str()), ("label", label.as_str())]),
        }
    }

    pub(super) fn home_skeleton(ui: &mut egui::Ui, _seed: usize) {
        card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
    }
}

pub(super) const APP_ID: &str = "miknah-desk";

pub(super) fn icon() -> egui::IconData {
    egui::IconData { rgba: crate::about::ICON.to_vec(), width: 256, height: 256 }
}

pub(super) const MENU_BAR: bool = true;

pub(super) const GATE_KEY: Option<Key> = None;

pub(super) fn own_stage(win: &mut Win, start: &Start) {
    let _ = start;
    win.hx.opens = true;
}

impl Win {
    pub(super) fn own_net_task(&self) -> crate::task::Kind {
        crate::task::Kind::Sync
    }

    pub(super) fn own_net_go(&mut self, now: f64) {
        let _ = self.house(crate::house::act::Act::with(crate::house::action::Action::Refresh, &[]));
        if self.own_gas_payer().is_some() {
            self.act(Action::ReadChainGas, now);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OwnChainPress {
    Bridge(u64, u64),
    Flow(u64, usize, usize),
    Wallet,
}

pub(super) struct GasTail {
    pub word: String,
    pub lit: bool,
    pub why: String,
    pub press: OwnChainPress,
}

fn refused_words(r: &miknah_vault::chains::Refused) -> String {
    use miknah_vault::chains::Refused;
    let label = |i: usize| crate::action::chain::cell_label(i);
    match r {
        Refused::Missing(_) => String::new(),
        Refused::Whole(i) => fill1(Key::ChainCellWhole, &label(*i)),
        Refused::Fixed(i) => fill1(Key::ChainCellFixed, &label(*i)),
        Refused::Address(_) => t(Key::FaultWhatAddressShape).to_string(),
        Refused::Node(u) | Refused::Index(u) => crate::chainx::address_said(u),
        Refused::Rest(_) => t(Key::NetRestBaseBad).to_string(),
        Refused::TestMode => t(Key::FaultWhatTestModeFixed).to_string(),
        Refused::Listed(_) => t(Key::FaultWhatNetworkListed).to_string(),
        Refused::Preset(c) => crate::action::chain::preset_words(*c),
    }
}

impl Win {
    pub(super) fn own_chain_ids(&self) -> Vec<(u64, (String, String), u8)> {
        self.shell
            .settings
            .chains
            .iter()
            .map(|c| {
                let name = self.house_chain_name(c.chain_id);
                let numbered = fill1(Key::ChainNumbered, &c.chain_id.to_string());
                let sub = if name == numbered { String::new() } else { numbered };
                (c.chain_id, (name, sub), 0)
            })
            .collect()
    }

    pub(super) fn own_chain_fixed(&self, chain: u64) -> bool {
        self.shell.settings.test_mode() && miknah_literals::constants::network_of(chain).is_some()
    }

    pub(super) fn own_chain_tags(&self, chain: u64) -> Vec<(String, PillTone)> {
        let s = &self.shell.settings;
        let tag = |on: bool, k: Key, tone: PillTone| on.then(|| (t(k).to_string(), tone));
        [
            tag(self.own_chain_fixed(chain), Key::ChainTagTest, PillTone::Warn),
            tag(miknah_vault::chains::is_wallet(s, chain), Key::ChainTagWallet, PillTone::Grey),
            tag(miknah_vault::chains::home_chain(s) == chain, Key::ChainTagHome, PillTone::Blue),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    pub(super) fn own_chain_online(&self, chain: u64) -> Option<(String, PillTone, bool)> {
        self.house_chain_online(chain)
    }

    pub(super) fn own_chain_nodes(&self, chain: u64) -> Vec<String> {
        self.shell.settings.chain(chain).map(|c| c.nodes.clone()).unwrap_or_default()
    }

    pub(super) fn own_address_said(&self, url: &str) -> String {
        miknah_chain::deploy::said(url)
    }

    pub(super) fn own_chain_rest(&self, chain: u64) -> Option<Vec<(String, String, String)>> {
        if !self.shell.settings.rest_on {
            return None;
        }
        let c = self.shell.settings.chain(chain)?;
        Some(c.rest.iter().map(|b| (b.clone(), self.shell.rest_key_said(b), t(super::network::service_label(b)).to_string())).collect())
    }

    pub(super) fn own_chain_registry(&self, chain: u64) -> Vec<(String, String)> {
        self.house_chain_contracts(chain)
    }

    pub(super) fn own_chain_removable(&self, chain: u64) -> Result<(), String> {
        crate::action::chain::removable(&self.shell, chain).map_err(|k| crate::action::chain::kept_word(k).unwrap_or_default())
    }

    pub(super) fn own_chain_homeable(&self, chain: u64) -> bool {
        miknah_vault::chains::set_home(&mut self.shell.settings.clone(), chain) == Ok(true)
    }

    pub(super) fn own_chain_home(&self, chain: u64) -> Action {
        Action::House(crate::house::act::Act::with(crate::house::action::Action::SetChainHome, &[("chain", chain.to_string().as_str())]))
    }

    pub(super) fn own_chain_more(&self, ui: &mut egui::Ui, f: &mut card::Form, chain: u64) -> Option<OwnChainPress> {
        self.house_chain_more(ui, f, chain)
    }

    pub(super) fn own_gas_row(&self, ui: &mut egui::Ui, f: &mut card::Form, title: &str, m: Mark, said: &miknah_ui::layer::Amount, tail: &GasTail) -> Option<OwnChainPress> {
        let (_, hit) = f.line(ui, None, title, "", false, false, c(C::Ink), |ui| {
            let hit = key::show(ui, key::Key::new(&tail.word, Role::Secondary).enabled(tail.lit).why(&tail.why)).clicked();
            let (r, _) = ui.allocate_exact_size(egui::vec2(miknah_ui::tokens::MARK, miknah_ui::tokens::MARK), egui::Sense::hover());
            miknah_ui::mark::paint_mark(ui.ctx(), ui.painter(), r.center(), m, miknah_ui::tokens::MARK);
            let shown = ui.label(egui::RichText::new(&said.shown).font(Type::Note.font()).color(c(C::Ink2)));
            let _ = miknah_ui::layer::amount_tip(shown, said);
            hit
        });
        hit.then_some(tail.press)
    }

    pub(super) fn own_chain_gas_tail(&self, chain: u64) -> Option<GasTail> {
        self.house_gas_tail(chain)
    }

    pub(super) fn own_net_frame(&mut self, ctx: &egui::Context, now: f64) {
        let _ = ctx;
        use crate::task::Kind;
        let wired: Vec<u64> = self.shell.settings.chains.iter().filter(|c| !c.nodes.is_empty()).map(|c| c.chain_id).collect();
        if let Some(who) = self.own_gas_payer().filter(|_| !self.shell.tasks.in_flight(Kind::ChainGas)) {
            let unread: Vec<u64> = wired.iter().copied().filter(|c| self.shell.chain_gas.of(*c, &who).is_none()).collect();
            if unread.is_empty() {
                self.hx.gas_asked.clear();
            } else if self.hx.gas_asked != unread {
                self.hx.gas_asked = unread;
                self.act(Action::ReadChainGas, now);
            }
        }
        if self.shell.desk.held.chains.is_none() && !self.shell.tasks.in_flight(Kind::Funds) {
            let _ = self.stepped(crate::house::action::Action::ChainsRead, &[]);
        }
    }

    pub(super) fn own_net_rows(&self, ui: &mut egui::Ui, f: &mut card::Form) -> Option<OwnChainPress> {
        self.house_global_rows(ui, f)
    }

    pub(super) fn own_chain_pressed(&mut self, p: OwnChainPress, now: f64) {
        let _ = now;
        self.house_chain_pressed(p);
    }

    pub(super) fn own_chain_remove(&self, chain: u64) -> Action {
        Action::RemoveChain { chain: chain.to_string() }
    }

    pub(super) fn own_chain_nodes_set(&self, chain: u64, urls: &[String]) -> Action {
        let specs = if urls.is_empty() { format!("{chain}=") } else { urls.iter().map(|u| format!("{chain}={u}")).collect::<Vec<_>>().join(" ") };
        Action::SetEndpoints { specs }
    }

    pub(super) fn own_chain_node_refused(&self, chain: u64, typed: &str, nodes: &[String]) -> Option<String> {
        let text = typed.trim();
        if text.is_empty() {
            return Some(String::new());
        }
        if text.chars().any(char::is_whitespace) {
            return Some(t(Key::NetRpcSpace).to_string());
        }
        let text = text.strip_prefix(&format!("{chain}=")).unwrap_or(text);
        let e = match crate::house::settings::node_typed(&format!("{chain}={text}")) {
            Ok(e) => e,
            Err(w) => return Some(w),
        };
        nodes.iter().any(|u| crate::chainx::typed(&format!("{chain}={u}")).is_ok_and(|x| x == e)).then(|| t(Key::NetRpcListed).to_string())
    }

    pub(super) fn own_chain_rest_refused(&self, chain: u64, base: &str, key: &crate::secret::Secret) -> Option<(bool, String)> {
        if base.is_empty() {
            return Some((false, String::new()));
        }
        let f = crate::action::add_refused(&self.shell, chain, base, key.expose())?;
        let keyed = miknah_chain::rest::base_of(base).is_ok() && f.which() == Some(crate::fault::Known::SettingsShape);
        let said = if keyed && key.expose().trim().is_empty() {
            ""
        } else if keyed {
            t(Key::NetRestKeySpaces)
        } else if f.human() == t(Key::FaultWhatSettingsShape) && !f.tail().is_empty() {
            f.tail()
        } else {
            f.human()
        };
        Some((keyed, said.to_string()))
    }

    pub(super) fn own_chain_rest_add(&self, chain: u64, base: &str, key: crate::secret::Secret) -> Action {
        Action::AddRest { chain: chain.to_string(), base: base.to_string(), key }
    }

    pub(super) fn own_chain_rest_remove(&self, chain: u64, base: &str) -> Action {
        Action::RemoveRest { chain: chain.to_string(), base: base.to_string() }
    }

    pub(super) fn own_chain_log_indexes(&self, chain: u64) -> Vec<(String, bool)> {
        self.shell.settings.chain(chain).map(|c| c.log_indexes.iter().map(|u| (u.clone(), crate::chainx::log_index_in_use(c, u))).collect()).unwrap_or_default()
    }

    pub(super) fn own_chain_log_index_add(&self, chain: u64, url: &str) -> Action {
        Action::AddLogIndex { chain: chain.to_string(), url: url.to_string() }
    }

    pub(super) fn own_chain_log_index_remove(&self, chain: u64, url: &str) -> Action {
        Action::RemoveLogIndex { chain: chain.to_string(), url: url.to_string() }
    }

    pub(super) fn own_chain_saved(&self, r: &Applied) -> bool {
        matches!(r, Applied::Endpoints(_) | Applied::RestAdded { .. } | Applied::RestKeyed { .. } | Applied::LogIndexAdded { .. })
    }

    pub(super) fn own_chain_contracts(&self) -> Vec<(String, String)> {
        let fixed = miknah_vault::chains::fixed();
        let token = (t(Key::ContractToken).to_string(), String::new());
        crate::action::chain::LABELS.iter().zip(fixed).map(|(k, a)| (t(*k).to_string(), a.to_string())).chain([token]).collect()
    }

    pub(super) fn own_chain_presets(&self) -> Vec<(String, Vec<String>)> {
        miknah_vault::chains::presets_left(&self.shell.settings)
            .into_iter()
            .map(|n| {
                let mut cells = miknah_vault::chains::of_preset_cells(&n);
                let name = crate::house::coin::chain_name(n.chain_id, Some(n.name));
                cells[miknah_vault::chains::CELL_NAME] = name.clone();
                (name, cells)
            })
            .collect()
    }

    pub(super) fn own_wallet_presets(&self) -> Vec<(String, Vec<String>, Vec<String>)> {
        miknah_vault::chains::wallet_presets_left(&self.shell.settings)
            .into_iter()
            .map(|n| {
                let mut cells = miknah_vault::chains::of_wallet_cells(&n);
                let name = crate::house::coin::chain_name(n.chain_id, Some(n.name));
                cells[miknah_vault::chains::CELL_NAME] = name.clone();
                (name, cells, n.tokens.iter().map(|t| t.symbol.to_string()).collect())
            })
            .collect()
    }

    pub(super) fn own_wallet_check(&self, cells: &[String]) -> Option<miknah_cli::deskops::chain::WalletCheck> {
        self.chain_checked_of(cells)?.wallet()
    }

    pub(super) fn chain_checked_of(&self, cells: &[String]) -> Option<&crate::house::ours::Checked> {
        self.shell.desk.held.checked.as_ref().filter(|c| c.stands(cells) && !self.own_chain_checking())
    }

    pub(super) fn own_wallet_listed(&self, cells: &[String]) -> Option<String> {
        let chain = cells.get(miknah_vault::chains::CELL_CHAIN)?.trim().parse::<u64>().ok()?;
        self.shell.settings.chain(chain).map(|_| self.house_chain_name(chain))
    }

    pub(super) fn own_chain_judged(&self, cells: &[String]) -> Option<Vec<Option<String>>> {
        self.chain_checked_of(cells)?.lacks()
    }

    fn preset_typed(&self, cells: &[String]) -> Option<u64> {
        use crate::chainpages as cp;
        let n = cells.get(cp::CHAIN)?.trim().parse::<u64>().ok()?;
        let known = self.shell.settings.chain(n).is_none() && miknah_literals::constants::network_of(n).is_some();
        let same = |p: &[String]| [cp::NAME, cp::CHAIN, cp::FROM].iter().all(|i| p.get(*i) == cells.get(*i));
        (known && !self.own_chain_presets().iter().any(|(_, p)| same(p))).then_some(n)
    }

    pub(super) fn own_chain_said(&self, cells: &[String]) -> Option<String> {
        if let Some(n) = self.preset_typed(cells) {
            return Some(crate::action::chain::preset_words(n));
        }
        let seen = self.chain_checked_of(cells)?;
        let lacks = seen.lacks().unwrap_or_default();
        let failed: Vec<(String, String)> = self.own_chain_contracts().into_iter().zip(lacks).filter_map(|((label, _), why)| Some((label, why?))).collect();
        seen.told().or_else(|| crate::chainpages::said(&failed))
    }

    pub(super) fn own_chain_checking(&self) -> bool {
        self.shell.tasks.in_flight(crate::task::Kind::ChainCheck)
    }

    pub(super) fn own_chain_landed(&self, cells: &[String]) -> bool {
        let passed = self.own_chain_judged(cells).is_some_and(|v| v.iter().all(Option::is_none));
        let chain = cells.get(crate::chainpages::CHAIN).and_then(|c| c.trim().parse::<u64>().ok());
        passed && chain.is_some_and(|c| self.shell.settings.chain(c).is_some())
    }

    pub(super) fn own_chain_landed_wallet(&self) -> bool {
        let cells = &self.typed.chain_cells;
        self.own_wallet_check(cells).is_some_and(|w| w.passed()) && cells.get(miknah_vault::chains::CELL_CHAIN).and_then(|c| c.trim().parse::<u64>().ok()).is_some_and(|c| self.shell.settings.chain(c).is_some())
    }

    pub(super) fn own_chain_wanted(&self, cells: &[String]) -> Vec<usize> {
        miknah_vault::chains::wanted(cells)
    }

    pub(super) fn own_chain_cell_of(&self, f: &crate::fault::Fault, cells: &[String]) -> Option<(usize, String)> {
        let _ = f;
        match miknah_vault::chains::asked_of(cells) {
            Err(miknah_vault::chains::Refused::Preset(_)) => Some((crate::chainpages::CHAIN, String::new())),
            Err(r) => crate::action::chain::cell_of(&r).map(|i| (i, refused_words(&r))),
            Ok(a) => self.shell.settings.chain(a.chain.chain_id).is_some().then(|| (crate::chainpages::CHAIN, t(Key::FaultWhatNetworkListed).to_string())),
        }
    }

    pub(super) fn own_chain_add(&self, cells: &[String]) -> Action {
        Action::AddChain { cells: cells.to_vec() }
    }

    pub(super) fn own_chain_check(&self, cells: &[String]) -> Action {
        Action::CheckChain { cells: cells.to_vec() }
    }
}

pub(super) fn lacking(cells: &[usize]) -> String {
    fill1(Key::GoodsPublishMissing, &cells.iter().map(|i| crate::action::chain::cell_label(*i)).collect::<Vec<_>>().join(t(Key::ListJoin)))
}

impl Win {
    pub(super) fn own_chain_checks(&self, ui: &mut egui::Ui, checking: bool) {
        let seen = self.chain_checked_of(&self.typed.chain_cells);
        let fits = seen.and_then(crate::house::ours::Checked::gas_fits);
        let m = match fits {
            _ if checking => Mark::Busy,
            Some(true) => Mark::Ok,
            Some(false) => Mark::Bad,
            None => return,
        };
        ui.add_space(tk::S3);
        states::checks(ui, &[(m, t(Key::ChainGasFits).to_string(), None)], false);
        if let Some(w) = seen.filter(|c| c.deployable()).and_then(crate::house::ours::Checked::most) {
            let fee = crate::fill!(Key::CardAbout; crate::house::queue::eth(&w));
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::WlFee), card::Show::Mono(&fee));
            });
        }
    }

    pub(super) fn own_chain_deployable(&self) -> bool {
        self.chain_checked_of(&self.typed.chain_cells).is_some_and(crate::house::ours::Checked::deployable)
    }

    pub(super) fn own_chain_deploy(&mut self) -> bool {
        let cells = self.typed.chain_cells.join("\u{1f}");
        self.stepped(crate::house::action::Action::ChainDeploy, &[("cells", &cells)])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OwnBk {}

impl Win {
    pub(super) fn own_bk_sheet(&mut self, ctx: &egui::Context, own: OwnBk, trouble: Option<crate::fault::Fault>, now: f64) -> (Option<Action>, bool, bool) {
        let _ = (ctx, trouble, now);
        match own {}
    }

    pub(super) fn own_bk_done(&self, r: &Applied) -> bool {
        let _ = r;
        false
    }

    pub(super) fn own_backup_rows(&self, ui: &mut egui::Ui, f: &mut card::Form) -> Option<OwnBk> {
        let last = self.shell.machine.backup.as_ref();
        let backup_say = match last {
            Some(b) => crate::when::when(b.at),
            None => t(Key::DataBackupNever).to_string(),
        };
        let _ = f.info(ui, t(Key::DataBackupLast), if last.is_some() { card::Show::Text(&backup_say) } else { card::Show::Empty(&backup_say) });
        None
    }

    pub(super) fn own_backup_after(&mut self, ui: &mut egui::Ui, now: f64) {
        let _ = now;
        card::group_foot(ui, t(Key::DataBackupSay));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OwnIdPress {
    Consent,
    Rotate,
}

pub(super) type DeleteRow = (Key, String, Vec<String>);

pub(super) fn own_delete_rows(shell: &crate::shell::Shell, row: Option<&crate::identity::Row>) -> Vec<DeleteRow> {
    use crate::roles::Role as Seat;
    let h = &shell.desk.held.leaves;
    let left = |seat: Seat, says: Key| -> Vec<String> {
        let Some(got) = h.got.as_ref().filter(|_| row.is_some_and(|r| r.id == h.id)) else {
            return vec![t(Key::DoingContracts).to_string()];
        };
        match got.iter().find(|(s, _)| *s == seat) {
            None => Vec::new(),
            Some((_, Err(e))) => vec![crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail)],
            Some((_, Ok(l))) => {
                let away: Vec<String> = l.unread.iter().map(|ch| shell.house_chain_named(*ch)).collect();
                let counted = (l.running > 0).then(|| fill1(says, &l.running.to_string()));
                counted.into_iter().chain((!away.is_empty()).then(|| fill1(Key::IdDeleteUnread, &away.join(t(Key::ListJoin))))).collect()
            }
        }
    };
    [(Seat::Author, Key::IdSeatAuthor, Key::IdDeleteAuthorEffect), (Seat::Grantee, Key::IdSeatGrantee, Key::IdDeleteGranteeEffect)]
        .into_iter()
        .filter_map(|(seat, name, says)| Some((name, row?.current(seat)?.hex(), left(seat, says))))
        .collect()
}

impl Win {
    pub(super) fn own_id_rows(&self, ui: &mut egui::Ui, f: &mut card::Form, current: bool, unseated: bool, can_sign: bool) -> Option<OwnIdPress> {
        let live = self.shell.unlocked();
        let _ = unseated;
        let unfinished = if self.shell.desk.held.keys.unfinished() { t(Key::FirstFailed) } else { "" };
        let rotate = f.go(ui, t(Key::IdRotate), unfinished, live && current && can_sign, "").clicked();
        let consent = f.go(ui, &crate::house::i18n::t(crate::house::i18n::Key::SetConsentRow), "", live && current && can_sign, "").clicked();
        rotate.then_some(OwnIdPress::Rotate).or(consent.then_some(OwnIdPress::Consent))
    }

    pub(super) fn own_id_pressed(&mut self, p: OwnIdPress, now: f64) {
        let _ = now;
        match p {
            OwnIdPress::Consent => self.house_consent_open(),
            OwnIdPress::Rotate => self.rotate_open(false),
        }
    }

    pub(super) fn own_key_rows(&self, row: Option<&crate::identity::Row>, seat: crate::roles::Role) -> Vec<(&'static str, Val)> {
        let _ = (row, seat);
        Vec::new()
    }

    pub(super) fn own_details(&self, seated: bool, seat: crate::roles::Role) -> Vec<(&'static str, Val)> {
        let _ = (seated, seat);
        Vec::new()
    }

    pub(super) fn own_hold(&self, a: &Action) -> Option<crate::fault::Fault> {
        let _ = a;
        None
    }

    pub(super) fn own_network_row(&mut self, f: &mut card::Form, ui: &mut egui::Ui, salt: &str) {
        let custom = miknah_vault::chains::home_record(&self.shell.settings).filter(|c| miknah_literals::constants::network_of(c.chain_id).is_none() && !self.shell.settings.test_mode()).map(|c| c.chain_id);
        let test = self.shell.desk.new_test.unwrap_or_else(|| self.shell.settings.test_mode());
        let on_custom = custom.is_some() && self.shell.desk.new_chain == custom;
        let mut chose = None;
        fields::off(ui, test, |ui| {
            if super::house::first_run::choice_row(ui, f, &format!("{salt}-main"), t(Key::ChainFactoryPick), "", !test && !on_custom) {
                chose = Some(None);
            }
            if let Some(c) = custom {
                if super::house::first_run::choice_row(ui, f, &format!("{salt}-custom"), t(Key::SetTokensCustom), &self.house_chain_name(c), !test && on_custom) {
                    chose = Some(Some(c));
                }
            }
        });
        if let Some(c) = chose.filter(|_| !test) {
            self.shell.desk.new_chain = c;
        }
        if f.switch(ui, t(Key::ChainTagTest), if test { t(Key::ChainSepoliaFull) } else { "" }, test, true) {
            self.shell.desk.new_test = Some(!test);
            self.shell.desk.new_chain = None;
        }
    }

    pub(super) fn own_gas_payer(&self) -> Option<crate::key::Address> {
        self.shell.anchor
    }

    pub(super) fn own_gas_unit(&self, chain: Option<u64>) -> Option<&'static str> {
        match chain {
            Some(c) => miknah_literals::constants::native_of(c),
            None => Some(miknah_literals::constants::NATIVE_SYMBOL),
        }
    }

    pub(super) fn own_id_address(&self, row: Option<&crate::identity::Row>, seat: crate::roles::Role) -> Option<crate::key::Address> {
        let _ = (row, seat);
        self.shell.anchor
    }

    pub(super) fn own_id_middle(&self) -> Option<(&'static str, Mark, String)> {
        None
    }

    pub(super) fn own_primary_how(&self, primary: Option<&crate::identity::Row>) -> Option<(String, String)> {
        self.house_primary_how(primary)
    }

    pub(super) fn own_keys_after(&mut self, ui: &mut egui::Ui, now: f64) {
        let _ = now;
        self.regs_card(ui);
    }
}

const fn import_tab(w: crate::house::seam::ImportWay) -> super::identity::ImportTab {
    match w {
        crate::house::seam::ImportWay::Words => super::identity::ImportTab::Words,
        crate::house::seam::ImportWay::KeyFile => super::identity::ImportTab::File,
        crate::house::seam::ImportWay::PrivateKey => super::identity::ImportTab::Key,
    }
}

const IMPORT_TAB_LIST: [super::identity::ImportTab; crate::house::seam::IMPORT_WAYS.len()] = {
    let mut out = [super::identity::ImportTab::Words; crate::house::seam::IMPORT_WAYS.len()];
    let mut i = 0;
    while i < out.len() {
        out[i] = import_tab(crate::house::seam::IMPORT_WAYS[i]);
        i += 1;
    }
    out
};

pub(super) const IMPORT_TABS: &[super::identity::ImportTab] = &IMPORT_TAB_LIST;

pub(super) const IMPORT_SEAT_ROW: bool = false;

impl Win {
    pub(super) fn own_rail_extra(&self, ui: &mut egui::Ui) -> bool {
        let _ = ui;
        false
    }

    pub(super) fn own_rail_go(&mut self, now: f64) {
        let _ = now;
    }

    pub(super) fn own_finished_words(&self) -> Option<String> {
        None
    }

    pub(super) fn own_wiz_enter(&mut self, step: crate::nav::Step) {
        let _ = step;
    }

    pub(super) fn own_pushed(&self, place: Place, hist: &mut History) {
        let _ = (place, hist);
    }
}

pub(super) fn own_net_key(ui: &mut egui::Ui, bare: bool, phase: Phase) -> bool {
    key::show(ui, key::Key::new(t(Key::LeftRefresh), Role::Secondary).enabled(!bare).phase(phase)).clicked()
}

#[cfg(test)]
mod gate_word_tests {
    use super::*;
    use crate::task::Kind;

    fn win() -> Win {
        let shell = crate::shell::Shell::boot(miknah_ui::skin::Dressed { found: miknah_ui::fonts::Found::none(), missing: Vec::new() });
        fresh_win(shell, Typed::default(), Ux::default())
    }

    fn asked(w: &mut Win, a: &Action, started: Kind) {
        w.ux.acting = action_word(a);
        let _ = w.told(Applied::Started(started), None, 0.0);
        w.ux.acting = None;
    }

    #[test]
    fn work_carried_past_the_passcode_gate_is_named_by_its_own_kind() {
        let ctx = egui::Context::default();
        let mut w = win();
        let export = Action::ExportBackup { pin: Default::default(), password: Default::default(), again: Default::default(), dir: String::new() };
        asked(&mut w, &export, Kind::Vault);
        w.shell.vault_said = Some(Applied::Started(Kind::Backup));
        w.land(&ctx, 0.0);
        assert_eq!(w.word_of(Kind::Backup), task_key(Kind::Backup), "victim: a user exporting a backup whose status line reads the passcode gate's work");
        assert_ne!(t(w.word_of(Kind::Backup)), t(task_key(Kind::Vault)));
    }

    #[test]
    fn work_started_without_the_gate_keeps_its_own_kind_word() {
        let mut w = win();
        asked(&mut w, &Action::Measure, Kind::Archive);
        assert_eq!(w.word_of(Kind::Archive), task_key(Kind::Archive));
        asked(&mut w, &Action::Unlock { pin: Default::default() }, Kind::Vault);
        assert_eq!(w.word_of(Kind::Vault), task_key(Kind::Vault), "the gate itself is still named as the passcode work");
    }
}
