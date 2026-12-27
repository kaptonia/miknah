use super::*;

#[derive(Default)]
pub(in crate::window) struct Keys {
    pub(super) cancel: String,
    pub(super) go: Vec<(String, Role, bool)>,
    pub(super) left: Vec<(String, Role, bool)>,
    pub(super) note: String,
}

fn foot(ui: &mut egui::Ui, k: &Keys) -> (Option<usize>, bool) {
    let stands = sheet_acting(ui.ctx());
    let acting = stands != Acting::No;
    let mut hit = None;
    for (i, (label, tone, on)) in k.go.iter().enumerate() {
        let busy = i == 0 && acting;
        let phase = if busy { key::Phase::Busy { frac: None } } else { key::Phase::Idle };
        if key::show(ui, key::Key::new(label, *tone).enabled(*on).phase(phase)).clicked() {
            hit = Some(i);
        }
    }
    if !k.left.is_empty() {
        for (i, (label, _, on)) in k.left.iter().enumerate() {
            if foot_leave(ui, label, *on) {
                hit = Some(k.go.len() + i);
            }
        }
        return (hit, false);
    }
    let back = foot_leave(ui, &k.cancel, true);
    if stands != Acting::Gone {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| miknah_ui::house::foot_line(ui, &k.note, false));
    }
    (hit, back)
}

impl Win {
    pub(super) fn sheet_keys(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>) {
        Self::sheet_keys_n(keys, cancel, go.as_slice());
    }

    pub(super) fn sheet_keys_n(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)]) {
        *keys = Keys { cancel: cancel.to_string(), go: go.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect(), left: Vec::new(), note: String::new() };
    }

    pub(super) fn sheet_keys_sides(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)], left: &[(&str, Role, bool)]) {
        Self::sheet_keys_n(keys, cancel, go);
        keys.left = left.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect();
    }

    pub(super) fn sheet_pick_as<B>(ctx: &egui::Context, spec: sheet::Spec<'_>, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        let mut keys = Keys::default();
        let out = sheet::show(ctx, spec, &mut keys, body, |ui, k| foot(ui, k));
        (out.body, out.foot.0, out.foot.1 || out.esc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    type K = crate::house::i18n::Key;

    fn w(lang: Lang, k: K) -> String {
        crate::house::i18n::get(lang, k).0
    }

    struct Laid {
        row: egui::Rect,
        keys: Vec<(String, egui::Rect)>,
    }

    fn words(s: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| words(x, out)),
            egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.visual_bounding_rect().center())),
            _ => {}
        }
    }

    fn laid(id: &str, mut draw: impl FnMut(&egui::Context)) -> Laid {
        let ctx = egui::Context::default();
        let _ = miknah_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut said = Vec::new();
        for i in 0..12 {
            miknah_ui::probe::begin(&ctx);
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |ui| draw(ui.ctx()));
            said.clear();
            out.shapes.iter().for_each(|c| words(&c.shape, &mut said));
        }
        let card = miknah_ui::probe::sheets(&ctx).into_iter().rfind(|s| s.id == id).expect("the sheet").card;
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new(("miknah-sheet", id)).with("card"));
        let row = egui::Rect::from_min_max(egui::pos2(card.left() + tk::SHEET_SIDE, card.bottom() - tk::S5 - tk::KEY_H), egui::pos2(card.right() - tk::SHEET_SIDE, card.bottom()));
        let rects: Vec<egui::Rect> = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.sense.senses_click() && w.rect.top() >= row.top() - 1.0 && (w.rect.height() - tk::KEY_H).abs() < 1.0).map(|w| w.rect).collect());
        let mut keys: Vec<(String, egui::Rect)> = rects.into_iter().filter_map(|r| said.iter().find(|(_, at)| r.contains(*at)).map(|(t, _)| (t.clone(), r))).collect();
        keys.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        Laid { row, keys }
    }

    fn stands_alone(lang: Lang, name: &str, l: &Laid, n: usize) {
        let cancel = w(lang, K::CfBack);
        assert_eq!(l.keys.len(), n, "{name} {lang:?}: every key is drawn: {:?}", l.keys);
        assert_eq!(l.keys[0].0, cancel, "victim: one who reaches for the confirming key and presses cancel, or the other way round: {name} {lang:?} {:?}", l.keys);
        assert!((l.keys[0].1.left() - l.row.left()).abs() < 1.0, "{name} {lang:?}: cancel begins at the left edge: {:?} {:?}", l.row, l.keys);
        if n > 1 {
            assert!((l.keys[n - 1].1.right() - l.row.right()).abs() < 1.0, "{name} {lang:?}: the others end at the right edge: {:?} {:?}", l.row, l.keys);
            assert!(l.keys[1].1.left() - l.keys[0].1.right() >= sheet::LEAVE_APART - 1.0, "{name} {lang:?}: room stays between the two sides: {:?}", l.keys);
            assert!(l.keys[1..].windows(2).all(|p| p[1].1.left() - p[0].1.right() < tk::S2 + 1.0), "{name} {lang:?}: the others stand together: {:?}", l.keys);
        }
    }

    #[test]
    fn once_its_send_has_left_a_sheet_offers_close_and_says_so_and_no_other_sheet_does() {
        let shown = |id: &'static str| {
            let l = laid(id, |ctx| {
                ctx.data_mut(|d| d.insert_temp(egui::Id::new(SHEET_GONE), vec![crate::house::exec::queue::SHEET_RAISE.to_string()]));
                let _ = Win::sheet_pick(ctx, id, miknah_ui::metrics::MODAL_W, |ui, keys| {
                    Win::sheet_head(ui, "a sheet", "");
                    Win::sheet_keys(keys, &w(Lang::En, K::CfBack), Some((&w(Lang::En, K::OrdersVoidKey), Role::Primary, true)));
                });
            });
            l.keys[0].0.clone()
        };
        crate::house::i18n::set(Lang::En);
        assert_eq!(shown(crate::house::exec::queue::SHEET_RAISE), w(Lang::En, K::ToastClose), "victim: one who presses Cancel on a send that has left and believes it stopped");
        assert_eq!(shown(crate::house::exec::queue::SHEET_VOID), w(Lang::En, K::CfBack), "another sheet's own Cancel is its own");
    }

    #[test]
    fn the_leaving_key_stands_alone_at_the_lower_left_of_every_sheet() {
        for lang in [Lang::Zh, Lang::En] {
            let long = "wide key ".repeat(3);
            let all: [&[&str]; 4] = [&[], &["go"], &["go", "another"], &[&long, &long, &long]];
            for (i, go) in all.iter().enumerate() {
                let go: Vec<(String, Role, bool)> = go.iter().enumerate().map(|(n, g)| (format!("{g}{n}"), if n == 0 { Role::Commit } else { Role::Secondary }, true)).collect();
                let l = laid("foot-test", |ctx| {
                    let _ = Win::sheet_pick(ctx, "foot-test", miknah_ui::metrics::MODAL_W, |ui, keys| {
                        Win::sheet_head(ui, "a sheet", "");
                        let go: Vec<(&str, Role, bool)> = go.iter().map(|(g, r, on)| (g.as_str(), *r, *on)).collect();
                        Win::sheet_keys_n(keys, &w(lang, K::CfBack), &go);
                    });
                });
                stands_alone(lang, &format!("shape {i}"), &l, go.len() + 1);
            }
        }
    }
}
