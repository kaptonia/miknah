use super::card_sheets::{Card, Go};
use super::contracts::named_title;
use super::docs::size_of;
use super::paper::*;
use super::*;
use crate::house::deals::party;
use crate::house::export::{item_said, pieces, step_said, Done, Tab};
use crate::house::papers::{number, rows, text};
use crate::house::term::Of;
use miknah_contracts::table::{At as Stood, Row};
use miknah_literals::json::In;
use miknah_terms::derive::Party;

const PAGE_GAP: f32 = 16.0;
const PAPER_W: f32 = 880.0;

#[derive(Clone, Debug, Default)]
pub(in crate::window) struct Pick {
    pub q: String,
    pub range: (String, String),
    pub sel: Option<Of>,
}

pub(super) fn of_row(r: &Row) -> Of {
    Of::new(r.chain, &r.instance)
}

fn began(r: &Row) -> Option<u64> {
    match &r.at {
        Stood::Stands(s) => Some(s.live.status.t0).filter(|t| *t > 0),
        _ => None,
    }
}

fn flag(v: &In, k: &str) -> usize {
    rows(v, k).len()
}

impl Win {
    fn contract_line(&self, r: &Row) -> (String, String) {
        let me = party(self.shell.desk.seat());
        let head = format!("{} \u{b7} {}", named_title(r.title.as_deref()), if r.other.is_empty() { short(&r.instance) } else { self.shell.name_of(&r.other) });
        let word = r.word(me).map(|w| t(super::contracts::state_say(w, me == Party::Serving).0).to_string());
        let day = began(r).map(|at| fill1(Key::KwSince, &miknah_contracts::when::day(at)));
        (head, word.into_iter().chain(day).collect::<Vec<_>>().join(" \u{b7} "))
    }

    fn all_contracts(&self) -> Option<Result<Vec<Row>, crate::house::parts::Said>> {
        self.shell.desk.held.deals.table.as_ref().map(|t| t.as_ref().map(|t| t.rows.clone()).map_err(Clone::clone))
    }

    pub(super) fn export_seg(&mut self, ui: &mut egui::Ui) {
        let at = usize::from(self.shell.exports().tab == Tab::Statement);
        let cells = [Key::AcDossierRow, Key::DxStatement].map(|k| miknah_ui::seg::Cell { text: t(k), count: None });
        if let Some(i) = miknah_ui::seg::seg(ui, "export-seg", &cells, at) {
            self.step(Step::ExTab, &[("v", if i == 0 { Tab::Dossier } else { Tab::Statement }.name())]);
        }
    }

    pub(super) fn export_page(&mut self, ui: &mut egui::Ui) {
        let h = self.shell.exports().clone();
        let busy = self.shell.tasks.in_flight(crate::task::Kind::Export);
        let all = match self.all_contracts() {
            None => {
                card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO));
                return;
            }
            Some(Err(s)) => {
                states::err_box(ui, "export", &crate::house::docs::refused_line(&s), "", t(Key::U3RawError), &format!("{} \u{b7} {}", s.name, s.detail));
                return;
            }
            Some(Ok(rows)) => rows,
        };
        if let Some(line) = self.unread_chains() {
            states::banner(ui, states::Banner::Warn, &line, |_| ());
        }
        if all.is_empty() && !self.shell.tasks.in_flight(crate::task::Kind::Contracts) {
            card::card(ui, |ui| states::empty(ui, Glyph::House(miknah_ui::page_marks::PageMark::Upload), t(Key::ExNoneYet)));
            return;
        }
        let chosen = h.sel.as_ref().and_then(|k| all.iter().find(|r| of_row(r) == *k));
        let (mut pick, mut place) = (false, false);
        card::section(ui, t(Key::QueueColContract), "", |ui| {
            card::form(ui, |ui, f| {
                let keys = |ui: &mut egui::Ui, word: Key, pick: &mut bool, place: &mut bool| {
                    *place = key::key(ui, t(Key::IdExportGroup), Role::Guide, chosen.is_some() && !busy).clicked();
                    *pick = key::key(ui, t(word), Role::Secondary, !busy).clicked();
                };
                match chosen {
                    Some(r) => {
                        let (head, sub) = self.contract_line(r);
                        let _ = f.line(ui, None, &head, &sub, false, false, c(C::Ink), |ui| keys(ui, Key::ExChange, &mut pick, &mut place));
                    }
                    None => {
                        let _ = f.line(ui, None, t(Key::ExNoPick), "", false, false, c(C::Ink3), |ui| keys(ui, Key::ExChoose, &mut pick, &mut place));
                    }
                }
            });
        });
        let head = t(if h.tab == Tab::Dossier { Key::ExContents } else { Key::DxStatement });
        if busy {
            card::section(ui, head, "", |ui| card::card(ui, |ui| states::skeleton_lines(ui, &miknah_ui::house::SKELETON_TWO)));
        } else if let Some(d) = h.result() {
            let d = d.clone();
            card::section(ui, head, "", |ui| self.export_done(ui, &d, &mut place));
        }
        if pick {
            self.card_open(Some(Card::ExPick(Box::new(Pick { sel: h.sel.clone(), ..Pick::default() }))));
        }
        if place {
            let dir = self.shell.export_dir();
            self.card_open(Some(Card::ExPlace { dir }));
        }
    }

    pub(super) fn reveal(&mut self, at: &str) {
        if let Err(e) = crate::house::platform::reveal(at) {
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: e, next: String::new(), detail: None });
        }
    }

    fn export_done(&mut self, ui: &mut egui::Ui, d: &Done, place: &mut bool) {
        let v = match &d.got {
            Ok(v) => v,
            Err(e) => {
                export_refused(ui, d, &e.0, &e.1, place);
                return;
            }
        };
        let (mut show, mut open) = (None, false);
        let coin = v.get("statement").map(|x| self.coin(d.of.chain, &text(x, "token"))).unwrap_or_default();
        card::form(ui, |ui, f| {
            if d.tab == Tab::Dossier {
                let counts = v.get("counts").cloned().unwrap_or(In::Null);
                let of = |k: &str| number(&counts, k).to_string();
                let clean = number(&counts, "unread") == 0;
                let sub = miknah_vault::lang::fill3(Key::DxCounts, &of("pass"), &of("mismatch"), &of("unread"));
                f.summary(ui, if clean { Glyph::Ok } else { Glyph::Warn }, if clean { card::Tint::Ok } else { card::Tint::Warn }, t(if clean { Key::ExDoneOk } else { Key::ExDoneSome }), None, &sub, |_| ());
                let self_check = v.get("selfcheck").cloned().unwrap_or(In::Null);
                let _ = f.info(ui, t(Key::ExTermsSig), card::Show::Mark(Mark::Ok, t(Key::ExHas)));
                let _ = f.info(ui, t(Key::MdChain), card::Show::Mark(Mark::Ok, &fill1(Key::ExLinksN, &(number(&self_check, "amendments") + 1).to_string())));
                let _ = f.info(ui, t(Key::WlTxsHead), card::Show::Mark(Mark::Ok, &fill1(Key::ExTxsAll, &number(v, "transactions").to_string())));
                let end = text(v, "terminal");
                let ended = miknah_export::transcript::ended(&end);
                let _ = f.info(ui, t(Key::DxEnd), if end.is_empty() { card::Show::Empty(&ended) } else { card::Show::Mark(Mark::Ok, &ended) });
                let rulings = number(v, "rulings");
                let _ = if rulings > 0 { f.info(ui, t(Key::CdRuling), card::Show::Mark(Mark::Ok, &fill1(Key::RoCopiesN, &rulings.to_string()))) } else { f.info(ui, t(Key::CdRuling), card::Show::Empty(t(Key::ExNoRuling))) };
                let manifests = number(v, "manifests");
                let _ = if manifests > 0 { f.info(ui, t(Key::CoManifest), card::Show::Text(&fill1(Key::RoCopiesN, &manifests.to_string()))) } else { f.info(ui, t(Key::CoManifest), card::Show::Empty(t(Key::Nothing))) };
                let retired = number(v, "retiredAmendment");
                if retired > 0 {
                    let _ = f.info(ui, t(Key::CardSeq), card::Show::Mark(Mark::Warn, &fill1(Key::ExRetired, &retired.to_string())));
                }
                let _ = f.info(ui, t(Key::DxChainCheck), card::Show::Pill(t(if clean { Key::PlPass } else { Key::DxUnread }), if clean { PillTone::Ok } else { PillTone::Warn }));
                for x in rows(v, "report").iter() {
                    let _ = f.info(ui, &item_said(x), card::Show::Mark(Mark::Warn, t(Key::DxUnread)));
                }
            } else {
                f.summary(ui, Glyph::Ok, card::Tint::Ok, t(Key::ExDoneSheet), None, "", |_| ());
                let st = v.get("statement").cloned().unwrap_or(In::Null);
                let sums = v.get("sums").cloned().unwrap_or(In::Null);
                let dec = |k: &str| miknah_terms::u256::U256::from_dec(&text(&sums, k)).map(|x| super::docs::dec(&x, &coin)).unwrap_or_default();
                let end = text(&st, "state");
                let ended = miknah_export::transcript::ended(&end);
                let _ = f.info(ui, t(Key::DxEnd), if end.is_empty() { card::Show::Empty(&ended) } else { card::Show::Text(&ended) });
                let _ = f.info(ui, t(Key::KfSettled), card::Show::Text(&number(&st, "settledThrough").to_string()));
                for (k, n) in [(Key::ExFees, "dues"), (Key::ExStandby, "standby"), (Key::WlEscrowed, "escrow"), (Key::FeServing, "serving"), (Key::FePaying, "paying"), (Key::FeJudge, "judge")] {
                    let _ = f.info(ui, t(k), card::Show::Mono(&dec(n)));
                }
                let _ = f.info(ui, t(Key::WlTxsHead), card::Show::Text(&fill1(Key::ExTxsAll, &number(&sums, "transactions").to_string())));
            }
            for (what, at) in pieces(v).into_iter() {
                let label = t(match what.as_str() {
                    "folder" => Key::ExFolderPiece,
                    "pack" => Key::ExZip,
                    "table" => Key::ExCsv,
                    _ => Key::ExPdf,
                });
                f.key(("piece", &at));
                let name = std::path::Path::new(&at).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                if what == "transcript" && d.drawn.is_some() {
                    open |= f.go(ui, label, &name, true, "").clicked();
                    continue;
                }
                if f.line(ui, None, label, &name, true, false, c(C::Ink), |ui| key::key(ui, t(Key::ReShow), Role::Secondary, true).clicked()).1 {
                    show = Some(at.clone());
                }
            }
            let inside = rows(v, "contents");
            if !inside.is_empty() {
                let sum: u64 = inside.iter().map(|x| number(x, "bytes")).sum();
                f.fold(ui, "export-files", t(Key::DxFiles), &fill2(Key::CmFiles, &inside.len().to_string(), &size_of(sum)), |ui, f| {
                    for x in inside {
                        f.key(("file", text(x, "name")));
                        let _ = f.line(ui, None, &text(x, "name"), &format!("{} \u{b7} {}", size_of(number(x, "bytes")), short(&text(x, "sha256"))), true, false, c(C::Ink), |ui| {
                            let _ = paint::text(ui, &text(x, "what"), Type::Note, c(C::Ink3));
                        });
                    }
                });
            }
        });
        if let Some(at) = show {
            self.reveal(&at);
        }
        if open {
            self.card_open(Some(Card::TrView));
        }
    }

    pub(super) fn ex_pick(&mut self, ctx: &egui::Context, mut p: Pick) -> Option<Go> {
        let was = format!("{p:?}");
        let all = self.all_contracts().and_then(Result::ok).unwrap_or_default();
        let hits = |r: &&Row| {
            let day = began(r).map(miknah_contracts::when::day).unwrap_or_default();
            let said = [named_title(r.title.as_deref()), self.shell.name_of(&r.other), r.other.clone(), r.instance.clone(), self.house_chain_name(r.chain)];
            miknah_contracts::table::hit(&p.q, &said.iter().map(String::as_str).collect::<Vec<_>>()) && (p.range.0.is_empty() || day >= p.range.0) && (p.range.1.is_empty() || !day.is_empty() && day <= p.range.1)
        };
        let shown: Vec<Row> = all.iter().filter(hits).cloned().collect();
        let now = self.shell.desk.pace_now();
        let mut twice = false;
        let (_, go, back) = Self::sheet_go(ctx, "ex-pick", PICK_WIDE_W, (t(Key::ExPickKey), Role::Primary, p.sel.is_some(), ""), false, |ui| {
            Self::sheet_head(ui, t(Key::ExChoose), "");
            search_row(ui, "ex-pick-search", &mut p.q, t(Key::KtSearch), &mut p.range, now);
            if shown.is_empty() {
                states::empty(ui, Glyph::Search, t(Key::ExNoMatch));
                return;
            }
            card::form(ui, |ui, f| {
                for r in &shown {
                    let k = of_row(r);
                    f.key(("ex", k.chain, &k.contract));
                    let lacks = r.title.is_none();
                    let (head, _) = self.contract_line(r);
                    let day = began(r).map(miknah_contracts::when::minute).unwrap_or_default();
                    let on = p.sel.as_ref() == Some(&k);
                    let ink = if lacks { c(C::Ink3) } else { c(C::Ink) };
                    let row = f.line(ui, on.then_some(card::Lead::Mark(Mark::Ok)), &head, &short(&r.instance), true, !lacks, ink, |ui| {
                        if lacks {
                            mark::pill(ui, &fill1(Key::ExLacks, t(Key::ImPack)), PillTone::Bad);
                        } else {
                            let _ = paint::text(ui, &day, Type::MonoSmall, c(C::Ink3));
                        }
                    });
                    if !lacks && row.0.clicked() {
                        p.sel = Some(k);
                        twice = row.0.double_clicked();
                    }
                }
            });
        });
        if format!("{p:?}") != was {
            self.hx.up.card = Some(Card::ExPick(Box::new(p.clone())));
        }
        if let Some(k) = p.sel.filter(|_| go || twice) {
            self.step(Step::ExPick, &[("chain", &k.chain.to_string()), ("contract", &k.contract)]);
            return Some(Go::Close);
        }
        back.then_some(Go::Close)
    }

    pub(super) fn ex_place(&mut self, ctx: &egui::Context, dir: &str) -> Option<Go> {
        let h = self.shell.exports().clone();
        let table = self.all_contracts().and_then(Result::ok).unwrap_or_default();
        let row = h.sel.as_ref().and_then(|k| table.iter().find(|r| of_row(r) == *k)).cloned();
        let named = row.map(|r| format!("{} \u{b7} {}", named_title(r.title.as_deref()), short(&r.instance))).unwrap_or_default();
        let out = sheet::show(
            ctx,
            sheet::Spec::new("ex-place", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(if h.tab == Tab::Dossier { Key::AcDossierRow } else { Key::DxStatement }), "");
                fields::rows(ui, |ui, f| {
                    let _ = f.info(ui, t(Key::QueueColContract), card::Show::Text(&named));
                    f.folder(ui, t(Key::MsgOutTo), dir, t(Key::PickNone));
                });
            },
            |ui, ()| {
                let go = key::show(ui, key::Key::new(t(Key::IdExportGroup), Role::Primary).enabled(!dir.is_empty()).why(t(Key::SlNoDir))).clicked();
                (go, foot_pick(ui, "ex-place", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if let Some(dir) = picked {
            self.hx.up.card = Some(Card::ExPlace { dir });
            return None;
        }
        if go {
            self.step(Step::ExRun, &[("out", dir)]);
            return Some(Go::Close);
        }
        (back || out.esc).then_some(Go::Close)
    }

    pub(super) fn tr_view(&mut self, ctx: &egui::Context) -> Option<Go> {
        let Some(pages) = self.shell.exports().result().and_then(|d| d.drawn.clone()) else { return Some(Go::Close) };
        let out = sheet::show(
            ctx,
            sheet::Spec::new("transcript", PAPER_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::ExPdf), "");
                pages.iter().for_each(|p| paper_page(ui, p));
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        (out.foot || out.esc).then_some(Go::Close)
    }

    pub(super) fn docs_out(&mut self, ctx: &egui::Context, of: Of, mut on: [bool; 4], dir: String) -> Option<Go> {
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let Some(s) = self.shell.desk.held.term.stands(&of) else { return Some(Go::Close) };
        let Some(p) = s.payload.clone() else { return Some(Go::Close) };
        let files: Vec<String> = miknah_file::documents::of(&p).map(|v| v.into_iter().map(|x| x.name).collect()).unwrap_or_default();
        let named = |head: &str| files.iter().filter(|n| n.starts_with(head)).cloned().collect::<Vec<_>>();
        let (classes, annexes) = (named("class-"), named("annex-"));
        let listed = |v: &[String]| if v.len() > 3 { format!("{} \u{2026} {}", v[0], v[v.len() - 1]) } else { v.join(" \u{b7} ") };
        let pack = miknah_file::names::pack(crate::house::papers::tongue(), &s.title);
        let was = on;
        let ready = on[0] || on[1] || on[2] && !annexes.is_empty() || on[3];
        let out = sheet::show(
            ctx,
            sheet::Spec::new(crate::house::export::SHEET_DOCS, tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::ExDocs), &s.title);
                card::form(ui, |ui, f| {
                    let mut row = |ui: &mut egui::Ui, f: &mut card::Form, i: usize, title: &str, sub: &str| {
                        f.key(("part", i));
                        if f.switch(ui, title, sub, on[i], true) {
                            on[i] = !on[i];
                        }
                    };
                    row(ui, f, 0, t(Key::DxFileTerms), "terms.md");
                    row(ui, f, 1, &fill1(Key::ExDocsClasses, &classes.len().to_string()), &listed(&classes));
                    if !annexes.is_empty() {
                        row(ui, f, 2, &fill1(Key::ExDocsAnnexes, &annexes.len().to_string()), &listed(&annexes));
                    }
                    row(ui, f, 3, t(Key::ImPack), &pack);
                });
                fields::rows(ui, |ui, f| f.folder(ui, t(Key::SlTo), &dir, t(Key::PickNone)));
                Self::sheet_said(ui, "docs-out-said", said.as_ref());
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let why = if dir.is_empty() { t(Key::SlNoDir) } else { "" };
                let go = key::show(ui, key::Key::new(t(Key::IdExportGroup), Role::Primary).enabled(ready && !busy && !dir.is_empty()).phase(phase).why(why)).clicked();
                (go, foot_pick(ui, "docs-out", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if on != was || picked.is_some() {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::DocsOut { of, on, dir: picked.unwrap_or(dir) });
            return None;
        }
        if go {
            let mut args = of.args();
            args.push(("out", dir));
            let parts = ["terms", "classes", "annexes", "pack"];
            args.extend(parts.iter().enumerate().filter(|(i, _)| on[*i] && (*i != 2 || !annexes.is_empty())).map(|(_, p)| ("part", (*p).to_string())));
            return Some(Go::Step(Step::DocsSave, args));
        }
        (back || out.esc).then_some(Go::Close)
    }
}

fn export_refused(ui: &mut egui::Ui, d: &Done, s: &crate::house::parts::Said, v: &In, place: &mut bool) {
    let wont = matches!(s.name.as_str(), miknah_export::E_UNWRITABLE);
    let step = v.get("selfcheck").map(|x| number(x, "step") as i64);
    let told = flag(v, "report") > 0;
    let (head, sub) = if wont {
        (fill1(Key::ExCannotWrite, &d.dir), t(Key::ExOtherPlace).to_string())
    } else if step.is_some() {
        (t(Key::ExOfflineBad).to_string(), t(Key::ExNothing).to_string())
    } else if told {
        (t(Key::ExChainBad).to_string(), t(Key::ExCheckBelow).to_string())
    } else {
        (crate::house::docs::refused_line(s), t(Key::ExNothing).to_string())
    };
    card::form(ui, |ui, f| {
        f.summary(ui, Glyph::Warn, card::Tint::Warn, &head, None, &sub, |ui| {
            *place |= key::key(ui, t(if wont { Key::ExMovePlace } else { Key::ExAgain }), Role::Secondary, true).clicked();
        });
        if let Some(n) = step {
            let _ = f.info(ui, &fill2(Key::ExStepN, &n.to_string(), t(step_said(n))), card::Show::Mark(Mark::Bad, t(Key::DxDiffer)));
        }
        for x in rows(v, "report") {
            let bad = text(x, "state") == "mismatch";
            let _ = f.info(ui, &item_said(x), card::Show::Mark(if bad { Mark::Bad } else { Mark::Warn }, t(if bad { Key::DxDiffer } else { Key::DxUnread })));
        }
    });
}

fn paper_page(ui: &mut egui::Ui, ops: &[miknah_export::pdf::Piece]) {
    use miknah_export::pdf::{Face, Piece, PAGE_H, PAGE_W};
    let w = ui.available_width();
    let k = w / PAGE_W;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, PAGE_H * k), egui::Sense::hover());
    ui.add_space(PAGE_GAP);
    if !ui.is_rect_visible(rect) {
        return;
    }
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    p.rect_filled(rect, 2.0, egui::Color32::WHITE);
    p.rect_stroke(rect, 2.0, egui::Stroke::new(1.0_f32, c(C::Line)), egui::StrokeKind::Inside);
    let at = |x: f32, y: f32| rect.min + egui::vec2(x * k, y * k);
    let ink = |i: &[f32; 3]| egui::Color32::from_rgb((i[0] * 255.0) as u8, (i[1] * 255.0) as u8, (i[2] * 255.0) as u8);
    let family = |f: Face| match f {
        Face::Medium => miknah_ui::fonts::medium(),
        Face::Strong => miknah_ui::fonts::strong(),
        Face::Mono => egui::FontFamily::Monospace,
        Face::MonoBold => miknah_ui::fonts::mono_bold(),
        Face::Regular | Face::Cjk => egui::FontFamily::Proportional,
    };
    for op in ops {
        match op {
            Piece::Text { face, size, x, y, ink: i, spacing, text } => {
                let mut job = egui::text::LayoutJob::default();
                let look = egui::TextFormat { font_id: egui::FontId::new(size * k, family(*face)), color: ink(i), extra_letter_spacing: spacing * k, ..Default::default() };
                job.append(text, 0.0, look);
                job.wrap.max_width = f32::INFINITY;
                let g = p.layout_job(job);
                let base = g.rows.first().and_then(|r| r.glyphs.first()).map_or(size * k * 0.8, |g| g.pos.y);
                p.galley(at(*x, *y) - egui::vec2(0.0, base), g, ink(i));
            }
            Piece::Line { at: [x1, y1, x2, y2], width, ink: i } => {
                p.line_segment([at(*x1, *y1), at(*x2, *y2)], egui::Stroke::new((width * k).max(0.5), ink(i)));
            }
            Piece::Check { x, y, size, ink: i } => {
                let u = size / 12.0;
                let q = |a: f32, b: f32| at(x + a * u, y + b * u);
                p.add(egui::Shape::line(vec![q(2.5, 6.4), q(5.0, 8.8), q(9.6, 3.5)], egui::Stroke::new(1.5 * u * k, ink(i))));
            }
        }
    }
}
