use super::card_sheets::{Card, Go};
use super::docs::size_of;
use super::paper::*;
use super::*;
use crate::house::papers::{rows, text};
use crate::house::term::Of;
use miknah_export::complaint::Kind;
use miknah_literals::json::In;

const PICK_W: f32 = 200.0;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct Form {
    pub of: Of,
    pub title: String,
    pub judge: String,
    pub guild: String,
    pub text: String,
    pub files: Vec<(Kind, String, u64)>,
    pub dir: String,
}

fn kind_word(k: Kind) -> &'static str {
    t(match k {
        Kind::Dispatch => Key::CpKindDispatch,
        Kind::Pass => Key::CpKindPass,
        Kind::AuditInput => Key::CpKindAuditInput,
        Kind::Other => Key::CpKindOther,
    })
}

fn guild_name(g: &In) -> String {
    let card = g.get("card").map(|c| text(c, "name")).filter(|n| !n.is_empty());
    card.unwrap_or_else(|| t(Key::CandsGuild).to_string())
}

impl Win {
    pub(super) fn complain_sheet(&mut self, ctx: &egui::Context, was: Form) -> Option<Go> {
        let mut form = was.clone();
        if let Some((_, at)) = self.shell.desk.held.export.written.clone().filter(|_| self.shell.desk.held.export.me == self.shell.desk.addr) {
            return self.complain_done(ctx, &was, &at);
        }
        let mut args = form.of.args();
        if !form.judge.is_empty() {
            args.push(("judge", form.judge.clone()));
        }
        self.shell.plan("complaint-open", &args);
        let got = self.shell.planned_for("complaint-open", &args).map(|p| p.got.clone());
        let row = got.as_ref().and_then(|r| r.as_ref().ok()).and_then(|v| v.get("complaint")).cloned();
        let judge = row.as_ref().map(|r| text(r, "judge")).unwrap_or_default();
        let judges: Vec<String> = row.as_ref().map(|r| rows(r, "judges").iter().filter_map(In::as_str).map(str::to_string).collect()).unwrap_or_default();
        let guilds: Vec<In> = row.as_ref().map(|r| rows(r, "guilds").to_vec()).unwrap_or_default();
        let at = |g: &In| text(g, "address");
        if !guilds.iter().any(|g| at(g) == form.guild) {
            form.guild = guilds.first().map(at).unwrap_or_default();
        }
        let shown = guilds.iter().find(|g| at(g) == form.guild).cloned();
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let why = if form.text.trim().is_empty() { t(Key::CpNeedText) } else if form.dir.is_empty() { t(Key::SlNoDir) } else { "" };
        let (mut add, mut gone, mut home) = (false, None, None);
        let out = sheet::show(
            ctx,
            sheet::Spec::new(crate::house::export::SHEET_COMPLAIN, tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::OrdersComplain), &form.title);
                let Some(_) = &row else {
                    match &got {
                        Some(Err(s)) => states::banner(ui, states::Banner::Warn, &crate::house::docs::refused_line(s), |_| ()),
                        _ => states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO),
                    }
                    return;
                };
                if judges.len() > 1 {
                    card::section(ui, t(Key::CpJudge), "", |ui| {
                        card::form(ui, |ui, f| {
                            for j in &judges {
                                f.key(("judge", j));
                                let on = *j == judge;
                                if f.line(ui, on.then_some(card::Lead::Mark(Mark::Ok)), &crate::house::deals::judge_name(&self.shell, j), &short(j), true, true, c(C::Ink), |_| ()).0.clicked() {
                                    form.judge = j.clone();
                                }
                            }
                        });
                    });
                }
                let copied = fields::rows(ui, |ui, f| {
                    let a = if judges.len() > 1 { None } else { f.info(ui, t(Key::CpJudge), card::Show::CopyAs(&crate::house::deals::judge_name(&self.shell, &judge), &judge)) };
                    if guilds.is_empty() {
                        let _ = f.info(ui, t(Key::CpTo), card::Show::Mark(Mark::Warn, t(Key::CpNotOnAny)));
                    }
                    a
                });
                tell_copied(ui.ctx(), copied);
                if guilds.is_empty() {
                    return;
                }
                let mut told = None;
                card::section(ui, t(Key::CpTo), "", |ui| {
                    card::form(ui, |ui, f| {
                        for g in &guilds {
                            f.key(("guild", at(g)));
                            let name = guild_name(g);
                            let on = at(g) == form.guild;
                            if guilds.len() == 1 {
                                told = f.info(ui, &name, card::Show::CopyAs(&short(&at(g)), &at(g)));
                            } else if f.line(ui, on.then_some(card::Lead::Mark(Mark::Ok)), &name, &short(&at(g)), true, true, c(C::Ink), |_| ()).0.clicked() {
                                form.guild = at(g);
                            }
                        }
                        if let Some(h) = shown.as_ref().and_then(|g| g.get("card")).map(|x| text(x, "home")).filter(|h| !h.is_empty()) {
                            if f.go(ui, t(Key::CandsHome), h.trim_start_matches("https://"), true, "").clicked() {
                                home = Some(h);
                            }
                        }
                    });
                });
                tell_copied(ui.ctx(), told);
                fields::stack(ui, |ui, st| st.field(ui, t(Key::CpText), None, None, |ui, _| miknah_ui::input::area_hint(ui, &mut form.text, 5, t(Key::CpTextHint))));
                card::section(ui, t(Key::CpFiles), "", |ui| {
                    card::form(ui, |ui, f| {
                        for (i, (k, p, n)) in form.files.iter_mut().enumerate() {
                            f.key(("cp-file", i));
                            let name = std::path::Path::new(p.as_str()).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone());
                            let _ = f.line(ui, Some(card::Lead::Glyph(Glyph::File)), &name, &size_of(*n), true, false, c(C::Ink), |ui| {
                                if key::key(ui, t(Key::KitRemove), Role::Plain, true).clicked() {
                                    gone = Some(i);
                                }
                                let items: Vec<menu::Item> = Kind::ALL.iter().map(|x| menu::Item::Row(menu::Row { label: kind_word(*x), check: Some(x == k), ..Default::default() })).collect();
                                if let Some(j) = menu::menu_key(ui, &format!("cp-kind-{i}"), kind_word(*k), false, PICK_W, &items) {
                                    *k = Kind::ALL[j];
                                }
                            });
                        }
                        add = f.add_row(ui, t(Key::CpAddFile)).clicked();
                    });
                });
                fields::rows(ui, |ui, f| f.folder(ui, t(Key::SlTo), &form.dir, t(Key::PickNone)));
                Self::sheet_said(ui, "complain-said", said.as_ref());
            },
            |ui, ()| {
                if guilds.is_empty() {
                    return (false, None, foot_leave(ui, t(Key::ToastClose), true));
                }
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let go = key::show(ui, key::Key::new(t(Key::CpWrite), Role::Commit).enabled(why.is_empty() && !busy).phase(phase).why(why)).clicked();
                (go, foot_pick(ui, "complain", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if let Some(i) = gone {
            form.files.remove(i);
        }
        if let Some(p) = path_answer(ctx, egui::Id::new("complain-file"), add, crate::platform::Pick::File) {
            if !form.files.iter().any(|(_, x, _)| *x == p) {
                let n = crate::house::post::weighs(&p);
                form.files.push((Kind::Other, p, n));
            }
        }
        if let Some(d) = picked {
            form.dir = d;
        }
        if let Some(h) = home {
            self.open_link(&h);
        }
        if format!("{form:?}") != format!("{was:?}") {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::Complain(Box::new(form)));
            return None;
        }
        if go {
            let mut args = form.of.args();
            args.extend([("judge", judge), ("guild", form.guild), ("text", form.text), ("out", form.dir)]);
            args.extend(form.files.iter().map(|(k, p, _)| ("attach", format!("{}:{p}", k.word()))));
            return Some(Go::Step(Step::ComplaintWrite, args));
        }
        (back || out.esc).then_some(Go::Close)
    }

    fn complain_done(&mut self, ctx: &egui::Context, form: &Form, at: &str) -> Option<Go> {
        let dir = std::path::Path::new(at).parent().map(|d| d.display().to_string()).unwrap_or_default();
        let name = std::path::Path::new(at).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let to = self.shell.desk.held.export.written.as_ref().map(|(g, _)| g.rsplit(':').next().map(|a| self.shell.name_of(a)).unwrap_or_default()).unwrap_or_default();
        let out = sheet::show(
            ctx,
            sheet::Spec::new("complain-done", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::OrdersComplain), &form.title);
                states::banner(ui, states::Banner::Ok, t(Key::PhoneCpWritten), |_| ());
                fields::rows(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::CpTo), card::Show::Text(&to));
                    let _ = f.info(ui, t(Key::CpFolder), card::Show::Mono(&dir));
                    let _ = f.info(ui, t(Key::OrdersFileSheet), card::Show::Mono(&name));
                });
            },
            |ui, ()| (key::key(ui, t(Key::ReShow), Role::Secondary, true).clicked(), foot_leave(ui, t(Key::WizFinish), true)),
        );
        if out.foot.0 {
            self.reveal(at);
        }
        if out.foot.1 || out.esc {
            self.shell.desk.held.export.written = None;
            return Some(Go::Close);
        }
        None
    }
}
