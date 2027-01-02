use super::card_sheets::{Card, Go};
use super::chatcard;
use super::docs::size_of;
use super::*;
use crate::house::deals::judge_name;
use crate::house::post::out::{flag, get, list, num, part, text};
use crate::house::post::words;
use crate::house::shell::Seat;
use crate::house::term::Of;
use miknah_claims::outbox::At;
use miknah_cli::post::verbs::Talk;
use miknah_cli::post::JUDGE;
use miknah_cli::standing::Standing;
use miknah_contracts::when;
use miknah_import::came::Came;
use miknah_literals::json::Out;

const FILE_MOST: u64 = miknah_casepost::FILE_MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::window) enum Span {
    #[default]
    All,
    Month,
    Last,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::window) struct OutForm {
    pub of: Option<Of>,
    pub which: usize,
    pub span: Span,
    pub json: bool,
    pub dir: String,
}

fn local_day(at: u64) -> (i64, u32, u32) {
    let (y, m, d, ..) = when::civil(at.saturating_add_signed(when::offset_at(at)));
    (y, m, d)
}

fn day_word(at: u64, now: u64) -> String {
    let (y, m, d) = local_day(at);
    if (y, m, d) == local_day(now) { t(Key::DateToday).to_string() } else { fill2(Key::MsgDay, &m.to_string(), &d.to_string()) }
}

fn named_or_short(label: &str, address: &str) -> (String, bool) {
    if label.is_empty() { (miknah_contracts::table::short(address), false) } else { (label.to_string(), true) }
}

fn member_state(st: &str) -> (chatcard::MemberState, String) {
    let of = |s: chatcard::MemberState, k: Key| (s, t(k).to_string());
    match st {
        "none" => of(chatcard::MemberState::None, Key::MsgStateNone),
        "closed" | "off" => of(chatcard::MemberState::Closed, Key::MsgStateClosed),
        "unreachable" => of(chatcard::MemberState::Down, Key::NetSaidUnreachable),
        "conflict" => of(chatcard::MemberState::Down, Key::MsgWhyConflict),
        _ => of(chatcard::MemberState::Ok, Key::MsgCanReceive),
    }
}

fn said_of(to: &[Out]) -> (u8, bool, Vec<chatcard::Said>) {
    let state = |o: &Out| text(o, "state");
    let sending = to.iter().any(|o| state(o) == "sending");
    let got: Vec<&Out> = to.iter().filter(|o| matches!(state(o).as_str(), "delivered" | "received")).collect();
    let ticks = if got.is_empty() { 0 } else if got.iter().all(|o| state(o) == "received") { 2 } else { 1 };
    let words = |o: &Out| words::delivery(&state(o), &text(o, "why"), &text(o, "seat"));
    let said = to.iter().filter(|_| !sending).filter_map(words).map(|s| chatcard::Said { words: s.words, bad: s.hard || got.is_empty(), opens: s.resend || s.settings }).collect();
    (ticks, sending, said)
}

fn moving(up: bool, key: &str, says: &str) -> (chatcard::FileState, String) {
    match miknah_casepost::moving::of(key).and_then(|m| m.percent().map(|n| (n, m.total))) {
        Some((n, total)) => (chatcard::FileState::Going(up, n), total.map(size_of).unwrap_or_default()),
        None => (chatcard::FileState::Moving(up, says.to_string()), String::new()),
    }
}

fn file_state(f: &Out, mine: bool) -> chatcard::FileState {
    let kept = !text(f, "path").is_empty();
    match text(f, "state").as_str() {
        "bad" => chatcard::FileState::Bad(t(Key::MsgFileBad).to_string()),
        "gone" => chatcard::FileState::Bad(t(Key::MsgFileGone).to_string()),
        "fetched" if kept => chatcard::FileState::Saved,
        _ if mine && kept => chatcard::FileState::Saved,
        _ if mine => chatcard::FileState::Sent,
        _ => chatcard::FileState::Fetch,
    }
}

fn evidence_at(e: &Out) -> Option<At> {
    At::heard(&text(e, "state"), &text(e, "why"), &text(e, "whyName"))
}

pub(super) fn counted(messages: u64, files: u64) -> String {
    let said = words::counted(messages, Key::MsgEvOne, Key::MsgEvN);
    match (messages, files) {
        (0, f) => fill1(Key::BoFilesN, &f.to_string()),
        (_, 0) => said,
        (1, f) => format!("{said} \u{b7} {}", fill1(Key::BoFilesN, &f.to_string())),
        (n, f) => fill2(Key::MsgEvNF, &n.to_string(), &f.to_string()),
    }
}

fn evidence_body(e: &Out, papers: bool) -> (chatcard::Body, u8, Vec<chatcard::Said>) {
    let sub = counted(num(e, "messages"), num(e, "files"));
    let at = evidence_at(e);
    let (pill, ok) = if at.is_some() { (t(Key::MsgEvOnChain), true) } else { (t(Key::QueueWaiting), false) };
    let was = !text(e, "was").is_empty();
    let said = at.and_then(|at| words::evidence(at, was)).map(|s| chatcard::Said { words: s.words, bad: s.hard, opens: true }).into_iter().collect();
    let ticks = match at {
        Some(At::Received) => 2,
        Some(At::Delivered) => 1,
        _ => 0,
    };
    (chatcard::Body::Evidence { title: t(if papers { Key::AcDossierRow } else { Key::OrdersEvidence }).to_string(), sub, pill: pill.to_string(), ok }, ticks, said)
}

fn paper(said: &str) -> Option<Key> {
    match miknah_import::came::text(said).ok()? {
        Came::Receipt(_) => Some(Key::RcTitle),
        Came::Settle(_) => Some(Key::StOffer),
        Came::Release(_) => Some(Key::ReOffer),
    }
}

fn system(m: &Out, from: &Out) -> chatcard::Item {
    let seat = words::seat_word(&text(from, "seat"));
    let (says, warn, mark) = match text(m, "system").as_str() {
        "judgeAdded" => (t(Key::MsgJudgeAdded).to_string(), false, chatcard::SysMark::Judge),
        "selfClosed" => (t(Key::MsgSelfClosed).to_string(), false, chatcard::SysMark::None),
        "selfReopened" => (t(Key::MsgSelfReopened).to_string(), false, chatcard::SysMark::None),
        "memberClosed" => (fill1(Key::MsgMemberClosed, &seat), true, chatcard::SysMark::None),
        _ => (fill1(Key::MsgMemberReopened, &seat), false, chatcard::SysMark::None),
    };
    let mine = flag(from, "me");
    let said = if mine { said_of(list(&part(m, "delivery"), "to")).2 } else { Vec::new() };
    chatcard::Item::System { id: text(m, "id"), text: says, warn, mark, seq: num(m, "seq"), unread: flag(m, "unread") && !mine, said }
}

fn told(day: String, text: String, mark: chatcard::SysMark) -> chatcard::Dated {
    chatcard::Dated { day, item: chatcard::Item::System { id: String::new(), text, warn: false, mark, seq: 0, unread: false, said: Vec::new() } }
}

struct Around<'a> {
    now: u64,
    picking: bool,
    picked: &'a [String],
    fetching: &'a std::collections::BTreeSet<String>,
    title: &'a str,
    names: &'a dyn Fn(&str) -> String,
    papers: &'a dyn Fn(&str) -> bool,
    also: Vec<(u64, String, chatcard::SysMark)>,
}

fn message(m: &Out, a: &Around<'_>) -> chatcard::Item {
    let (id, from) = (text(m, "id"), part(m, "from"));
    let mine = flag(&from, "me");
    if text(m, "kind") == "system" {
        return system(m, &from);
    }
    let d = part(m, "delivery");
    let (mut ticks, mut sending, mut said) = if mine { said_of(list(&d, "to")) } else { (0, false, Vec::new()) };
    let body = match text(m, "kind").as_str() {
        "file" => {
            let f = part(m, "file");
            let (state, moved) = if a.fetching.contains(&id) {
                moving(false, &id, t(Key::MsgDownloading))
            } else if mine && flag(&d, "sending") {
                moving(true, &id, t(Key::MsgUploading))
            } else {
                (file_state(&f, mine), String::new())
            };
            let size = if moved.is_empty() { size_of(num(&f, "bytes")) } else { moved };
            chatcard::Body::File { name: text(&f, "name"), size, state, caption: text(m, "text") }
        }
        "evidence" => {
            let e = part(m, "evidence");
            let (body, n, w) = evidence_body(&e, (a.papers)(&text(&e, "manifest")));
            (ticks, sending, said) = (n, false, w);
            body
        }
        _ => match paper(&text(m, "text")) {
            Some(k) => chatcard::Body::File { name: t(k).to_string(), size: a.title.to_string(), state: if mine { chatcard::FileState::Sent } else { chatcard::FileState::Saved }, caption: String::new() },
            None => chatcard::Body::Text(text(m, "text")),
        },
    };
    let hidden = get(m, "hidden");
    let alone = hidden.filter(|h| !flag(h, "content")).and_then(|h| miknah_casepost::hidden::Of::ALL.into_iter().find(|o| o.word() == text(h, "of")));
    let body = match alone {
        Some(of) => chatcard::Body::Hidden { says: miknah_cli::post::hidden::says(of), missing: Some(t(Key::HideNotCome).to_string()) },
        None => body,
    };
    let at = num(m, "at");
    let seat = text(&from, "seat");
    let label = Some(text(&from, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| (a.names)(&text(&from, "address")));
    let (who, named) = named_or_short(&label, &text(&from, "address"));
    chatcard::Item::Msg(chatcard::Msg {
        pickable: a.picking && alone.is_none() && matches!(text(m, "kind").as_str(), "text" | "file"),
        picked: a.picked.contains(&id),
        id,
        seq: num(m, "seq"),
        unread: flag(m, "unread"),
        mine,
        seat: chatcard::Seat::of(&seat),
        role: words::seat_word(&seat),
        who,
        named,
        flag: (!mine && seat == JUDGE && flag(&from, "former")).then(|| t(Key::MsgFormerJudge).to_string()),
        at: when::hm(at),
        body,
        ticks,
        sending,
        said,
        unseen: hidden.filter(|_| alone.is_none()).map(|_| t(Key::HideMark).to_string()),
    })
}

fn stream(rows: &[Out], first_new: &mut Option<String>, a: &Around<'_>) -> Vec<chatcard::Item> {
    let mut dated: Vec<(u64, chatcard::Dated)> = a.also.iter().map(|(at, w, mark)| (*at, told(day_word(*at, a.now), w.clone(), *mark))).collect();
    dated.extend(rows.iter().map(|m| (num(m, "at"), chatcard::Dated { day: day_word(num(m, "at"), a.now), item: message(m, a) })));
    dated.sort_by_key(|(at, _)| *at);
    let dated: Vec<chatcard::Dated> = dated.into_iter().map(|(_, d)| d).collect();
    if first_new.is_none() {
        *first_new = chatcard::first_unread(&dated);
    }
    chatcard::arrange(dated, first_new.as_deref(), t(Key::MsgRemind))
}

fn happened(s: &Standing, me: Seat) -> Vec<(u64, String, chatcard::SysMark)> {
    let l = &s.live;
    let sued: Vec<usize> = miknah_watch::seat::claimed(l).iter().map(|(at, ..)| *at).collect();
    let mut out = Vec::new();
    let mut last: Option<&str> = None;
    let opened = |x: &miknah_standard::chain::Seat| if x.window_start > 0 { x.window_start } else { x.accepted };
    for x in l.seats.iter().enumerate().filter(|(i, x)| !sued.contains(i) && opened(x) > 0).map(|(_, x)| x) {
        match last {
            None => out.push((opened(x), t(Key::MsgJudgeIn).to_string(), chatcard::SysMark::Judge)),
            Some(j) if !j.eq_ignore_ascii_case(&x.judge) => out.push((opened(x), t(Key::MsgJudgeSwap).to_string(), chatcard::SysMark::Judge)),
            _ => {}
        }
        last = Some(&x.judge);
    }
    let mine = crate::house::deals::party(me);
    for h in &s.handed {
        let Some(at) = s.records.lines.iter().find(|r| r.tx.as_deref() == Some(h.tx.as_str())).and_then(|r| r.at) else { continue };
        let papers = h.by == mine && s.shelf.iter().any(|e| e.dossier && e.manifest.eq_ignore_ascii_case(&h.manifest));
        out.push((at, fill1(if papers { Key::MsgDossierSys } else { Key::MsgEvSentSys }, &words::seat_word(h.by.name())), chatcard::SysMark::Judge));
    }
    out
}

fn note(ui: &egui::Ui, id: egui::Id) -> Option<String> {
    ui.ctx().data(|d| d.get_temp(id))
}

impl Win {
    fn chat_menu(&mut self, ui: &egui::Ui, id: egui::Id, of: &Of, s: &Standing, open: bool, receiving: bool, talked: bool) {
        let Some(at) = ui.ctx().data(|d| d.get_temp::<egui::Rect>(id.with("at"))) else { return };
        let over = s.live.status.phase == 3;
        let none = s.live.status.no_judge;
        let why = if over { t(Key::DvOver) } else if none { t(Key::CdNoJudgeLeft) } else { "" };
        let row = |label: &'static str, disabled: bool, sub: &'static str| menu::Item::Row(menu::Row { label, disabled, sub, ..Default::default() });
        let mut items = vec![row(t(Key::MsgMoreOut), !talked, "")];
        if open {
            items.extend([menu::Item::Sep, row(t(Key::MsgMoreEvidence), over || none, why), row(t(Key::MsgMoreClose), !receiving, "")]);
        }
        match menu::show(ui.ctx(), id, at, false, 200.0, &items) {
            Some(0) => {
                let dir = self.out_dir();
                self.card_open(Some(Card::MsgOut(OutForm { of: Some(of.clone()), dir, ..OutForm::default() })));
            }
            Some(2) => self.step(Step::MsgPick, &[("on", "true")]),
            Some(3) => self.card_open(Some(Card::MsgClose { of: of.clone() })),
            _ => {}
        }
    }

    fn out_dir(&self) -> String {
        format!("{}/MIKNAH", self.shell.documents)
    }

    fn chat_members(&self, of: &Of, line: &str) -> (Vec<chatcard::Member>, Vec<String>) {
        let h = &self.shell.desk.held.post;
        let Some(shown) = h.shown.as_ref().filter(|s| s.of == *of) else { return (Vec::new(), Vec::new()) };
        let rows: Vec<Out> = shown.view.members.iter().cloned().map(Out::O).collect();
        let on = |m: &&Out| flag(m, "me") || list(m, "lines").iter().any(|l| matches!(l, Out::S(w) if w == line));
        let mut all: Vec<(u8, chatcard::Member, String)> = rows
            .iter()
            .filter(on)
            .map(|m| {
                let (address, me) = (text(m, "address"), flag(m, "me"));
                let st = Some(text(m, "state")).filter(|s| !s.is_empty()).or_else(|| h.states.get(&address).cloned()).unwrap_or_default();
                let (state, state_says) = member_state(&st);
                let seat = text(m, "seat");
                let label = Some(text(m, "label")).filter(|l| !l.is_empty()).unwrap_or_else(|| self.name_or_none(&address));
                let (who, named) = named_or_short(&label, &address);
                let rank = if me { 0 } else if seat == JUDGE { 2 } else { 1 };
                (rank, chatcard::Member { seat: chatcard::Seat::of(&seat), role: words::seat_word(&seat), me, who, named, state: if me { chatcard::MemberState::Ok } else { state }, state_says }, address)
            })
            .collect();
        all.sort_by_key(|(r, ..)| *r);
        all.into_iter().map(|(_, m, a)| (m, a)).unzip()
    }

    fn name_or_none(&self, address: &str) -> String {
        Some(judge_name(&self.shell, address)).filter(|n| *n != miknah_contracts::table::short(address)).unwrap_or_default()
    }

    fn chat_block(&self, off: Off, busy: bool) -> chatcard::Block {
        let own = |k: Key| t(k).to_string();
        match off {
            Off::Company => chatcard::Block { title: own(Key::ErrEMSGCOMPANY), sub: own(Key::MsgCompanySub), key: None, blue: false, busy: false },
            Off::NotSetUp => chatcard::Block { title: own(Key::MsgSetUpTitle), sub: own(Key::MsgSetUpSub), key: Some(own(if busy { Key::MsgSettingUp } else { Key::MsgSetUpKey })), blue: true, busy },
            Off::Shut => chatcard::Block { title: own(Key::MsgMasterOffTitle), sub: own(Key::MsgMasterOffSub), key: Some(own(Key::PhoneAllowGo)), blue: false, busy: false },
        }
    }

    pub(super) fn chat_tab(&mut self, ui: &mut egui::Ui, of: &Of, s: &Standing) {
        let ctx = ui.ctx().clone();
        let salt = (of.chain, of.contract.clone());
        let new_id = egui::Id::new(("chat-new-from", &salt));
        let pass_id = egui::Id::new(("chat-pass", &salt));
        let pass = ctx.cumulative_pass_nr();
        let last: u64 = ctx.data(|d| d.get_temp(pass_id)).unwrap_or(0);
        ctx.data_mut(|d| d.insert_temp(pass_id, pass));
        if pass > last + 1 {
            ctx.data_mut(|d| d.remove_temp::<String>(new_id));
        }
        let line = self.shell.post().line_of(of);
        let (set, company, since) = match &self.shell.desk.held.post.mail {
            None => return super::contracts::more_to_come(ui),
            Some(Err(e)) => return states::err_box(ui, "chat-unread", &crate::house::docs::refused_line(e), "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail)),
            Some(Ok(m)) => (m.set.clone(), m.company, m.since),
        };
        let off = if company { Some(Off::Company) } else if set.is_none() { Some(Off::NotSetUp) } else if set.is_some_and(|s| !s.on) { Some(Off::Shut) } else { None };
        if off != Some(Off::Company) {
            self.shell.post_view(of, &line);
        }
        if off.is_none() {
            self.shell.post_states(of);
        }
        let h = &self.shell.desk.held.post;
        let shown = h.shown.clone().filter(|x| x.of == *of);
        if off != Some(Off::Company) && off != Some(Off::NotSetUp) && shown.is_none() {
            return match &h.lost {
                Some((k, _, e)) if k == of => states::err_box(ui, "chat-lost", &crate::house::docs::refused_line(e), "", t(Key::U3RawError), &format!("{} \u{b7} {}", e.name, e.detail)),
                _ => super::contracts::more_to_come(ui),
            };
        }
        let view = shown.as_ref().map(|x| x.view.clone());
        let talked = view.as_ref().is_some_and(|v| v.talked);
        let whole = off.filter(|o| *o != Off::Shut || !talked);
        let open = off.is_none();
        let receiving = view.as_ref().is_none_or(|v| !v.closed);
        let muted = view.as_ref().is_some_and(|v| v.muted);
        let picking = h.picking && open;
        let picked = h.picked.clone();
        let mail = h.mail();
        let unread = |l: &str| mail.map_or(0, |m| m.talks.iter().filter(|t| t.thread.chain == of.chain && t.thread.instance.eq_ignore_ascii_case(&of.contract) && t.thread.line == l).map(|t| t.thread.unread as usize).sum());
        let cells = [miknah_cli::post::ALL, JUDGE];
        let lines: Vec<chatcard::LineCell> = if whole.is_some() { Vec::new() } else { cells.iter().map(|l| chatcard::LineCell { label: words::line_word(l), unread: unread(l) }).collect() };
        let (members, addresses) = self.chat_members(of, &line);
        let shut: Vec<String> = members.iter().filter(|m| open && !m.me && m.state == chatcard::MemberState::Closed).map(|m| m.role.clone()).collect();
        let now = self.shell.desk.now();
        let rows = h.rows(of, &line);
        let mut also = if line == JUDGE || whole.is_some() { Vec::new() } else { happened(s, self.shell.desk.seat()) };
        also.extend(since.filter(|_| line != JUDGE && whole.is_none()).map(|at| (at, t(Key::MsgSetUpDone).to_string(), chatcard::SysMark::None)));
        if let Some((locked, opened)) = h.lock {
            let n = rows.iter().filter(|m| !flag(&part(m, "from"), "me") && num(m, "at") >= locked && num(m, "gotAt") >= opened.saturating_sub(1)).count();
            also.extend((n > 0).then(|| (opened, fill1(Key::MsgLockCatch, &n.to_string()), chatcard::SysMark::Lock)));
        }
        let mut first_new = note(ui, new_id);
        let fetching = h.fetching.clone();
        let names = |a: &str| self.name_or_none(a);
        let papers = |m: &str| s.shelf.iter().any(|e| e.dossier && e.manifest.eq_ignore_ascii_case(m));
        let around = Around { now, picking, picked: &picked, fetching: &fetching, title: &s.title, names: &names, papers: &papers, also };
        let items = if whole.is_some() { Vec::new() } else { stream(&rows, &mut first_new, &around) };
        if let Some(f) = &first_new {
            ctx.data_mut(|d| d.insert_temp(new_id, f.clone()));
        }
        let busy = h.setting_up;
        let moves = chatcard::Moves { entered: h.motion.entered.as_ref().map(|e| (e.id.clone(), e.stamp)), ticked: h.motion.ticked.clone(), stepped: h.motion.stepped.clone() };
        let (draft_id, file_id, hide_id) = (egui::Id::new(("chat-draft", &salt, &line)), egui::Id::new(("chat-file", &salt, &line)), egui::Id::new(("chat-hide", &salt, &line)));
        let mut draft = note(ui, draft_id).unwrap_or_default();
        let mut file = note(ui, file_id);
        let all = line == miknah_cli::post::ALL;
        let mut hide = all && ctx.data(|d| d.get_temp::<bool>(hide_id)).unwrap_or(false);
        if draft.is_empty()
            && open
            && let Some(back) = self.shell.words_back(of, &line)
        {
            hide = back.hidden || (hide && file.is_some());
            draft = back.text;
        }
        let accepted = view.as_ref().is_some_and(|v| v.judge_accepted);
        let tools = all && (accepted || hide || view.as_ref().is_some_and(|v| !v.over));
        let hiding = tools.then(|| chatcard::Tool { tip: t(if accepted || hide { Key::HideOn } else { Key::HideAfterAccept }).to_string(), on: hide, ready: accepted || hide });
        let attached = file.as_ref().map(|p| {
            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            (name, note(ui, file_id.with("size")).unwrap_or_default())
        });
        let no_judge = line == JUDGE && !members.iter().any(|m| m.seat == chatcard::Seat::Judge);
        let foot = match (whole, off) {
            (Some(_), _) => None,
            (None, Some(_)) => Some(chatcard::Foot::Bar { says: t(Key::MsgMasterOffTitle).to_string(), warn: false, keys: vec![(t(Key::PhoneAllowGo).to_string(), Role::Secondary, true)] }),
            _ if !receiving => Some(chatcard::Foot::Bar { says: t(Key::MsgStateClosed).to_string(), warn: true, keys: vec![(t(Key::MsgReopen).to_string(), Role::Secondary, true)] }),
            _ if picking => {
                let says = if picked.is_empty() { t(Key::MsgSelHint).to_string() } else { fill1(Key::MsgSelN, &picked.len().to_string()) };
                Some(chatcard::Foot::Bar { says, warn: false, keys: vec![(t(Key::CfBack).to_string(), Role::Secondary, true), (t(Key::OrdersEvidenceKey).to_string(), Role::Primary, !picked.is_empty())] })
            }
            _ => Some(chatcard::Foot::Compose { draft: &mut draft, hint: t(if hide { Key::HideHint } else { Key::MsgHint }), attach_tip: t(Key::MsgAttach), send_tip: t(Key::MsgSend), attached, hide: hiding }),
        };
        if !shut.is_empty() {
            states::banner(ui, states::Banner::Warn, &fill1(Key::MsgMemberClosed, &shut.join(t(Key::ListJoin))), |_| ());
        }
        let card = chatcard::View {
            id: egui::Id::new(("chat", &salt)),
            line: cells.iter().position(|l| *l == line).unwrap_or_default(),
            lines,
            members,
            muted: open.then(|| (muted, t(if muted { Key::MsgUnmute } else { Key::MsgMute }).to_string())),
            more_tip: whole.is_none().then(|| t(Key::WlMore).to_string()),
            items,
            picking,
            block: whole.map(|o| self.chat_block(o, busy)),
            foot,
            empty: t(Key::MsgEmpty).to_string(),
            below: t(Key::MsgBelow).to_string(),
            height: chatcard::room(ui, tk::PAGE_PAD),
            moves,
        };
        let hits = chatcard::card(ui, card);
        let menu_id = egui::Id::new(("chat-more", &salt));
        let (chain, at) = (of.chain.to_string(), of.contract.clone());
        let on = [("contract", at.as_str()), ("chain", chain.as_str())];
        let mut seen: Option<u64> = None;
        let mut ask_file = false;
        for hit in hits {
            match hit {
                chatcard::Hit::Line(i) => {
                    ctx.data_mut(|d| d.remove_temp::<String>(new_id));
                    self.step(Step::MsgLine, &[on[0], on[1], ("line", cells[i.min(1)])]);
                }
                chatcard::Hit::Member(i) => {
                    if let Some(a) = addresses.get(i) {
                        let label = self.name_or_none(a);
                        self.party_open(a, &label);
                    }
                }
                chatcard::Hit::Mute => self.step(Step::MsgMute, &[on[0], on[1], ("on", if muted { "false" } else { "true" })]),
                chatcard::Hit::More(r) => {
                    ctx.data_mut(|d| d.insert_temp(menu_id.with("at"), r));
                    menu::toggle(&ctx, menu_id);
                }
                chatcard::Hit::Fetch(id) => self.step(Step::MsgFetch, &[on[0], on[1], ("message", &id)]),
                chatcard::Hit::Open(id) => {
                    if let Some(m) = rows.iter().find(|m| text(m, "id") == id) {
                        self.chat_opens(m);
                    }
                }
                chatcard::Hit::Pick(id) => self.step(Step::MsgPick, &[("message", &id)]),
                chatcard::Hit::Said(id) => {
                    let evidence = rows.iter().find(|m| text(m, "id") == id && text(m, "kind") == "evidence").map(|m| text(&part(m, "evidence"), "manifest"));
                    match evidence {
                        Some(manifest) => self.step(Step::EvidenceOpen, &[on[0], on[1], ("form", "delivery"), ("manifest", &manifest)]),
                        None => self.card_open(Some(Card::MsgDel { of: of.clone(), line: line.clone(), id })),
                    }
                }
                chatcard::Hit::Attach => ask_file = true,
                chatcard::Hit::Unattach => file = None,
                chatcard::Hit::Hide => hide = !hide,
                chatcard::Hit::Send if no_judge => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: t(Key::MsgNoJudgeYet).to_string(), next: t(Key::MsgNoDraw).to_string(), detail: None }),
                chatcard::Hit::Send => {
                    let (said, hidden) = (draft.trim().to_string(), if hide { "true" } else { "false" });
                    let sent = match &file {
                        Some(p) => self.stepped(Step::MsgSendFile, &[on[0], on[1], ("line", &line), ("file", p), ("text", &said), ("hidden", hidden)]),
                        None => !said.is_empty() && self.stepped(Step::MsgSend, &[on[0], on[1], ("line", &line), ("text", &said), ("hidden", hidden)]),
                    };
                    if sent {
                        draft.clear();
                        file = None;
                    }
                }
                chatcard::Hit::BarKey(_) if off == Some(Off::Shut) => self.go(Place::Settings(crate::nav::Section::Notify), ui.input(|i| i.time)),
                chatcard::Hit::BarKey(0) if !receiving => self.step(Step::MsgReceiving, &[on[0], on[1], ("on", "true")]),
                chatcard::Hit::BarKey(0) => self.step(Step::MsgPick, &[("on", "false")]),
                chatcard::Hit::BarKey(_) => {
                    self.shell.post().quote = None;
                    self.card_open(Some(Card::MsgEvidence { of: of.clone(), ids: picked.clone(), claim: None }));
                }
                chatcard::Hit::BlockKey if off == Some(Off::NotSetUp) => self.step(Step::SetMessages, &[("on", "true")]),
                chatcard::Hit::BlockKey => self.go(Place::Settings(crate::nav::Section::Notify), ui.input(|i| i.time)),
                chatcard::Hit::Seen(seq) => seen = seen.max(Some(seq)),
            }
        }
        if let Some(p) = path_answer(&ctx, file_id.with("pick"), ask_file, crate::platform::Pick::File) {
            let size = crate::house::post::weighs(&p);
            if size > FILE_MOST {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: t(Key::ErrEMSGTOOLARGE).to_string(), next: t(Key::ErrEMSGTOOLARGENext).to_string(), detail: None });
            } else {
                ctx.data_mut(|d| d.insert_temp(file_id.with("size"), size_of(size)));
                file = Some(p);
            }
        }
        ctx.data_mut(|d| {
            d.insert_temp(draft_id, draft);
            d.insert_temp(hide_id, hide);
            match file {
                Some(p) => drop(d.insert_temp(file_id, p)),
                None => d.remove::<String>(file_id),
            }
        });
        self.chat_menu(ui, menu_id, of, s, open, receiving, talked);
        let told_id = egui::Id::new(("chat-read-told", &salt, &line));
        if let Some(seq) = seen.filter(|seq| ctx.data(|d| d.get_temp::<u64>(told_id)).is_none_or(|told| told < *seq)) {
            ctx.data_mut(|d| d.insert_temp(told_id, seq));
            self.step(Step::MsgRead, &[on[0], on[1], ("line", &line), ("through", &seq.to_string())]);
        }
    }

    fn chat_opens(&mut self, m: &Out) {
        if text(m, "kind") != "file" {
            self.text_see(&text(m, "text"));
            return;
        }
        let path = text(&part(m, "file"), "path");
        if path.to_ascii_lowercase().ends_with(".miknah") {
            self.step(Step::OpenFile, &[("u", &path)]);
            return;
        }
        if let Err(e) = crate::house::platform::open_kept(&path) {
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: e, next: String::new(), detail: None });
        }
    }

    pub(super) fn msg_close(&mut self, ctx: &egui::Context, of: &Of) -> Option<Go> {
        let busy = self.card_busy();
        let ((), go, back) = Self::sheet_go(ctx, "chat-close", tk::SHEET_W, (t(Key::MsgCloseKey), Role::Danger, !busy, ""), busy, |ui| Self::sheet_head(ui, t(Key::MsgCloseQ), t(Key::MsgCloseSub)));
        if go {
            self.step(Step::MsgReceiving, &[("contract", &of.contract), ("chain", &of.chain.to_string()), ("on", "false")]);
            return Some(Go::Close);
        }
        back.then_some(Go::Close)
    }

    pub(super) fn msg_del(&mut self, ctx: &egui::Context, of: &Of, line: &str, id: &str) -> Option<Go> {
        let rows = self.shell.desk.held.post.rows(of, line);
        let Some(m) = rows.iter().find(|m| text(m, "id") == id) else { return Some(Go::Close) };
        let to: Vec<Out> = list(&part(m, "delivery"), "to").to_vec();
        let mine = text(&part(m, "from"), "seat");
        let resending = self.shell.desk.held.post.resending.clone().filter(|(m, _)| m == id).map(|(_, to)| to);
        let (mut again, mut settings) = (None, false);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("chat-delivery", tk::SHEET_WIDE),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::MsgDeliveryTitle), "");
                card::form(ui, |ui, f| {
                    for (i, o) in to.iter().enumerate() {
                        f.key(("to", i));
                        let (st, why, seat, address) = (text(o, "state"), text(o, "why"), text(o, "seat"), text(o, "address"));
                        let can = words::delivery(&st, &why, &seat);
                        let who = named_or_short(&self.name_or_none(&address), &address).0;
                        let (r, ()) = f.line(ui, Some(card::Lead::Glyph(Glyph::Person)), &format!("{} \u{b7} {who}", words::seat_word(&seat)), &words::delivery_line(&st, &why, &mine), false, false, c(C::Ink), |ui| {
                            if matches!(st.as_str(), "received" | "delivered") {
                                chatcard::ticks_in(ui, if st == "received" { 2 } else { 1 });
                            } else if resending.as_ref().is_some_and(|to| to.is_empty() || to.eq_ignore_ascii_case(&address)) {
                                let _ = mark::mark(ui, Mark::Busy);
                                let _ = paint::text(ui, t(Key::MsgResending), Type::Note, c(C::Ink2));
                            } else if let Some(x) = can {
                                if x.settings && key::key(ui, t(Key::PhoneAllowGo), Role::Secondary, true).clicked() {
                                    settings = true;
                                }
                                if x.resend && key::key(ui, t(Key::MsgResend), Role::Secondary, resending.is_none()).clicked() {
                                    again = Some(address.clone());
                                }
                            }
                        });
                        chatcard::lead_small_avatar(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect), chatcard::Seat::of(&seat));
                    }
                });
            },
            |ui, ()| foot_leave(ui, t(Key::ToastClose), true),
        );
        if let Some(to) = again {
            self.step(Step::MsgResend, &[("contract", &of.contract), ("chain", &of.chain.to_string()), ("message", id), ("to", &to)]);
        }
        if settings {
            self.go(Place::Settings(crate::nav::Section::Notify), motion::now(ctx));
            return Some(Go::Close);
        }
        (out.foot || out.esc).then_some(Go::Close)
    }

    pub(super) fn msg_evidence(&mut self, ctx: &egui::Context, of: &Of, ids: &[String], was: Option<usize>) -> Option<Go> {
        let mut claim = was;
        let args = |claim: Option<usize>| {
            let mut a = of.args();
            a.push(("messages", ids.join(",")));
            a.extend(claim.map(|n| ("claim", (n + 1).to_string())));
            a
        };
        let key = crate::house::docs::plan_key("message-evidence", &args(claim));
        let held = self.shell.desk.held.post.quote.clone().filter(|(k, _)| *k == key).map(|(_, r)| r);
        if held.is_none() && !self.shell.tasks.in_flight(crate::task::Kind::PostLook) && !self.card_busy() {
            let given = args(claim);
            let given: Vec<(&str, &str)> = given.iter().map(|(k, v)| (*k, v.as_str())).collect();
            self.step(Step::MsgEvidence, &given);
        }
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let q = held.as_ref().and_then(|r| r.as_ref().ok());
        let yes = |k: &str| q.and_then(|q| q.get(k)).is_some_and(|v| matches!(v, miknah_literals::json::In::Bool(true)));
        let already = yes("already");
        let files = q.map(|q| crate::house::papers::rows(q, "files").len().saturating_sub(1));
        let what = files.map(|n| if n > 0 { [t(Key::MsgEvPaper).to_string(), fill1(Key::BoFilesN, &n.to_string())].join(t(Key::ListJoin)) } else { t(Key::MsgEvPaper).to_string() });
        let bad = held.as_ref().and_then(|r| r.as_ref().err()).map(crate::house::docs::refused_line);
        let fee = q.and_then(|q| q.get("networkFee")).map(|f| crate::house::papers::text(f, "most")).filter(|w| !w.is_empty()).map(|w| fill1(Key::CardAbout, &crate::house::queue::eth(&w)));
        let s = self.shell.desk.held.term.stands(of);
        let titles: Vec<String> = s.as_ref().map(|s| s.live.claims.iter().enumerate().map(|(i, _)| fill1(Key::CardClaimN, &(i + 1).to_string())).collect()).unwrap_or_default();
        let judge = s.as_ref().and_then(|s| miknah_claims::outbox::seated(&s.live)).map(|x| judge_name(&self.shell, &x.judge));
        let title = s.as_ref().map(|s| s.title.clone()).unwrap_or_default();
        let head = if ids.len() == 1 { t(Key::MsgEvTOne).to_string() } else { fill1(Key::MsgEvT, &ids.len().to_string()) };
        let hidden = self.shell.desk.held.post.rows(of, miknah_cli::post::ALL).iter().any(|m| ids.contains(&text(m, "id")) && get(m, "hidden").is_some());
        let ready = q.is_some() && !already && !busy;
        let ((), go, back) = Self::sheet_go(ctx, crate::house::post::SHEET_EVIDENCE, tk::SHEET_W, (t(Key::OrdersEvidenceKey), Role::Commit, ready, ""), busy, |ui| {
            Self::sheet_head(ui, &head, if hidden { t(Key::HideWillShow) } else { &title });
            fields::rows(ui, |ui, f| {
                let _ = match &what {
                    Some(w) => f.info(ui, t(Key::DataContent), card::Show::Text(w)),
                    None => f.info(ui, t(Key::DataContent), card::Show::Empty(if bad.is_some() { "\u{2014}" } else { t(Key::MsgEvTaking) })),
                };
                if !titles.is_empty() {
                    let mut all = vec![menu::Item::Row(menu::Row { label: t(Key::CmWhole), check: Some(claim.is_none()), ..Default::default() })];
                    all.extend(titles.iter().enumerate().map(|(i, n)| menu::Item::Row(menu::Row { label: n, check: Some(claim == Some(i)), ..Default::default() })));
                    let shown = claim.and_then(|i| titles.get(i).cloned()).unwrap_or_else(|| t(Key::CmWhole).to_string());
                    if let Some(i) = f.with(ui, t(Key::CmAbout), "", |ui| menu::menu_key(ui, "msg-ev-claim", &shown, false, 200.0, &all)) {
                        claim = i.checked_sub(1);
                    }
                }
                let _ = match &judge {
                    Some(j) => f.info(ui, t(Key::PlCands), card::Show::Text(j)),
                    None => f.info(ui, t(Key::PlCands), card::Show::Empty(t(Key::DvDrawAuto))),
                };
                if !already {
                    let _ = f.info(ui, t(Key::WlFee), fee.as_ref().map_or_else(|| card::Show::Empty(t(Key::MsgEvFeeReading)), |w| card::Show::Mono(w)));
                }
            });
            if already {
                states::okline(ui, Mark::Ok, t(Key::OrdersSentCommit));
            } else if let Some(b) = &bad {
                states::banner(ui, states::Banner::Bad, b, |_| ());
            }
            Self::sheet_said(ui, "msg-evidence-said", said.as_ref());
        });
        if claim != was {
            self.hx.up.card = Some(Card::MsgEvidence { of: of.clone(), ids: ids.to_vec(), claim });
        }
        if go {
            let mut a = args(claim);
            a.push(("send", "true".into()));
            return Some(Go::Step(Step::MsgEvidence, a));
        }
        back.then_some(Go::Close)
    }

    pub(super) fn msg_out(&mut self, ctx: &egui::Context, was: &OutForm) -> Option<Go> {
        let mut f = was.clone();
        let now = self.shell.desk.now();
        let (from, until) = span(f.span, now);
        let talks: Vec<Talk> = self.shell.desk.held.post.mail().map(|m| m.talks.clone()).unwrap_or_default();
        let mine = |x: &&Talk| match &f.of {
            Some(k) => x.thread.chain == k.chain && x.thread.instance.eq_ignore_ascii_case(&k.contract),
            None => f.which == 0 || x.past == (f.which == 2),
        };
        let held: Vec<(usize, usize)> = talks.iter().filter(mine).map(|x| x.thread.within(from, until)).filter(|(n, _)| *n > 0).collect();
        let (messages, files) = held.iter().fold((0, 0), |(a, b), (n, m)| (a + n, b + m));
        let title = f.of.as_ref().and_then(|k| self.shell.desk.held.term.stands(k)).map(|s| s.title.clone()).unwrap_or_default();
        let (said, busy) = (self.shell.desk.held.said.clone(), self.card_busy());
        let cell = |k: Key| seg::Cell { text: t(k), count: None };
        let out = sheet::show(
            ctx,
            sheet::Spec::new("chat-out", tk::SHEET_W),
            &mut (),
            |ui, ()| {
                Self::sheet_head(ui, t(Key::MsgOutKey), &title);
                fields::stack(ui, |ui, st| {
                    if f.of.is_none()
                        && let Some(i) = st.field(ui, t(Key::MsgOutWhich), None, None, |ui, _| seg::seg(ui, "out-which", &[cell(Key::WlMax), cell(Key::KtLive), cell(Key::MsgPast)], f.which))
                    {
                        f.which = i;
                    }
                    if let Some(i) = st.field(ui, t(Key::MsgOutWhen), None, None, |ui, _| seg::seg(ui, "out-when", &[cell(Key::WlMax), cell(Key::MsgOutMonth), cell(Key::MsgOutLast)], f.span as usize)) {
                        f.span = [Span::All, Span::Month, Span::Last][i.min(2)];
                    }
                    if let Some(i) = st.field(ui, t(Key::MsgOutForm), None, None, |ui, _| seg::seg(ui, "out-form", &[seg::Cell { text: "PDF", count: None }, seg::Cell { text: "JSON", count: None }], usize::from(f.json))) {
                        f.json = i == 1;
                    }
                });
                fields::rows(ui, |ui, r| {
                    r.folder(ui, t(Key::MsgOutTo), &f.dir, t(Key::PickNone));
                    if f.of.is_none() {
                        let _ = r.info(ui, t(Key::MsgOutWhich), card::Show::Text(&held.len().to_string()));
                    }
                    let _ = r.info(ui, t(Key::BoTabMessages), card::Show::Text(&messages.to_string()));
                    let _ = r.info(ui, t(Key::MsgOutFiles), card::Show::Text(&files.to_string()));
                });
                Self::sheet_said(ui, "chat-out-said", said.as_ref());
            },
            |ui, ()| {
                let phase = if busy { Phase::Busy { frac: None } } else { Phase::Idle };
                let go = key::show(ui, key::Key::new(t(Key::IdExportGroup), Role::Primary).enabled(!busy && messages > 0).phase(phase).why(t(Key::MsgOutNone))).clicked();
                (go, foot_pick(ui, "chat-out-dir", crate::platform::Pick::Folder), foot_cancel(ui, true))
            },
        );
        let (go, picked, back) = out.foot;
        if let Some(d) = picked {
            f.dir = d;
        }
        if f != *was {
            self.shell.desk.held.said = None;
            self.hx.up.card = Some(Card::MsgOut(f.clone()));
        }
        if go {
            let mut a = f.of.as_ref().map(Of::args).unwrap_or_default();
            a.extend([("format", if f.json { "json" } else { "pdf" }.to_string()), ("out", f.dir.clone())]);
            a.extend((from > 0).then(|| ("since", from.to_string())));
            a.extend((until < u64::MAX).then(|| ("until", until.to_string())));
            a.extend((f.of.is_none() && f.which > 0).then(|| ("tab", if f.which == 1 { "active" } else { "done" }.to_string())));
            return Some(Go::Step(Step::MsgExport, a));
        }
        (back || out.esc).then_some(Go::Close)
    }

    pub(super) fn messages_card(&mut self, ui: &mut egui::Ui) {
        let h = &self.shell.desk.held.post;
        let Some(mail) = h.mail() else { return };
        let shown = mail.set.as_ref().is_some_and(|s| s.on) || !mail.talks.is_empty();
        let n = if mail.set.as_ref().is_some_and(|s| s.on) { mail.new_ones() } else { 0 };
        let mut open = false;
        if shown {
            card::section(ui, t(Key::BoTabMessages), "", |ui| {
                let say = if n > 0 { words::counted(n as u64, Key::NoteMsgOne, Key::NoteMsgs) } else { t(Key::NoteMsgsNone).to_string() };
                card::form(ui, |ui, f| {
                    let (r, ()) = f.line(ui, Some(card::Lead::Glyph(Glyph::Inbox)), &say, "", false, true, c(C::Ink), |ui| {
                        if n > 0 {
                            chatcard::badge_in(ui, n, false);
                        }
                    });
                    chatcard::lead_tile(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect));
                    open = r.clicked();
                });
            });
        }
        if open {
            self.step(Step::MsgTalks, &[("open", "true")]);
        }
    }

    fn talks_keys(&mut self, ui: &mut egui::Ui) {
        let talks: Vec<bool> = self.shell.desk.held.post.mail().map(|m| m.talks.iter().map(|t| t.past).collect()).unwrap_or_default();
        let count = |past: bool| Some(talks.iter().filter(|p| **p == past).count());
        let cells = [seg::Cell { text: t(Key::KtLive), count: count(false) }, seg::Cell { text: t(Key::MsgPast), count: count(true) }];
        let at = self.shell.post().seg;
        ui.horizontal(|ui| {
            if let Some(i) = seg::seg(ui, "talks-seg", &cells, at) {
                self.shell.post().seg = i;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if key::show(ui, key::Key::new(t(Key::MsgOutKey), Role::Secondary).enabled(!talks.is_empty()).why(t(Key::MsgEmpty))).clicked() {
                    let which = if self.shell.post().seg == 1 { 2 } else { 0 };
                    let dir = self.out_dir();
                    self.card_open(Some(Card::MsgOut(OutForm { which, dir, ..OutForm::default() })));
                }
            });
        });
    }

    fn talk_says(&self, x: &Talk) -> String {
        let l = &x.thread.last;
        let who = if l.me { t(Key::MsgMe).to_string() } else { Some(words::seat_word(&l.seat)).filter(|w| !w.is_empty()).unwrap_or_else(|| miknah_contracts::table::short(&l.from)) };
        let said = paper(&l.text).filter(|_| l.kind == "text").map_or_else(|| l.say().replace('\n', " "), |k| t(k).to_string());
        fill2(Key::MsgBrief, &who, &said)
    }

    pub(super) fn talks_page(&mut self, ui: &mut egui::Ui) {
        let Some(talks) = self.shell.desk.held.post.mail().map(|m| m.talks.clone()) else { return super::contracts::more_to_come(ui) };
        self.talks_keys(ui);
        ui.add_space(tk::S3);
        let mut q = self.shell.post().q.clone();
        if input::search(ui, &mut q, t(Key::MsgSearch), ui.available_width()).changed() {
            self.shell.post().q = q.clone();
        }
        let titled = |x: &Talk| if x.title.is_empty() { miknah_cli::book::number_of(x.thread.chain, &x.thread.instance) } else { x.title.clone() };
        let other = |x: &Talk| self.shell.desk.held.deals.row(&Of::new(x.thread.chain, &x.thread.instance)).map(|r| self.shell.name_of(&r.other)).unwrap_or_default();
        let hit = |x: &&Talk| miknah_contracts::table::hit(&q, &[titled(x).as_str(), other(x).as_str(), x.who.as_str(), x.thread.words.as_str()]);
        let (past, live): (Vec<&Talk>, Vec<&Talk>) = talks.iter().filter(hit).partition(|x| x.past);
        let me = if self.shell.desk.seat() == Seat::Serving { chatcard::Seat::Seller } else { chatcard::Seat::Buyer };
        let now = self.shell.desk.now();
        let mut go: Option<(Of, &'static str)> = None;
        let mut rows = |ui: &mut egui::Ui, all: &[&Talk], none: &str| {
            card::form(ui, |ui, f| {
                if all.is_empty() {
                    f.note(ui, none);
                }
                for x in all {
                    f.key(("talk", x.thread.chain, &x.thread.instance, x.thread.line));
                    let sub = if x.past { words::counted(x.thread.count, Key::MsgEvOne, Key::MsgEvN) } else { self.talk_says(x) };
                    let (r, ()) = f.line(ui, Some(card::Lead::Glyph(Glyph::Person)), &format!("{} \u{b7} {}", titled(x), words::line_word(x.thread.line)), &sub, false, true, c(C::Ink), |ui| {
                        if x.thread.unread > 0 {
                            chatcard::badge_in(ui, x.thread.unread as usize, x.thread.muted);
                        }
                        let _ = paint::text(ui, &when::clock_or_day(x.thread.last.at, now), Type::MonoSmall, c(C::Ink3));
                    });
                    chatcard::lead_avatar(ui.painter(), chatcard::lead_at(ui.ctx(), r.rect), if x.thread.line == JUDGE { chatcard::Seat::Judge } else { me });
                    if r.clicked() {
                        go = Some((Of::new(x.thread.chain, &x.thread.instance), x.thread.line));
                    }
                }
            });
        };
        if q.trim().is_empty() {
            if self.shell.desk.held.post.seg == 1 { rows(ui, &past, t(Key::MsgNoPast)) } else { rows(ui, &live, t(Key::MsgNoLive)) }
        } else if live.is_empty() && past.is_empty() {
            rows(ui, &[], t(Key::OrdersNoHit));
        } else {
            for (all, k) in [(&live, Key::KtLive), (&past, Key::MsgPast)] {
                if !all.is_empty() {
                    card::section(ui, t(k), "", |ui| rows(ui, all, ""));
                }
            }
        }
        if let Some((of, line)) = go {
            self.step(Step::MsgOpen, &[("contract", &of.contract), ("chain", &of.chain.to_string()), ("line", line)]);
        }
    }

    pub(super) fn post_rows(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let pass_id = egui::Id::new("post-settings-pass");
        let (pass, last): (u64, u64) = (ctx.cumulative_pass_nr(), ctx.data(|d| d.get_temp(pass_id)).unwrap_or(0));
        ctx.data_mut(|d| d.insert_temp(pass_id, pass));
        if pass > last + 1 {
            self.shell.post().stations_due = true;
        }
        self.shell.stations_look();
        let Some(mail) = self.shell.desk.held.post.mail() else { return };
        let on = mail.set.as_ref().is_some_and(|s| s.on);
        let set = mail.set.clone().unwrap_or_else(miknah_cli::post::host::defaults);
        let checked = self.shell.desk.held.post.stations.clone();
        let mut go: Option<(Step, &str, String)> = None;
        stagger(ui, 2, |ui| {
            card::section(ui, t(Key::MsgNet), "", |ui| {
                card::form(ui, |ui, f| {
                    f.key("post-master");
                    if f.switch(ui, t(Key::MsgMaster), t(Key::MsgMasterSub), on, true) {
                        go = Some((Step::SetMessages, "on", (!on).to_string()));
                    }
                });
            });
        });
        for (title, add, hint, rows, step_add, step_remove, salt) in [
            (Key::MsgRelays, Key::MsgAddRelay, "wss://\u{2026}", &set.inbox, Step::SetInboxAdd, Step::SetInboxRemove, "post-relays"),
            (Key::MsgFilesTitle, Key::MsgAddFiles, "https://\u{2026}", &set.files, Step::SetFilesAdd, Step::SetFilesRemove, "post-files"),
        ] {
            stagger(ui, 3, |ui| {
                card::section(ui, t(title), "", |ui| {
                    card::form(ui, |ui, f| {
                        f.key(salt);
                        for url in rows {
                            let seen = checked.get(url);
                            let (mark, said) = match seen.map(|(s, _)| *s) {
                                Some("ok") => (Mark::Ok, ""),
                                Some("mediaOnly") => (Mark::Warn, t(Key::MsgStationMedia)),
                                Some("refused") => (Mark::Bad, t(Key::MsgDFilesRefused)),
                                Some(_) => (Mark::Bad, t(Key::NetSaidUnreachable)),
                                None => (Mark::Todo, t(Key::MsgUnchecked)),
                            };
                            let when = seen.map(|(_, at)| fill1(Key::MsgCheckedAt, &when::clock_or_day(*at, crate::house::desk::wall_now()))).unwrap_or_default();
                            let note = [said.to_string(), when].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
                            f.row_with(ui, Some(mark), url, &note, card::Value::None, |ui| {
                                if key::icon_key(ui, Glyph::No, 14.0, true, t(Key::KitRemove)).clicked() {
                                    go = Some((step_remove, "url", url.clone()));
                                }
                            });
                        }
                        let id = egui::Id::new(("post-add", salt));
                        let mut typed: String = ctx.data(|d| d.get_temp(id)).unwrap_or_default();
                        let ready = !typed.trim().is_empty();
                        let mut added = false;
                        f.panel(ui, |ui| {
                            fields::stack(ui, |ui, st| {
                                st.field(ui, t(add), None, None, |ui, w| {
                                    let look = fields::Look { mono: true, ..Default::default() };
                                    let (resp, hit) = fields::joined(ui, &mut typed, hint, w, look, Some(|ui: &mut egui::Ui| fields::inner_key(ui, t(Key::ReadNetAdd), None).clicked() && ready));
                                    added = hit.unwrap_or(false) || (ready && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                                });
                            });
                        });
                        if added {
                            go = Some((step_add, "url", typed.trim().to_string()));
                            typed.clear();
                        }
                        ctx.data_mut(|d| d.insert_temp(id, typed));
                    });
                });
            });
        }
        if let Some((step, name, v)) = go {
            self.step(step, &[(name, &v)]);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Off {
    Company,
    NotSetUp,
    Shut,
}

fn span(s: Span, now: u64) -> (u64, u64) {
    let this = when::month_start(now);
    match s {
        Span::All => (0, u64::MAX),
        Span::Month => (this, u64::MAX),
        Span::Last => (when::month_start(this.saturating_sub(1)), this),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_month_ends_where_this_one_begins() {
        miknah_vault::testing::fresh();
        when::set(when::Zone::Utc);
        let now = 1_767_100_000;
        let (this, end) = span(Span::Month, now);
        let (from, until) = span(Span::Last, now);
        assert_eq!((when::when(this).starts_with("2025-12-01 00:00"), end), (true, u64::MAX), "{}", when::when(this));
        assert_eq!((when::when(from).starts_with("2025-11-01 00:00"), until), (true, this), "victim: one whose record of last month lacks its last day");
        assert_eq!(span(Span::All, now), (0, u64::MAX));
    }

    #[test]
    fn a_message_that_is_a_paper_is_shown_as_one_and_plain_words_as_words() {
        miknah_vault::testing::fresh();
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        assert_eq!(paper("第三期的报告何时发来?"), None);
        assert_eq!((counted(0, 2), counted(1, 0), counted(3, 1)), ("2 个文件".into(), "1 条消息".into(), "3 条消息 · 1 个文件".into()));
        let e = Out::O(vec![("files", Out::N(1)), ("messages", Out::N(2)), ("state", Out::S("on".into())), ("why", Out::S("judgeClosed".into()))]);
        let (_, ticks, said) = evidence_body(&e, false);
        assert!(ticks == 0 && said.len() == 1 && said[0].bad, "victim: one who takes evidence on chain for evidence the judge has");
    }
}
