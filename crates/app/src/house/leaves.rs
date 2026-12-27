use miknah_cli::standing;
use miknah_contracts::table::At;

use crate::house::desk::Site;
use crate::house::docs::Asked;
use crate::house::landed::Landed;
use crate::house::parts::Said;
use crate::house::shell::Seat;
use crate::roles::Role;
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub running: usize,
    pub unread: Vec<u64>,
}

pub type Seats = Vec<(Role, Result<Left, Said>)>;

#[derive(Clone, Debug, Default)]
pub struct Held {
    pub id: String,
    pub got: Option<Seats>,
    pub asked: Asked,
}

impl Left {
    fn of(t: &standing::Table) -> Left {
        let mut unread: Vec<u64> = t.read.unread.iter().map(|(chain, _)| *chain).collect();
        unread.extend(t.rows.iter().filter(|r| matches!(r.at, At::Unread(_))).map(|r| r.chain));
        unread.sort_unstable();
        unread.dedup();
        Left { running: t.rows.iter().filter(|r| matches!(r.at, At::Stands(_)) && !r.done()).count(), unread }
    }
}

fn whole(got: &Seats) -> bool {
    got.iter().all(|(_, g)| g.as_ref().is_ok_and(|l| l.unread.is_empty()))
}

impl Shell {
    pub(crate) fn leaves_turn(&mut self, id: Option<&str>) {
        let Some(id) = id.filter(|_| self.unlocked()) else {
            if !self.desk.held.leaves.id.is_empty() {
                self.desk.held.leaves = Held::default();
            }
            return;
        };
        if self.desk.held.leaves.id != id {
            self.desk.held.leaves = Held { id: id.to_string(), ..Held::default() };
        }
        if !self.desk.held.leaves.asked.wants(id) {
            return;
        }
        let Some(row) = self.identities.as_ref().and_then(|r| r.find(id)).cloned() else { return };
        let mut seats = Vec::new();
        for role in [Role::Author, Role::Grantee] {
            let Some(key) = row.current(role) else { continue };
            let Ok(session) = self.desk.session.fork() else { return };
            seats.push((role, key.hex(), session));
        }
        let (data, now, at) = (self.desk.data.clone(), self.desk.pace_now(), id.to_string());
        let started = self.house_spawn(Kind::Contracts, Site::Page, false, move || {
            let said = |f: miknah_cli::fault::Fault| Said::bad(f.token(), f.detail());
            let read = |role, key: &str, session| {
                let seat = Seat::of_store(miknah_vault::vault::seat_of(role));
                let c = crate::house::refresh::ctx_of(session, &data, key, seat, now)?;
                standing::table(&c).map(|t| Left::of(&t)).map_err(said)
            };
            Landed::Leaves(at, seats.into_iter().map(|(role, key, session)| (role, read(role, &key, session))).collect())
        });
        if started {
            self.desk.held.leaves.asked.sent(id);
        }
    }
}

pub(crate) fn landed(sh: &mut Shell, id: &str, got: Seats) {
    let h = &mut sh.desk.held.leaves;
    if h.id == id {
        h.asked.came(!whole(&got));
        h.got = Some(got);
    }
}
