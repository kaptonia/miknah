use crate::house::desk::{wall_now, Flying, Site};
use crate::house::i18n::{self, Key};
use crate::house::landed::Landed;
use crate::house::parts::{Page, Said, Tone};
use crate::house::refresh::{Cause, Round, SYNC_SAID_SECS};
use crate::house::shell::{Seat, Stand, Table, Toast, Write};
use crate::house::sync::Say;
use crate::shell::Shell;
use crate::task::{Done, Kind, Spawned};

impl Shell {
    pub(crate) fn house_spawn(&mut self, kind: Kind, site: Site, act: bool, f: impl FnOnce() -> Landed + Send + 'static) -> bool {
        miknah_literals::misuse::speaks(crate::house::papers::tongue());
        let stop = std::sync::Arc::new(miknah_cli::stop::Stop::default());
        let held = stop.clone();
        let work = move || Ok(Done::House(Box::new(miknah_cli::stop::under(held, f))));
        match crate::action::spawn_for(self, kind, work) {
            Spawned::Started => {
                self.desk.stops.retain(|(k, ..)| *k != kind);
                self.desk.sheets_left.retain(|k| *k != kind);
                self.desk.stops.push((kind, self.desk.sheet_top.clone().filter(|_| act), stop));
                self.desk.flying.retain(|(k, _)| *k != kind);
                self.desk.flying.push((kind, Flying { site, act, shown: act, word: kind.doing(act, false) }));
                true
            }
            Spawned::InFlight => {
                if act {
                    self.desk.busy_said();
                }
                false
            }
        }
    }

    pub(crate) fn house_in_flight(&self, kind: Kind) -> bool {
        self.tasks.in_flight(kind)
    }

    pub(crate) fn sheet_acting(&self) -> bool {
        self.desk.flying.iter().any(|(k, f)| f.act && matches!(f.site, Site::Sheet(_)) && self.tasks.in_flight(*k))
    }

    pub(crate) fn steps_gone(&self) -> Vec<String> {
        self.desk.stops.iter().filter(|(k, _, s)| s.left() && self.tasks.in_flight(*k)).filter_map(|(_, site, _)| site.clone()).collect()
    }

    pub(crate) fn stopped_said(&mut self, s: &Said) {
        self.desk.sh.toast(Toast { tone: Tone::Note, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) });
    }

    pub(crate) fn sheet_done(&mut self, kind: Kind) {
        self.desk.stops.iter_mut().filter(|(k, ..)| *k == kind).for_each(|(_, site, _)| *site = None);
    }

    pub(crate) fn went_out(&self, kind: Kind) -> bool {
        self.desk.stops.iter().any(|(k, _, s)| *k == kind && s.sent())
    }

    pub(crate) fn sheet_left(&mut self, sheet: &str) {
        let mut gone = false;
        for (k, site, s) in self.desk.stops.iter_mut().filter(|(_, site, _)| site.as_deref() == Some(sheet)) {
            gone |= self.tasks.in_flight(*k) && !s.ask();
            self.desk.sheets_left.push(*k);
            *site = None;
        }
        if gone {
            self.desk.sh.toast(Toast { tone: Tone::Note, head: i18n::t(Key::SheetLeavingNote), next: String::new(), detail: None });
        }
    }

    pub(crate) fn house_doing(&self, kind: Kind) -> bool {
        self.tasks.in_flight(kind) && self.desk.flying(kind).is_some_and(|f| f.shown)
    }

    pub(crate) fn doing_word(&self, lang: i18n::Lang, kind: Kind) -> String {
        i18n::get(lang, self.desk.flying(kind).map_or_else(|| kind.doing(false, false), |f| f.word)).0
    }

    pub(crate) fn moved(&mut self) {
        self.tasks.new_epoch();
        self.desk.again = None;
        self.desk.sync_asked = false;
        self.desk.sync_said_at = None;
    }

    pub(crate) fn drop_parked(&mut self) {}

    pub(crate) fn covered(&self) -> bool {
        self.desk.wizard_up.is_some() || self.vault.gate_up()
    }

    pub(crate) fn write_cause(&self, w: Write) -> Option<&'static str> {
        let table = if let Write::Chain(c) = w { self.desk.sh.table_on(c) } else { Table::Unread };
        let s = Stand { locked: !self.unlocked(), writer: self.writer(), mark_unread: self.mark_unread(), unheld: self.home.is_none() && self.unlocked(), has_key: !self.desk.addr.is_empty() };
        crate::house::shell::write_block(&s, table, w)
    }

    pub(crate) fn write_why(&self, w: Write) -> Option<String> {
        self.write_cause(w).map(|k| i18n::get_named(crate::lang::lang(), k).0)
    }

    pub(crate) fn writer(&self) -> Option<miknah_store::lock::Mode> {
        self.lock.as_ref().map(|l| l.mode())
    }

    pub(crate) fn mark_unread(&self) -> bool {
        self.lock.as_ref().and_then(|l| l.mark_trouble()).is_some()
    }

    pub(crate) fn zone_follow(&self) {
        let z = crate::when::chosen(self.settings.zone);
        crate::when::set(z);
        miknah_contracts::when::set(crate::house::settings::zone_of(z.as_str()));
    }

    pub fn refresh_addr(&mut self) {
        if self.take_addr() {
            self.refresh_for(Cause::Switch);
        }
    }

    pub(crate) fn take_addr(&mut self) -> bool {
        let seat = Seat::of_store(miknah_vault::vault::seat_of(self.settings.role));
        self.desk.sh.set_seat(seat);
        let was = std::mem::take(&mut self.desk.addr);
        let was_seat = self.desk.addr_seat.replace(seat);
        self.desk.addr = crate::house::shell::current_key(&self.desk.data, seat).unwrap_or_default();
        self.reread_ready();
        if was.eq_ignore_ascii_case(&self.desk.addr) && was_seat.is_none_or(|s| s == seat) {
            return false;
        }
        self.draws_left(&was);
        self.moved();
        self.zone_follow();
        self.sync_forget();
        self.funds_forget(true);
        self.desk.consent = None;
        self.desk.sh.queue = None;
        self.book_forget();
        self.book_read();
        if self.desk.sh.page() == Some(Page::Queue) {
            self.queue_read();
        }
        let rekeyed = !was.is_empty() && miknah_vault::accounts::same_row(&self.desk.data, &was, &self.desk.addr);
        if self.unlocked() && self.seat_unready() && (was_seat != Some(seat) || !rekeyed) {
            self.desk.wizard_due = true;
        }
        true
    }

    pub(crate) fn house_door_landed(&mut self) {
        let moved = self.settings_written();
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        if crate::action::follow_register(self) == crate::action::Followed::Moved {
            self.seat_follow();
        }
        let keyed = self.take_addr();
        self.queue_read();
        self.mail_again();
        if keyed || moved {
            self.refresh_for(if keyed { Cause::Switch } else { Cause::Endpoints });
        }
    }

    pub(crate) fn settings_written(&mut self) -> bool {
        if let Ok(m) = crate::machine::read() {
            self.machine = m;
        }
        let Some(h) = self.home.as_ref() else { return false };
        let Ok(now) = crate::settings::Settings::read(h) else { return false };
        let nodes = |s: &crate::settings::Settings| s.chains.iter().map(|c| (c.chain_id, c.nodes.clone(), c.rest.clone())).collect::<Vec<_>>();
        let moved = nodes(&self.settings) != nodes(&now);
        self.settings = now;
        self.zone_follow();
        if moved {
            crate::chainx::forget_serving();
            self.sync_forget();
        }
        moved
    }

    fn seat_unready(&self) -> bool {
        !self.desk.ready.seat && !self.desk.addr.is_empty()
    }

    pub(crate) fn home_landed(&mut self) {
        self.reread_ready();
        if self.unlocked() && !self.desk.addr.is_empty() && self.desk.ready.seat && !self.desk.ready.chained {
            self.desk.net_due = true;
        }
        if self.unlocked() && (self.seat_unready() || self.desk.net_due) {
            self.desk.wizard_due = true;
        }
    }

    pub(crate) fn wizard_wanted(&mut self) -> bool {
        let asked = std::mem::take(&mut self.desk.wizard_asked);
        if !std::mem::take(&mut self.desk.wizard_due) {
            return asked;
        }
        self.reread_ready();
        asked || (self.unlocked() && !self.desk.addr.is_empty() && !(self.desk.ready.seat && self.desk.ready.chained))
    }

    pub(crate) fn reread_ready(&mut self) {
        self.desk.ready = if self.unlocked() { crate::house::first::Ready::read(&self.desk.data, self.desk.seat().store(), &self.desk.addr) } else { crate::house::first::Ready::default() };
        if self.desk.ready.chained {
            self.desk.net_due = false;
        }
    }

    pub(crate) fn sync_forget(&mut self) {
        self.desk.sync_done_at = None;
        self.desk.sh.refresh_at = None;
        let settings = self.settings.clone();
        crate::house::sync::forget(&mut self.desk.sh, &settings);
    }

    pub(crate) fn refresh_for(&mut self, cause: Cause) {
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        let chains: Vec<u64> = self.settings.chains.iter().filter(|c| !c.nodes.is_empty()).map(|c| c.chain_id).collect();
        if chains.is_empty() {
            self.desk.sh.refresh_at = Some(self.desk.pace_now());
            return;
        }
        let Ok(session) = self.desk.session.fork() else { return };
        let plan = crate::house::refresh::Plan { session, data: self.desk.data.clone(), me: self.desk.addr.clone(), seat: self.desk.seat(), now: self.desk.pace_now(), chains, cause };
        if self.house_spawn(Kind::Sync, Site::Page, false, move || Landed::Round(Box::new(crate::house::refresh::run(plan)))) {
            self.desk.sh.refresh_at = Some(self.desk.pace_now());
        } else if cause != Cause::Period {
            self.desk.again = Some(cause);
        }
    }

    pub(crate) fn round_landed(&mut self, r: Round, stale: bool) {
        if stale || !r.me.eq_ignore_ascii_case(&self.desk.addr) {
            return;
        }
        self.funds_forget(false);
        self.keys_again();
        self.ways_turn();
        let failed: Vec<(u64, String)> = r.heads.iter().filter_map(|h| h.got.as_ref().err().map(|(n, _)| (h.chain, n.clone()))).collect();
        crate::house::refresh::note(&mut self.desk.sh.refreshes, crate::house::refresh::Seen { cause: r.cause, read: r.heads.len() - failed.len(), failed, rows: r.rows.as_ref().map_or(0, Vec::len) });
        for h in &r.heads {
            crate::house::sync::land(&mut self.desk.sh, h, r.at);
        }
        self.queue_rows(r.rows);
        if r.local.is_some() {
            self.home_held().local = r.local;
        }
        let asked = std::mem::take(&mut self.desk.sync_asked);
        match self.desk.sh.failed_any().and_then(|o| o.failed.clone().map(|f| (o.chain, f))) {
            Some((chain, (name, why))) if asked => {
                let head = crate::fill!(Key::SyncReadFailOn; self.house_chain_named(chain));
                self.desk.sh.toast(Toast { tone: Tone::Bad, head, next: i18n::t(crate::house::sync::next_of(&name)), detail: Some(format!("{name} · {why}")) });
            }
            Some(_) => {}
            None => {
                self.desk.sync_done_at = Some(r.at);
                if asked {
                    self.desk.sync_said_at = Some(r.at);
                }
            }
        }
        self.autos_ask();
        self.term_turn(None);
        self.slow_turn();
        self.home_held().again();
        self.desk.flush();
    }

    pub(crate) fn queue_read(&mut self) {
        let (data, me, seat, now) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat(), self.desk.pace_now());
        let Ok(session) = self.desk.session.fork() else { return };
        if me.is_empty() {
            return;
        }
        self.house_spawn(Kind::Queue, Site::Page, false, move || {
            let rows = crate::house::refresh::ctx_of(session, &data, &me, seat, now).and_then(|c| crate::house::queue::kept(&c, &me));
            Landed::Queue(me, rows)
        });
    }

    pub(crate) fn queue_rows(&mut self, rows: Result<Vec<crate::house::queue::Row>, Said>) {
        let v = self.desk.sh.queue.get_or_insert_with(Default::default);
        let was = v.list().to_vec();
        let rows = rows.map(|rows| rows.into_iter().map(|r| r.after(&was)).filter(crate::house::queue::Row::listed).collect());
        v.rows = Some(rows);
        if v.open.is_some() && v.shown().is_none() {
            v.open = None;
            v.ask = None;
        }
    }

    pub(crate) fn chain_reading(&self) -> bool {
        self.house_in_flight(Kind::Sync)
    }

    pub(crate) fn rail_say(&self, doing: &[Kind], syncing: bool, _status: bool, wall: u64) -> Say {
        let d = &self.desk.sh;
        if let Some(k) = doing.last() {
            return Say::Doing { kind: *k, others: doing.len() - 1 };
        }
        if let Some(q) = &d.queue && let Some(first) = q.waiting().first() {
            return Say::Sending { word: crate::house::queue::doing_key(&first.what), others: q.waiting().len() - 1 };
        }
        if syncing {
            return Say::Syncing;
        }
        if self.desk.sync_said_at.is_some_and(|at| wall.saturating_sub(at) < SYNC_SAID_SECS) {
            return Say::Done;
        }
        if let Some(o) = d.on.iter().find(|o| !matches!(o.table, Table::Ready | Table::Unread) || o.failed.is_some()) {
            return match o.table {
                Table::Unset => Say::NoNodes(self.house_chain_named(o.chain)),
                Table::Bad => Say::BadTable,
                Table::WrongChain => Say::WrongChain,
                _ => Say::FailedOn(self.house_chain_named(o.chain)),
            };
        }
        d.read_at().map_or(Say::Never, |at| Say::ReadAt { at, now: wall })
    }

    pub(crate) fn house_chain_named(&self, chain: u64) -> String {
        crate::house::coin::chain_name(chain, self.settings.chain(chain).and_then(|c| c.name.as_deref()))
    }

    pub(crate) fn go_page_now(&mut self, p: Option<Page>) {
        if p != Some(Page::Papers) && self.papers().open.is_some() {
            self.paper_leave();
        }
        self.desk.sh.set_page(p);
        self.desk.goto = Some(p);
        match p {
            Some(Page::Cands) => drop(self.cands_read(false)),
            Some(Page::Papers) => drop(self.papers_read()),
            Some(Page::Dues) => drop(self.dues_read()),
            Some(Page::Contracts) => drop(self.contracts_read()),
            Some(Page::Book) => drop(self.book_read()),
            _ => {}
        }
        if p == Some(Page::Queue) {
            self.queue_read();
            let old = self.desk.sh.read_at().is_none_or(|at| self.desk.pace_now().saturating_sub(at) >= miknah_literals::constants::DETAIL_READ_SECS);
            if old && !self.house_in_flight(Kind::Sync) {
                self.refresh_for(Cause::Page);
            }
        }
    }

    pub(crate) fn landing_now(&self) -> Result<miknah_vault::onboard::Landing, Said> {
        let data = if self.desk.data.is_empty() { crate::house::data().unwrap_or_default() } else { self.desk.data.clone() };
        let was = Some(self.desk.addr.as_str()).filter(|a| !a.is_empty());
        crate::house::first::landing(&data, was, self.desk.new_chain, self.desk.new_test)
    }

    pub(crate) fn land_before_birth(&mut self) {
        self.desk.new_landing = self.landing_now().ok();
    }

    pub(crate) fn key_born(&mut self, row: &crate::identity::Row) {
        use crate::house::action::Action as Step;
        let data = if self.desk.data.is_empty() { crate::house::data().unwrap_or_default() } else { self.desk.data.clone() };
        if data.is_empty() {
            return;
        }
        let here = miknah_vault::vault::role_of(self.desk.seat().store());
        let Some(me) = row.address(here).or_else(|| row.seats().into_iter().find_map(|r| row.address(r))).map(|a: crate::key::Address| a.hex()) else { return };
        let unplaced = self.desk.wizard_up.is_some() && !self.desk.wiz_chain_done;
        let landing = self.desk.new_landing.take();
        self.desk.new_chain = None;
        self.desk.new_test = None;
        let laid = miknah_vault::records::lay_seats(row).map_err(|f| crate::house::said_fault(&f));
        let born = laid.and_then(|()| {
            if unplaced {
                return crate::house::first::land_unplaced(&data, &me, self.desk.now());
            }
            let l = landing.unwrap_or(miknah_vault::onboard::Landing { ground: miknah_vault::chains::Ground::Factory, testing: false, custom: None, defaults: true });
            crate::house::first::land_key(&data, &me, miknah_vault::onboard::Landing { defaults: self.desk.wizard_up.is_none(), ..l }, self.desk.now()).map(|_| ())
        });
        if self.settings_written() {
            self.endpoints_landed();
        }
        match born {
            Ok(()) => self.desk.tr.push(Step::Seat, miknah_vault::mark::FEATURE, "添钥出生".into()),
            Err(s) => {
                self.desk.tr.push(Step::Seat, miknah_vault::mark::FEATURE, format!("添钥出生没成 · {}", s.name));
                self.desk.sh.toast(Toast::refused(&s));
            }
        }
    }

    pub(crate) fn seat_follow(&mut self) {
        use crate::house::action::Action as Step;
        self.refresh_addr();
        crate::house::exec::first::role_landed(self);
        let seat = self.desk.seat();
        self.desk.tr.push(Step::Seat, crate::house::mark::FEATURE, seat.name().to_string());
        if self.unlocked() && self.seat_unready() {
            self.desk.wizard_due = true;
        }
        self.desk.flush();
    }

    pub(crate) fn unlock_house(&mut self) {
        if self.desk.data.is_empty() {
            self.desk.data = crate::house::data().unwrap_or_default();
            self.desk.session = miknah_vault::session::Session::locked(&self.desk.data);
        }
        let _ = self.desk.session.opened();
        self.desk.sh.refresh_every = crate::house::general::read();
        self.moved();
        self.take_addr();
        self.zone_follow();
        self.sync_forget();
        self.desk.sh.last_input = wall_now();
        self.desk.first_until = Some(std::time::Instant::now() + crate::cli_port::FIRST_READ_WAIT);
        self.hold_data();
        self.home_landed();
        self.mail_unlocked();
        self.queue_read();
        self.book_read();
        self.refresh_for(Cause::Unlock);
        self.desk.flush();
    }

    fn hold_data(&mut self) {
        if self.writer() != Some(miknah_store::lock::Mode::Writer) || self.desk.data.is_empty() {
            return;
        }
        if let Err(e) = miknah_vault::store::open_write(&self.desk.data, crate::house::WRITER, crate::house::now_secs().max(1)) {
            self.faults.push(crate::house::store_fault(e));
        }
    }

    pub(crate) fn lock_house(&mut self) {
        self.mail_locked();
        crate::cli_port::locking(self);
        self.desk.consent = None;
        self.desk.layered = false;
        if self.lock_waits() {
            return;
        }
        self.desk.session.lock();
        self.moved();
        self.desk.sh.lock_reads();
        self.desk.tr.push(crate::house::action::Action::Lock, crate::house::mark::FEATURE, i18n::t(Key::PinLockedTitle));
        self.desk.flush();
    }

    fn period_may(&self) -> bool {
        self.unlocked() && !self.covered() && !self.house_in_flight(Kind::Sync)
    }

    pub fn house_wake_in(&self) -> Option<std::time::Duration> {
        if self.desk.data.is_empty() || !self.unlocked() {
            return None;
        }
        let now = self.desk.pace_now();
        let every = if self.period_may() { self.desk.sh.refresh_every } else { 0 };
        let period = self.desk.sh.refresh_at.filter(|_| every > 0).map(|t| if now < t { 0 } else { t.saturating_add(every).saturating_sub(now) });
        let door = crate::house::approve::next_due(self).map(|t| t.saturating_sub(now));
        let wall = wall_now();
        let said = self.desk.sync_said_at.map(|at| at.saturating_add(SYNC_SAID_SECS)).filter(|end| *end > wall).map(|end| end - wall);
        let clock = self.clock_due().filter(|_| self.period_may());
        let h = &self.desk.held;
        let again = [&h.docs.look, &h.docs.evidence.asked, &h.term.again, &h.leaves.asked, &h.cands.asked, &h.keys.asked, &h.keys.updates.asked, &h.company.left].into_iter().chain(h.docs.plans.iter().map(|p| &p.asked)).chain(h.allow.as_ref().map(|a| &a.asked)).filter_map(crate::house::docs::Asked::due).min();
        let watch = if self.house_in_flight(Kind::Watch) { None } else { self.keys_wait() };
        [period, door, said, clock, again, watch].into_iter().flatten().min().map(|s| std::time::Duration::from_secs(s.max(1)))
    }

    pub(crate) fn sending(&self) -> bool {
        [Kind::Deal, Kind::QueueAct, Kind::Settings].into_iter().any(|k| self.tasks.in_flight(k))
    }

    pub(crate) fn stays(&mut self) -> Option<crate::action::Applied> {
        self.sending().then(|| {
            self.desk.busy_said();
            crate::action::Applied::Trouble(crate::fault::Fault::known(crate::fault::Known::InFlight, String::new()))
        })
    }

    fn open_turn(&mut self) {
        self.keys_turn();
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        if self.cands().rows.is_none() {
            self.cands_listed();
        }
        if !self.house_in_flight(Kind::Papers) {
            let h = self.papers();
            if let Some((id, draft)) = h.open.clone().filter(|_| h.ed.is_none() && h.lost.is_none()) {
                self.paper_open(&id, draft);
            }
        }
        if !self.house_in_flight(Kind::Docs) {
            self.doc_unread();
        }
        if !self.house_in_flight(Kind::Term) {
            let h = self.term();
            if let Some(k) = h.at.last().map(|a| a.of().clone()).filter(|k| h.look(k).is_none()) {
                self.term_look(&k);
            }
        }
    }

    pub fn house_tick(&mut self) {
        self.arrivals_turn();
        crate::house::exec::queue::fee_turn(self);
        if self.desk.data.is_empty() || self.swapping {
            return;
        }
        self.open_turn();
        if self.period_may() {
            if let Some(cause) = self.desk.again.take() {
                self.refresh_for(cause);
            } else if crate::house::refresh::due(self.desk.sh.refresh_at, self.desk.pace_now(), self.desk.sh.refresh_every) {
                self.refresh_for(Cause::Period);
            }
        }
        if self.period_may() {
            self.clock_turn();
            self.draw_turn();
        }
        self.post_turn();
        self.home_turn();
        if self.desk.sync_said_at.is_some_and(|at| wall_now() >= at.saturating_add(SYNC_SAID_SECS)) {
            self.desk.sync_said_at = None;
        }
    }

    pub fn house_busy(&self) -> bool {
        Kind::ALL.iter().any(|k| self.desk.flying(*k).is_some() && self.tasks.in_flight(*k)) || self.desk.door_local.is_some()
    }

    pub(crate) fn house_landed(&mut self, kind: Kind, got: Landed, stale: bool) {
        let fl = self.desk.flying(kind).unwrap_or(Flying { site: Site::Page, act: false, shown: false, word: kind.doing(false, false) });
        if !self.tasks.in_flight(kind) {
            self.desk.flying.retain(|(k, _)| *k != kind);
        }
        let gone = self.desk.sheets_left.contains(&kind);
        let shown = if gone && fl.act { Some(self.desk.held.said.take()) } else { None };
        crate::house::landed::land(self, got, stale, fl);
        if let Some(shown) = shown {
            if let Some(s) = std::mem::replace(&mut self.desk.held.said, shown) {
                self.desk.sh.toast(Toast { next: crate::house::docs::refused_line(&s), ..Toast::refused(&s) });
            }
        }
    }

    pub(crate) fn house_failed(&mut self, kind: Kind, f: &crate::fault::Fault) {
        if !self.tasks.in_flight(kind) {
            self.desk.flying.retain(|(k, _)| *k != kind);
        }
        self.desk.sh.toast(Toast { tone: Tone::Bad, head: f.human().to_string(), next: f.next().to_string(), detail: Some(f.shown()) });
    }

    pub(crate) fn endpoints_landed(&mut self) {
        self.desk.nodes_touched.clear();
        self.sync_forget();
        self.funds_forget(true);
        self.refresh_for(Cause::Endpoints);
    }
}
