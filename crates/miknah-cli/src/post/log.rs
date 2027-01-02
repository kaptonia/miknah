use std::path::Path;

use miknah_casepost::letter::{self, Type};
use miknah_casepost::post::{self, Book};
use miknah_export::messages::{self, File, Log, Message, Talk, Words};
use miknah_literals::misuse::{lang, Lang};

use super::evidence::{line_say, seat_say};
use super::facts::{self, Facts};
use super::host::{fault, Home};
use super::rows::{label, line_word};
use crate::fault::{Fault, R};
use crate::home::Ctx;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ask {
    pub only: Option<(u64, String)>,
    pub past: Option<bool>,
    pub since: u64,
    pub until: u64,
}

fn said(zh: &str, en: &str) -> String {
    if lang() == Lang::En { en } else { zh }.to_string()
}

pub fn words() -> Words {
    Words { title: said("消息记录", "Message record"), made: said("截至", "As of"), bytes: said("字节", "bytes"), evidence: said("证据清单", "Evidence manifest") }
}

pub fn is_past(b: &Book, f: Option<&Facts>) -> bool {
    let pairs = super::hidden::pairs(b, f);
    let waits = b.entries.iter().any(|e| super::rows::unread(e, b) && !pairs.joined(&e.letter.id_hex()));
    f.is_some_and(|f| f.over) && !waits
}

fn talk(b: &Book, f: Option<&Facts>, names: &[miknah_addrbook::Entry], a: &Ask) -> Vec<Talk> {
    let Some(case) = &b.case else { return Vec::new() };
    let mut lines: Vec<&letter::Line> = b.entries.iter().map(|e| &e.line).collect();
    lines.sort();
    lines.dedup();
    let one = |e: &post::Stored| {
        let l = letter::read(&e.letter).filter(|l| matches!(l.kind, Type::Note | Type::File | Type::Evidence))?;
        let at = e.letter.created_at;
        if at < a.since || at >= a.until {
            return None;
        }
        let seat = f.map(|f| f.seat_of(&e.from)).filter(|w| !w.is_empty()).unwrap_or(if e.mine { b.seat.as_str() } else { "" });
        let file = l.blobs.first().filter(|_| l.kind == Type::File).map(|x| File { name: x.name.clone(), bytes: x.bytes.saturating_sub(16), sha256: miknah_casepost::hexs::prefixed(&x.ox) });
        Some(Message { id: e.letter.id_hex(), at, seat: seat_say(seat), who: label(names, &e.from), address: e.from.clone(), text: e.letter.content.clone(), file, manifest: l.manifest.clone() })
    };
    lines
        .into_iter()
        .filter_map(|l| {
            let messages: Vec<Message> = b.entries.iter().filter(|e| e.line == *l).filter_map(one).collect();
            let title = f.map(|f| f.title.clone()).unwrap_or_default();
            (!messages.is_empty()).then(|| Talk { title, number: crate::book::number_of(case.chain, &case.venue), chain: case.chain, instance: case.venue.clone(), line: line_word(l).to_string(), line_say: line_say(l), messages })
        })
        .collect()
}

pub fn gather(c: &Ctx, a: &Ask) -> R<Log> {
    let me = c.who()?;
    let h = Home::of(c)?;
    let names = crate::labels::entries(c)?;
    let mut talks = Vec::new();
    for b in post::books(&h, &me).map_err(fault)? {
        let Some(case) = b.case.clone() else { continue };
        if a.only.as_ref().is_some_and(|(chain, at)| *chain != case.chain || !at.eq_ignore_ascii_case(&case.venue)) {
            continue;
        }
        let f = facts::known(&c.data, &me, case.chain, &case.venue);
        if a.past.is_some_and(|p| p != is_past(&b, f.as_ref())) {
            continue;
        }
        talks.extend(talk(&b, f.as_ref(), &names, a));
    }
    talks.sort_by_key(|t| std::cmp::Reverse(t.messages.iter().map(|m| m.at).max()));
    Ok(Log { made: c.now, talks })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Pdf,
    Json,
}

impl Form {
    pub const fn word(self) -> &'static str {
        match self {
            Form::Pdf => "pdf",
            Form::Json => "json",
        }
    }
}

pub fn write(c: &Ctx, l: &Log, form: Form, dir: &Path, only: Option<&(u64, String)>) -> R<String> {
    if l.messages() == 0 {
        return Err(Fault::down("M1", post::E_NO_MESSAGE, ""));
    }
    let told = |(name, detail): miknah_claims::Why| Fault::down("M1", name, detail);
    let bytes = match form {
        Form::Pdf => messages::pdf(l, &words()).map_err(told)?,
        Form::Json => messages::json(l),
    };
    std::fs::create_dir_all(dir).map_err(|e| Fault::named("E_APP_WRITE", format!("{}: {e}", dir.display())))?;
    let of = only.map(|(_, at)| format!("{}-", at.trim_start_matches("0x").get(..8).unwrap_or_default())).unwrap_or_default();
    let day = miknah_contracts::when::day(c.now);
    super::ops::landed(dir, &format!("miknah-messages-{of}{day}.{}", form.word()), &bytes)
}
