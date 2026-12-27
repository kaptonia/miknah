use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::i18n::{self, Key};
use crate::house::parts::{Page, Tone};
use crate::house::refresh::Cause;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let whole = |v: String| v.parse::<u64>().map_err(|_| "at 要是整数".to_string());
    Some(match a.step {
        Step::Page => page(sh, a),
        Step::Seat => seat(sh, a),
        Step::OpenFile if files(a).len() > 1 => {
            let given = files(a);
            let n = given.len();
            given.into_iter().for_each(|p| crate::house::openurl::arrive(crate::house::openurl::Arrived::File(p)));
            sh.arrivals_turn();
            Ok(format!("{n} 份"))
        }
        Step::Url | Step::OpenFile => a.arg("u").map(|u| {
            let given = if a.step == Step::Url { crate::house::openurl::Arrived::Url(u) } else { crate::house::openurl::Arrived::File(u) };
            let before = sh.desk.sh.taken.len();
            sh.take_arrived(given);
            sh.desk.sh.taken.get(before).map_or_else(|| format!("排队 {}", sh.desk.pending.len()), |(k, _)| (*k).to_string())
        }),
        Step::Word => a.arg("key").map(|key| {
            let (text, got) = i18n::get_named(crate::lang::lang(), &key);
            sh.desk.sh.words.push((key.clone(), got, text.clone()));
            if !got {
                sh.desk.tr.push(Step::I18nMiss, miknah_literals::trace::Feature::H5, format!("取不到 {key}"));
            }
            text
        }),
        Step::Input => a.arg("at").and_then(whole).map(|at| {
            sh.desk.sh.last_input = at;
            format!("输入 · {at}")
        }),
        Step::Tick => a.arg("at").and_then(whole).map(|at| {
            if sh.idle_tick(sh.desk.sh.last_input as f64, at as f64) {
                return "闲置到时".to_string();
            }
            sh.desk.clock = Some(at);
            let had = sh.desk.sh.refresh_at;
            sh.house_tick();
            if sh.desk.sh.refresh_at != had { format!("周期到 · {at}") } else { format!("未到时 · {at}") }
        }),
        Step::Refresh => {
            sh.desk.sync_asked = true;
            sh.queue_read();
            sh.refresh_for(Cause::Key);
            Ok("刷新".into())
        }
        Step::DoorApprove => Ok(door(sh, true)),
        Step::DoorDecline => Ok(door(sh, false)),
        _ => return None,
    })
}

fn files(a: &Act) -> Vec<String> {
    a.args.iter().filter(|(k, _)| k == "u").flat_map(|(_, v)| v.split('\n').map(str::to_string)).collect()
}

fn page(sh: &mut Shell, a: &Act) -> Said {
    let to = a.arg("to")?;
    let p = Page::of(&to).ok_or_else(|| format!("认不出这一页:{to}"))?;
    if p == Some(Page::Queue) && sh.desk.addr.is_empty() {
        return Err(i18n::t(Key::ErrNoKey));
    }
    let section = a.opt("section").map(|s| crate::house::routing::section_of(s).ok_or_else(|| format!("没有这一节:{s}"))).transpose()?;
    sh.go_page_now(p);
    sh.desk.goto_section = section;
    Ok(p.map_or(crate::house::seam::PAGE_HOME, Page::name).to_string())
}

fn seat(sh: &mut Shell, a: &Act) -> Said {
    let to = a.arg("to")?;
    let s = Seat::of(&to).ok_or_else(|| format!("认不出这一席:{to}"))?;
    if s != sh.desk.seat()
        && let crate::action::Applied::Trouble(f) = crate::action::apply_settled(sh, crate::action::Action::SwitchRole { to: miknah_vault::vault::role_of(s.store()) })
    {
        return Err(format!("{} · {}", f.said(), f.tail()));
    }
    Ok(to)
}

fn door(sh: &mut Shell, go: bool) -> String {
    let Some(verb) = crate::house::approve::awaiting(sh).map(|q| q.verb.clone()) else { return "门 · 没有待批的请求".to_string() };
    if go {
        crate::house::approve::approve(sh);
        return format!("门 · 同意 {verb}");
    }
    crate::house::approve::decline(sh);
    sh.desk.sh.toast(Toast { tone: Tone::Note, head: i18n::t(Key::DoorDeclined), next: String::new(), detail: None });
    format!("门 · 拒绝 {verb}")
}
