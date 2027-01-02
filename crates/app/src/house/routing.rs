use crate::house::action::Action as Step;
use crate::house::parts::Page;
use crate::nav::{Detail, Place, Route, Section, View};
use crate::shell::Shell;

pub fn place_of(p: Option<Page>) -> Place {
    match p {
        None => Place::Home,
        Some(Page::Contracts) => Place::View(View::Contracts, 0),
        Some(Page::Book) => Place::View(View::Book, 0),
        Some(Page::Papers) => Place::View(View::Papers, 0),
        Some(Page::Dues) => Place::View(View::Dues, 0),
        Some(Page::Cands) => Place::View(View::Cands, 0),
        Some(Page::Wallet) => Place::View(View::Wallet, 0),
        Some(Page::Export) => Place::View(View::Export, 0),
        Some(Page::Queue) => Place::View(View::Queue, 0),
        Some(Page::Alerts) => Place::View(View::Alerts, 0),
        Some(Page::Settings) => Place::SettingsHome,
    }
}

pub fn page_of(place: Place) -> Option<Option<Page>> {
    match place {
        Place::Home => Some(None),
        Place::View(View::Contracts, _) => Some(Some(Page::Contracts)),
        Place::View(View::Book, _) => Some(Some(Page::Book)),
        Place::View(View::Papers, _) => Some(Some(Page::Papers)),
        Place::View(View::Dues, _) => Some(Some(Page::Dues)),
        Place::View(View::Cands, _) => Some(Some(Page::Cands)),
        Place::View(View::Wallet, _) => Some(Some(Page::Wallet)),
        Place::View(View::Export, _) => Some(Some(Page::Export)),
        Place::View(View::Queue, _) => Some(Some(Page::Queue)),
        Place::View(View::Alerts, _) => Some(Some(Page::Alerts)),
        Place::SettingsHome | Place::Settings(_) => Some(Some(Page::Settings)),
        Place::Page(_) => None,
    }
}

pub fn details(sh: &Shell) -> Vec<Route> {
    let term = &sh.desk.held.term;
    if !term.at.is_empty() && term.page == sh.desk.sh.page() && term.me.eq_ignore_ascii_case(&sh.desk.addr) {
        return term.at.iter().map(|at| Route::House(Detail::Term(at.word(), at.id()))).collect();
    }
    let held = &sh.desk.held;
    let all = match sh.desk.sh.page() {
        Some(Page::Queue) => sh.desk.sh.queue.as_ref().and_then(|q| q.open.clone()).map(Detail::Sent).into_iter().collect(),
        Some(Page::Cands) => held.cands.open.as_ref().map(|o| {
            let member = (!o.member.is_empty()).then(|| Detail::Member(o.address.clone(), o.member.clone()));
            let lapse = o.quote.as_ref().map(|(chain, token)| Detail::Lapse(o.address.clone(), o.member.clone(), format!("{chain}:{token}")));
            [Some(Detail::Cand(o.address.clone())), member, lapse].into_iter().flatten().collect()
        }).unwrap_or_default(),
        Some(Page::Papers) if !held.docs.at.is_empty() && held.docs.me.eq_ignore_ascii_case(&sh.desk.addr) => held.docs.at.iter().map(|at| Detail::Doc(at.word(), at.id().to_string())).collect(),
        Some(Page::Papers) => held.papers.open.as_ref().map(|(id, _)| {
            let kind = held.papers.ed.as_ref().filter(|e| e.held.id == *id).and_then(|e| e.kind.as_ref());
            let claim = kind.map(|k| Detail::Claim(id.clone(), k.at.map_or_else(|| "new".to_string(), |i| i.to_string())));
            [Some(Detail::Paper(id.clone())), claim].into_iter().flatten().collect()
        }).unwrap_or_default(),
        Some(Page::Alerts) => held.post.talks_open.then_some(Detail::Talks).into_iter().collect(),
        None | Some(Page::Contracts | Page::Book | Page::Dues | Page::Wallet | Page::Export | Page::Settings) => Vec::new(),
    };
    all.into_iter().map(Route::House).collect()
}

pub fn detail(sh: &Shell) -> Option<Route> {
    details(sh).pop()
}

pub type Closing = (Step, Vec<(&'static str, String)>);

pub fn back_step(route: &Route) -> Option<Closing> {
    let (step, mut args) = up_step(route)?;
    args.push(("all", "true".to_string()));
    Some((if step == Step::TypeOpen { Step::TplOpen } else { step }, args))
}

pub fn up_step(top: &Route) -> Option<Closing> {
    let Route::House(d) = top else { return None };
    let step = match d {
        Detail::Sent(_) => Step::QueueOpen,
        Detail::Talks => Step::MsgTalks,
        Detail::Cand(_) | Detail::Member(..) | Detail::Lapse(..) => Step::CandOpen,
        Detail::Doc(..) => Step::DocOpen,
        Detail::Term(..) => Step::TermOpen,
        Detail::Paper(_) => Step::TplOpen,
        Detail::Claim(..) => Step::TypeOpen,
    };
    Some((step, vec![("open", "false".to_string())]))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    Up,
    Down,
    Across,
}

pub fn nested(r: &Route, up: &Route) -> bool {
    matches!((r, up), (Route::House(a), Route::House(b)) if a.under(b))
}

pub fn turned(layers: &[Route], to: &Route) -> Turned {
    match layers {
        [.., up, _] if up == to => Turned::Up,
        [.., top] if nested(to, top) => Turned::Down,
        _ => Turned::Across,
    }
}

pub fn open_step(d: &Detail) -> (Step, Vec<(&'static str, String)>) {
    match d {
        Detail::Talks => (Step::MsgTalks, vec![("open", "true".to_string())]),
        Detail::Sent(tx) => (Step::QueueOpen, vec![("tx", tx.clone())]),
        Detail::Cand(a) => (Step::CandOpen, vec![("a", a.clone())]),
        Detail::Member(a, m) => (Step::CandOpen, vec![("a", a.clone()), ("member", m.clone())]),
        Detail::Lapse(a, m, q) => {
            let (chain, token) = q.split_once(':').unwrap_or_default();
            (Step::CandOpen, vec![("a", a.clone()), ("member", m.clone()), ("chain", chain.to_string()), ("token", token.to_string())])
        }
        Detail::Paper(id) => (Step::TplOpen, vec![("id", id.clone())]),
        Detail::Claim(_, i) => (Step::TypeOpen, vec![("i", i.clone())]),
        Detail::Term(kind, id) => (Step::TermOpen, vec![("form", kind.to_string()), ("id", id.clone())]),
        Detail::Doc(kind, id) => (Step::DocOpen, vec![("kind", kind.to_string()), ("id", id.clone())]),
    }
}

pub fn section_of(name: &str) -> Option<Section> {
    crate::nav::sections(crate::roles::Role::Author).into_iter().chain(crate::nav::Own::ALL.map(Section::House)).find(|s| s.as_str() == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_layer_up_is_a_step_of_its_own_and_only_a_leap_opens_again() {
        let r = Route::House;
        let (tpl, claim) = (r(Detail::Paper("t".into())), r(Detail::Claim("t".into(), "0".into())));
        let (guild, member) = (r(Detail::Cand("g".into())), r(Detail::Member("g".into(), "m".into())));
        for (up, top) in [(&tpl, &claim), (&guild, &member)] {
            assert_eq!(turned(&[up.clone(), top.clone()], up), Turned::Up, "victim: one who goes back and finds the page opened afresh");
            assert_eq!(turned(std::slice::from_ref(up), top), Turned::Down);
        }
        assert_eq!(turned(&[tpl.clone(), claim], &guild), Turned::Across);
        assert_eq!(turned(&[tpl], &Route::Root(Place::View(View::Papers, 0))), Turned::Across);
    }

    #[test]
    fn every_page_has_a_place_and_the_place_leads_back_to_it() {
        for p in [None, Some(Page::Contracts), Some(Page::Book), Some(Page::Papers), Some(Page::Dues), Some(Page::Cands), Some(Page::Wallet), Some(Page::Export), Some(Page::Queue), Some(Page::Settings)] {
            assert_eq!(page_of(place_of(p)), Some(p));
        }
        assert!(["identity", "network", "tokens", "about", "company"].iter().all(|n| section_of(n).is_some()) && section_of("judge").is_none());
        assert!(crate::nav::sections(crate::roles::Role::Author).iter().all(|s| s.as_str() != "company"), "victim: one offered a setting not yet open to anyone");
    }
}
