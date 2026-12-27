use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::landed::Landed;
use crate::house::parts::Tone;
use crate::house::queue::{self, Ask, Asked, State};
use crate::house::refresh::Cause;
use crate::house::shell::Toast;
use crate::shell::Shell;
use crate::task::Kind;

pub const SHEET_RAISE: &str = "queue-raise";
pub const SHEET_VOID: &str = "queue-void";

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    match a.step {
        Step::QueueOpen => Some(open(sh, a)),
        Step::QueueCheck | Step::QueueVoid | Step::QueueResend | Step::QueueRaise | Step::QueueHandled => Some(a.arg("tx").and_then(|tx| send(sh, a, &tx))),
        _ => None,
    }
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    let q = sh.desk.sh.queue.as_mut().ok_or_else(|| "待上链页还没有读到".to_string())?;
    if a.opt("open") == Some("false") {
        *q = queue::View { rows: q.rows.take(), ..Default::default() };
        return Ok("false".into());
    }
    let tx = a.arg("tx")?;
    let row = q.find(&tx).ok_or_else(|| format!("没有这一笔:{tx}"))?;
    q.open = Some(row.tx.clone());
    q.said = None;
    q.ask = None;
    Ok(tx)
}

fn send(sh: &mut Shell, a: &Act, tx: &str) -> Said {
    let row = sh.desk.sh.queue.as_ref().and_then(|q| q.find(tx).cloned()).ok_or_else(|| format!("没有这一笔:{tx}"))?;
    let asks = match a.step {
        Step::QueueRaise => Some(Ask::Raise),
        Step::QueueVoid => Some(Ask::Void),
        _ => None,
    };
    if a.opt("go") != Some("true") && let Some(ask) = asks {
        if let Some(q) = sh.desk.sh.queue.as_mut() {
            q.ask = (a.opt("close") != Some("true")).then_some(ask);
            q.fee = None;
        }
        fee_turn(sh);
        return Ok("问".into());
    }
    if let Some(why) = sh.write_why(crate::house::shell::Write::Chain(row.chain)) {
        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: why.clone(), next: String::new(), detail: None });
        return Err(why);
    }
    let (data, me) = (sh.desk.data.clone(), sh.desk.addr.clone());
    let (seat, now) = (sh.desk.seat(), sh.desk.pace_now());
    let session = sh.desk.session.fork().map_err(|e| crate::house::said_of(&e).detail)?;
    let site = match asks {
        Some(Ask::Raise) => Site::Sheet(SHEET_RAISE),
        Some(Ask::Void) => Site::Sheet(SHEET_VOID),
        None => Site::Page,
    };
    let (step, at) = (a.step, row.tx.clone());
    let (verb, args) = queue::verb_of(step).ok_or_else(|| step.name().to_string())?;
    let started = sh.house_spawn(Kind::QueueAct, site, true, move || {
        let given: Vec<(&str, &str)> = [("tx", at.as_str())].into_iter().chain(args).collect();
        let req = Asked { data: &data, seat, me: &me, now }.request(verb, &given);
        let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
        Landed::Sent(step, at, body)
    });
    if !started {
        return Ok("忙".into());
    }
    Ok(a.step.name().to_string())
}

pub(crate) fn fee_turn(sh: &mut Shell) {
    let Some(tx) = sh.desk.sh.queue.as_ref().filter(|q| q.ask == Some(Ask::Raise) && q.fee.is_none()).and_then(|q| q.shown()).filter(|r| r.state == State::Waiting).map(|r| r.tx.clone()) else { return };
    if sh.tasks.in_flight(Kind::Card) {
        return;
    }
    let (data, me, seat, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.seat(), sh.desk.pace_now());
    let Ok(session) = sh.desk.session.fork() else { return };
    sh.house_spawn(Kind::Card, Site::Page, false, move || {
        let req = Asked { data: &data, seat, me: &me, now }.raise_fee(&tx);
        let body = miknah_cli::deskwire::run_for_desktop(&req, miknah_cli::deskwire::Lent { session }).unwrap_or_default();
        Landed::Fee(tx, queue::fee_words(&body))
    });
}

pub(crate) fn fee_landed(sh: &mut Shell, tx: &str, got: Result<String, crate::house::parts::Said>) {
    if let Some(q) = sh.desk.sh.queue.as_mut().filter(|q| q.open.as_deref() == Some(tx)) {
        q.fee = Some(got);
    }
}

pub(crate) fn landed(sh: &mut Shell, step: Step, tx: &str, body: &str) {
    let row = sh.desk.sh.queue.as_ref().and_then(|q| q.find(tx).cloned());
    let name = row.as_ref().map(queue::act_name).unwrap_or_default();
    let refused = crate::house::refusal::of_answer(crate::lang::lang(), body);
    let member = |k: &str| miknah_literals::json::read(body.as_bytes()).ok().and_then(|v| v.get(k).and_then(|x| x.as_str().map(str::to_string)));
    let said = match &refused {
        Some(s) => s.clone(),
        None => queue::done(step, member("state").as_deref(), &name),
    };
    let by_choice = refused.as_ref().is_some_and(|s| s.name == miknah_cli::stop::E_SEND_STOPPED);
    if let Some(q) = sh.desk.sh.queue.as_mut() {
        if refused.is_none() && matches!(step, Step::QueueVoid | Step::QueueHandled) {
            q.open = None;
        }
        q.ask = None;
        q.fee = None;
        q.said = refused.filter(|_| !by_choice);
        let to = member("tx").filter(|_| matches!(step, Step::QueueResend | Step::QueueRaise) && q.said.is_none());
        if let (Some(to), Some(Ok(rows))) = (to, q.rows.as_mut())
            && let Some(r) = rows.iter_mut().find(|r| r.tx.eq_ignore_ascii_case(tx))
        {
            r.tx = to.clone();
            r.state = State::Waiting;
            r.judged = true;
            if q.open.is_some() {
                q.open = Some(to);
            }
        }
    }
    let toast = if said.tone == Tone::Bad {
        Toast::refused(&said)
    } else {
        Toast { tone: said.tone, head: said.detail.clone(), next: String::new(), detail: None }
    };
    if by_choice {
        sh.stopped_said(&said);
    } else {
        sh.desk.sh.toast(toast);
    }
    sh.desk.tr.push(step, crate::house::mark::FEATURE, format!("{} · {}", said.name, said.detail));
    sh.queue_read();
    sh.refresh_for(Cause::Landed);
    sh.desk.flush();
}
