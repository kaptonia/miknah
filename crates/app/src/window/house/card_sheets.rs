use super::settings::kind_word;
use super::term_cards::Watch;
use super::*;
use crate::house::parts::Said;
use crate::house::term::Of;
use miknah_literals::json::In;

#[derive(Clone, Debug)]
pub(in crate::window) enum Card {
    TokenView { chain: u64, address: String, used: Result<Vec<String>, Said> },
    TokenAdd { chain: u64, address: String, label: String, decimals: String },
    TokenRemove { chain: u64, address: String },
    TokenDecimals { chain: u64, address: String, text: String },
    Zikaron { dir: String },
    Fund { text: String },
    Payout { text: String, again: String },
    Allow { chain: u64, token: String, text: Option<String> },
    CandAdd { guild: bool, at: String, label: String },
    CandName { address: String, label: String },
    CandDel { address: String, label: String, used: usize },
    TplDel { id: String, title: String },
    DraftSend { id: String, title: String, rows: Vec<String> },
    OfferSend(Box<super::doc_sheets::SignForm>),
    OfferSigned { id: String },
    Activate { offer: String, title: String, receipt: bool },
    Activated(Box<crate::house::docs::Activated>),
    PasteRcpt { text: String },
    Receipt { offer: String, title: String, by: crate::house::docs::Payer },
    RcptOut { text: String, title: String },
    RcptView { instance: String, chain: u64, paying: String, title: String },
    ImportBad { name: String, bytes: u64, refused: miknah_file::refusal::Refusal },
    PasteText { text: String },
    Commit(Box<super::evidence_sheets::CommitForm>),
    EvOpen { chain: u64, contract: String, manifest: String },
    Delivery { chain: u64, contract: String, manifest: String },
    Seal { chain: u64, contract: String, manifest: String, dir: String },
    Pay { of: Of, watch: Watch },
    Notice { of: Of, watch: Watch },
    Due { of: Of, due: crate::house::term::Due, watch: Watch },
    Take { step: Step, args: Vec<(&'static str, String)>, on: (u64, String, String), watch: Watch },
    Release { of: Of, theirs: Option<String>, watch: Watch },
    ReleaseText { text: String, title: String },
    AmendSigned { of: Of, seq: u64, title: String },
    Register { of: Of, seq: u64, watch: Watch },
    Event { of: Of, line: Box<miknah_contracts::record::Line> },
    Ladder(Box<super::contracts::Rungs>),
    Respond { of: Of, claim: u64, how: super::claim_cards::How, proof: crate::house::term::Proof, watch: Watch },
    Follow { of: Of, claim: u64, proof: crate::house::term::Proof, watch: Watch },
    Settle { of: Of, claim: u64, form: super::claim_cards::SettleForm },
    SettleText { text: String, title: String },
    Accept { of: Of, text: String, watch: Watch },
    TypeOf { of: Of, at: usize },
    MsgClose { of: Of },
    MsgDel { of: Of, line: String, id: String },
    MsgEvidence { of: Of, ids: Vec<String>, claim: Option<usize> },
    MsgOut(super::chat::OutForm),
    Rotate(Box<super::keyring::RotForm>),
    ZeroAllow,
    Resign { days: String },
    ResignAfter { payout: bool, n: u64 },
    Receive,
    Send(Box<super::wallet_sheets::SendForm>),
    Swap(Box<super::wallet_sheets::SwapForm>),
    Cross(Box<super::wallet_sheets::CrossForm>),
    EthBridge(Box<super::wallet_sheets::CrossForm>),
    Find { from: u64, tx: String },
    FlowOne { id: String },
    TxMore(Box<super::wallet_sheets::TxFilter>),
    TxOne { hash: String },
    ExPick(Box<super::export::Pick>),
    ExPlace { dir: String },
    TrView,
    DocsOut { of: Of, on: [bool; 4], dir: String },
    Complain(Box<super::complaint::Form>),
    CoAddr { chain: u64, text: String },
    CoTime { item: String, left: u64, bound: u64, was: Option<Box<Card>> },
    CoDone(Box<crate::house::company::Done>),
    CoHeir { chain: u64, new: bool, text: String },
    Restored,
}

pub(super) fn of_term(s: crate::house::term::Sheet) -> Card {
    use crate::house::term::Sheet;
    let watch = Watch::default();
    match s {
        Sheet::Pay(of) => Card::Pay { of, watch },
        Sheet::Notice(of) => Card::Notice { of, watch },
        Sheet::Due { of, due } => Card::Due { of, due, watch },
        Sheet::Release { of, theirs } => Card::Release { of, theirs, watch },
        Sheet::ReleaseText { text, title } => Card::ReleaseText { text, title },
        Sheet::AmendSigned { of, seq, title } => Card::AmendSigned { of, seq, title },
        Sheet::Register { of, seq } => Card::Register { of, seq, watch },
        Sheet::Event { of, line } => Card::Event { of, line },
        Sheet::Respond { of, claim } => Card::Respond { of, claim, how: Default::default(), proof: Default::default(), watch },
        Sheet::Follow { of, claim } => Card::Follow { of, claim, proof: Default::default(), watch },
        Sheet::Settle { of, claim } => Card::Settle { of, claim, form: Default::default() },
        Sheet::SettleText { text, title } => Card::SettleText { text, title },
        Sheet::Accept { of, text } => Card::Accept { of, text, watch },
        Sheet::Type { of, at } => Card::TypeOf { of, at },
    }
}

#[derive(Default)]
pub(in crate::window) struct CardUp {
    pub(in crate::window) card: Option<Card>,
    asked: Option<u64>,
    bad: Vec<(usize, Key)>,
}

impl CardUp {
    pub(super) fn taken(&self) -> bool {
        self.card.is_some() && self.asked.is_none()
    }
}

pub(super) enum Go {
    Step(Step, Vec<(&'static str, String)>),
    Next(Card),
    Close,
}

const HEX_HINT: &str = "0x\u{2026}";
const DECIMALS_HINT: &str = "0\u{2013}77";

pub(super) fn is_address(v: &str) -> bool {
    miknah_galeed::hexform::is_hex20(&v.trim().to_ascii_lowercase())
}

fn text(v: &In, k: &str) -> String {
    v.get(k).and_then(In::as_str).unwrap_or_default().to_string()
}

use miknah_cli::book::unlimited;

fn typed(st: &mut fields::Stack, ui: &mut egui::Ui, label: Key, v: &mut String, hint: &str, mono: bool, bad: Option<Key>) -> bool {
    let line = bad.map(|k| (t(k), true));
    let look = fields::Look { mono, bad: bad.is_some(), ..Default::default() };
    st.field(ui, t(label), None, line, |ui, w| fields::line(ui, v, hint, w, look)).changed()
}

fn token_details(ui: &mut egui::Ui, f: &mut card::Form, salt: &str, address: &str, chain: u64) {
    let rows = [(t(Key::SetTokensAddress), Val::mono(address)), (t(Key::SetChainId), Val::mono(chain.to_string()))];
    let (detail, widest) = detail_rows_of(ui, &rows);
    let copied = f.details(ui, salt, t(Key::ToastDetail), &detail, widest);
    tell_copied(ui.ctx(), copied);
}

impl Win {
    pub(in crate::window) fn card_open(&mut self, card: Option<Card>) {
        self.shell.desk.held.said = None;
        self.hx.up = CardUp { card, ..Default::default() };
    }

    pub(super) fn card_step(&mut self, step: Step, args: &[(&'static str, String)]) {
        let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.hx.up.asked = Some(self.shell.desk.held.done);
        if !self.stepped(step, &given) {
            self.hx.up.asked = None;
        }
    }

    pub(super) fn card_busy(&self) -> bool {
        use crate::task::Kind;
        let writes = match self.hx.up.card {
            Some(Card::Allow { chain, .. }) if self.co(chain) => Kind::Deal,
            Some(Card::Allow { .. } | Card::Send(_) | Card::Swap(_) | Card::Cross(_) | Card::EthBridge(_) | Card::Find { .. } | Card::Take { .. }) => Kind::QueueAct,
            Some(Card::TplDel { .. } | Card::DraftSend { .. }) => Kind::Paper,
            Some(Card::OfferSend(_) | Card::OfferSigned { .. } | Card::Activate { .. } | Card::PasteRcpt { .. } | Card::Receipt { .. } | Card::PasteText { .. } | Card::Commit(_) | Card::Seal { .. } | Card::Pay { .. } | Card::Notice { .. } | Card::Due { .. } | Card::Release { .. } | Card::AmendSigned { .. } | Card::Register { .. } | Card::Respond { .. } | Card::Follow { .. } | Card::Settle { .. } | Card::Accept { .. } | Card::MsgEvidence { .. } | Card::Rotate(_) | Card::ZeroAllow | Card::Resign { .. } | Card::DocsOut { .. } | Card::Complain(_) | Card::CoTime { .. } | Card::CoHeir { .. }) => Kind::Deal,
            Some(Card::CoAddr { .. }) => Kind::ChainCheck,
            Some(Card::MsgClose { .. } | Card::MsgOut(_)) => Kind::Post,
            _ => Kind::Settings,
        };
        self.shell.tasks.in_flight(writes)
    }

    pub(in crate::window) fn card_sheets(&mut self, ctx: &egui::Context) {
        self.fee_way_turn(ctx);
        let done = self.shell.desk.held.done;
        if self.hx.up.asked.is_some_and(|at| done > at) {
            self.card_open(None);
            self.shell.desk.held.allow = None;
        }
        self.keys_sheet_turn();
        let Some(card) = self.hx.up.card.clone() else {
            self.draft_sent(ctx);
            return;
        };
        let go = match card {
            Card::TokenView { chain, address, used } => self.token_view(ctx, chain, &address, &used),
            Card::TokenAdd { chain, address, label, decimals } => self.token_add(ctx, chain, address, label, decimals),
            Card::TokenRemove { chain, address } => self.token_remove(ctx, chain, &address),
            Card::TokenDecimals { chain, address, text } => self.token_decimals(ctx, chain, &address, text),
            Card::Zikaron { dir } => self.zikaron_dir(ctx, dir),
            Card::Fund { text } => self.fund_sheet(ctx, text),
            Card::Payout { text, again } => self.payout_sheet(ctx, text, again),
            Card::Allow { chain, token, text } => self.allow_sheet(ctx, chain, &token, text),
            Card::CandAdd { guild, at, label } => self.cand_add(ctx, guild, at, label),
            Card::CandName { address, label } => self.cand_name_sheet(ctx, &address, label),
            Card::CandDel { address, label, used } => self.cand_del(ctx, &address, &label, used),
            Card::TplDel { id, title } => self.tpl_del(ctx, &id, &title),
            Card::DraftSend { id, title, rows } => self.draft_send(ctx, &id, &title, rows),
            Card::OfferSend(f) => self.offer_send(ctx, *f),
            Card::OfferSigned { id } => self.offer_signed(ctx, &id),
            Card::Activate { offer, title, receipt: false } => self.activate_sheet(ctx, &offer, &title),
            Card::Activate { offer, title, receipt: true } => self.sign_receipt(ctx, &offer, &title),
            Card::Activated(a) => self.activated(ctx, &a),
            Card::PasteRcpt { text } => self.paste_receipt(ctx, text),
            Card::Receipt { offer, title, by } => self.receipt_sheet(ctx, &offer, &title, &by),
            Card::RcptOut { text, title } => self.receipt_out(ctx, &text, &title),
            Card::RcptView { instance, chain, paying, title } => self.receipt_view(ctx, &instance, chain, &paying, &title),
            Card::ImportBad { name, bytes, refused } => self.import_bad(ctx, &name, bytes, &refused),
            Card::PasteText { text } => self.paste_text(ctx, text),
            Card::Commit(f) => self.commit_sheet(ctx, *f),
            Card::EvOpen { chain, contract, manifest } => self.evidence_one(ctx, chain, &contract, &manifest),
            Card::Delivery { chain, contract, manifest } => self.delivery_sheet(ctx, chain, &contract, &manifest),
            Card::Seal { chain, contract, manifest, dir } => self.seal_sheet(ctx, chain, &contract, &manifest, dir),
            Card::Pay { of, watch } => self.pay_sheet(ctx, of, watch),
            Card::Notice { of, watch } => self.notice_sheet(ctx, of, watch),
            Card::Due { of, due, watch } => self.due_sheet(ctx, of, due, watch),
            Card::Take { step, args, on, watch } => self.take_sheet(ctx, step, args, on, watch),
            Card::Release { of, theirs, watch } => self.release_sheet(ctx, of, theirs, watch),
            Card::ReleaseText { text, title } => self.release_text(ctx, &text, &title),
            Card::AmendSigned { of, seq, title } => self.amend_signed(ctx, &of, seq, &title),
            Card::Register { of, seq, watch } => self.register_sheet(ctx, of, seq, watch),
            Card::Restored => Self::restored_sheet(ctx),
            Card::Event { of, line } => self.event_sheet(ctx, &of, &line),
            Card::Ladder(r) => self.ladder_sheet(ctx, &r),
            Card::Respond { of, claim, how, proof, watch } => self.respond_sheet(ctx, of, claim, how, proof, watch),
            Card::Follow { of, claim, proof, watch } => self.follow_sheet(ctx, of, claim, proof, watch),
            Card::Settle { of, claim, form } => self.settle_sheet(ctx, of, claim, form),
            Card::SettleText { text, title } => self.settle_text(ctx, &text, &title),
            Card::Accept { of, text, watch } => self.accept_sheet(ctx, of, text, watch),
            Card::TypeOf { of, at } => self.type_sheet(ctx, &of, at),
            Card::MsgClose { of } => self.msg_close(ctx, &of),
            Card::MsgDel { of, line, id } => self.msg_del(ctx, &of, &line, &id),
            Card::MsgEvidence { of, ids, claim } => self.msg_evidence(ctx, &of, &ids, claim),
            Card::MsgOut(f) => self.msg_out(ctx, &f),
            Card::Rotate(f) => self.rotate_sheet(ctx, *f),
            Card::ZeroAllow => self.zero_sheet(ctx),
            Card::Resign { days } => self.resign_sheet(ctx, days),
            Card::ResignAfter { payout, n } => self.resign_after(ctx, payout, n),
            Card::Receive => self.receive_sheet(ctx),
            Card::Send(f) => self.send_sheet(ctx, *f),
            Card::Swap(f) => self.swap_sheet(ctx, *f),
            Card::Cross(f) => self.cross_sheet(ctx, *f),
            Card::EthBridge(f) => self.eth_sheet(ctx, *f),
            Card::Find { from, tx } => self.find_sheet(ctx, from, tx),
            Card::FlowOne { id } => self.flow_sheet(ctx, &id),
            Card::TxMore(f) => self.txs_sheet(ctx, *f),
            Card::TxOne { hash } => self.tx_sheet(ctx, &hash),
            Card::ExPick(p) => self.ex_pick(ctx, *p),
            Card::ExPlace { dir } => self.ex_place(ctx, &dir),
            Card::TrView => self.tr_view(ctx),
            Card::DocsOut { of, on, dir } => self.docs_out(ctx, of, on, dir),
            Card::Complain(f) => self.complain_sheet(ctx, *f),
            Card::CoAddr { chain, text } => self.co_addr(ctx, chain, text),
            Card::CoTime { item, left, bound, was } => self.co_time(ctx, &item, left, bound, was),
            Card::CoDone(d) => self.co_done(ctx, &d),
            Card::CoHeir { chain, new, text } => self.co_heir(ctx, chain, new, text),
        };
        match go {
            None => {}
            Some(Go::Step(step, args)) => self.card_step(step, &args),
            Some(Go::Next(c)) => self.card_open(Some(c)),
            Some(Go::Close) => {
                self.shell.desk.held.allow = None;
                self.card_open(None);
            }
        }
    }

    fn token_row(&self, chain: u64, address: &str) -> Option<miknah_store::settings::TokenRow> {
        miknah_vault::tokens::find(&miknah_vault::tokens::shared(&self.shell.desk.data), chain, address).cloned()
    }

    fn token_view(&mut self, ctx: &egui::Context, chain: u64, address: &str, used: &Result<Vec<String>, Said>) -> Option<Go> {
        let Some(r) = self.token_row(chain, address) else { return Some(Go::Close) };
        let kind = kind_word(&r);
        let typed = matches!(r.source.as_str(), miknah_vault::tokens::FROM_MANUAL | miknah_vault::tokens::FROM_PENDING);
        let from = t(match r.source.as_str() {
            miknah_vault::tokens::FROM_FACTORY => Key::SetTokensFromFactory,
            miknah_vault::tokens::FROM_CHAIN => Key::SetTokensFromChain,
            miknah_vault::tokens::FROM_CHAIN_SINGLE => Key::SetTokensFromChainSingle,
            miknah_vault::tokens::FROM_MANUAL => Key::SetTokensFromManual,
            _ => Key::SetTokensFromPending,
        });
        let out = sheet::show(
            ctx,
            sheet::Spec::new("token-view", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, &r.label, kind);
                fields::rows(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::GoodsName), card::Show::Text(&r.label));
                    let _ = f.info(ui, t(Key::WlColKind), card::Show::Text(kind));
                    let _ = match used {
                        Ok(v) if v.is_empty() => f.info(ui, t(Key::SetTokensUsed), card::Show::Text(t(Key::SetTokensUnused))),
                        Ok(v) => f.info(ui, t(Key::SetTokensUsed), card::Show::Mark(Mark::Ok, &format!("{} \u{b7} {}", t(Key::IdIsCurrent), v.join(t(Key::ListJoin))))),
                        Err(e) => f.info(ui, t(Key::SetTokensUsed), card::Show::Text(&crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail))),
                    };
                    let said = r.decimals.map_or_else(|| from.to_string(), |d| format!("{d} \u{b7} {from}"));
                    let _ = f.info(ui, t(Key::SetTokensDecimals), card::Show::Text(&said));
                    token_details(ui, f, "token-view-detail", &r.address, chain);
                });
            },
            |ui, ()| {
                let remove = key::key(ui, t(Key::CandsRemoveDots), Role::Guide, true).clicked();
                let edit = typed && key::key(ui, t(Key::SetTokensDecimalsEdit), Role::Secondary, true).clicked();
                (remove, edit, foot_leave(ui, t(Key::ToastClose), true))
            },
        );
        let (remove, edit, close) = out.foot;
        let address = r.address.clone();
        if remove {
            Some(Go::Next(Card::TokenRemove { chain, address }))
        } else if edit {
            Some(Go::Next(Card::TokenDecimals { chain, address, text: r.decimals.map(|d| d.to_string()).unwrap_or_default() }))
        } else {
            (close || out.esc).then_some(Go::Close)
        }
    }

    fn token_add(&mut self, ctx: &egui::Context, chain: u64, mut address: String, mut label: String, mut decimals: String) -> Option<Go> {
        let said = self.shell.desk.held.said.clone();
        let bare = self.shell.settings.chain(chain).is_none_or(|c| c.nodes.is_empty());
        let manual = bare || said.as_ref().is_some_and(|s| s.name == miknah_cli::deskops::tokens::R_MANUAL || s.name == miknah_vault::tokens::R_DECIMALS_BAD);
        let ready = !address.trim().is_empty() && !label.trim().is_empty();
        let notifies = said.as_ref().is_some_and(|s| s.name == miknah_cli::deskops::tokens::R_NOTIFIES);
        let busy = self.card_busy();
        let lacks: Vec<&str> = [(address.trim().is_empty(), Key::SetTokensAddress), (label.trim().is_empty(), Key::GoodsName)].into_iter().filter(|(l, _)| *l).map(|(_, k)| t(k)).collect();
        let why = if lacks.is_empty() { String::new() } else { fill1(Key::GoodsPublishMissing, &lacks.join(t(Key::ListJoin))) };
        let (changed, go, back) = Self::sheet_go(ctx, "token-add", tk::SHEET_W, (t(if notifies { Key::HnAddAnyway } else { Key::ReadNetAdd }), Role::Primary, ready && !busy, &why), busy, |ui| {
            Self::sheet_head(ui, t(Key::SetTokensAdd), "");
            let changed = fields::stack(ui, |ui, st| {
                let a = typed(st, ui, Key::SetTokensAddress, &mut address, HEX_HINT, true, None);
                let b = typed(st, ui, Key::GoodsName, &mut label, "", false, None);
                let d = manual && typed(st, ui, Key::SetTokensDecimals, &mut decimals, DECIMALS_HINT, true, None);
                a || b || d
            });
            if notifies {
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::banner(ui, states::Banner::Warn, t(Key::HnNotifies), |_| ());
            } else {
                Self::sheet_said(ui, "token-add-said", said.as_ref());
            }
            changed
        });
        if changed {
            self.shell.desk.held.said = self.shell.desk.held.said.take().filter(|_| !notifies);
            self.hx.up.card = Some(Card::TokenAdd { chain, address: address.clone(), label: label.clone(), decimals: decimals.clone() });
        }
        if go {
            let mut args = vec![("chain", chain.to_string()), ("token", address.trim().to_string()), ("label", label.trim().to_string())];
            args.extend(notifies.then(|| ("anyway", "true".to_string())));
            args.extend((manual && !decimals.trim().is_empty()).then(|| ("decimals", decimals.trim().to_string())));
            return Some(Go::Step(Step::TokenAdd, args));
        }
        back.then_some(Go::Close)
    }

    fn token_remove(&mut self, ctx: &egui::Context, chain: u64, address: &str) -> Option<Go> {
        let r = self.token_row(chain, address);
        let label = r.map(|r| r.label).unwrap_or_default();
        let (said, busy, name) = (self.shell.desk.held.said.clone(), self.card_busy(), self.house_chain_name(chain));
        let ((), go, back) = Self::sheet_go(ctx, "token-remove", tk::SHEET_W, (t(Key::KitRemove), Role::Commit, !busy, ""), busy, |ui| {
            Self::sheet_head(ui, &fill1(Key::SetTokensRemoveTitle, &label), t(Key::SetTokensEffectSays));
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::SetChain), card::Show::Text(&name));
                token_details(ui, f, "token-remove-detail", address, chain);
            });
            Self::sheet_said(ui, "token-remove-said", said.as_ref());
        });
        if go {
            return Some(Go::Step(Step::TokenRemove, vec![("chain", chain.to_string()), ("token", address.to_string())]));
        }
        back.then_some(Go::Close)
    }

    fn token_decimals(&mut self, ctx: &egui::Context, chain: u64, address: &str, mut text: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let ready = !text.trim().is_empty() && !busy;
        let (changed, go, back) = Self::sheet_go(ctx, "token-decimals", tk::SHEET_W, (t(Key::ReadNetSave), Role::Primary, ready, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::SetTokensDecimalsEdit), "");
            let changed = fields::stack(ui, |ui, st| typed(st, ui, Key::SetTokensDecimals, &mut text, DECIMALS_HINT, true, None));
            Self::sheet_said(ui, "token-decimals-said", said.as_ref());
            changed
        });
        if changed {
            self.hx.up.card = Some(Card::TokenDecimals { chain, address: address.to_string(), text: text.clone() });
        }
        if go {
            return Some(Go::Step(Step::TokenDecimals, vec![("chain", chain.to_string()), ("token", address.to_string()), ("decimals", text.trim().to_string())]));
        }
        back.then_some(Go::Close)
    }

    fn zikaron_dir(&mut self, ctx: &egui::Context, dir: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let out = sheet::show(
            ctx,
            sheet::Spec::new("zikaron-dir", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::SetChangeZk), "");
                fields::rows(ui, |ui, f| f.folder(ui, t(Key::SetZkDir), &dir, t(Key::PickNone)));
                Self::sheet_said(ui, "zikaron-dir-said", said.as_ref());
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let go = key::show(ui, key::Key::new(t(Key::ReadNetSave), Role::Primary).enabled(!busy).phase(phase)).clicked();
                (go, foot_pick(ui, "zikaron-dir", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if let Some(dir) = picked {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Zikaron { dir });
            return None;
        }
        if go {
            return Some(Go::Step(Step::ZkDir, vec![("zikaron-dir", dir)]));
        }
        (back || out.esc).then_some(Go::Close)
    }

    fn fund_sheet(&mut self, ctx: &egui::Context, mut text: String) -> Option<Go> {
        let (said, busy, bad) = (self.shell.desk.held.said.clone(), self.card_busy(), self.hx.up.bad.first().map(|(_, k)| *k));
        let ready = !text.trim().is_empty() && !busy;
        let (changed, go, back) = Self::sheet_go(ctx, "fund-set", tk::SHEET_W, (t(Key::ReadNetSave), Role::Primary, ready, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::WlVaultSetKey), "");
            let changed = fields::stack(ui, |ui, st| typed(st, ui, Key::WlVaultAddr, &mut text, HEX_HINT, true, bad));
            Self::sheet_said(ui, "fund-set-said", said.as_ref());
            changed
        });
        if changed {
            self.hx.up.bad.clear();
            self.hx.up.card = Some(Card::Fund { text: text.clone() });
        }
        if go {
            let given = text.trim();
            let wrong = if !is_address(given) {
                Some(Key::FaultWhatAddressShape)
            } else {
                given.eq_ignore_ascii_case(&self.shell.desk.addr).then_some(Key::WlVaultIsKey)
            };
            if let Some(k) = wrong {
                self.hx.up.bad = vec![(0, k)];
                return None;
            }
            return Some(Go::Step(Step::FundSet, vec![("fund", given.to_string())]));
        }
        back.then_some(Go::Close)
    }

    fn payout_sheet(&mut self, ctx: &egui::Context, mut a: String, mut b: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let bad = self.hx.up.bad.clone();
        let contract = said.as_ref().is_some_and(|s| s.name == miknah_cli::funds::E_PAYOUT_CONTRACT);
        let of = |i: usize| bad.iter().find(|(at, _)| *at == i).map(|(_, k)| *k).or((i == 0 && contract).then_some(Key::HnPayoutContract));
        let ready = !a.trim().is_empty() && !b.trim().is_empty() && !busy && !contract;
        let (changed, go, back) = Self::sheet_go(ctx, "payout-set", tk::SHEET_W, (t(Key::ReadNetSave), Role::Primary, ready, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::WlPayoutChange), "");
            let changed = fields::stack(ui, |ui, st| {
                let x = typed(st, ui, Key::SetPayout, &mut a, HEX_HINT, true, of(0));
                let y = typed(st, ui, Key::SetAgain, &mut b, HEX_HINT, true, of(1));
                x || y
            });
            Self::sheet_said(ui, "payout-set-said", said.as_ref().filter(|_| !contract));
            changed
        });
        if changed {
            self.hx.up.bad.clear();
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Payout { text: a.clone(), again: b.clone() });
        }
        if go {
            let (x, y) = (a.trim(), b.trim());
            let wrong = if !is_address(x) {
                Some((0, Key::ErrEVAULTADDRESS))
            } else if !x.eq_ignore_ascii_case(y) {
                Some((1, Key::ErrEP7AGAIN))
            } else {
                x.eq_ignore_ascii_case(&self.shell.desk.addr).then_some((0, Key::WlPayoutIsKey))
            };
            if let Some(w) = wrong {
                self.hx.up.bad = vec![w];
                return None;
            }
            return Some(Go::Step(Step::PayoutSet, vec![("payout", x.to_string()), ("again", y.to_string())]));
        }
        back.then_some(Go::Close)
    }

    fn allow_sheet(&mut self, ctx: &egui::Context, chain: u64, token: &str, typed_text: Option<String>) -> Option<Go> {
        let lang = crate::lang::lang();
        self.shell.fund_look_again();
        let held = self.shell.desk.held.allow.clone().filter(|a| a.chain == chain && a.token.eq_ignore_ascii_case(token));
        let seen = held.as_ref().and_then(|a| a.seen.clone());
        let ok = seen.as_ref().and_then(|r| r.as_ref().ok());
        let (name, decimals) = miknah_cli::book::coin(chain, token, &self.shell.desk.data);
        let figure = |raw: &str| decimals.map_or_else(|| raw.to_string(), |d| miknah_literals::units::units_text(raw, d, true));
        let was = ok.map(|v| text(v, "allowance")).unwrap_or_default();
        let plain = match decimals {
            Some(d) if !unlimited(&was) && !was.is_empty() => miknah_literals::units::units_text(&was, d, false),
            _ => String::new(),
        };
        let mut amount = typed_text.clone().unwrap_or_else(|| plain.clone());
        let raw = decimals.and_then(|d| miknah_literals::units::units_of(amount.trim(), d).ok());
        let bad = !amount.trim().is_empty() && decimals.is_some() && raw.is_none();
        let by = self.co(chain);
        let own = by || ok.is_some_and(|v| matches!(v.get("own"), Some(In::Bool(true))));
        let changes = raw.as_ref().is_some_and(|r| *r != was);
        let two = changes && was != "0" && raw.as_deref() != Some("0");
        let calls = held.as_ref().and_then(|a| a.calls.clone()).filter(|(at, _)| *at == amount.trim()).map(|(_, c)| c);
        let fund = ok.map(|v| text(v, "fund")).or_else(|| self.shell.ours().and_then(|o| o.ways.ok()).map(|w| w.fund.at)).unwrap_or_default();
        let fee = held.as_ref().and_then(|a| a.fee.as_ref()).and_then(|f| f.parse::<u128>().ok()).map(|f| self.fee_said(chain, f * if two { 2 } else { 1 }));
        let drawn = pool_rows(ok, &figure, &name);
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let reading = self.shell.tasks.in_flight(crate::task::Kind::Funds);
        let chain_name = self.house_chain_name(chain);
        let mut open_uri: Option<String> = None;
        let note = if bad { t(Key::WlAllowBad) } else if by { t(Key::CoMajority) } else if own && two { t(Key::WlAllowTwo) } else { "" };
        let word = if !own && calls.is_some() { t(Key::WlVaultReread) } else { self.co_word(by, t(Key::WlAdjust)) };
        let role = if own { Role::Commit } else { Role::Primary };
        let stranger = ok.is_some_and(|v| v.get("boundKeys").and_then(In::as_arr).is_some_and(|a| a.iter().any(|k| text(k, "known") == "unknown")));
        let unbound = !own && ok.is_some_and(|v| v.get("boundKeys").and_then(In::as_arr).is_none());
        let stops = (stranger || unbound) && raw.as_deref() != Some("0");
        let mut copied_key = None;
        let on = ok.is_some() && !busy && !stops && if own { changes } else { !reading && (calls.is_some() || raw.is_some()) };
        let out = sheet::show(
            ctx,
            sheet::Spec::new("fund-allow", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::WlAdjust), &chain_name);
                let copied = fields::rows(ui, |ui, f| f.info(ui, t(if by { Key::SetCoWallet } else { Key::WlVault }), card::Show::Short(&fund)));
                tell_copied(ui.ctx(), copied);
                match &seen {
                    None => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                    Some(Err(e)) => Self::sheet_said(ui, "fund-allow-unread", Some(e)),
                    Some(Ok(v)) => {
                        copied_key = if by { None } else { bound_view(ui, v, &self.shell.desk.addr) };
                        if stranger {
                            ui.add_space(miknah_ui::metrics::CARD_GAP);
                            states::err_box(ui, "fund-bound", t(Key::HnBoundStop), t(Key::HnBoundStopSay), "", "");
                        } else if unbound {
                            ui.add_space(miknah_ui::metrics::CARD_GAP);
                            states::note_box(ui, t(Key::HnBoundUnread));
                        }
                        fields::stack(ui, |ui, st| {
                            let look = fields::Look { mono: true, bad, ..Default::default() };
                            st.field(ui, t(Key::WlAllowance), None, None, |ui, w| {
                                let unit = |ui: &mut egui::Ui| {
                                    ui.add_space(tk::S2);
                                    let _ = paint::text(ui, &name, Type::Note, c(C::Ink2));
                                    ui.add_space(tk::S1);
                                };
                                let _ = fields::joined(ui, &mut amount, "", w, look, Some(unit));
                            });
                        });
                        fields::rows(ui, |ui, f| {
                            if drawn.rows.is_empty() {
                                let _ = f.info(ui, t(Key::WlPool), card::Show::Empty(t(Key::Nothing)));
                            } else {
                                f.fold(ui, "fund-allow-pool", t(Key::WlPool), &drawn.total, |ui, f| {
                                    for (title, sub, v) in &drawn.rows {
                                        let _ = f.line(ui, None, title, sub, false, false, c(C::Ink), |ui| paint::text(ui, v, Type::MonoSmall, c(C::Ink2)));
                                    }
                                });
                            }
                            if let Some(w) = fee.as_ref().filter(|_| own && !by) {
                                let _ = f.line(ui, None, t(Key::WlFee), "", false, false, c(C::Ink), |ui| miknah_ui::layer::amount_tip(ui.label(egui::RichText::new(&w.shown).font(Type::Mono.font()).color(c(C::Ink2))), w));
                            }
                        });
                    }
                }
                match &calls {
                    Some(Ok(all)) if all.is_empty() => states::okline(ui, Mark::Ok, t(Key::WlVaultNothing)),
                    Some(Ok(all)) => {
                        for (i, call) in all.iter().enumerate() {
                            card::form(ui, |ui, f| {
                                if f.act(ui, &fill1(Key::WlVaultCall, &(i + 1).to_string()), "", key::Key::new(t(Key::WlOpenVault), Role::Secondary)).clicked() {
                                    open_uri = Some(call.uri.clone());
                                }
                                if call.binds {
                                    f.note(ui, t(Key::WlVaultBindNote));
                                }
                                f.free(ui, |ui| ui.vertical_centered(|ui| qr_plate(ui, &call.uri)));
                                let rows = [("to", Val::mono(call.to.clone())), ("data", Val::mono(call.data.clone()))];
                                let (detail, widest) = detail_rows_of(ui, &rows);
                                let copied = f.details(ui, &format!("fund-call-{i}"), t(Key::ToastDetail), &detail, widest);
                                tell_copied(ui.ctx(), copied);
                            });
                        }
                    }
                    Some(Err(e)) => Self::sheet_said(ui, "fund-allow-calls", Some(e)),
                    None => {}
                }
                Self::sheet_said(ui, "fund-allow-said", said.as_ref());
            },
            |ui, ()| {
                let phase = if busy || (!own && reading && ok.is_some()) { Phase::Busy { frac: None } } else { Phase::Idle };
                let go = key::show(ui, key::Key::new(word, role).enabled(on).phase(phase)).clicked();
                let change = stranger && key::key(ui, t(Key::HnChangeVault), Role::Primary, !busy).clicked();
                let back = foot_cancel(ui, true);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, note, bad));
                (go, back, change)
            },
        );
        let (go, back, change) = out.foot;
        tell_copied(ctx, copied_key);
        if change {
            return Some(Go::Next(Card::Fund { text: String::new() }));
        }
        let _ = lang;
        if let Some(u) = open_uri {
            self.wallet_opened(&u);
        }
        if amount != typed_text.clone().unwrap_or(plain) {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Allow { chain, token: token.to_string(), text: Some(amount.clone()) });
        }
        if back || out.esc {
            return Some(Go::Close);
        }
        if !go {
            return None;
        }
        let mut args = vec![("chain", chain.to_string()), ("token", token.to_string()), ("amount-text", amount.trim().to_string())];
        if own {
            args.push(("send", "true".into()));
            return Some(Go::Step(Step::FundAllow, args));
        }
        if calls.is_some() {
            self.shell.desk.held.funds = None;
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head: t(Key::WlReread).to_string(), next: String::new(), detail: None });
            return Some(Go::Close);
        }
        let given: Vec<(&str, &str)> = args.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.step(Step::FundBind, &given);
        None
    }

    fn wallet_opened(&mut self, uri: &str) {
        let now = self.ux.now;
        match crate::house::platform::open_wallet(uri) {
            Ok(()) => self.toasts.say(t(Key::WlVaultHanded), Tone::Note, now),
            Err(e) => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: t(Key::WlVaultNoApp).to_string(), next: String::new(), detail: Some(e) }),
        }
    }

    pub(super) fn sheet_go<B>(ctx: &egui::Context, id: &str, width: f32, go: (&str, Role, bool, &str), busy: bool, body: impl FnOnce(&mut egui::Ui) -> B) -> (B, bool, bool) {
        let (word, role, on, why) = go;
        let out = sheet::show(ctx, sheet::Spec::new(id, width), &mut (), |ui, ()| body(ui), |ui, ()| {
            let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
            let go = key::show(ui, key::Key::new(word, role).enabled(on).phase(phase).why(why)).clicked();
            (go, foot_cancel(ui, true))
        });
        (out.body, out.foot.0, out.foot.1 || out.esc)
    }
}

fn bound_view(ui: &mut egui::Ui, v: &In, me: &str) -> Option<String> {
    let all = v.get("boundKeys").and_then(In::as_arr).unwrap_or(&[]);
    let mut copied = None;
    if all.is_empty() {
        return copied;
    }
    fields::stack(ui, |ui, st| {
        st.field(ui, t(Key::HnBound), None, None, |ui, _| {
            fields::rows(ui, |ui, f| {
                for k in all {
                    let (key, label) = (text(k, "key"), text(k, "label"));
                    let (lead, title, sub) = match text(k, "known").as_str() {
                        "own" => (Mark::Ok, label, t(if key.eq_ignore_ascii_case(me) { Key::IdPrimaryThis } else { Key::IdKindExisting })),
                        "book" => (Mark::Warn, label, t(Key::HnBoundBook)),
                        _ => (Mark::Bad, t(Key::HnBoundUnknown).to_string(), ""),
                    };
                    f.key(("bound", &key));
                    let ink = if lead == Mark::Bad { c(C::BadInk) } else { c(C::Ink) };
                    copied = f.line(ui, Some(card::Lead::Mark(lead)), &title, sub, false, false, ink, |ui| super::docs::copy_as(ui, &miknah_contracts::table::short(&key), &key)).1.or(copied.take());
                }
            });
        });
    });
    copied
}

struct Pool {
    rows: Vec<(String, String, String)>,
    total: String,
}

fn pool_rows(seen: Option<&In>, figure: &dyn Fn(&str) -> String, name: &str) -> Pool {
    let list = |k: &str| seen.and_then(|v| v.get("inUse")).and_then(|u| u.get(k)).and_then(In::as_arr).unwrap_or(&[]);
    let titled = |r: &In, other: &str| Some(text(r, "title")).filter(|t| !t.is_empty()).unwrap_or_else(|| miknah_contracts::table::short(&text(r, other)));
    let mut rows: Vec<(String, String, String)> = list("contracts").iter().map(|r| (titled(r, "instance"), text(r, "number"), String::new())).collect();
    rows.extend(list("offers").iter().map(|r| (titled(r, "id"), t(Key::WlOfferWaiting).to_string(), format!("{} {name}", figure(&text(r, "amount"))))));
    let sum = seen.map(|v| (text(v, "allowance"), text(v, "balance"), text(v, "available")));
    let total = match sum {
        Some(_) if !list("offers").is_empty() => {
            let all = list("offers").iter().fold(miknah_terms::u256::U256::ZERO, |x, r| miknah_terms::u256::U256::from_dec(&text(r, "amount")).map_or(x, |a| miknah_standard::ladder::plus(&x, &a)));
            format!("{} {name}", figure(&all.to_dec()))
        }
        _ => String::new(),
    };
    Pool { rows, total }
}

pub(in crate::window) fn qr_plate(ui: &mut egui::Ui, text: &str) {
    let id = egui::Id::new(("miknah-qr", text));
    let code = ui.ctx().data_mut(|d| d.get_temp::<Option<std::sync::Arc<miknah_qr::Code>>>(id)).flatten().or_else(|| {
        let c = miknah_qr::encode(text.as_bytes()).map(std::sync::Arc::new);
        ui.ctx().data_mut(|d| d.insert_temp(id, c.clone()));
        c
    });
    match code {
        Some(code) => {
            paint::qr(ui, &code.modules, miknah_ui::house::QR_SIDE);
        }
        None => states::hint_ex(ui, t(Key::QrNotMade), true),
    }
}
