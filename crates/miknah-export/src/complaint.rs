use miknah_galeed::hash::{hex_encode, keccak256, sha256};
use miknah_galeed::Value;
use miknah_literals::literals as lit;
use miknah_terms::derive::Party;

use crate::{names, why, Why, E_UNWRITABLE};

pub const FORMAT: &str = lit::DOC_COMPLAINT;
pub const E_TEXT: &str = "E_COMPLAINT_TEXT";
pub const E_NO_GUILD: &str = "E_COMPLAINT_NO_GUILD";
pub const E_SIGNER: &str = "E_COMPLAINT_SIGNER";
pub const E_FILE: &str = "E_COMPLAINT_FILE";
pub const E_EXISTS: &str = "E_COMPLAINT_EXISTS";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dispatch,
    Pass,
    AuditInput,
    Other,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Dispatch, Kind::Pass, Kind::AuditInput, Kind::Other];

    pub const fn word(self) -> &'static str {
        match self {
            Kind::Dispatch => "dispatch",
            Kind::Pass => "pass",
            Kind::AuditInput => "audit-input",
            Kind::Other => "other",
        }
    }

    pub fn of(w: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    pub kind: Kind,
    pub name: String,
    pub bytes: Vec<u8>,
}

pub fn attachment(kind: Kind, path: &str) -> Result<Attachment, Why> {
    let p = std::path::Path::new(path);
    let name = p.file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).ok_or_else(|| why(E_FILE, format!("{path} 不是一个文件")))?.to_string();
    let bytes = std::fs::read(p).map_err(|e| why(E_FILE, format!("读不到 {path}:{e}")))?;
    Ok(Attachment { kind, name, bytes })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub chain_id: u64,
    pub instance: String,
    pub case_id: String,
    pub logic: String,
    pub judge: String,
    pub guild: String,
    pub complainant: String,
    pub role: Party,
    pub text: String,
    pub created_at: u64,
    pub attachments: Vec<Attachment>,
}

fn lower(s: &str) -> Value {
    Value::Str(s.trim().to_ascii_lowercase())
}

fn body(d: &Draft) -> Result<Vec<(String, Value)>, Why> {
    if d.text.trim().is_empty() {
        return Err(why(E_TEXT, "投诉内容为空"));
    }
    if d.guild.trim().is_empty() {
        return Err(why(E_NO_GUILD, format!("已知的行会里没有收判官 {} 的", d.judge)));
    }
    let atts = d.attachments.iter().map(|a| {
        Value::Obj(vec![
            ("kind".into(), Value::Str(a.kind.word().into())),
            ("name".into(), Value::Str(a.name.clone())),
            ("sha256".into(), Value::Str(hex_encode(&sha256(&a.bytes)))),
            ("base64".into(), Value::Str(base64(&a.bytes))),
        ])
    });
    let rows: Vec<(String, Value)> = vec![
        ("v".into(), Value::Str(FORMAT.into())),
        ("chainId".into(), Value::Int(d.chain_id)),
        ("instance".into(), lower(&d.instance)),
        ("caseId".into(), lower(&d.case_id)),
        ("logic".into(), lower(&d.logic)),
        ("judge".into(), lower(&d.judge)),
        ("guild".into(), Value::Str(d.guild.trim().to_string())),
        ("complainant".into(), Value::Obj(vec![("address".into(), lower(&d.complainant)), ("role".into(), Value::Str(d.role.name().into()))])),
        ("text".into(), Value::Str(d.text.clone())),
        ("createdAt".into(), Value::Int(d.created_at)),
        ("attachments".into(), Value::Arr(atts.collect())),
    ];
    Ok(rows)
}

fn written(rows: Vec<(String, Value)>) -> Result<Vec<u8>, Why> {
    miknah_galeed::canon::canonical(&Value::Obj(rows)).map_err(|t| why(E_FILE, t.name()))
}

pub fn personal_digest(m: &[u8]) -> [u8; 32] {
    let mut pre = b"\x19Ethereum Signed Message:\n".to_vec();
    pre.extend(m.len().to_string().into_bytes());
    pre.extend_from_slice(m);
    keccak256(&pre)
}

pub fn signed(d: &Draft, sign: &dyn Fn(&[u8; 32]) -> Result<String, Why>) -> Result<Vec<u8>, Why> {
    let mut rows = body(d)?;
    let digest = personal_digest(&written(rows.clone())?);
    let sig = sign(&digest)?;
    let by = miknah_terms::sig::signer(&digest, &sig).map_err(|f| why(E_SIGNER, f.token.name()))?;
    if !by.eq_ignore_ascii_case(d.complainant.trim()) {
        return Err(why(E_SIGNER, format!("签字的钥是 {by},投诉人是 {}", d.complainant)));
    }
    rows.push(("sig".into(), Value::Str(sig)));
    written(rows)
}

pub fn write(dir: &std::path::Path, d: &Draft, sign: &dyn Fn(&[u8; 32]) -> Result<String, Why>) -> Result<String, Why> {
    crate::mark::mark(miknah_literals::trace::Feature::D2);
    let bytes = signed(d, sign)?;
    let got = crate::landing::together(dir, &[(names::complaint(&d.instance, d.created_at), bytes)]);
    let at = got.map_err(|(n, w)| if n == crate::E_TAKEN { why(E_EXISTS, w) } else { why(E_UNWRITABLE, w) })?;
    Ok(at.first().map(|p| p.display().to_string()).unwrap_or_default())
}

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for chunk in b.chunks(3) {
        let mut buf = [0u8; 3];
        buf[..chunk.len()].copy_from_slice(chunk);
        let v = (u32::from(buf[0]) << 16) | (u32::from(buf[1]) << 8) | u32::from(buf[2]);
        for k in 0..4 {
            out.push(if k <= chunk.len() { char::from(A[((v >> (18 - 6 * k)) & 0x3f) as usize]) } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [7u8; 32];
    const GUILD: &str = "galeed:guild:11155111:0x3333333333333333333333333333333333333333";

    fn sign(d: &[u8; 32]) -> Result<String, Why> {
        miknah_terms::sig::sign_secp256k1(&KEY, d).map(|(s, _)| s).ok_or_else(|| why(E_SIGNER, ""))
    }

    fn me() -> String {
        miknah_terms::sig::sign_secp256k1(&KEY, &[1; 32]).expect("a key").1
    }

    fn draft(guild: &str) -> Draft {
        Draft {
            chain_id: 11_155_111,
            instance: "0xAbCd00000000000000000000000000000000Ef01".into(),
            case_id: format!("0x{}C5", "0".repeat(62)),
            logic: format!("0x{}", "1".repeat(40)),
            judge: format!("0x{}", "2".repeat(40)),
            guild: guild.into(),
            complainant: me(),
            role: Party::Paying,
            text: "判官接单后\n过了裁决期限也不裁。".into(),
            created_at: 1_794_240_000,
            attachments: vec![Attachment { kind: Kind::AuditInput, name: "审计.json".into(), bytes: vec![0, 1, 2, 250, 251] }],
        }
    }

    #[test]
    fn a_complaint_is_the_form_the_guilds_desk_reads_signed_by_the_one_who_complains() {
        let b = signed(&draft(GUILD), &sign).expect("signed");
        let v: serde_json::Value = serde_json::from_slice(&b).unwrap();
        assert_eq!((v["v"].as_str(), v["complainant"]["role"].as_str(), v["instance"].as_str()), (Some("miknah.complaint/1"), Some("paying"), Some("0xabcd00000000000000000000000000000000ef01")));
        assert_eq!((v["attachments"][0]["base64"].as_str(), v["attachments"][0]["kind"].as_str(), v["attachments"][0]["name"].as_str()), (Some("AAEC+vs="), Some("audit-input"), Some("审计.json")));
        let text = String::from_utf8(b).unwrap();
        assert!(text.starts_with("{\"attachments\":[{\"base64\":") && !text.contains(": "));
        let sig = v["sig"].as_str().unwrap();
        let covered = text.replace(&format!("\"sig\":\"{sig}\","), "");
        assert_eq!(miknah_terms::sig::signer(&personal_digest(covered.as_bytes()), sig).unwrap(), me(), "victim: one whose complaint the guild's desk refuses as unsigned");
    }

    #[test]
    fn no_guild_no_text_or_another_key_writes_nothing() {
        let d = std::env::temp_dir().join(format!("miknah-complaint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(write(&d, &draft(" "), &sign).unwrap_err().0, E_NO_GUILD);
        assert_eq!(write(&d, &Draft { text: " \n".into(), ..draft(GUILD) }, &sign).unwrap_err().0, E_TEXT);
        assert_eq!(write(&d, &Draft { complainant: format!("0x{}", "9".repeat(40)), ..draft(GUILD) }, &sign).unwrap_err().0, E_SIGNER);
        assert!(!d.exists());
        let at = write(&d, &draft(GUILD), &sign).unwrap();
        assert!(at.ends_with("complaint-abcd0000-1794240000.json"));
        assert_eq!(write(&d, &draft(GUILD), &sign).unwrap_err().0, E_EXISTS);
        let _ = std::fs::remove_dir_all(&d);
    }
}
