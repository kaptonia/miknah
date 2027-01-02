use miknah_casepost::book::Me;
use miknah_casepost::host::{Fact, Fan, Host, Job, Keys, Known, Said, Set, Shelf, Store, Want};
use miknah_casepost::letter::Case;
use miknah_casepost::member::Members;
use miknah_casepost::post::{self, CaseRef, Landing};
use miknah_claims::host::{table, Keyed, Kept};
use miknah_store::settings::PostSet;
use miknah_store::vault::Seat;
use miknah_vault::session::Session;

use super::facts::{self, Facts};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub fn reach(c: &Ctx) -> R<()> {
    c.take_route()?;
    let _ = table();
    Ok(())
}

pub fn fault((name, detail): Said) -> Fault {
    Fault::down("M1", name, detail)
}

pub struct Home<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub now: u64,
    pub session: Option<&'a Session>,
    pub own: Option<&'a Ctx>,
    pub inline: bool,
    pub begun: Option<u64>,
    pub locals: Vec<(String, Seat)>,
}

pub fn ctx_of(session: Session, data: &str, writer: &str, owner: &str, seat: Seat, now: u64) -> R<Ctx> {
    let argv: Vec<String> = [("--data", data), ("--now", now.to_string().as_str()), ("--address", owner), ("--writer", writer)].iter().flat_map(|(k, v)| [k.to_string(), v.to_string()]).collect();
    let made = Flags::read(&argv).and_then(|f| Ctx::of(&f, seat));
    made.map(|c| c.lent(session)).map_err(|m| Fault::Arg(m.said().zh.to_string()))
}

impl<'a> Home<'a> {
    pub fn of(c: &'a Ctx) -> R<Home<'a>> {
        Ok(Home { data: &c.data, writer: &c.writer, now: c.now, session: Some(c.session()?), own: Some(c), inline: true, begun: None, locals: vec![(c.who()?, c.seat)] })
    }

    pub fn all(data: &'a str, writer: &'a str, now: u64, session: &'a Session) -> Home<'a> {
        let _ = table();
        let locals = session.vault().map(|v| v.identities.iter().map(|i| (i.address.to_ascii_lowercase(), i.seat)).collect()).unwrap_or_default();
        Home { data, writer, now, session: Some(session), own: None, inline: false, begun: None, locals }
    }

    pub fn anew(self) -> Home<'a> {
        Home { begun: Some(facts::stamp()), ..self }
    }

    pub fn after_the_last(self) -> Home<'a> {
        let told = self.locals.iter().flat_map(|(o, _)| post::mine_of(&self, o).published).map(|(_, t)| t).max();
        Home { now: told.map_or(self.now, |t| self.now.max(t + 1)), ..self }
    }

    fn kept(&self) -> Kept<'_> {
        Kept { data: self.data, writer: self.writer, now: self.now }
    }

    pub fn seat_of(&self, owner: &str) -> Option<Seat> {
        self.locals.iter().find(|(o, _)| o.eq_ignore_ascii_case(owner)).map(|(_, s)| *s)
    }

    pub fn within<T>(&self, owner: &str, run: impl FnOnce(&Ctx) -> Result<T, Said>) -> Result<T, Said> {
        if let Some(c) = self.own.filter(|c| c.who().is_ok_and(|w| w.eq_ignore_ascii_case(owner))) {
            return run(c);
        }
        let locked = || ("E_VAULT_LOCKED".to_string(), String::new());
        let seat = self.seat_of(owner).ok_or_else(locked)?;
        let session = self.session.and_then(|s| s.fork().ok()).ok_or_else(locked)?;
        let c = ctx_of(session, self.data, self.writer, owner, seat, self.now).map_err(|e| facts::unread(&e))?;
        run(&c)
    }

    fn read(&self, owner: &str, case: &Case) -> Result<Facts, Said> {
        self.within(owner, |c| facts::read(c, case.chain, &case.venue))
    }

    pub fn facts_now(&self, owner: &str, case: &Case) -> Result<Facts, Said> {
        self.read(owner, case)
    }

    pub fn me(&self, owner: &str) -> R<Me> {
        Me::of(self, owner).map_err(fault)
    }
}

pub struct Voice<'a>(Home<'a>);

impl<'a> std::ops::Deref for Voice<'a> {
    type Target = Home<'a>;

    fn deref(&self) -> &Home<'a> {
        &self.0
    }
}

impl<'a> Voice<'a> {
    fn by(c: &Ctx, home: impl FnOnce() -> R<Home<'a>>) -> R<Voice<'a>> {
        c.left_to_the_desktop()?;
        Ok(Voice(home()?))
    }

    pub fn of(c: &'a Ctx) -> R<Voice<'a>> {
        Voice::by(c, || Home::of(c))
    }

    pub fn every(c: &'a Ctx) -> R<Voice<'a>> {
        Voice::by(c, || Ok(Home::all(&c.data, &c.writer, c.now, c.session()?).after_the_last()))
    }

    pub fn while_reading(c: &'a Ctx) -> R<Option<Voice<'a>>> {
        match Voice::of(c) {
            Err(e) if e.token() == crate::home::E_CLI_QUEUE_ONLY => Ok(None),
            got => got.map(Some),
        }
    }

    pub fn of_the_desktop(h: Home<'a>) -> Voice<'a> {
        Voice(h)
    }

    pub fn anew(self) -> Voice<'a> {
        Voice(self.0.anew())
    }
}

impl Store for Home<'_> {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        self.kept().fields(owner, shelf, name)
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        self.kept().part(owner, shelf, name, part)
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        self.kept().put(owner, shelf, name, fields, parts)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        self.kept().names(owner, shelf)
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        self.kept().delete(owner, shelf, name)
    }
}

impl Keys for Home<'_> {
    fn address(&self, owner: &str) -> Result<String, Said> {
        Keyed(self.session).address(owner)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        Keyed(self.session).derive(owner, info)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        Keyed(self.session).sign(owner, text)
    }
}

pub fn set_of(data: &str) -> Option<PostSet> {
    miknah_vault::store::read_global(data).ok().and_then(|g| g.post)
}

pub fn set_in(c: &Ctx) -> R<Option<PostSet>> {
    c.session()?;
    Ok(miknah_vault::store::read_global(&c.data)?.post)
}

pub fn as_set(p: &PostSet) -> Set {
    Set { on: p.on, inbox: p.inbox.clone(), files: p.files.clone() }
}

impl Host for Home<'_> {
    fn set(&self) -> Option<Set> {
        set_of(self.data).map(|p| as_set(&p))
    }

    fn facts(&self, owner: &str, case: &Case, since: u64) -> Known<Fact<Members>> {
        let read = || self.read(owner, case);
        let inline: Option<&dyn Fn() -> Result<Facts, Said>> = if self.inline || self.begun.is_some() { Some(&read) } else { None };
        facts::members(self.data, owner, case, since.max(self.begun.unwrap_or(0)), inline)
    }

    fn current(&self, owner: &str, chain: u64, since: u64) -> Known<Fact<String>> {
        let read = || self.within(owner, |c| facts::key_now(c, chain));
        let inline: Option<&dyn Fn() -> Result<(String, u64), Said>> = if self.inline || self.begun.is_some() { Some(&read) } else { None };
        facts::key(owner, chain, since, inline)
    }

    fn ask(&self, owner: &str, want: &Want) {
        if !self.inline {
            facts::ask(owner, want);
        }
    }

    fn locals(&self) -> Vec<(String, String)> {
        self.locals.iter().map(|(o, s)| (o.clone(), s.word().to_string())).collect()
    }

    fn formers(&self, owner: &str) -> Vec<String> {
        miknah_vault::store::keys_of(self.data, owner).unwrap_or_default().into_iter().filter(|k| !k.eq_ignore_ascii_case(owner)).collect()
    }

    fn title(&self, case: &Case) -> String {
        crate::book::number_of(case.chain, &case.venue)
    }

    fn now(&self) -> u64 {
        self.now
    }

    fn stamp(&self) -> u64 {
        self.begun.unwrap_or_else(facts::stamp)
    }
}

pub fn look_up(h: &Home<'_>) -> usize {
    let wanted = facts::wanted();
    let n = wanted.len();
    for (owner, want) in wanted {
        let got = match &want {
            Want::Case(case) => h.read(&owner, case).map(drop),
            Want::Current(chain) => h.within(&owner, |c| facts::key_now(c, *chain)).map(drop),
        };
        match got {
            Ok(()) => facts::answered(&owner, &want),
            Err(s) => facts::failed(&owner, &want, s),
        }
    }
    n
}

pub struct Threads;

impl Fan for Threads {
    fn all(&self, jobs: Vec<Job>, each: &mut dyn FnMut(Landing)) {
        let (tx, rx) = std::sync::mpsc::channel::<Landing>();
        std::thread::scope(|s| {
            for j in jobs {
                let tx = tx.clone();
                s.spawn(move || {
                    let _ = tx.send(j());
                });
            }
            drop(tx);
            while let Ok(l) = rx.recv() {
                each(l);
            }
        });
    }
}

pub fn case_ref(f: &Facts, seat: Seat) -> R<CaseRef> {
    let case = f.case().ok_or_else(|| Fault::down("M1", facts::E_NO_CASE, f.venue.clone()))?;
    Ok(CaseRef { title: crate::book::number_of(case.chain, &case.venue), case, seat: seat.word().to_string() })
}

pub fn directory() -> Vec<String> {
    table().directory
}

pub fn defaults() -> PostSet {
    let s = table();
    PostSet { on: true, inbox: s.inbox, files: s.files }
}

pub fn bound(h: &Home<'_>, owner: &str) -> bool {
    let mine = post::mine_of(h, owner);
    directory().iter().any(|d| mine.told_at(owner, d).is_some())
}
