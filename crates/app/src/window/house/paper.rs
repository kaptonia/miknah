use super::*;

pub(in crate::window) fn short(a: &str) -> String {
    miknah_contracts::table::short(a)
}

pub(in crate::window) use crate::house::shown::lasts;

pub(in crate::window) fn percent(bps: u64) -> String {
    let whole = miknah_literals::units::units_text(&bps.to_string(), 2, false);
    format!("{whole}%")
}

pub(in crate::window) fn amount(raw: &str, coin: &(String, Option<u8>)) -> String {
    crate::house::coin::amount(raw, coin.1, &coin.0)
}

pub(in crate::window) fn fee_formula(q: &miknah_terms::quote::Quote, chain: u64, data: &str) -> String {
    let coin = &crate::house::papers::coin_of(chain, if q.direct() { &q.token } else { &q.fee_unit }, data);
    let none = |x: &miknah_terms::u256::U256| x.to_dec() == "0";
    let mut f = if none(&q.fee_fixed) { fill1(Key::FfOf, &percent(q.fee_bps)) } else { fill2(Key::FfPlus, &amount(&q.fee_fixed.to_dec(), coin), &percent(q.fee_bps)) };
    if !none(&q.fee_min) {
        f += &fill1(Key::FfLeast, &amount(&q.fee_min.to_dec(), coin));
    }
    if !none(&q.fee_max) {
        f += &fill1(Key::FfMost, &amount(&q.fee_max.to_dec(), coin));
    }
    f
}

pub(in crate::window) fn in_lines(ui: &egui::Ui, parts: &[String], between: &str, room: f32) -> String {
    in_lines_of(ui, parts, between, room, Type::Small.font())
}

pub(in crate::window) fn in_lines_of(ui: &egui::Ui, parts: &[String], between: &str, room: f32, font: egui::FontId) -> String {
    let mut out: Vec<String> = Vec::new();
    for p in parts.iter().filter(|p| !p.is_empty()) {
        match out.last_mut().map(|l| format!("{l}{between}{p}")).filter(|l| miknah_ui::width::width_in(ui, l, font.clone()) <= room) {
            Some(l) => *out.last_mut().unwrap_or(&mut String::new()) = l,
            None => out.push(p.clone()),
        }
    }
    out.join("\n")
}

pub(in crate::window) fn text_box(ui: &mut egui::Ui, id: &str, text: &str, max_h: f32) {
    card::form(ui, |ui, f| {
        f.free(ui, |ui| {
            miknah_ui::scroll::nested(ui, egui::ScrollArea::vertical().id_salt(("miknah-text-box", id)).max_height(max_h).auto_shrink([false, true]), |ui| {
                ui.set_width(ui.available_width());
                miknah_ui::mdedit::md_view(ui, text);
            });
        });
    });
}

pub(in crate::window) fn text_whole(ui: &mut egui::Ui, text: &str) {
    card::form(ui, |ui, f| {
        f.free(ui, |ui| miknah_ui::mdedit::md_view(ui, text));
    });
}

const OPEN_MARK: f32 = 15.0;
const LINK_MIN_W: f32 = 160.0;

pub(in crate::window) fn link_row(ui: &mut egui::Ui, f: &mut card::Form, title: &str, url: &str) -> bool {
    let room = (ui.available_width() * 0.55).max(LINK_MIN_W);
    let mut copied = None;
    let (row, ()) = f.line(ui, None, title, "", false, true, c(C::Ink), |ui| {
        let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(miknah_ui::house::COPY_KEY), egui::Sense::click());
        let hot = resp.hovered();
        miknah_ui::icons::glyph_at(ui.painter(), Glyph::Copy, r.center(), miknah_ui::house::COPY_GLYPH, if hot { c(C::Ink) } else { c(C::Ink3) });
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            ui.ctx().copy_text(url.to_string());
            copied = Some(url.to_string());
        }
        let (o, _) = ui.allocate_exact_size(egui::Vec2::splat(OPEN_MARK), egui::Sense::hover());
        paint_open(ui.painter(), o, c(C::Ink3));
        let font = Type::MonoSmall.font();
        let shown = width::elide_mid(ui, url, font.clone(), room);
        let r = ui.label(egui::RichText::new(&shown).font(font).color(c(C::Ink)));
        if shown != url {
            let _ = miknah_ui::layer::tip(r, url);
        }
    });
    let pressed = row.clicked() && copied.is_none();
    tell_copied(ui.ctx(), copied);
    pressed
}

fn paint_open(p: &egui::Painter, r: egui::Rect, ink: egui::Color32) {
    let s = egui::Stroke::new(1.5_f32, ink);
    let r = r.shrink(2.0);
    let (l, t, rr, b) = (r.left(), r.top(), r.right(), r.bottom());
    let mid = r.width() * 0.45;
    for (x, y) in [((l + mid, t), (l, t)), ((l, t), (l, b)), ((l, b), (rr, b)), ((rr, b), (rr, b - mid)), ((l + r.width() * 0.4, b - r.height() * 0.4), (rr, t)), ((rr - mid * 0.8, t), (rr, t)), ((rr, t), (rr, t + mid * 0.8))] {
        p.line_segment([egui::pos2(x.0, x.1), egui::pos2(y.0, y.1)], s);
    }
}

pub(in crate::window) fn small_unit(ui: &mut egui::Ui, text: &mut String, hint: &str, w: f32, unit: &str, bad: bool) -> bool {
    if !unit.is_empty() {
        let _ = paint::text(ui, unit.trim(), Type::Note, c(C::Ink2));
    }
    fields::small(ui, text, hint, w, bad).changed()
}

impl Win {
    pub(in crate::window) fn open_link(&mut self, url: &str) {
        if let Err(e) = crate::house::platform::open_foreign(url) {
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: e, next: String::new(), detail: None });
        }
    }

    pub(in crate::window) fn coin(&self, chain: u64, token: &str) -> (String, Option<u8>) {
        crate::house::papers::coin_of(chain, token, &self.shell.desk.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_is_said_without_empty_places() {
        assert_eq!([100, 90, 1_000, 10_000, 1].map(percent), ["1%", "0.9%", "10%", "100%", "0.01%"].map(String::from));
    }
}
