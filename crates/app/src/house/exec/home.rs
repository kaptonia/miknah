use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::home::Find;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::HomeActs => Ok(acts(sh, a)),
        Step::NoteOpen => a.arg("reminder").and_then(|k| sh.note_open(&k)),
        _ => return None,
    })
}

fn acts(sh: &mut Shell, a: &Act) -> String {
    let h = sh.home_held();
    if a.opt("open") == Some("false") {
        h.find = None;
        return "false".into();
    }
    let was = h.find.clone().unwrap_or_default();
    let of = |k: &str, was: String| a.opt(k).map_or(was, str::to_string);
    h.find = Some(Find { q: of("q", was.q), from: of("from", was.from), to: of("to", was.to) });
    "true".into()
}
