use crate::house::desk::DoorLocal;
use crate::shell::Shell;
use miknah_cli::deskport::{Asked, Port};
use miknah_cli::fault::{Fault as Cf, R};
use miknah_literals::json::Out;

pub fn install() {
    static DESK: Desk = Desk;
    miknah_cli::deskport::install(&DESK);
    miknah_wallet::install();
    miknah_export::pdf::faces_from(miknah_ui::fonts::embedded);
}

struct Desk;

impl Port for Desk {
    fn act(&self, a: &Asked) -> R<Out> {
        let act = crate::cli_local::action_of(a)?;
        let mut shell = Shell::boot(miknah_ui::skin::Dressed { found: miknah_ui::fonts::Found::none(), missing: Vec::new() });
        if !a.who.is_empty() {
            opened(&mut shell, a)?;
        }
        let got = crate::cli_local::settle(&mut shell, act);
        crate::cli_local::answer(&shell, a, &got)
    }
}

fn opened(shell: &mut Shell, a: &Asked) -> R<()> {
    let down = |f: crate::fault::Fault| crate::cli_local::refused(&f);
    shell.desk.data = a.data.clone();
    shell.desk.addr = a.who.clone();
    shell.reread_vault();
    let dir = miknah_vault::store::home_at(&a.data, &a.who)?.ok_or_else(|| down(crate::fault::Fault::known(crate::fault::Known::NoHome, a.who.clone())))?;
    let mode = crate::action::chain::open_here(shell, &dir.display().to_string()).map_err(down)?;
    if mode.writable() {
        return Ok(());
    }
    let holder = shell.lock.as_ref().map(|l| l.holder().to_string()).unwrap_or_default();
    Err(miknah_store::fault::Fault::Locked { holder }.into())
}

fn body(r: R<Out>) -> miknah_cli::door::Reply {
    miknah_cli::door::Reply::Answered { body: miknah_cli::deskwire::written(&r.unwrap_or_else(|f| miknah_cli::answer::refuse(&f))) }
}

pub fn unfit(shell: &Shell, req: &miknah_cli::door::Request) -> Option<miknah_cli::door::Reply> {
    miknah_cli::verbwire::split(&req.verb)?;
    if let Some(f) = standing(shell, req) {
        return Some(body(Err(f)));
    }
    miknah_cli::deskwire::read_request(req).err().map(|body| miknah_cli::door::Reply::Answered { body })
}

fn standing(shell: &Shell, req: &miknah_cli::door::Request) -> Option<Cf> {
    let (seat, _) = miknah_cli::verbwire::split(&req.verb)?;
    if seat != shell.desk.seat().name() {
        return Some(Cf::down("desk", "E_DESK_OTHER_SEAT", format!("桌面停在 {}", shell.desk.seat().name())));
    }
    let who = req.one("address")?;
    (!who.eq_ignore_ascii_case(&shell.desk.addr)).then(|| Cf::down("desk", "E_DOOR_OTHER_KEY", who.to_string()))
}

pub fn at_desk(shell: &mut Shell, req: &miknah_cli::door::Request, answer: &std::sync::mpsc::Sender<miknah_cli::door::Reply>) -> bool {
    let Some((seat, verb)) = miknah_cli::verbwire::split(&req.verb).filter(|(_, v)| miknah_cli::deskport::local(v)) else { return false };
    let asked = Asked { seat: miknah_cli::seam::seat_of(seat), verb: verb.to_string(), data: shell.desk.data.clone(), who: shell.desk.addr.clone(), now: shell.desk.pace_now(), args: req.args.clone(), at_desk: true };
    let act = match crate::cli_local::action_of(&asked) {
        Ok(a) => a,
        Err(f) => {
            shell.door_send(answer, body(Err(f)));
            return true;
        }
    };
    match crate::action::apply(shell, act) {
        crate::action::Applied::Started(kind) => {
            let since = shell.tasks.landings(kind);
            shell.desk.door_local = Some(DoorLocal { answer: answer.clone(), asked, kind, since });
        }
        got => {
            let r = crate::cli_local::answer(shell, &asked, &got);
            shell.door_send(answer, body(r));
        }
    }
    true
}

pub fn first_read_owed(shell: &Shell) -> bool {
    let reading = shell.house_in_flight(crate::task::Kind::Sync) && shell.desk.sh.read_at().is_none() && shell.desk.sh.failed_any().is_none();
    reading && shell.desk.first_until.is_some_and(|t| std::time::Instant::now() < t)
}

pub const FIRST_READ_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

pub fn door_turn(shell: &mut Shell) {
    let Some(d) = shell.desk.door_local.take() else { return };
    if shell.tasks.in_flight(d.kind) {
        shell.desk.door_local = Some(d);
        return;
    }
    let r = if shell.tasks.landings(d.kind) > d.since { crate::cli_local::answer(shell, &d.asked, &crate::action::Applied::Started(d.kind)) } else { Err(crate::cli_local::lost(&d.asked.verb)) };
    shell.door_send(&d.answer, body(r));
}

pub(crate) fn closing(shell: &mut Shell) {
    locking(shell);
    crate::house::approve::closing(shell);
}

pub(crate) fn locking(shell: &mut Shell) {
    let Some(d) = shell.desk.door_local.take() else { return };
    shell.door_send(&d.answer, body(Err(crate::cli_local::lost(&d.asked.verb))));
}

pub(crate) fn run(shell: &mut Shell, req: miknah_cli::door::Request, answer: std::sync::mpsc::Sender<miknah_cli::door::Reply>) {
    use crate::door::{refused, Doing};
    use crate::fault::{Fault, Known};
    use crate::task::{Done, Kind};
    use miknah_cli::door::Reply;
    let data = req.home.clone();
    let asker = shell.door_asker.clone();
    let mut req = req;
    if req.one("address").is_none() && !shell.desk.addr.is_empty() {
        req.args.push(("address".into(), shell.desk.addr.clone()));
    }
    let started = crate::action::spawn_for(shell, Kind::Door, move || {
        let session = miknah_vault::session::Session::borrowed(&data).map_err(Fault::from)?;
        let lent = miknah_cli::deskwire::Lent { session };
        Ok(Done::Door(match miknah_cli::deskops::underway::under(Some(asker), || miknah_cli::deskwire::run_for_desktop(&req, lent)) {
            Some(body) => Reply::Answered { body },
            None => refused(&Fault::known(Known::DoorUnread, req.verb.clone())),
        }))
    });
    match started {
        crate::task::Spawned::Started => match shell.tasks.serial_of(Kind::Door) {
            Some(serial) => shell.door_doing = Some(Doing::Verb { answer, serial }),
            None => shell.door_send(&answer, refused(&Fault::known(Known::OutcomeLost, Kind::Door.as_str().to_string()))),
        },
        crate::task::Spawned::InFlight => shell.door_send(&answer, refused(&Fault::known(Known::InFlight, Kind::Door.as_str().to_string()))),
    }
}
