use miknah_ui::egui;

fn words(shapes: &[egui::epaint::ClippedShape]) -> String {
    fn walk(s: &egui::Shape, out: &mut String) {
        match s {
            egui::Shape::Text(t) => out.push_str(&t.galley.job.text),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
        out.push('\n');
    }
    let mut out = String::new();
    shapes.iter().for_each(|c| walk(&c.shape, &mut out));
    out
}

#[test]
fn a_numbered_line_is_read_with_the_number_it_is_written_with() {
    let ctx = egui::Context::default();
    let _ = miknah_ui::skin::dress(&ctx);
    let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
    let mut seen = String::new();
    for _ in 0..2 {
        seen = words(&ctx.run_ui(input.clone(), |ui| miknah_ui::mdedit::md_view(ui, "3. the third duty\n7. the seventh duty\n\n1. another list")).shapes);
    }
    for line in ["3. the third duty", "7. the seventh duty", "1. another list"] {
        assert!(seen.contains(line), "victim: two parties who point at duty 7 while one of them reads 2: {seen}");
    }
}
