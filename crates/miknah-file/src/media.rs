#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Media {
    Pdf,
    Png,
    Jpeg,
    Gif,
    Webp,
    Docx,
    Xlsx,
    Pptx,
    Text,
    Other,
}

impl Media {
    pub const ALL: [Media; 10] = [Media::Pdf, Media::Png, Media::Jpeg, Media::Gif, Media::Webp, Media::Docx, Media::Xlsx, Media::Pptx, Media::Text, Media::Other];

    pub const fn extension(self) -> &'static str {
        match self {
            Media::Pdf => "pdf",
            Media::Png => "png",
            Media::Jpeg => "jpg",
            Media::Gif => "gif",
            Media::Webp => "webp",
            Media::Docx => "docx",
            Media::Xlsx => "xlsx",
            Media::Pptx => "pptx",
            Media::Text => "txt",
            Media::Other => "bin",
        }
    }

    pub const fn opens(self) -> bool {
        !matches!(self, Media::Other)
    }
}

pub fn of(b: &[u8]) -> Media {
    match b {
        [b'%', b'P', b'D', b'F', b'-', ..] => Media::Pdf,
        [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', ..] => Media::Png,
        [0xff, 0xd8, 0xff, ..] => Media::Jpeg,
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => Media::Gif,
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Media::Webp,
        [b'P', b'K', 3, 4, ..] => office(b).unwrap_or(Media::Other),
        _ if plain(b) => Media::Text,
        _ => Media::Other,
    }
}

fn plain(b: &[u8]) -> bool {
    let printed = |c: char| !c.is_control() || matches!(c, '\t' | '\n' | '\r');
    !b.is_empty() && std::str::from_utf8(b).is_ok_and(|s| s.chars().all(printed))
}

const PARTS: [(&[u8], Media); 3] = [(b"word/document.xml", Media::Docx), (b"xl/workbook.xml", Media::Xlsx), (b"ppt/presentation.xml", Media::Pptx)];

fn office(b: &[u8]) -> Option<Media> {
    let names = zip_names(b)?;
    let macros = names.iter().any(|n| n.ends_with(b"vbaProject.bin"));
    if macros || !names.contains(&&b"[Content_Types].xml"[..]) {
        return None;
    }
    let mut held = PARTS.into_iter().filter(|(p, _)| names.contains(p));
    let (one, more) = (held.next()?, held.next());
    more.is_none().then_some(one.1)
}

fn zip_names(b: &[u8]) -> Option<Vec<&[u8]>> {
    let int = |at: usize, n: usize| b.get(at..at + n).map(|s| s.iter().rev().fold(0usize, |v, x| (v << 8) | *x as usize));
    let last = b.len().checked_sub(22)?;
    let end = (last.saturating_sub(65_535)..=last).rev().find(|i| b[*i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (int(end + 10, 2)?, int(end + 16, 4)?);
    let mut names = Vec::new();
    for _ in 0..count {
        if !b.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (name, extra, note) = (int(at + 28, 2)?, int(at + 30, 2)?, int(at + 32, 2)?);
        names.push(b.get(at + 46..at + 46 + name)?);
        at += 46 + name + extra + note;
    }
    Some(names)
}
