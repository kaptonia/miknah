use miknah_ui::egui::{self, vec2, Pos2, Rect};
use miknah_ui::{button, probe, sheet, tokens};

fn laid(width: f32, keys: &[&str], leave: &[&str]) -> (Rect, Vec<Rect>, Vec<Rect>) {
    let ctx = egui::Context::default();
    let _ = miknah_ui::skin::dress(&ctx);
    let mut got = (Vec::new(), Vec::new());
    for i in 0..8 {
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1180.0, 800.0))), time: Some(f64::from(i) * 0.1), ..Default::default() };
        let _ = ctx.run_ui(input, |root| {
            let ctx = &root.ctx().clone();
            sheet::show(ctx, sheet::Spec::new("away", width), &mut got, |ui, _| ui.label("正文"), |ui, got| {
                got.0 = keys.iter().map(|k| button::key(ui, k, button::Role::Secondary, true).rect).collect();
                got.1 = leave.iter().map(|k| sheet::leave(ui, k, true).rect).collect();
            });
        });
    }
    let card = probe::sheets(&ctx).into_iter().last().expect("the sheet is drawn").card;
    (card, got.0, got.1)
}

#[test]
fn the_key_that_leaves_stands_at_the_left_edge_and_the_others_at_the_right() {
    for (width, keys, leave) in [(460.0, vec!["签署", "上一步"], vec!["取消"]), (340.0, vec!["确定"], vec!["取消"]), (520.0, vec!["签署"], vec!["取消", "稍后"])] {
        let (card, keys, away) = laid(width, &keys, &leave);
        let (left, right) = (card.left() + tokens::SHEET_SIDE, card.right() - tokens::SHEET_SIDE);
        assert!((away[0].left() - left).abs() < 0.6, "the leaving key starts at the row's left: {away:?} in {card:?}");
        assert!((keys[0].right() - right).abs() < 0.6, "the first key ends at the row's right: {keys:?} in {card:?}");
        let last = away.iter().map(|r| r.right()).fold(f32::MIN, f32::max);
        let first = keys.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
        assert!(first - last >= sheet::LEAVE_APART - 0.6, "the two sides stand apart: {away:?} {keys:?}");
    }
}

#[test]
fn a_row_too_narrow_for_both_sides_makes_the_sheet_wider() {
    let (card, keys, away) = laid(300.0, &["签署并发送给对方", "返回修改这一份"], &["暂不处理"]);
    assert!(card.width() > 300.5, "{card:?}");
    let last = away[0].right();
    let first = keys.iter().map(|r| r.left()).fold(f32::MAX, f32::min);
    assert!(first - last >= sheet::LEAVE_APART - 0.6, "{away:?} {keys:?}");
    assert!((away[0].left() - card.left() - tokens::SHEET_SIDE).abs() < 0.6);
}
