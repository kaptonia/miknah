use super::card_sheets::{Card, Go};
use super::paper::short;
use super::*;
use crate::house::papers::Made;
use miknah_draft::send::{self, Row};

const HEX_HINT: &str = "0x\u{2026}";

const PICK_MIN_W: f32 = 280.0;

#[derive(Clone, Default)]
pub(super) struct Names {
    book: Option<crate::house::addrbook::Book>,
    me: String,
}

impl Names {
    fn picks(&self) -> Vec<(String, String)> {
        let all = self.book.as_ref().map(|b| b.list()).unwrap_or_default();
        all.iter().filter(|e| !e.address.eq_ignore_ascii_case(&self.me)).map(|e| (e.label.clone(), e.address.clone())).collect()
    }

    fn line(&self, typed: &str) -> Option<(String, bool)> {
        let b = self.book.as_ref()?;
        if let Some(n) = b.label(typed.trim()) {
            return Some((n.to_string(), false));
        }
        b.near(typed.trim()).map(|(_, n)| (fill1(Key::BookLike, n), true))
    }
}

pub(super) fn who_field(ui: &mut egui::Ui, st: &mut fields::Stack, label: &str, a: &mut String, bad: Option<&str>, names: &Names) {
    let picks = names.picks();
    let trails: Vec<String> = picks.iter().map(|(_, a)| short(a)).collect();
    let line = bad.map(|b| (b.to_string(), true)).or_else(|| names.line(a));
    let look = fields::Look { mono: true, bad: bad.is_some(), ..Default::default() };
    let hit = st.field(ui, label, None, line.as_ref().map(|(s, b)| (s.as_str(), *b)), |ui, w| {
        let items: Vec<menu::Item> = picks.iter().zip(&trails).map(|((n, _), t)| menu::Item::Row(menu::Row { label: n, trail: t, ..Default::default() })).collect();
        let book = |ui: &mut egui::Ui| menu::inner_menu_key(ui, "pay-pick", t(Key::NavAddrbook), PICK_MIN_W, &items);
        if items.is_empty() { fields::line(ui, a, HEX_HINT, w, look); None } else { fields::joined(ui, a, HEX_HINT, w, look, Some(book)).1.flatten() }
    });
    if let Some((_, x)) = hit.and_then(|i| picks.get(i)) {
        a.clone_from(x);
    }
}

impl Win {
    pub(super) fn names(&self) -> Names {
        Names { book: self.own_book(), me: self.shell.desk.addr.clone() }
    }

    pub(super) fn cand_add(&mut self, ctx: &egui::Context, guild: bool, mut at: String, mut label: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let ready = !at.trim().is_empty() && !label.trim().is_empty() && !busy;
        let hint = if guild { miknah_cands::table::pointer_hint(miknah_vault::chains::trade_chains(&self.shell.settings).first().copied().unwrap_or(1)) } else { HEX_HINT.to_string() };
        let (changed, go, back) = Self::sheet_go(ctx, "cand-add", tk::SHEET_W, (t(Key::ReadNetAdd), Role::Primary, ready, ""), busy, |ui| {
            Self::sheet_head(ui, t(if guild { Key::CandsAddGuild } else { Key::CandsAddJudge }), "");
            let changed = fields::stack(ui, |ui, st| {
                let look = fields::Look { mono: true, ..Default::default() };
                let a = st.field(ui, t(if guild { Key::CandsPointer } else { Key::Address }), None, None, |ui, w| fields::line(ui, &mut at, &hint, w, look)).changed();
                let b = st.field(ui, t(Key::IdLabel), None, None, |ui, w| fields::line(ui, &mut label, "", w, fields::Look::default())).changed();
                a || b
            });
            Self::sheet_said(ui, "cand-add-said", said.as_ref());
            changed
        });
        if changed {
            self.hx.up.card = Some(Card::CandAdd { guild, at: at.clone(), label: label.clone() });
        }
        if go {
            let kind = if guild { "guild" } else { "judge" };
            return Some(Go::Step(Step::CandAdd, vec![("kind", kind.into()), ("candidate", at.trim().to_string()), ("label", label.trim().to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn cand_name_sheet(&mut self, ctx: &egui::Context, address: &str, mut label: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let ready = !label.trim().is_empty() && !busy;
        let (changed, go, back) = Self::sheet_go(ctx, "cand-name", tk::SHEET_W, (t(Key::CandsSaveLabel), Role::Primary, ready, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::CandsRename), "");
            let changed = fields::stack(ui, |ui, st| st.field(ui, t(Key::IdLabel), None, None, |ui, w| fields::line(ui, &mut label, "", w, fields::Look::default())).changed());
            Self::sheet_said(ui, "cand-name-said", said.as_ref());
            changed
        });
        if changed {
            self.hx.up.card = Some(Card::CandName { address: address.to_string(), label: label.clone() });
        }
        if go {
            return Some(Go::Step(Step::CandRename, vec![("candidate", address.to_string()), ("label", label.trim().to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn cand_del(&mut self, ctx: &egui::Context, address: &str, label: &str, used: usize) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let ((), go, back) = Self::sheet_go(ctx, "cand-del", tk::SHEET_W, (t(Key::KitRemove), Role::Danger, !busy, ""), busy, |ui| {
            Self::sheet_head(ui, t(Key::KitRemove), "");
            fields::rows(ui, |ui, f| {
                let _ = f.info(ui, t(Key::IdLabel), card::Show::Text(label));
                if used > 0 {
                    let _ = f.info(ui, t(Key::CdUsedIn), card::Show::Mark(Mark::Warn, &fill1(Key::CdUsedN, &used.to_string())));
                }
            });
            Self::sheet_said(ui, "cand-del-said", said.as_ref());
        });
        if go {
            return Some(Go::Step(Step::CandRemove, vec![("candidate", address.to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn tpl_del(&mut self, ctx: &egui::Context, id: &str, title: &str) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let paying = self.shell.desk.seat() == crate::house::shell::Seat::Paying;
        let held = said.as_ref().filter(|s| s.name == "E_TEMPLATE_USED").map(|s| s.detail.chars().filter(char::is_ascii_digit).collect::<String>());
        let on = !busy && held.is_none();
        let ((), go, back) = Self::sheet_go(ctx, "tpl-del", tk::SHEET_W, (t(Key::SetRemove), Role::Danger, on, t(Key::TpHeldWhy)), busy, |ui| {
            Self::sheet_head(ui, t(Key::TpDeleteAsk), "");
            kv::kv(ui, &[(t(Key::PpTemplates), kv::Val::text(title))]);
            match &held {
                Some(n) => {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::note_box(ui, &fill1(Key::TpHeldN, n));
                }
                None if paying => {
                    ui.add_space(miknah_ui::metrics::CARD_GAP);
                    states::note_box(ui, t(Key::TpDraftsStand));
                }
                None => Self::sheet_said(ui, "tpl-del-said", said.as_ref()),
            }
        });
        if go {
            return Some(Go::Step(Step::TplRemove, vec![("id", id.to_string())]));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn draft_send(&mut self, ctx: &egui::Context, id: &str, title: &str, mut rows: Vec<String>) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let fund = self.shell.ours().and_then(|o| o.ways.ok()).is_some_and(|w| w.fund.set().is_some());
        let was = rows.clone();
        let (me, names) = (self.shell.desk.addr.clone(), self.names());
        let judged = send::rows(&rows, &me);
        let to = send::ready(&judged);
        let n = to.as_ref().map_or(0, Vec::len);
        let word = if n > 1 { fill1(Key::DrMakeN, &n.to_string()) } else { t(Key::DrMake).to_string() };
        let why = t(if fund { Key::DrNoAddr } else { Key::DrNoVault });
        let (more, go, back) = Self::sheet_go(ctx, "draft-send", tk::SHEET_WIDE, (&word, Role::Primary, to.is_some() && fund && !busy, why), busy, |ui| {
            Self::sheet_head(ui, t(Key::TpSendDraft), title);
            let mut more = false;
            fields::stack(ui, |ui, st| {
                for (i, r) in rows.iter_mut().enumerate() {
                    let bad = match &judged[i] {
                        Row::Empty | Row::Good(_) => None,
                        Row::NotAnAddress => Some(t(Key::NetSaidBadAddress).to_string()),
                        Row::SameAs(j) => Some(fill1(Key::DrRowSame, &(j + 1).to_string())),
                        Row::Myself => Some(t(Key::DrRowMe).to_string()),
                    };
                    let label = if i == 0 { t(Key::IdSeatAuthor).to_string() } else { format!("{} {}", t(Key::IdSeatAuthor), i + 1) };
                    ui.push_id(("draft-to", i), |ui| who_field(ui, st, &label, r, bad.as_deref(), &names));
                }
            });
            if rows.len() < send::AT_ONCE {
                more = miknah_ui::house::quiet_link(ui, t(Key::DrAddOne));
            }
            ui.add_space(miknah_ui::metrics::CARD_GAP);
            states::note_box(ui, t(Key::DrNote));
            Self::sheet_said(ui, "draft-send-said", said.as_ref());
            more
        });
        for i in 0..rows.len() {
            send::pasted(&mut rows, i);
        }
        if more {
            rows.push(String::new());
        }
        if rows != was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::DraftSend { id: id.to_string(), title: title.to_string(), rows });
        }
        if let Some(to) = to.filter(|_| go) {
            self.shell.papers().title = title.to_string();
            return Some(Go::Step(Step::DraftMake, std::iter::once(("id", id.to_string())).chain(to.into_iter().map(|a| ("serving", a))).collect()));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn draft_sent(&mut self, ctx: &egui::Context) {
        let made: Vec<Made> = self.shell.papers().made.clone();
        if made.is_empty() {
            return;
        }
        let title = self.shell.papers().title.clone();
        let inside = self.shell.desk.held.papers.ed.as_ref().map_or(0, |e| e.held.files.len());
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Paper);
        let many = made.len() > 1;
        let head = if many { fill1(Key::DrReadyN, &made.len().to_string()) } else { t(Key::DrReady).to_string() };
        let saved = made.iter().all(|m| m.file.is_some());
        let out = sheet::show(
            ctx,
            sheet::Spec::new("draft-sent", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, &head, &title);
                for m in &made {
                    let mark = if many { m.serving.get(2..10).unwrap_or_default() } else { "" };
                    let name = m.file.as_ref().and_then(|f| std::path::Path::new(f).file_name()).map_or_else(|| miknah_file::names::draft(crate::house::papers::tongue(), &title, mark), |n| n.to_string_lossy().into_owned());
                    let mut sub = crate::house::shown::figure::size_say(m.bytes);
                    if inside > 0 {
                        sub += &format!(" \u{b7} {}", fill1(Key::DrInside, &inside.to_string()));
                    }
                    let _ = drop::file_row(ui, &m.id, &name, &sub, false, "");
                    let copied = fields::rows(ui, |ui, f| f.info(ui, t(Key::IdSeatAuthor), card::Show::CopyAs(&short(&m.serving), &m.serving)));
                    tell_copied(ui.ctx(), copied);
                }
                ui.add_space(miknah_ui::metrics::CARD_GAP);
                states::note_box(ui, t(Key::DrGive));
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let word = t(if many { Key::DrSavedAll } else { Key::TpSaveFile });
                let asked = key::show(ui, key::Key::new(word, if saved { Role::Secondary } else { Role::Primary }).enabled(!busy).phase(phase)).clicked();
                let dir = path_answer(ui.ctx(), egui::Id::new("draft-sent-save"), asked, crate::platform::Pick::Folder);
                (dir, foot_leave(ui, t(Key::WizFinish), !busy))
            },
        );
        let (dir, done) = out.foot;
        if let Some(dir) = dir {
            let ids: Vec<&str> = made.iter().map(|m| m.id.as_str()).collect();
            let args: Vec<(&str, &str)> = ids.iter().map(|id| ("id", *id)).chain([("out", dir.as_str())]).collect();
            self.step(Step::DraftSave, &args);
        } else if done || out.esc {
            self.shell.papers().made.clear();
            self.shell.papers().seg = 1;
        }
    }
}
