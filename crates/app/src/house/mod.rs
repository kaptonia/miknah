pub mod act;
pub mod action;
pub mod addrbook;
pub mod approve;
pub mod bundle;
pub mod cands;
pub mod card;
pub mod coin;
pub mod company;
pub mod bychain;
pub mod deals;
pub mod desk;
pub mod docs;
pub mod came;
pub mod evidence;
pub mod drive;
pub mod exec;
pub mod export;
pub mod first;
pub mod flow;
pub mod forms;
pub mod gatecard;
pub mod general;
pub mod home;
pub mod i18n;
pub mod keys;
pub mod landed;
pub mod leaves;
pub mod links;
pub mod notice;
pub mod openurl;
pub mod ours;
pub mod papers;
pub mod parts;
pub mod post;
pub use crate::platform::house as platform;
pub mod purse;
pub mod queue;
pub mod refresh;
pub mod refusal;
pub mod routing;
pub mod seam;
pub mod settings;
pub mod shell;
pub mod shown;
pub mod steps;
pub mod sync;
pub mod term;
pub mod vocab;

#[macro_export]
macro_rules! fill {
    ($key:expr; $($a:expr),* $(,)?) => {
        $crate::house::i18n::filln($key, &[$($crate::house::i18n::arg(&$a)),*])
    };
}

pub fn said_of(e: &miknah_vault::vfault::Fault) -> parts::Said {
    match e.family() {
        Some(f) => parts::Said::bad(f.which().map_or("", |k| k.as_str()), f.human()),
        None => parts::Said::bad(e.name(), e.detail()),
    }
}

pub fn said_fault(f: &crate::fault::Fault) -> parts::Said {
    parts::Said::bad(f.which().map_or("", |k| k.as_str()), f.said())
}

pub mod mark {
    pub const FEATURE: miknah_literals::trace::Feature = miknah_literals::trace::Feature::H1;
}

pub fn is_house(k: crate::task::Kind) -> bool {
    use crate::task::Kind;
    matches!(k, Kind::Sync | Kind::Queue | Kind::QueueAct | Kind::First | Kind::Settings | Kind::Funds | Kind::ChainCheck | Kind::Card | Kind::Cands | Kind::Papers | Kind::Paper | Kind::Audit | Kind::Docs | Kind::Plan | Kind::Deal | Kind::Term | Kind::Dues | Kind::Contracts | Kind::Draw | Kind::Addrbook | Kind::Post | Kind::PostRead | Kind::PostLook | Kind::PostFetch | Kind::Watch | Kind::Keys | Kind::Renew | Kind::Export | Kind::Company | Kind::Others | Kind::Remind)
}

pub const WRITER: &str = "miknah-app";

pub fn data() -> Result<String, crate::fault::Fault> {
    Ok(crate::home::machine_dir()?.display().to_string())
}

pub fn store_fault(e: miknah_store::fault::Fault) -> crate::fault::Fault {
    crate::fault::Fault::from(e)
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn write_global(f: impl FnOnce(&mut miknah_store::settings::Global)) -> Result<(), crate::fault::Fault> {
    let data = data()?;
    let s = miknah_vault::store::open_write(&data, WRITER, now_secs().max(1)).map_err(store_fault)?;
    let mut g = miknah_vault::store::global_to_change(s.data()).map_err(store_fault)?;
    let was = g.clone();
    f(&mut g);
    if g == was {
        return Ok(());
    }
    miknah_vault::store::write_global(s.data(), &g).map_err(store_fault)
}

pub fn remeasure(shell: &mut crate::shell::Shell) {
    if !shell.desk.reads_all {
        shell.desk.measure_owed = true;
        return;
    }
    if let Some(root) = shell.home.as_ref().map(|h| h.root().to_path_buf()) {
        crate::action::spawn_for(shell, crate::task::Kind::Archive, move || measure(&root));
    }
}

pub fn measure(root: &std::path::Path) -> Result<crate::task::Done, crate::fault::Fault> {
    crate::task::stage_at(crate::task::Kind::Archive, 0);
    let home = crate::home::Home::open(root)?;
    let bytes = home.usage()?;
    let records = crate::backup::count_now()? as usize;
    let machine_items = crate::machine::read().and_then(|m| crate::backup::measured(m.backup.as_ref()));
    Ok(crate::task::Done::Archive { bytes, records, machine_items })
}
