use super::*;

pub(in crate::window) fn listed_gen(rows_gen: u64, search: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (rows_gen, search).hash(&mut h);
    h.finish()
}

pub(in crate::window) fn detail_rows_of<'a>(ui: &egui::Ui, rows: &[(&'a str, kv::Val)]) -> (Vec<(&'a str, card::Detail)>, f32) {
    let font = miknah_ui::tokens::Type::Note.font();
    let widest = rows
        .iter()
        .flat_map(|(k, _)| [Some(*k), crate::lang::twin(k)])
        .flatten()
        .map(|k| ui.painter().layout_no_wrap(k.to_string(), font.clone(), c(C::Ink)).size().x)
        .fold(0.0, f32::max);
    let detail = rows
        .iter()
        .map(|(k, v)| {
            let d = match v {
                kv::Val::Mono(s) => card::Detail::Mono(s.clone()),
                kv::Val::Figure(s) => card::Detail::Figure(s.clone()),
                kv::Val::Amount(a) => card::Detail::Figure(a.whole.clone()),
                kv::Val::Quiet(s) => card::Detail::Quiet(s.clone()),
                kv::Val::Text(s) | kv::Val::Mark(_, s) => card::Detail::Text(s.clone()),
                kv::Val::Loading(_) => card::Detail::Quiet(String::new()),
            };
            (*k, d)
        })
        .collect();
    (detail, widest)
}


pub(in crate::window) fn copy_mono(ui: &mut egui::Ui, v: &str) -> Option<String> {
    let (r, resp) = ui.allocate_exact_size(egui::Vec2::splat(miknah_ui::house::COPY_KEY), egui::Sense::click());
    miknah_ui::icons::glyph_at(ui.painter(), miknah_ui::icons::Glyph::Copy, r.center(), miknah_ui::house::COPY_GLYPH, if resp.hovered() { c(C::Ink) } else { c(C::Ink3) });
    let copied = resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked().then(|| {
        ui.ctx().copy_text(v.to_string());
        v.to_string()
    });
    let l = ui.label(egui::RichText::new(miknah_contracts::table::short(v)).font(Type::MonoSmall.font()).color(c(C::Ink)));
    let _ = miknah_ui::layer::tip(l, v);
    copied
}
