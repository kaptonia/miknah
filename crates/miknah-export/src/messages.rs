use miknah_contracts::when;
use miknah_literals::json::Out;

use crate::pdf::{mm, rgb, Doc, Face, Fonts, Rgb, PAGE_H, PAGE_W};
use crate::{why, Why};

pub const E_FONTS: &str = "E_MSG_PDF_FONTS";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Message {
    pub id: String,
    pub at: u64,
    pub seat: String,
    pub who: String,
    pub address: String,
    pub text: String,
    pub file: Option<File>,
    pub manifest: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Talk {
    pub title: String,
    pub number: String,
    pub chain: u64,
    pub instance: String,
    pub line: String,
    pub line_say: String,
    pub messages: Vec<Message>,
}

pub struct Words {
    pub title: String,
    pub made: String,
    pub bytes: String,
    pub evidence: String,
}

pub struct Log {
    pub made: u64,
    pub talks: Vec<Talk>,
}

impl Log {
    pub fn messages(&self) -> u64 {
        self.talks.iter().map(|t| t.messages.len() as u64).sum()
    }

    pub fn files(&self) -> u64 {
        self.talks.iter().flat_map(|t| &t.messages).filter(|m| m.file.is_some()).count() as u64
    }

    pub fn conversations(&self) -> u64 {
        self.talks.len() as u64
    }
}

pub fn json(l: &Log) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    let one = |m: &Message| {
        let file = m.file.as_ref().map_or(Out::Null, |f| Out::O(vec![("bytes", Out::N(f.bytes)), ("name", s(&f.name)), ("sha256", s(&f.sha256))]));
        Out::O(vec![("address", s(&m.address)), ("at", Out::N(m.at)), ("file", file), ("id", s(&m.id)), ("manifest", m.manifest.as_deref().map_or(Out::Null, s)), ("name", s(&m.who)), ("seat", s(&m.seat)), ("text", s(&m.text))])
    };
    let talk = |t: &Talk| Out::O(vec![("chainId", Out::N(t.chain)), ("instance", s(&t.instance)), ("line", s(&t.line)), ("messages", Out::A(t.messages.iter().map(one).collect())), ("title", s(&t.title))]);
    miknah_literals::json::write(&Out::O(vec![("conversations", Out::A(l.talks.iter().map(talk).collect())), ("made", Out::N(l.made))]))
}

const INK: u32 = 0x1d1d1f;
const INK2: u32 = 0x6e6e73;
const RULE: u32 = 0xd2d2d7;

struct Pen {
    doc: Doc,
    page: usize,
    y: f32,
}

const SIDE: f32 = 20.0;
const TOP: f32 = 22.0;
const FOOT: f32 = 20.0;

impl Pen {
    fn room(&mut self, h: f32) {
        if self.y + h > PAGE_H - mm(FOOT) {
            self.doc.new_page();
            self.page += 1;
            self.y = mm(TOP);
        }
    }

    fn line(&mut self, face: Face, size: f32, ink: u32, text: &str) {
        self.room(size * 1.5);
        self.y += size;
        let _ = self.doc.text_on(self.page, face, size, 0.0, mm(SIDE), self.y, rgb(ink), text);
        self.y += size * 0.5;
    }

    fn wrapped(&mut self, face: Face, size: f32, ink: u32, text: &str) {
        let most = PAGE_W - 2.0 * mm(SIDE);
        for para in text.split('\n') {
            for l in broken(&self.doc, face, size, most, para) {
                self.line(face, size, ink, &l);
            }
        }
    }

    fn rule(&mut self) {
        self.room(8.0);
        self.y += 6.0;
        let ink: Rgb = rgb(RULE);
        let y = self.y;
        self.doc.pages[self.page].ops.push(crate::pdf::Op::Line { x1: mm(SIDE), y1: y, x2: PAGE_W - mm(SIDE), y2: y, width: 0.5, ink });
        self.y += 6.0;
    }
}

fn broken(doc: &Doc, face: Face, size: f32, most: f32, para: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut now = String::new();
    let mut wide = 0.0;
    for c in para.chars().map(|c| if c.is_control() { ' ' } else { c }) {
        let w = doc.width(face, size, 0.0, c.encode_utf8(&mut [0; 4]));
        if wide + w > most && !now.is_empty() {
            let back = now.rfind(' ').filter(|i| c != ' ' && c.is_ascii() && *i > now.len() / 2);
            let rest = back.map(|i| now.split_off(i + 1)).unwrap_or_default();
            out.push(std::mem::replace(&mut now, rest));
            wide = doc.width(face, size, 0.0, &now);
        }
        now.push(c);
        wide += w;
    }
    out.push(now);
    out
}

pub fn pdf(l: &Log, w: &Words) -> Result<Vec<u8>, Why> {
    let fonts = Fonts::load().map_err(|e| why(E_FONTS, e))?;
    let mut p = Pen { doc: Doc::new(fonts), page: 0, y: mm(TOP) };
    p.line(Face::Strong, 16.0, INK, &w.title);
    p.line(Face::Regular, 9.0, INK2, &format!("{} {}", w.made, when::when(l.made)));
    for t in &l.talks {
        p.rule();
        let title = if t.title.is_empty() { &t.number } else { &t.title };
        p.wrapped(Face::Strong, 12.0, INK, &format!("{title} · {}", t.line_say));
        p.line(Face::Mono, 8.0, INK2, &t.number);
        p.y += 4.0;
        for m in &t.messages {
            p.room(30.0);
            let named = if m.who.is_empty() { m.seat.clone() } else { format!("{} · {}", m.seat, m.who) };
            p.line(Face::Medium, 8.5, INK2, &format!("{named} · {}", when::when(m.at)));
            if !m.text.is_empty() {
                p.wrapped(Face::Regular, 10.5, INK, &m.text);
            }
            if let Some(f) = &m.file {
                p.wrapped(Face::Mono, 8.0, INK2, &format!("{} · {} {} · SHA-256 {}", f.name, f.bytes, w.bytes, f.sha256));
            }
            if let Some(h) = &m.manifest {
                p.wrapped(Face::Mono, 8.0, INK2, &format!("{} · {h}", w.evidence));
            }
            p.y += 5.0;
        }
    }
    p.doc.finish(&w.title).map_err(|e| why(E_FONTS, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(text: &str) -> Log {
        let m = Message { id: "ab".into(), at: 1_765_000_000, seat: "服务方".into(), who: "成远".into(), address: "0xa1".into(), text: text.into(), file: Some(File { name: "月报.pdf".into(), bytes: 9, sha256: "0x01".into() }), manifest: None };
        Log { made: 1_765_000_100, talks: vec![Talk { title: "网站维护".into(), number: "OP · 0x12".into(), chain: 10, instance: "0x12".into(), line: "all".into(), line_say: "全体".into(), messages: vec![m.clone(), Message { file: None, ..m }] }] }
    }

    fn words() -> Words {
        Words { title: "消息记录".into(), made: "截至".into(), bytes: "字节".into(), evidence: "证据清单".into() }
    }

    #[test]
    fn a_long_talk_goes_on_over_pages_and_every_word_of_it_is_in_the_file() {
        crate::pdf::faces_from(miknah_ui::fonts::embedded);
        let long = "第一句。the second sentence is in English 第三句。".repeat(200);
        let l = log(&long);
        let b = pdf(&l, &words()).expect("written");
        assert!(b.starts_with(b"%PDF-") && b.len() > 4_000, "{}", b.len());
        let doc = Doc::new(Fonts::load().expect("fonts"));
        let lines = broken(&doc, Face::Regular, 10.5, 400.0, &long);
        assert_eq!(lines.concat(), long, "victim: one whose record of the talk lost the ends of its lines");
        assert!(lines.iter().all(|x| doc.width(Face::Regular, 10.5, 0.0, x) <= 401.0));
        assert_eq!((l.conversations(), l.messages(), l.files()), (1, 2, 1));
    }

    #[test]
    fn the_same_talk_written_for_programs_keeps_each_message_whole() {
        let v = String::from_utf8(json(&log("两行\n第二行"))).expect("utf-8");
        assert!(v.contains(r#""text":"两行\n第二行""#) && v.contains(r#""name":"月报.pdf""#) && v.contains(r#""line":"all""#), "{v}");
    }
}
