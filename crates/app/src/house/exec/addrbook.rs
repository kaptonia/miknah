use miknah_contracts::label::{self, Change};

use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::parts::Tone;
use crate::house::shell::{Toast, Write};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let of = |k: &str| a.opt(k).unwrap_or_default().trim().to_string();
    let (to, was, name) = (of("to"), of("was"), of("label"));
    Some(match a.step {
        Step::BookAdd => write(sh, a, Change::Add { to: &to, label: &name }),
        Step::BookRename => write(sh, a, Change::Rename { to: &to, label: &name }),
        Step::BookReaddress => write(sh, a, Change::Readdress { was: &was, to: &to }),
        Step::BookRemove => write(sh, a, Change::Remove { to: &to }),
        Step::ContractLabel => write(sh, a, Change::Pin { to: &to, label: &name }),
        _ => return None,
    })
}

fn refusal_words(name: &str, detail: &str) -> String {
    match name {
        label::E_ADDRESS => t(Key::BookBadAddress),
        label::E_LABEL => t(Key::ErrECANDSLABEL),
        label::E_NAMED => crate::fill!(Key::BookNamed; detail.to_string()),
        label::E_NOT_IN => t(Key::BookNotIn),
        _ => crate::house::refusal::line(crate::lang::lang(), name, detail),
    }
}

fn refuse(sh: &mut Shell, name: &str, field: &str, said: String) -> Said {
    sh.desk.book_bad = Some((field.to_string(), name.to_string(), said.clone()));
    Err(format!("{name}: {said}"))
}

const NEAR: &str = "near";

fn write(sh: &mut Shell, a: &Act, c: Change<'_>) -> Said {
    if let Some(why) = sh.write_why(Write::Local) {
        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
        return Err(why);
    }
    let (data, me, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now());
    if let Change::Add { to, .. } | Change::Readdress { to, .. } = &c {
        let like = sh.desk.held.book.as_ref().and_then(|b| b.near(to)).map(|(_, n)| n.to_string());
        let asked = sh.desk.book_bad.as_ref().is_some_and(|(_, n, _)| *n == format!("{NEAR}:{to}"));
        if let Some(n) = like.filter(|_| !asked) {
            return refuse(sh, &format!("{NEAR}:{to}"), "address", crate::fill!(Key::BookNear; n));
        }
    }
    match label::change(&data, crate::house::seam::WRITER, now, &me, c) {
        Ok(writes) => {
            sh.desk.book_bad = None;
            sh.desk.book_form = None;
            sh.desk.rows_gen += 1;
            sh.book_read();
            if writes.is_empty() {
                return Ok(String::new());
            }
            let kept = writes.last().is_some_and(|(_, l)| !l.is_empty());
            let head = t(if kept { Key::BookSaved } else { Key::BookRemoved });
            sh.desk.sh.toast(Toast { tone: Tone::Ok, head: head.clone(), next: String::new(), detail: None });
            sh.desk.tr.push(a.step, miknah_contracts::mark::BOOK, head.clone());
            Ok(head)
        }
        Err((name, detail)) => {
            let said = refusal_words(&name, &detail);
            refuse(sh, &name, label::field_of(&name).unwrap_or("address"), said)
        }
    }
}
