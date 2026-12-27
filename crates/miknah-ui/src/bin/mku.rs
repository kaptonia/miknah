use miknah_ui::egui::{self, pos2, vec2, Event, Key, Modifiers, PointerButton, Pos2, Rect};
use miknah_ui::frames::{self, Reading};
use miknah_ui::{button, mdedit, probe, report, sheet, skin};
use std::process::ExitCode;

const USE: &str = "mku form | looks | frames | editor | foot";

const SCREEN: egui::Vec2 = egui::Vec2 { x: 900.0, y: 700.0 };

const WRITTEN: &str = "软件维护";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let said = match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["form"] => form(),
        ["looks"] => looks(),
        ["frames"] => object(frames::read_all().into_iter().map(|(k, r)| (k.to_string(), reading(&r)))),
        ["editor"] => editor(),
        ["foot"] => foot(),
        _ => {
            eprintln!("E_ARGS\n{USE}");
            return ExitCode::from(2);
        }
    };
    println!("{said}");
    ExitCode::SUCCESS
}

fn text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn list(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

fn object(items: impl IntoIterator<Item = (String, String)>) -> String {
    format!("{{{}}}", items.into_iter().map(|(k, v)| format!("{}:{v}", text(&k))).collect::<Vec<_>>().join(","))
}

fn reading(r: &Reading) -> String {
    match r {
        Reading::Nums(v) => list(v.iter().map(|x| format!("{x}"))),
        Reading::Words(v) => list(v.iter().map(|x| text(x))),
        Reading::Flags(v) => object(v.iter().map(|(k, b)| ((*k).to_string(), b.to_string()))),
    }
}

fn numbers(rows: Vec<(&'static str, f32)>) -> String {
    object(rows.into_iter().map(|(k, v)| (k.to_string(), format!("{v}"))))
}

fn dressed() -> egui::Context {
    let ctx = egui::Context::default();
    let _ = skin::dress(&ctx);
    ctx
}

fn form() -> String {
    let ctx = dressed();
    object([
        ("floorOk".to_string(), report::floor_ok(&ctx).to_string()),
        ("form".to_string(), numbers(report::metrics_rows())),
        ("installed".to_string(), numbers(report::installed_rows(&ctx))),
    ])
}

fn looks() -> String {
    let rows = report::token_rows();
    let look = |name: &str| object(rows.iter().filter(|r| r.0 == name).map(|r| (r.1.to_string(), text(&format!("{:06x}{:02x}", r.2, r.3)))));
    let keys = object(report::key_rows().into_iter().map(|(k, fill, ink, line)| (k.to_string(), list([fill, ink, line].map(|c| text(&format!("{c:06x}")))))));
    object([("dark".to_string(), look("dark")), ("keys".to_string(), keys), ("light".to_string(), look("light"))])
}

struct Stage {
    ctx: egui::Context,
    at: f64,
}

impl Stage {
    fn new() -> Stage {
        Stage { ctx: dressed(), at: 0.0 }
    }

    fn frame(&mut self, events: Vec<Event>, modifiers: Modifiers, mut draw: impl FnMut(&mut egui::Ui)) -> egui::FullOutput {
        self.at += 0.1;
        let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)), time: Some(self.at), events, modifiers, ..Default::default() };
        self.ctx.run_ui(input, |ui| draw(ui))
    }
}

fn press(at: Pos2) -> Vec<Event> {
    let key = |pressed| Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    vec![Event::PointerMoved(at), key(true), key(false)]
}

fn with_command(key: Key) -> Vec<Event> {
    vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND }]
}

const READ: &str = "**重要**:每月 `restic` 备份,\\*照原样\\*";

fn reader() -> String {
    let out = Stage::new().frame(Vec::new(), Modifiers::NONE, |ui| {
        egui::CentralPanel::default().show_inside(ui, |ui| mdedit::md_view(ui, READ));
    });
    let mut said = String::new();
    for x in out.shapes.iter().filter_map(|x| if let egui::Shape::Text(t) = &x.shape { Some(&t.galley.job) } else { None }) {
        let shown = x.sections.iter().filter(|s| s.format.color.a() > 0 && s.format.font_id.size > 2.0);
        said.extend(shown.map(|s| &x.text[s.byte_range.clone()]));
    }
    said
}

fn editor() -> String {
    let mut stage = Stage::new();
    let mut src = String::from(WRITTEN);
    let mut draw = |stage: &mut Stage, events: Vec<Event>, modifiers: Modifiers| {
        stage.frame(events, modifiers, |ui| {
            egui::CentralPanel::default().show_inside(ui, |ui| {
                mdedit::md_editor(ui, "body", &mut src, ["标题", "加粗", "斜体", "列表", "编号", "引用", "代码"], 300.0, |_| {});
            });
        });
    };
    draw(&mut stage, Vec::new(), Modifiers::NONE);
    draw(&mut stage, press(pos2(300.0, 200.0)), Modifiers::NONE);
    draw(&mut stage, with_command(Key::A), Modifiers::COMMAND);
    draw(&mut stage, with_command(Key::B), Modifiers::COMMAND);
    draw(&mut stage, Vec::new(), Modifiers::NONE);
    object([("bold".to_string(), text(&src)), ("read".to_string(), text(&reader())), ("written".to_string(), text(WRITTEN))])
}

fn foot() -> String {
    let mut stage = Stage::new();
    let mut keys: Vec<Rect> = Vec::new();
    for _ in 0..6 {
        stage.frame(Vec::new(), Modifiers::NONE, |ui| {
            let ctx = ui.ctx().clone();
            sheet::show(&ctx, sheet::Spec::new("foot", 460.0), &mut keys, |ui, _| ui.label(WRITTEN), |ui, keys| {
                let done = button::key(ui, "签署", button::Role::Primary, true).rect;
                let back = button::key(ui, "上一步", button::Role::Secondary, true).rect;
                let away = sheet::leave(ui, "取消", true).rect;
                *keys = vec![away, back, done];
            });
        });
    }
    let card = probe::sheets(&stage.ctx).last().map_or(Rect::NOTHING, |s| s.card);
    let side = |r: &Rect| list([r.left(), r.right()].map(|x| format!("{x}")));
    object([("card".to_string(), side(&card)), ("keys".to_string(), list(keys.iter().map(side))), ("wide".to_string(), format!("{}", vec2(card.width(), 0.0).x))])
}
