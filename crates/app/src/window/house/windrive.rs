use miknah_literals::json::{In, Out};
use miknah_ui::egui;

use super::super::{fresh_win, Place, Typed, Ux, Win};
use super::shot::{png, Plates};
use crate::action::Action as Fam;
use crate::house::action::Action;
use crate::house::drive::{arg, args_of, said_of};
use crate::house::i18n::{t, Key};
use crate::shell::Shell;
use crate::task::Kind;

pub struct WinDrive {
    pub(crate) size: egui::Vec2,
    ctx: egui::Context,
    w: Win,
    t: f64,
    scale: f32,
    vault_frames: u64,
    plates: Plates,
    drawn: Vec<(String, egui::Rect)>,
    shots: Vec<Out>,
}

const STEP: f64 = miknah_ui::frames::STEP;

const PACE_MS: u64 = 16;

const SETTLE_MAX: usize = 4000;

pub(crate) const SETTLE_SECS: u64 = 120;

fn num(st: &In, k: &str) -> Option<f32> {
    st.get(k).and_then(|x| x.as_str()).and_then(|x| x.parse().ok())
}

fn text(st: &In, k: &str) -> String {
    st.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn words(s: &egui::Shape, clip: egui::Rect, out: &mut Vec<(String, egui::Rect)>) {
    match s {
        egui::Shape::Vec(v) => v.iter().for_each(|s| words(s, clip, out)),
        egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.visual_bounding_rect().intersect(clip))),
        _ => {}
    }
}

const FIELD_IN: f32 = 12.0;
const FIELD_BELOW: f32 = 37.0;
const FIELD_AFTER: f32 = 24.0;
const FIELD_BEFORE: f32 = 39.0;

impl WinDrive {
    pub fn start(mut shell: Shell, st: &In) -> Result<WinDrive, String> {
        let ctx = egui::Context::default();
        let look = text(st, "look");
        if !look.is_empty() {
            shell.machine.appearance = Some(look);
        }
        let _ = miknah_ui::skin::dress(&ctx);
        let mut ux = Ux::default();
        ux.nav.land(crate::nav::history_of(Place::Home, shell.settings.role));
        let mut w = fresh_win(shell, Typed::default(), ux);
        w.faults_told = usize::MAX;
        let size = egui::vec2(num(st, "width").unwrap_or(miknah_ui::house::WINDOW_W), num(st, "height").unwrap_or(miknah_ui::house::WINDOW_H));
        let scale = num(st, "scale").unwrap_or(1.0);
        let mut d = WinDrive { size, ctx, w, t: 0.0, scale, vault_frames: 0, plates: Plates::default(), drawn: Vec::new(), shots: Vec::new() };
        d.frames(2);
        if !text(st, "passcode").is_empty() && !d.w.shell.unlocked() {
            let now = d.t;
            let _ = d.w.act(Fam::Unlock { pin: crate::secret::Secret::of(&text(st, "passcode")) }, now);
            d.vault_settle();
        }
        Ok(d)
    }

    pub fn shell_mut(&mut self) -> &mut Shell {
        &mut self.w.shell
    }

    fn sized(&mut self, st: &In) -> String {
        self.size = egui::vec2(num(st, "width").unwrap_or(self.size.x), num(st, "height").unwrap_or(self.size.y));
        self.frames(3);
        format!("{} × {}", self.size.x, self.size.y)
    }

    pub(crate) fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(Vec::new());
        }
    }

    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
        self.t += STEP;
        let raw = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)), time: Some(self.t), modifiers: modifiers(&events), events, ..Default::default() };
        self.ctx.set_pixels_per_point(self.scale);
        let w = &mut self.w;
        let out = self.ctx.run_ui(raw, |ui| w.draw(ui));
        self.plates.keep(&out.textures_delta);
        self.drawn.clear();
        out.shapes.iter().for_each(|c| words(&c.shape, c.clip_rect, &mut self.drawn));
        self.drawn.retain(|(_, r)| r.is_positive());
        out.shapes
    }

    pub(crate) fn texts(&self) -> String {
        self.drawn.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join("\n")
    }

    fn flying(&self) -> Vec<&'static str> {
        self.w.shell.tasks.flying().into_iter().map(Kind::as_str).collect()
    }

    fn all_finished(&self) -> bool {
        self.w.shell.tasks.flying().into_iter().all(|k| self.w.shell.tasks.finished_in_flight(k))
    }

    fn wait_for(&mut self, k: Kind) -> usize {
        let (mut n, cap) = (0, std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS));
        while self.w.shell.tasks.in_flight(k) && std::time::Instant::now() < cap {
            self.frames(1);
            n += 1;
            if !self.w.shell.tasks.finished_in_flight(k) {
                std::thread::sleep(std::time::Duration::from_millis(PACE_MS));
            }
        }
        self.frames(1);
        n
    }

    fn vault_settle(&mut self) -> usize {
        let n = self.wait_for(Kind::Vault);
        self.vault_frames += n as u64;
        n
    }

    fn vault(&mut self, act: &str, st: &In) -> Result<(), String> {
        let now = self.t;
        match act {
            "pin" => {
                let pin = crate::secret::Secret::of(&text(st, "d"));
                if self.w.ux.gate_recover && self.w.ux.pin_words.iter().all(|w| !w.expose().trim().is_empty()) {
                    if self.w.ux.pin_again.is_empty() {
                        self.w.ux.pin_again = pin;
                    } else {
                        let words = super::super::faces::joined(&self.w.ux.pin_words);
                        let first = std::mem::take(&mut self.w.ux.pin_again);
                        let _ = self.w.act(Fam::RecoverWords { words, pin: first, again: pin }, now);
                    }
                    return Ok(());
                }
                let a = if self.w.ux.gate_reseal { Fam::Reseal { pin } } else { Fam::Unlock { pin } };
                let _ = self.w.act(a, now);
            }
            "forget" => self.w.ux.gate_recover = true,
            "words" => {
                let w = miknah_vault::words::split(&text(st, "w"));
                self.w.ux.pin_words = std::array::from_fn(|i| crate::secret::Secret::of(w.get(i).map(String::as_str).unwrap_or_default()));
            }
            "file" => {
                self.w.ux.pin_ks_path = text(st, "path");
                self.w.ux.pin_ks_pw = crate::secret::Secret::of(&text(st, "p"));
            }
            step => {
                let a = Action::of(step).ok_or_else(|| format!("口令一族里没有这一样:{step}"))?;
                let fam = crate::house::drive::fam::fam_of(&mut self.w.shell, a, st).ok_or_else(|| format!("口令一族里没有这一样:{step}"))??;
                let _ = self.w.act(fam, now);
            }
        }
        Ok(())
    }

    fn pick(&mut self, st: &In) -> Result<String, String> {
        let kind = match text(st, "kind").as_str() {
            "" | "file" => crate::platform::Pick::File,
            "folder" => crate::platform::Pick::Folder,
            "any" => crate::platform::Pick::FileOrFolder,
            other => return Err(format!("选档只收 file、folder、any:{other}")),
        };
        let with = text(st, "with");
        if !matches!(with.as_str(), "answer" | "refuse" | "cancel") {
            return Err(format!("选档替身只收 answer、refuse、cancel:{with}"));
        }
        if let Ok(mut s) = STAND_IN.lock() {
            *s = (with.clone(), text(st, "path"));
        }
        self.w.asker = stand_in_asker;
        let _ = kind;
        Ok(format!("选档替身 · {with}"))
    }

    fn press(&mut self, at: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
        self.frames(2);
    }

    fn click(&mut self, st: &In) -> Result<String, String> {
        let words = arg(st, "text")?;
        let nth: usize = num(st, "nth").map_or(0, |n| n as usize);
        let hits: Vec<egui::Rect> = self.drawn.iter().filter(|(t, _)| *t == words).map(|(_, r)| *r).collect();
        let at = if text(st, "last") == "true" { hits.last() } else { hits.get(nth) };
        let at = at.ok_or_else(|| format!("面上没有「{words}」这几个字"))?;
        self.press(match text(st, "field").as_str() {
            "under" => at.left_bottom() + egui::vec2(FIELD_IN, FIELD_BELOW),
            "after" => at.right_center() + egui::vec2(FIELD_AFTER, 0.0),
            "before" => at.left_center() - egui::vec2(FIELD_BEFORE, 0.0),
            _ => at.center(),
        });
        Ok(format!("按 {words}"))
    }

    fn icon(&mut self, st: &In) -> Result<String, String> {
        let want = arg(st, "icon")?;
        let nth: usize = num(st, "nth").map_or(0, |n| n as usize);
        let beside = text(st, "beside");
        let rows: Vec<egui::Rect> = self.drawn.iter().filter(|(t, _)| *t == beside).map(|(_, r)| *r).collect();
        if !beside.is_empty() && rows.is_empty() {
            return Err(format!("面上没有「{beside}」这几个字"));
        }
        let level = |at: egui::Pos2| beside.is_empty() || rows.iter().any(|r| at.y > r.top() - 12.0 && at.y < r.bottom() + 12.0 && at.x > r.left());
        let (screen, spots) = (egui::Rect::from_min_size(egui::Pos2::ZERO, self.size), miknah_ui::probe::spots(&self.ctx));
        let pressed = |at: egui::Pos2| self.ctx.viewport(|v| v.prev_pass.widgets.layers().any(|(_, w)| w.iter().any(|w| w.sense.senses_click() && w.enabled && w.interact_rect.contains(at))));
        let hits: Vec<egui::Pos2> = spots.iter().filter(|(n, _)| n.eq_ignore_ascii_case(&want)).map(|(_, r)| r.center()).filter(|at| screen.contains(*at) && level(*at) && pressed(*at)).collect();
        let at = *hits.get(nth).ok_or_else(|| format!("面上没有按得动的「{want}」图标键{}", if beside.is_empty() { String::new() } else { format!(",与「{beside}」同一行") }))?;
        self.press(at);
        Ok(format!("按图标 {want}"))
    }

    fn shot(&mut self, st: &In) -> Result<String, String> {
        let to = arg(st, "to")?;
        self.frames(num(st, "after").map_or(30, |n| n as usize));
        let shapes = self.frame(Vec::new());
        let prims = self.ctx.tessellate(shapes, self.scale);
        let size = [(self.size.x * self.scale) as usize, (self.size.y * self.scale) as usize];
        let rgba = self.plates.paint(&prims, size, self.scale);
        std::fs::write(&to, png(&rgba, size[0] as u32, size[1] as u32)).map_err(|e| format!("图写不进 {to}:{e}"))?;
        self.shots.push(Out::O(vec![
            ("height", Out::N(size[1] as u64)),
            ("route", Out::S(self.w.route().name())),
            ("texts", Out::A(self.drawn.iter().map(|(t, _)| Out::S(t.clone())).collect())),
            ("to", Out::S(to.clone())),
            ("width", Out::N(size[0] as u64)),
        ]));
        Ok(to)
    }

    fn house(&mut self, step: Action, args: &[(&str, &str)]) -> String {
        match self.w.house(crate::house::act::Act::with(step, args)) {
            Ok(s) => s,
            Err(e) => format!("拒 · {e}"),
        }
    }

    pub fn step(&mut self, act: Action, st: &In) -> Result<String, String> {
        let now = self.t;
        let held = text(st, "hold") == "true";
        Ok(match act {
            Action::Win => {
                let looks = text(st, "look");
                let other = !looks.is_empty() && self.w.shell.machine.appearance.as_deref() != Some(looks.as_str());
                let scaled = num(st, "scale").is_some_and(|x| x != self.scale);
                if other || scaled || !text(st, "passcode").is_empty() {
                    return Err("窗已经起了,这一步 win 只改得了宽高;深浅、倍数与口令写在头一步".into());
                }
                self.sized(st)
            }
            Action::WinPage => {
                let p = Some(text(st, "page")).filter(|p| !p.is_empty()).unwrap_or(crate::house::seam::PAGE_HOME.to_string());
                let seat = text(st, "seat");
                let a = if seat.is_empty() { String::new() } else { self.house(Action::Seat, &[("to", &seat)]) };
                let section = text(st, "section");
                let all = [("to", p.as_str()), ("section", section.as_str())];
                let b = self.house(Action::Page, &all[..if section.is_empty() { 1 } else { 2 }]);
                self.frames(3);
                format!("{a} · {p} · {b}")
            }
            Action::WinRail => {
                let p = arg(st, "page")?;
                let page = crate::house::parts::Page::of(&p).ok_or_else(|| format!("认不出这一页:{p}"))?;
                self.w.rail_to(Win::place_of(page), now);
                self.frames(2);
                format!("{p} · {}", self.w.route().name())
            }
            Action::WinKeyPress => {
                let key = arg(st, "key")?;
                let k = egui::Key::from_name(&key).ok_or_else(|| format!("认不出这一枚键:{key}"))?;
                let modifiers = if text(st, "command") == "true" { egui::Modifiers::COMMAND | egui::Modifiers::MAC_CMD } else { egui::Modifiers::NONE };
                for pressed in [true, false] {
                    self.frame(vec![egui::Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers }]);
                }
                self.frames(2);
                format!("{key} · {}", self.w.route().name())
            }
            Action::WinType if !text(st, "new-words").is_empty() => {
                let wrong = Some(text(st, "text")).filter(|_| text(st, "new-words") == "wrong");
                let asked = self.w.shell.new_words.as_ref().map(|f| f.picks.map(|p| (p, f.words()[p].clone()))).ok_or("没有要核的新助记词")?;
                for (p, w) in &asked {
                    let label = t(Key::IdWordN).replace("{0}", &(p + 1).to_string());
                    let at = self.drawn.iter().find(|(t, _)| *t == label).map(|(_, r)| *r).ok_or_else(|| format!("面上没有「{label}」这一格"))?;
                    self.press(at.left_bottom() + egui::vec2(FIELD_IN, FIELD_BELOW));
                    self.frame(vec![egui::Event::Text(wrong.clone().unwrap_or_else(|| w.expose().to_string()))]);
                }
                self.frames(2);
                format!("键入新助记词的 {} 格", asked.len())
            }
            Action::WinType => {
                let t = arg(st, "text")?;
                if text(st, "paste") == "true" {
                    self.frame(vec![egui::Event::Paste(t.clone())]);
                    self.frames(1);
                    return Ok(format!("粘贴 {} 字", t.chars().count()));
                }
                if self.ctx.memory(|m| m.focused().is_none()) {
                    return Err("没有键入:焦点不在输入格".into());
                }
                let whole = text(st, "whole") == "true";
                let back = || egui::Event::Key { key: egui::Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE };
                if whole && !self.ctx.text_edit_focused() {
                    self.frame((0..64).map(|_| back()).collect());
                } else if whole {
                    for pressed in [true, false] {
                        self.frame(vec![egui::Event::Key { key: egui::Key::A, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::COMMAND | egui::Modifiers::MAC_CMD }]);
                    }
                }
                self.frame(vec![if t.is_empty() { back() } else { egui::Event::Text(t.clone()) }]);
                self.frames(1);
                format!("{} {} 字", if whole { "换成" } else { "键入" }, t.chars().count())
            }
            Action::WinClick => self.click(st)?,
            Action::WinIcon => self.icon(st)?,
            Action::WinShot => self.shot(st)?,
            Action::WinSize => self.sized(st),
            Action::WinLock => {
                let _ = self.w.act(Fam::Lock, now);
                self.frames(1);
                "锁定".to_string()
            }
            Action::WinUnlock => {
                let pin = arg(st, "pin")?;
                let got = self.w.act(Fam::Unlock { pin: crate::secret::Secret::of(&pin) }, now);
                self.vault_settle();
                if self.w.shell.unlocked() { "解锁".to_string() } else { said_of(&got) }
            }
            Action::WinVault => {
                let a = arg(st, "act")?;
                self.vault(&a, st)?;
                if held { format!("{a} · 在飞") } else { format!("{a} · 落地前画 {} 帧", self.vault_settle()) }
            }
            Action::WinKey => {
                let id = crate::house::drive::fam::id_of(&arg(st, "to")?)?;
                let _ = self.w.act(Fam::SwitchIdentity { id }, now);
                if !held {
                    self.wait_for(Kind::Seat);
                }
                "切钥".to_string()
            }
            Action::WinSync => format!("刷新 · {}", self.house(Action::Refresh, &[])),
            Action::WinPass => {
                let by = num(st, "seconds").ok_or("win-pass 要 seconds")?;
                miknah_watch::clock::let_pass(std::time::Duration::from_secs_f32(by.max(0.0)));
                self.frames(2);
                format!("过了 {by} 秒")
            }
            Action::WinAwait if !text(st, "text").is_empty() => {
                let want = text(st, "text");
                let cap = std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS);
                while !self.texts().contains(&want) {
                    if std::time::Instant::now() >= cap {
                        return Err(format!("等不到「{want}」:{}", self.texts()));
                    }
                    self.frames(2);
                    std::thread::sleep(std::time::Duration::from_millis(PACE_MS));
                }
                self.frames(20);
                format!("等到 {want}")
            }
            Action::WinAwait => {
                let p = arg(st, "fifo")?;
                let mut b = [0u8; 1];
                let mut f = std::fs::File::open(&p).map_err(|e| format!("{p} 开不了:{e}"))?;
                std::io::Read::read_exact(&mut f, &mut b).map_err(|e| format!("{p} 读不到:{e}"))?;
                "后台在读".to_string()
            }
            Action::WinRelease => {
                let p = arg(st, "fifo")?;
                std::fs::write(&p, b"1").map_err(|e| format!("{p} 写不了:{e}"))?;
                "放行".to_string()
            }
            Action::WinJoin => {
                let cap = std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS);
                while !self.all_finished() && std::time::Instant::now() < cap {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                format!("做完 · 在飞 {}", self.flying().join(" "))
            }
            Action::WinFrame => {
                let n = num(st, "n").map_or(1, |n| n as usize);
                self.frames(n);
                format!("画 {n} 帧 · 门上 {} 位", self.w.ux.pin.chars())
            }
            Action::WinPick => self.pick(st)?,
            Action::DoorWait => {
                let want = self.w.shell.door_answered + num(st, "n").map_or(1, |n| n as usize);
                let cap = std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS);
                let ready = |s: &Shell| crate::house::approve::awaiting_card(s).is_some_and(|c| c.shown.is_some());
                while self.w.shell.door_answered < want && !ready(&self.w.shell) && std::time::Instant::now() < cap {
                    self.frames(1);
                    std::thread::sleep(std::time::Duration::from_millis(PACE_MS));
                }
                self.frames(2);
                let waiting = crate::house::approve::awaiting(&self.w.shell).map(|q| q.verb.clone()).unwrap_or_default();
                format!("桌面门 · 答了 {} 件 · 待批 {waiting}", self.w.shell.door_answered)
            }
            Action::WinSettle => {
                let (mut n, cap) = (0, std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS));
                while n < SETTLE_MAX && (!self.flying().is_empty() || self.w.shell.house_busy()) && std::time::Instant::now() < cap {
                    self.frames(1);
                    n += 1;
                    std::thread::sleep(std::time::Duration::from_millis(PACE_MS));
                }
                self.frames(30);
                format!("落定 · 在飞 {}", self.flying().join(" "))
            }
            other => {
                let args = args_of(st)?;
                let refs: Vec<(&str, &str)> = args.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                let said = match crate::house::drive::fam::fam_of(&mut self.w.shell, other, st) {
                    Some(f) => {
                        let got = self.w.act(f?, now);
                        if !held {
                            self.vault_settle();
                        }
                        said_of(&got)
                    }
                    None => self.house(other, &refs),
                };
                self.frames(1);
                said
            }
        })
    }

    pub fn finish(mut self) -> (Shell, Out) {
        let flying: Vec<Out> = self.flying().into_iter().map(|k| Out::S(k.to_string())).collect();
        let route = self.w.route().name();
        let texts = self.texts();
        let mut sh = self.w.shell;
        let rows = vec![
            ("flying", Out::A(flying)),
            ("route", Out::S(route)),
            ("texts", Out::S(texts)),
            ("vaultFrames", Out::N(self.vault_frames)),
            ("wizard", sh.desk.wizard_up.map_or(Out::Null, |w| Out::S(w.to_string()))),
            ("wordsShown", Out::B(sh.words.is_some())),
        ];
        sh.desk.sh.win = Some(Out::O(rows));
        (sh, Out::A(self.shots))
    }
}

fn modifiers(events: &[egui::Event]) -> egui::Modifiers {
    events.iter().find_map(|e| if let egui::Event::Key { modifiers, .. } = e { Some(*modifiers) } else { None }).unwrap_or_default()
}

static STAND_IN: std::sync::Mutex<(String, String)> = std::sync::Mutex::new((String::new(), String::new()));

fn stand_in_asker(_kind: crate::platform::Pick) -> Result<crate::platform::Wait, crate::fault::Fault> {
    let (with, path) = STAND_IN.lock().map(|s| s.clone()).unwrap_or_default();
    match with.as_str() {
        "refuse" => Err(crate::fault::Fault::known(crate::fault::Known::DialogUnavailable, crate::house::seam::PICK_NO_PANEL.to_string())),
        "cancel" => Ok(Box::new(|| Ok(None))),
        _ => Ok(Box::new(move || Ok(Some(path)))),
    }
}
