use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

const WINDOW: [&str; 8] = ["eframe", "egui-winit", "egui_glow", "winit", "rfd", "wgpu", "arboard", "wayland-client"];

fn crates_of(target: &str, features: miknah_pack::notices::Features) -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let text = miknah_pack::notices::make_with(&cargo, &root().join("Cargo.toml"), target, &["app", "miknah-cli"], &[], features).expect("notices");
    text.lines().take_while(|l| !l.trim().is_empty()).filter_map(|l| l.split(' ').next()).map(str::to_string).collect()
}

#[test]
fn the_command_line_builds_without_the_window() {
    let app = read("crates/app/Cargo.toml");
    let bin = app.split("[[bin]]").find(|b| b.contains("name = \"miknah\"")).expect("the miknah program");
    let bin = bin.split("\n[").next().unwrap_or(bin);
    assert!(!bin.contains("required-features"), "victim: one running the command line on a server with no window, handed a program that needs the window's libraries: {bin}");
    let desk = app.split("[[bin]]").find(|b| b.contains("name = \"miknah-app\"")).expect("the window program");
    assert!(desk.contains("required-features = [\"desktop\"]"), "the window program still needs the window");
}

#[test]
fn the_headless_tree_carries_none_of_the_window() {
    for target in ["x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl"] {
        let headless = crates_of(target, miknah_pack::notices::Features::NoDefault);
        assert!(headless.iter().any(|c| c == "ring"), "{target}: the tree is the command line's ({} crates)", headless.len());
        let window: Vec<&String> = headless.iter().filter(|c| WINDOW.contains(&c.as_str())).collect();
        assert!(window.is_empty(), "{target}: the headless build links the window's {window:?}");
    }
    let desk = crates_of("x86_64-unknown-linux-gnu", miknah_pack::notices::Features::Default);
    assert!(desk.iter().any(|c| c == "eframe"), "the desktop build's tree is told apart: the check above could fail");
}

#[test]
fn a_font_licence_goes_with_a_program_exactly_when_the_font_is_in_it() {
    let dir = root().join(miknah_pack::notices::FONTS);
    let noto = std::fs::read(dir.join("NotoSansSC-Regular.otf")).expect("the font");
    let mut program = vec![0x90u8; 4096];
    assert!(miknah_pack::notices::fonts_in(&root(), &program).expect("read").is_empty(), "victim: one handed a program whose notices name a font it does not carry");
    program.extend_from_slice(&noto);
    program.extend_from_slice(&[0x90u8; 64]);
    let found = miknah_pack::notices::fonts_in(&root(), &program).expect("read");
    assert_eq!(found, vec![PathBuf::from(miknah_pack::notices::FONTS).join("OFL-NotoSansSC.txt")], "victim: one redistributing a program that carries a font without its licence");
    let inter = std::fs::read(dir.join("Inter-Regular.ttf")).expect("the font");
    let bold = std::fs::read(dir.join("Inter-SemiBold.ttf")).expect("the font");
    program.extend_from_slice(&inter);
    program.extend_from_slice(&bold);
    let found = miknah_pack::notices::fonts_in(&root(), &program).expect("read");
    assert_eq!(found.len(), 2, "two faces of one family bring its licence once: {found:?}");
}
