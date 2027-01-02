use miknah_literals::json::{read, In, Out};

use crate::action::{Action as Fam, Applied};
use crate::house::act::Act;
use crate::house::action::Action;
use crate::house::i18n::Lang;
use crate::shell::Shell;
use crate::task::Kind;

pub(crate) mod fam;
mod gate;
mod menu;

pub struct Run<'a> {
    pub data: &'a str,
    pub lang: Lang,
    pub budget_ms: u64,
    pub now: u64,
    pub passcode: Option<String>,
}

pub struct Driven {
    pub shell: Shell,
    pub path: String,
    pub gate: Out,
    pub menu: Out,
    pub shots: Out,
}

struct Drive {
    gate: gate::Gate,
    menu: Option<menu::Menu>,
    door: usize,
    #[cfg(feature = "desktop")]
    win: Option<crate::window::house::windrive::WinDrive>,
}

static CLOCK: std::sync::Mutex<Option<(usize, String, std::time::Instant)>> = std::sync::Mutex::new(None);

pub const STEP_SPANS: u64 = 3;

fn clock_on(i: usize, what: &str) {
    *CLOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some((i, what.to_string(), std::time::Instant::now()));
}

fn clock_off() {
    *CLOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn watch(budget_ms: u64, then: impl Fn(String) + Send + 'static) -> Result<(), String> {
    crate::task::start_named("drive-clock", move || loop {
        std::thread::sleep(std::time::Duration::from_millis(50));
        overdue_then(budget_ms, &then);
    })
    .map(|_| ())
    .map_err(|e| format!("驱动门的钟起不来:{e}"))
}

pub fn overdue_then(budget_ms: u64, then: impl FnOnce(String)) {
    let g = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(feature = "desktop")]
    let backstop = crate::window::house::windrive::SETTLE_SECS;
    #[cfg(not(feature = "desktop"))]
    let backstop = 0;
    let limit = std::time::Duration::from_millis(budget_ms.max(1).saturating_mul(STEP_SPANS)) + std::time::Duration::from_secs(backstop);
    if let Some((i, what, at)) = g.as_ref().filter(|(.., at)| at.elapsed() >= limit) {
        let _ = at;
        then(format!("第 {i} 步 {what} 过了步单预算({budget_ms} 毫秒 × {STEP_SPANS},加窗步落定上限 {backstop} 秒),没有回来"));
    }
}

pub fn run(script: &[u8], r: &Run<'_>) -> Result<Driven, String> {
    let out = run_steps(script, r);
    clock_off();
    out
}

fn run_steps(script: &[u8], r: &Run<'_>) -> Result<Driven, String> {
    let doc = read(script).map_err(|e| format!("脚本不是一份读得动的 JSON:{e}"))?;
    let steps = match doc.get("steps") {
        Some(In::Arr(a)) => a.clone(),
        _ => return Err("脚本上要有一张 steps 表".to_string()),
    };
    crate::house::i18n::set(r.lang);
    clock_on(0, "start");
    let mut sh = boot(r)?;
    crate::house::notice::log::turn(&mut sh);
    let mut d = Drive { gate: gate::Gate::default(), menu: None, door: 0, #[cfg(feature = "desktop")] win: None };
    for (i, st) in steps.iter().enumerate() {
        let what = st.get("do").and_then(|x| x.as_str()).ok_or_else(|| format!("第 {} 步上没有 do", i + 1))?;
        clock_on(i + 1, what);
        let act = Action::of(what).ok_or_else(|| format!("脚本上认不出这一步:{what}"))?;
        #[cfg(feature = "desktop")]
        if let Some(w) = d.win.as_mut() {
            let say = w.step(act, st)?;
            w.shell_mut().desk.tr.push(act, crate::house::mark::FEATURE, say);
            continue;
        }
        #[cfg(feature = "desktop")]
        if act == Action::Win {
            let shell = std::mem::replace(&mut sh, boot_bare());
            let mut w = crate::window::house::windrive::WinDrive::start(shell, st)?;
            w.shell_mut().desk.tr.push(act, crate::house::mark::FEATURE, "起窗".into());
            d.win = Some(w);
            continue;
        }
        let before = sh.desk.tr.taken;
        let say = d.step(&mut sh, r, act, st)?;
        if st.get("hold").and_then(|x| x.as_str()) != Some("true") {
            settle(&mut sh, r.budget_ms);
        }
        crate::house::notice::log::turn(&mut sh);
        let fresh = (sh.desk.tr.taken - before) as usize;
        if !sh.desk.tr.steps.iter().rev().take(fresh).any(|x| x.what == act.name()) {
            sh.desk.tr.push(act, crate::house::mark::FEATURE, say);
        }
    }
    clock_on(steps.len() + 1, "finish");
    let mut shots = Out::A(Vec::new());
    #[cfg(feature = "desktop")]
    if let Some(w) = d.win.take() {
        (sh, shots) = w.finish();
    }
    #[cfg(not(feature = "desktop"))]
    let _ = &mut shots;
    clock_off();
    let path = sh.desk.tr.save(r.data)?;
    let gate = d.gate.rows(&sh);
    let menu = d.menu.as_ref().map_or(Out::O(Vec::new()), menu::Menu::rows);
    Ok(Driven { shell: sh, path, gate, menu, shots })
}

fn boot(r: &Run<'_>) -> Result<Shell, String> {
    miknah_vault::records::bind(r.data).map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
    let mut sh = boot_bare();
    sh.desk.reads_all = true;
    sh.desk.data = r.data.to_string();
    sh.desk.session = miknah_vault::session::Session::locked(r.data);
    sh.desk.clock = (r.now > 0).then_some(r.now);
    let _ = crate::action::start(&mut sh);
    if let Some(l) = sh.speaks() {
        crate::lang::set(l);
    }
    if let Some(p) = &r.passcode {
        match applied(&mut sh, Fam::Unlock { pin: crate::secret::Secret::of(p) }) {
            Applied::Unlocked => {}
            Applied::Trouble(f) => return Err(format!("开局口令没过:{} · {}", f.said(), f.tail())),
            other => return Err(format!("开局口令没过:{other:?}")),
        }
        settle(&mut sh, r.budget_ms);
    }
    Ok(sh)
}

pub(crate) fn boot_bare() -> Shell {
    #[cfg(feature = "desktop")]
    return crate::window::house::shell_headless();
    #[cfg(not(feature = "desktop"))]
    return Shell::boot(miknah_ui::skin::Dressed { found: miknah_ui::fonts::find(), missing: Vec::new() });
}

pub(crate) fn settle(sh: &mut Shell, budget_ms: u64) {
    let start = std::time::Instant::now();
    let until = start + std::time::Duration::from_millis(budget_ms.max(1));
    loop {
        let landed = sh.drain_at(start.elapsed().as_secs_f64());
        crate::house::notice::log::landed(sh, &landed);
        sh.house_tick();
        let busy = sh.house_busy() || Kind::ALL.iter().any(|k| sh.tasks.in_flight(*k));
        if !busy || std::time::Instant::now() >= until {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

impl Drive {
    fn step(&mut self, sh: &mut Shell, r: &Run<'_>, act: Action, st: &In) -> Result<String, String> {
        if let Some(said) = gate::step(&mut self.gate, sh, r, act, st) {
            return said;
        }
        if let Some(said) = menu::step(&mut self.menu, sh, act, st) {
            return said;
        }
        if act == Action::DoorWait {
            return self.door_wait(sh, r, st);
        }
        match fam::fam_of(sh, act, st) {
            Some(f) => fam::applied_step(sh, act, f?),
            None => house_said(sh, Act { step: act, args: args_of(st)? }),
        }
    }

    fn door_wait(&mut self, sh: &mut Shell, r: &Run<'_>, st: &In) -> Result<String, String> {
        let n: usize = arg(st, "n")?.parse().map_err(|_| "n 要是要接的请求数".to_string())?;
        sh.door_sync();
        if sh.door.is_none() {
            let why = match &sh.door_shut {
                Some((_, f)) => f.said().to_string(),
                None if !sh.unlocked() => "锁着".to_string(),
                None => "本实例不是这一数据根的写者".to_string(),
            };
            return Ok(format!("door-wait · 门没开:{why}"));
        }
        let start = self.door.min(sh.door_answered);
        let until = std::time::Instant::now() + std::time::Duration::from_millis(r.budget_ms.max(1));
        let ready = |sh: &Shell| crate::house::approve::awaiting_card(sh).is_some_and(|c| c.shown.is_some());
        while (sh.door_answered - start < n || sh.door_doing.is_some() || sh.desk.door_local.is_some()) && !ready(sh) && std::time::Instant::now() < until {
            settle(sh, 20);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.door = sh.door_answered;
        let waiting = crate::house::approve::awaiting(sh).map(|q| format!(" · 待批 {}", q.verb)).unwrap_or_default();
        Ok(format!("door-wait · 接了 {} 件{waiting}", sh.door_answered - start))
    }
}

pub(crate) fn applied(sh: &mut Shell, f: Fam) -> Applied {
    let got = crate::action::apply_settled(sh, f);
    crate::house::notice::log::applied(sh, &got);
    got
}

pub(crate) fn house_said(sh: &mut Shell, a: Act) -> Result<String, String> {
    let before = sh.desk.sh.toasts.clone();
    match applied(sh, Fam::House(a)) {
        Applied::House(said) => {
            if let Err(e) = &said {
                crate::house::notice::log::refused(sh, &before, e);
            }
            Ok(said.unwrap_or_else(|e| format!("拒 · {e}")))
        }
        other => Ok(said_of(&other)),
    }
}

pub(crate) fn said_of(a: &Applied) -> String {
    match a {
        Applied::Trouble(f) => format!("拒 · {} · {}", f.said(), f.tail()),
        other => {
            let s = format!("{other:?}");
            s.split([' ', '(', '{']).next().unwrap_or_default().to_string()
        }
    }
}

pub(crate) fn arg(st: &In, k: &str) -> Result<String, String> {
    st.get(k).and_then(|x| x.as_str()).map(str::to_string).ok_or_else(|| format!("这一步要 {k}"))
}

pub(crate) fn args_of(st: &In) -> Result<Vec<(String, String)>, String> {
    let In::Obj(m) = st else { return Ok(Vec::new()) };
    m.iter()
        .filter(|(k, _)| k != "do")
        .map(|(k, v)| {
            Ok((k.clone(), match v {
                In::Str(s) => s.clone(),
                In::Int(n) => n.to_string(),
                In::Bool(b) => b.to_string(),
                _ => return Err(format!("{k} 这一栏的形认不出")),
            }))
        })
        .collect()
}

pub fn rows(d: &Driven) -> Out {
    let sh = &d.shell;
    let s = |x: &str| Out::S(x.to_string());
    let writes = |w| sh.write_cause(w).map_or(Out::Null, s);
    let say = sh.rail_say(&Kind::ALL.iter().copied().filter(|k| sh.house_doing(*k)).collect::<Vec<_>>(), sh.chain_reading(), false, crate::house::desk::wall_now());
    let (status, _) = crate::house::sync::say_words_by(crate::lang::lang(), &say, &|k| sh.doing_word(crate::lang::lang(), k));
    let mut shell = sh.desk.sh.rows();
    shell.extend(sh.desk.held.term.rows());
    shell.extend(crate::house::export::rows_of(&sh.desk.held.export));
    shell.extend(crate::house::company::rows_of(&sh.desk.held.company));
    shell.sort_by(|a, b| a.0.cmp(b.0));
    let mut m = vec![
        ("address", s(&sh.desk.addr)),
        ("arrivals", Out::A(sh.desk.pending.iter().map(|a| Out::O(vec![("kind", s(a.word())), ("what", s(a.what()))])).collect())),
        ("door", Out::O(vec![
            ("answered", Out::N(sh.door_answered as u64)),
            ("card", crate::house::approve::awaiting(sh).map_or(Out::Null, |q| crate::house::card::out(q, crate::house::approve::awaiting_card(sh)))),
            ("open", Out::B(sh.door.is_some())),
            ("queued", Out::N(crate::house::approve::queued(sh) as u64)),
        ])),
        ("gate", d.gate.clone()),
        ("lang", s(crate::lang::lang().as_str())),
        ("locked", Out::B(!sh.unlocked())),
        ("menu", d.menu.clone()),
        ("notices", sh.desk.notices.out()),
        ("shell", Out::O(shell)),
        ("shots", d.shots.clone()),
        ("status", s(&status)),
        ("steps", sh.desk.tr.rows()),
        ("trace", s(&d.path)),
        ("write", Out::O(vec![("local", writes(crate::house::shell::Write::Local)), ("vault", writes(crate::house::shell::Write::Vault))])),
        ("writer", sh.writer().map_or(Out::Null, |w| s(w.as_str()))),
    ];
    m.push(("ok", Out::B(true)));
    Out::O(m)
}
