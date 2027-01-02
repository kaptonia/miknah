use crate::house::act::{Act, Said};
use crate::shell::Shell;

mod addrbook;
mod core;
mod docs;
mod export;
mod home;
mod keys;
pub(crate) mod first;
pub(crate) mod queue;
mod papers;
mod post;
mod settings;
mod term;

pub fn run(sh: &mut Shell, a: &Act) -> Said {
    let was = sh.desk.acting.replace(a.step);
    sh.desk.rows_gen += 1;
    let domains: [fn(&mut Shell, &Act) -> Option<Said>; 12] = [core::run, home::run, addrbook::run, queue::run, first::run, papers::run, docs::run, keys::run, term::run, post::run, export::run, settings::run];
    let said = domains.iter().find_map(|d| d(sh, a)).unwrap_or_else(|| Err(format!("{} 在这一层没有执行处", a.step.name())));
    sh.desk.acting = was;
    said
}
