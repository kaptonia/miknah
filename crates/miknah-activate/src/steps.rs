#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Approve,
    Deploy,
    Init,
    Draw,
    Dossier,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Approve, Step::Deploy, Step::Init, Step::Draw, Step::Dossier];

    pub const fn word(self) -> &'static str {
        match self {
            Step::Approve => "approve",
            Step::Deploy => "deploy",
            Step::Init => "init",
            Step::Draw => "redraw",
            Step::Dossier => "commit",
        }
    }

    pub fn of_word(w: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|x| x.word() == w)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Owes {
    pub draw: bool,
    pub dossier: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct At {
    pub approvals: usize,
    pub stands: bool,
    pub begun: bool,
    pub by_guild: bool,
    pub by_hand: bool,
    pub owes: Owes,
}

pub fn of(x: &At) -> Vec<(Step, bool)> {
    crate::mark::mark(crate::mark::FEATURE);
    let mut out: Vec<(Step, bool)> = (0..x.approvals).map(|_| (Step::Approve, false)).collect();
    if x.approvals == 0 {
        out.push((Step::Approve, true));
    }
    out.extend([(Step::Deploy, x.stands), (Step::Init, x.begun)]);
    if x.by_guild {
        out.push((Step::Draw, x.begun && !x.owes.draw));
    }
    let undrawn = !x.begun || x.owes.draw;
    if undrawn && x.by_hand || x.begun && x.owes.dossier {
        out.push((Step::Dossier, false));
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub types: u64,
    pub rungs: u64,
    pub members: u64,
    pub routed: bool,
    pub state: u64,
}

const APPROVE: u64 = 60_000;
const DEPLOY: u64 = 450_000;
const DRAW: u64 = 350_000;
const DRAW_PER_MEMBER: u64 = 5_000;
const ROUTED: u64 = 1_100_000;
const DOSSIER: u64 = 150_000;

pub fn room(step: Step, s: &Size) -> u64 {
    let (gas, pushes, routed) = match step {
        Step::Approve => (APPROVE, 0, false),
        Step::Deploy => (DEPLOY, 0, false),
        Step::Init => (miknah_standard::gas::activation(s.types, s.rungs, s.members), 0, false),
        Step::Draw => (DRAW.saturating_add(DRAW_PER_MEMBER.saturating_mul(s.members)).saturating_add(if s.routed { ROUTED } else { 0 }), 2, s.routed),
        Step::Dossier => (DOSSIER, 0, false),
    };
    let new = match step {
        Step::Approve | Step::Dossier => 1,
        Step::Deploy => 2,
        Step::Init => s.types.saturating_add(s.rungs).saturating_mul(2).saturating_add(s.members).saturating_add(8),
        Step::Draw => 4,
    };
    miknah_chain::send::limit_of(gas.saturating_add(s.state.saturating_mul(new)), pushes, routed).unwrap_or(miknah_literals::constants::TX_GAS_MAX)
}

pub fn most(all: &[(Step, bool)], s: &Size) -> u64 {
    all.iter().filter(|(_, done)| !done).fold(0, |sum, (x, _)| sum.saturating_add(room(*x, s)))
}

pub fn left(all: &[(Step, bool)]) -> Option<Step> {
    all.iter().find(|(_, done)| !done).map(|(x, _)| *x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_it_takes_is_the_sum_of_what_is_left_to_send() {
        let size = Size { types: 2, rungs: 6, members: 3, routed: false, state: 0 };
        let all = |begun, by_hand| of(&At { approvals: 1, stands: false, begun, by_guild: true, by_hand, owes: Owes { draw: begun, dossier: false } });
        let sum = |steps: &[Step]| steps.iter().map(|x| room(*x, &size)).sum::<u64>();
        assert_eq!(most(&all(false, true), &size), sum(&Step::ALL), "victim: one who keeps the most said at hand and is short of the last send");
        assert_eq!(most(&all(false, false), &size), sum(&Step::ALL[..4]));
        assert_eq!(most(&[(Step::Approve, true), (Step::Init, true)], &size), 0);
        assert!(room(Step::Draw, &Size { routed: true, ..size }) > room(Step::Draw, &size));
        let dear = Size { types: 2, rungs: 5, members: 0, routed: false, state: 186_391 };
        assert!(room(Step::Approve, &dear) >= 139_993 && room(Step::Init, &dear) >= 5_559_196, "victim: one told a fee that a chain charging more for new state never keeps to");
    }

    #[test]
    fn a_step_that_landed_is_not_asked_for_again_wherever_it_was_cut() {
        let at = |approvals, stands, begun, owes| At { approvals, stands, begun, by_guild: true, by_hand: false, owes };
        let fresh = of(&at(1, false, false, Owes::default()));
        assert_eq!(fresh, [(Step::Approve, false), (Step::Deploy, false), (Step::Init, false), (Step::Draw, false)]);
        let next = |a: At| left(&of(&a));
        assert_eq!(next(at(0, false, false, Owes::default())), Some(Step::Deploy), "victim: one who approves twice because the first run was cut");
        assert_eq!(next(at(0, true, false, Owes::default())), Some(Step::Init));
        assert_eq!(next(at(0, true, true, Owes { draw: true, dossier: false })), Some(Step::Draw));
        assert_eq!(next(at(0, true, true, Owes { draw: false, dossier: true })), Some(Step::Dossier));
        assert_eq!(next(at(0, true, true, Owes::default())), None);
        let by_hand = |a: At| of(&At { by_hand: true, ..a }).last().copied();
        assert_eq!(by_hand(at(1, false, false, Owes::default())), Some((Step::Dossier, false)), "victim: one told of three payments of gas who makes four");
        assert_eq!(by_hand(at(0, true, true, Owes { draw: true, dossier: false })), Some((Step::Dossier, false)), "whoever is drawn takes cases by hand");
        assert_eq!(by_hand(at(0, true, true, Owes::default())), Some((Step::Draw, true)), "a judge who has accepted is owed nothing");
        assert!(Step::ALL.iter().all(|x| Step::of_word(x.word()) == Some(*x)));
    }
}
