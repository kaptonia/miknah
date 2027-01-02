use crate::door::Asked;
use crate::fault::{Fault, Known};
use crate::shell::Shell;
use miknah_cli::door::{Reply, Request};

pub struct Held {
    pub asked: Asked,
    pub open_until: Option<u64>,
    pub home: Option<std::path::PathBuf>,
    pub approved: bool,
    pub card: crate::house::card::Card,
}

pub struct Told {
    pub verb: String,
    pub serial: Option<u64>,
    pub answer: std::sync::mpsc::Receiver<Reply>,
    pub req: Request,
    pub home: Option<std::path::PathBuf>,
    pub card: crate::house::card::Card,
    pub back: Option<std::sync::mpsc::Sender<Reply>>,
    pub waited: bool,
    pub(crate) asker: crate::door::Asker,
}

fn home_of(shell: &Shell) -> Option<std::path::PathBuf> {
    shell.home.as_ref().map(|h| h.root().to_path_buf())
}

fn signs(q: &Request) -> bool {
    miknah_cli::verbwire::split(&q.verb).is_some_and(|(seat, v)| miknah_cli::schema::signs(seat, v, &q.args))
}

fn consents(q: &Request) -> bool {
    miknah_cli::verbwire::split(&q.verb).is_some_and(|(seat, v)| miknah_cli::schema::consents(seat, v))
}

fn wait_of(q: &Request) -> u64 {
    q.one("wait").and_then(|w| w.parse().ok()).unwrap_or(0)
}

pub fn gate(shell: &mut Shell, a: Asked) -> Option<Asked> {
    if let Some(r) = crate::cli_port::unfit(shell, &a.req) {
        shell.door_send(&a.answer, r);
        return None;
    }
    let leaves = || miknah_seal::machine::turn(miknah_cli::home::anchor_now(&shell.machine), 1) == miknah_seal::machine::Turn::Leave;
    if consents(&a.req) && leaves() {
        let f = Fault::known(Known::CliQueueOnly, a.req.verb.clone());
        shell.door_send(&a.answer, crate::door::refused(&f));
        return None;
    }
    if !signs(&a.req) || std::mem::take(&mut shell.desk.door_cleared) {
        return Some(a);
    }
    match miknah_seal::machine::turn(miknah_cli::home::anchor_now(&shell.machine), 1) {
        miknah_seal::machine::Turn::Send | miknah_seal::machine::Turn::Nothing => Some(a),
        miknah_seal::machine::Turn::Leave => {
            queue(shell, a);
            None
        }
    }
}


fn queue(shell: &mut Shell, a: Asked) {
    let wait = wait_of(&a.req);
    let open_until = (wait > 0).then(|| shell.desk.pace_now().saturating_add(wait));
    let count = shell.desk.door_held.len() as u64 + 1;
    if open_until.is_none() {
        shell.door_send(&a.answer, Reply::Queued { count });
    }
    let home = home_of(shell);
    let card = crate::house::card::Card::fresh(shell.desk.pace_now());
    shell.desk.door_held.push_back(Held { asked: a, open_until, home, approved: false, card });
    look(shell);
}

pub fn look(shell: &mut Shell) {
    let Some(i) = front(shell) else { return };
    let now = shell.desk.pace_now();
    if shell.desk.door_held[i].card.read_due().is_none_or(|t| now < t) || shell.tasks.in_flight(crate::task::Kind::Card) {
        return;
    }
    preview(shell, i);
}

fn preview(shell: &mut Shell, i: usize) {
    let now = shell.desk.pace_now();
    let Some((id, now, req)) = shell.desk.door_held.get_mut(i).map(|h| {
        h.card.read = now;
        (h.card.id, h.card.timed(now), h.asked.req.clone())
    }) else {
        return;
    };
    let Ok(session) = shell.desk.session.fork() else { return };
    let (data, addr) = (shell.desk.data.clone(), shell.desk.addr.clone());
    shell.house_spawn(crate::task::Kind::Card, crate::house::desk::Site::Page, false, move || crate::house::landed::Landed::Card(id, crate::house::card::preview(&req, &data, &addr, now, session)));
}

pub fn card_landed(shell: &mut Shell, id: u64, got: crate::house::card::Shown) {
    let Some(i) = shell.desk.door_held.iter().position(|h| h.card.id == id) else { return look(shell) };
    let card = &mut shell.desk.door_held[i].card;
    let asked = std::mem::take(&mut card.asked);
    let same = card.shown.as_ref().is_some_and(|s| s.same(&got));
    if asked && same {
        shell.desk.door_held[i].approved = true;
        return run_approved(shell);
    }
    if asked {
        card.was = card.shown.take();
    }
    card.shown = Some(got);
    look(shell);
}

pub fn awaiting_card(shell: &Shell) -> Option<&crate::house::card::Card> {
    front(shell).map(|i| &shell.desk.door_held[i].card)
}

pub fn card_held(shell: &Shell) -> bool {
    shell.desk.door_held.iter().any(|h| h.open_until.is_some())
}

fn busy(shell: &Shell) -> bool {
    shell.door_doing.is_some() || shell.desk.door_local.is_some() || shell.tasks.in_flight(crate::task::Kind::Door)
}

pub fn holding(shell: &Shell) -> bool {
    card_held(shell) || busy(shell) || crate::cli_port::first_read_owed(shell)
}

fn front(shell: &Shell) -> Option<usize> {
    if !shell.unlocked() {
        return None;
    }
    shell.desk.door_held.iter().position(|h| !h.approved)
}

pub fn awaiting(shell: &Shell) -> Option<&Request> {
    front(shell).map(|i| &shell.desk.door_held[i].asked.req)
}

pub fn queued(shell: &Shell) -> usize {
    shell.desk.door_held.len()
}

pub fn awaiting_flags(shell: &Shell) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for (k, _) in awaiting(shell).map(|q| q.args.as_slice()).unwrap_or_default() {
        if !names.contains(k) {
            names.push(k.clone());
        }
    }
    names
}

pub fn approve(shell: &mut Shell) {
    let Some(i) = front(shell) else { return };
    let card = &mut shell.desk.door_held[i].card;
    if card.asked || !card.ready() {
        return;
    }
    card.asked = true;
    if !shell.tasks.in_flight(crate::task::Kind::Card) {
        preview(shell, i);
    }
}

fn run_approved(shell: &mut Shell) {
    if !shell.unlocked() || busy(shell) {
        return;
    }
    let Some(i) = shell.desk.door_held.iter().position(|h| h.approved) else { return };
    let Some(h) = shell.desk.door_held.remove(i) else { return };
    let back = h.open_until.is_some().then_some(h.asked.answer);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut req = h.asked.req.clone();
    if req.one("now").is_none() {
        req.args.push(("now".into(), h.card.at.to_string()));
    }
    shell.desk.door_cleared = true;
    let asker = h.asked.asker.clone();
    shell.door_do(Asked { req: req.clone(), answer: tx, asker: h.asked.asker });
    shell.desk.door_cleared = false;
    let serial = match &shell.door_doing {
        Some(crate::door::Doing::Verb { serial, .. }) => Some(*serial),
        None => None,
    };
    shell.desk.door_told.push(Told { verb: req.verb.clone(), serial, answer: rx, req, home: h.home, card: h.card, waited: back.is_some(), back, asker });
}

pub fn told(shell: &mut Shell, landed: &[crate::task::Outcome]) {
    let mut kept = Vec::new();
    for t in std::mem::take(&mut shell.desk.door_told) {
        let got = match t.serial {
            Some(serial) => match landed.iter().find(|o| o.serial == serial) {
                Some(o) => Some(match &o.result {
                    Ok(crate::task::Done::Door(r)) => r.clone(),
                    Err(f) if !t.waited && f.which() == Some(Known::VaultLocked) && !shell.unlocked() => {
                        let (answer, _) = std::sync::mpsc::channel();
                        shell.desk.door_held.push_front(Held { asked: Asked { req: t.req, answer, asker: t.asker }, open_until: None, home: t.home, approved: true, card: t.card });
                        continue;
                    }
                    Err(f) => crate::door::refused(f),
                    Ok(_) => crate::door::refused(&Fault::known(Known::OutcomeLost, crate::task::Kind::Door.as_str().to_string())),
                }),
                None if shell.tasks.serial_of(crate::task::Kind::Door) != Some(serial) => Some(crate::door::refused(&Fault::known(Known::OutcomeLost, crate::task::Kind::Door.as_str().to_string()))),
                None => None,
            },
            None => match t.answer.try_recv() {
                Ok(r) => Some(r),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(crate::door::refused(&Fault::known(Known::OutcomeLost, crate::task::Kind::Door.as_str().to_string()))),
            },
        };
        match got {
            Some(r) => {
                if let Some(back) = &t.back {
                    let _ = back.send(r.clone());
                } else {
                    crate::door::heard(&t.asker, &r);
                }
                crate::house::remeasure(shell);
                shell.queue_read();
                shell.refresh_for(crate::house::refresh::Cause::Landed);
                let (tone, head, detail) = outcome(&crate::house::card::action_line(&t.req), &r);
                shell.desk.door_lines.push_back(crate::house::shell::Toast { tone, head, next: String::new(), detail });
            }
            None => kept.push(t),
        }
    }
    shell.desk.door_told = kept;
    if shell.unlocked() && !shell.covered() && shell.desk.sh.toasts.is_empty() {
        if let Some(line) = shell.desk.door_lines.pop_front() {
            shell.desk.sh.toast(line);
        }
    }
}

fn outcome(verb: &str, r: &Reply) -> (crate::house::parts::Tone, String, Option<String>) {
    use crate::house::parts::Tone;
    let not_done = |detail: String| (Tone::Bad, crate::house::i18n::filln(crate::house::i18n::Key::DoorApprovedFailed, &[verb]), Some(detail));
    match r {
        Reply::Answered { body } => {
            let ok = miknah_literals::json::read_raw(body.as_bytes()).ok().is_some_and(|v| v.get("ok") == Some(&miknah_literals::json::Raw::Bool(true)));
            if ok {
                (Tone::Ok, crate::house::i18n::filln(crate::house::i18n::Key::DoorApprovedDone, &[verb]), None)
            } else {
                not_done(body.clone())
            }
        }
        Reply::Refused { code, tail, .. } | Reply::Partial { code, tail, .. } => not_done(format!("{code} · {tail}")),
        Reply::Reverted { tx, status } => not_done(format!("reverted {tx} status {status}")),
        Reply::Wrote { entry_id, .. } => not_done(format!("wrote {entry_id}")),
        Reply::Anchored { tx, block } => not_done(format!("anchored {tx} block {block}")),
        Reply::NotYet { tx, .. } => not_done(format!("not yet {tx}")),
        Reply::Unheard { tx, detail } => not_done(format!("unheard {tx} · {detail}")),
        Reply::Voided { tx } => not_done(format!("voided {tx}")),
        Reply::Kit { kit_id, .. } => not_done(format!("kit {kit_id}")),
        Reply::Queued { count } => not_done(format!("queued {count}")),
        Reply::OnDesktop => not_done("on desktop".to_string()),
        Reply::Beside { reply, .. } => outcome(verb, reply),
        Reply::Closed => not_done("closed".to_string()),
    }
}

pub fn decline(shell: &mut Shell) {
    let Some(i) = front(shell) else { return };
    let Some(h) = shell.desk.door_held.remove(i) else { return };
    let f = Fault::known(Known::Denied, h.asked.req.verb.clone()).worded(Some(crate::lang::Key::DoorDeclined), Some(crate::lang::Key::DoorDeclinedNext));
    let r = crate::door::refused(&f);
    shell.door_send(&h.asked.answer, r);
    look(shell);
}

pub fn expire(shell: &mut Shell, landed: &[crate::task::Outcome]) {
    let here = home_of(shell);
    let locked = !shell.unlocked();
    let mut gone: Vec<Held> = Vec::new();
    let mut kept = std::collections::VecDeque::new();
    for h in std::mem::take(&mut shell.desk.door_held) {
        if locked || (here.is_some() && h.home == here) {
            kept.push_back(h);
        } else {
            gone.push(h);
        }
    }
    shell.desk.door_held = kept;
    for h in &gone {
        if h.open_until.is_some() {
            shell.door_send(&h.asked.answer, Reply::Closed);
        }
    }
    if !gone.is_empty() {
        dropped_said(shell, gone.len());
    }
    let now = shell.desk.pace_now();
    let count = shell.desk.door_held.len() as u64;
    let due: Vec<usize> = shell.desk.door_held.iter().enumerate().filter(|(_, h)| !h.approved && h.open_until.is_some_and(|t| now >= t)).map(|(i, _)| i).collect();
    for i in due {
        let answer = shell.desk.door_held[i].asked.answer.clone();
        shell.desk.door_held[i].open_until = None;
        shell.door_send(&answer, Reply::Queued { count });
    }
    told(shell, landed);
    run_approved(shell);
    look(shell);
}

fn dropped_said(shell: &mut Shell, n: usize) {
    let head = crate::house::i18n::filln(crate::house::i18n::Key::DoorQueueDropped, &[&n.to_string()]);
    shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head, next: String::new(), detail: None });
}

pub fn next_due(shell: &Shell) -> Option<u64> {
    let waits = shell.desk.door_held.iter().filter(|h| !h.approved).filter_map(|h| h.open_until);
    waits.chain(awaiting_card(shell).filter(|c| c.shown.is_some()).and_then(|c| c.read_due())).min()
}

pub fn closing(shell: &mut Shell) {
    for t in &mut shell.desk.door_told {
        let Some(back) = t.back.take() else { continue };
        let own = if t.serial.is_none() { t.answer.try_recv().ok() } else { None };
        if let Some(r) = &own {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(r.clone());
            t.answer = rx;
        }
        let _ = back.send(own.unwrap_or_else(|| crate::door::cut_reply(&t.req.verb, crate::door::Cut { tx: t.asker.last(), ..crate::own::door_cut(&t.req.verb, &t.req.args) })));
    }
}

pub fn closed(shell: &mut Shell) {
    let held = std::mem::take(&mut shell.desk.door_held);
    for h in held {
        if h.open_until.is_some() {
            shell.door_send(&h.asked.answer, Reply::Closed);
        } else {
            shell.desk.door_held.push_back(h);
        }
    }
    shell.desk.door_cleared = false;
}

#[cfg(test)]
mod outcome_tests {
    use super::outcome;
    use crate::house::i18n::{filln, Key};
    use crate::house::parts::Tone;
    use miknah_cli::door::Reply;

    #[test]
    fn done_only_when_the_verbs_own_answer_says_ok() {
        let v = "seller-offer-sign";
        let done = filln(Key::DoorApprovedDone, &[v]);
        let failed = filln(Key::DoorApprovedFailed, &[v]);
        assert_eq!(outcome(v, &Reply::Answered { body: r#"{"ok":true,"sig":"0x01"}"#.into() }), (Tone::Ok, done, None));
        let inner = r#"{"ok":false,"reason":"E_X","detail":"\"ok\":true"}"#;
        assert_eq!(outcome(v, &Reply::Answered { body: inner.into() }), (Tone::Bad, failed.clone(), Some(inner.to_string())));
        assert_eq!(outcome(v, &Reply::Answered { body: "not json".into() }).1, failed);
        let refused = Reply::Refused { code: "LOCKED".into(), tail: "t".into(), network: false, zh: String::new(), en: String::new() };
        assert_eq!(outcome(v, &refused), (Tone::Bad, failed.clone(), Some("LOCKED · t".to_string())));
        for r in [Reply::Closed, Reply::OnDesktop, Reply::Queued { count: 1 }, Reply::Anchored { tx: "0x02".into(), block: 7 }, Reply::Reverted { tx: "0x03".into(), status: 0 }] {
            let (tone, head, detail) = outcome(v, &r);
            assert!(tone == Tone::Bad && head == failed && detail.is_some_and(|d| !d.is_empty()), "{r:?}");
        }
    }
}
