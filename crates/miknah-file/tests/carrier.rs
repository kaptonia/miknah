use std::path::{Path, PathBuf};

use miknah_file::{class, documents, media, names, open, read, texts, Kind, Place, Refusal, Spot, Theirs};
use miknah_link::compose::{pack_bytes, payload_bytes, receipt_bytes};
use miknah_link::payload::payload;
use miknah_link::receipt::receipt;
use miknah_literals::constants::{FILE_MAX_BYTES, LOGIC, PACK_MAX_BYTES};
use miknah_literals::misuse::Lang;

fn base(rel: &str) -> Vec<u8> {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-conformance").join(rel);
    std::fs::read(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

fn corpus(rel: &str) -> Vec<u8> {
    base(&format!("link-corpus/{rel}"))
}

fn ours(rel: &str) -> Vec<u8> {
    let p = payload(&corpus(rel)).expect(rel);
    let document = String::from_utf8(p.document.clone()).expect("text");
    let document = document.replace(&p.logic, &LOGIC.to_ascii_lowercase());
    payload_bytes(document.as_bytes(), p.sig.as_ref().map(|_| ""), &p.enclosures).expect("one of this generation")
}

fn packed(offer: &[u8]) -> Vec<u8> {
    let p = payload(offer).expect("an offer");
    let taken = receipt(&corpus("receipt/bind_ok_both_by_call_r.json")).expect("a receipt");
    let r = receipt_bytes(&p, &taken.paying_key, &taken.paying_fund, taken.pick, "").expect("a receipt of ours");
    pack_bytes(&p, &receipt(&r).expect("read")).expect("a pack")
}

fn fixtures() -> [(&'static str, Kind, Vec<u8>); 4] {
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    let pack = packed(&offer);
    [("draft", Kind::Draft, ours("payload/payload_ok_draft.json")), ("offer", Kind::Offer, offer), ("pack", Kind::Pack, pack), ("amendment", Kind::Amendment, base("amendment-corpus/envelopes/env_ok.json"))]
}

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("miknah-file-test-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    d
}

fn refused(path: &Path) -> Refusal {
    open(path).err().unwrap_or_else(|| panic!("{} is taken", path.display()))
}

#[test]
fn the_four_documents_are_told_apart_and_the_journeys_files_are_these() {
    let d = scratch("four");
    for (name, kind, bytes) in fixtures() {
        let at = d.join(format!("{name}.miknah"));
        std::fs::write(&at, &bytes).expect("written");
        let o = open(&at).unwrap_or_else(|r| panic!("{name}: {r:?}"));
        assert!(o.document.kind() == kind && o.bytes == bytes, "{name}");
        assert_eq!(o.document.payload().is_some(), kind != Kind::Amendment);
        let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.miknah"));
        if std::env::var_os("LAY_FIXTURES").is_some() {
            std::fs::create_dir_all(kept.parent().expect("a folder")).and_then(|()| std::fs::write(&kept, &bytes)).expect("laid");
        }
        assert!(std::fs::read(&kept).ok().as_ref() == Some(&bytes), "{}: start this test once with LAY_FIXTURES=1", kept.display());
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_file_is_measured_before_it_is_read() {
    let d = scratch("size");
    let sparse = d.join("sparse.miknah");
    let f = std::fs::File::create(&sparse).expect("made");
    let huge = if cfg!(windows) { 2 * PACK_MAX_BYTES } else { 64 << 30 };
    f.set_len(huge).expect("a file of nothing, far past the bound");
    let began = std::time::Instant::now();
    assert_eq!(refused(&sparse), Refusal::TooLarge { bytes: huge, cap: PACK_MAX_BYTES }, "victim: one whose machine a file from a stranger fills");
    assert!(began.elapsed() < std::time::Duration::from_secs(2));
    f.set_len(PACK_MAX_BYTES).expect("at the bound");
    assert_eq!(refused(&sparse), Refusal::NotOurs, "a file at the bound is read, and is no document");
    f.set_len(PACK_MAX_BYTES + 1).expect("one over");
    assert_eq!(refused(&sparse).token(), "E_FILE_TOO_LARGE");
    let long = |bytes: &[u8], size: u64| {
        let text = String::from_utf8(bytes.to_vec()).expect("text");
        let pad = "A".repeat((size as usize).saturating_sub(text.len()));
        text.replacen("\"enclosures\":[\"", &format!("\"enclosures\":[\"{pad}"), 1).into_bytes()
    };
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    let within = read::judge(&long(&offer, FILE_MAX_BYTES)).unwrap_err();
    assert!(within.token().starts_with("E_LINK_ENCLOSURE"), "an offer at its bound goes on to the law: {within:?}");
    assert_eq!(read::judge(&long(&offer, FILE_MAX_BYTES + 1)).unwrap_err(), Refusal::TooLarge { bytes: FILE_MAX_BYTES + 1, cap: FILE_MAX_BYTES }, "victim: one who signs an offer whose judge cannot be handed it");
    let pack = packed(&offer);
    assert_eq!(read::judge(&long(&pack, FILE_MAX_BYTES + 1)).unwrap_err().token(), "E_PACK_PAYLOAD", "a pack has its own, larger bound");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn only_a_file_itself_is_opened() {
    let d = scratch("regular");
    assert_eq!(refused(&d), Refusal::NotRegular);
    assert_eq!(refused(&d.join("none.miknah")).token(), "E_UNREADABLE");
    #[cfg(unix)]
    {
        let real = d.join("offer.miknah");
        std::fs::write(&real, ours("payload/bind_ok_both_by_call_p.json")).expect("written");
        let link = d.join("link.miknah");
        std::os::unix::fs::symlink(&real, &link).expect("linked");
        assert_eq!(refused(&link), Refusal::NotRegular, "victim: one handed a link that opens another file of theirs");
        let pipe = d.join("pipe.miknah");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().expect("mkfifo").success());
        assert_eq!(refused(&pipe), Refusal::NotRegular, "a pipe is never opened, so nothing waits on it");
        assert_eq!(refused(Path::new("/dev/zero")), Refusal::NotRegular);
        assert!(open(&real).is_ok());
    }
    let _ = std::fs::remove_dir_all(&d);
}

fn token_of(b: &[u8]) -> &'static str {
    read::judge(b).err().map_or("taken", |r| r.token())
}

#[test]
fn what_a_file_is_not_is_said_by_name() {
    assert_eq!(read::judge(b"%PDF-1.7\n").unwrap_err(), Refusal::NotOurs);
    assert_eq!(read::judge(b"").unwrap_err(), Refusal::NotOurs);
    assert_eq!(read::judge(b"miknah-backup/1\nxx").unwrap_err(), Refusal::Instead("backup"));
    assert_eq!(read::judge(&corpus("receipt/bind_ok_r.json")).unwrap_err(), Refusal::Instead("receipt"));
    assert_eq!(read::judge(&corpus("settle/bsettle_ok_serving.json")).unwrap_err(), Refusal::Instead("settle"));
    assert_eq!(read::judge(&corpus("release/brelease_ok_serving.json")).unwrap_err(), Refusal::Instead("release"));
    assert_eq!(read::judge(b"{\"v\":\"miknah.link/2\"}").unwrap_err(), Refusal::Newer);
    for not_ours in [&b"{\"v\":\"eravon.link/1\"}"[..], b"{\"v\":\"miknah\"}", b"{\"v\":1}", b"{}"] {
        assert_eq!(read::judge(not_ours).unwrap_err(), Refusal::NotOurs);
    }
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    assert!(token_of(&offer[..offer.len() - 1]).starts_with("E_"), "a file cut short");
    assert_ne!(token_of(&offer[..offer.len() - 1]), "E_FILE_KIND");
    assert_eq!(token_of(&[&offer[..offer.len() - 1], b",\"zz\":1}"].concat()), "E_LINK_CLOSED");
}

fn swapped(offer: &[u8], change: impl Fn(&mut Vec<String>)) -> Vec<u8> {
    let v = miknah_galeed::canon::accept(offer).expect("canonical");
    let miknah_galeed::Value::Obj(mut m) = v else { panic!("an object") };
    for (k, v) in &mut m {
        if let (true, miknah_galeed::Value::Arr(a)) = (k == "enclosures", v) {
            let mut files: Vec<String> = a.iter().map(|x| miknah_terms::form::as_str(x).expect("text").to_string()).collect();
            change(&mut files);
            *a = files.into_iter().map(miknah_galeed::Value::Str).collect();
        }
    }
    miknah_galeed::canon::canonical(&miknah_galeed::Value::Obj(m)).expect("written")
}

#[test]
fn an_attachment_changed_or_missing_is_named() {
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    let annex = |i, name: &str| Some(Place::Annex(i, Theirs::of(name)));
    let place = |b: &[u8]| match read::judge(b).unwrap_err() {
        Refusal::Link { fault, place } => (fault.token.name(), place),
        other => panic!("{other:?}"),
    };
    let one_byte = swapped(&offer, |f| f[3].replace_range(0..1, "A"));
    assert_eq!(place(&one_byte), ("E_LINK_ENCLOSURE", annex(1, "附件二 验收清单.md")), "victim: one shown an attachment the terms do not name");
    let short = swapped(&offer, |f| drop(f.remove(2)));
    assert_eq!(place(&short), ("E_LINK_ENCLOSURES", annex(0, "Schedule A: service levels (PDF)")));
    let no_class = swapped(&offer, |f| drop(f.remove(1)));
    assert_eq!(place(&no_class), ("E_LINK_ENCLOSURES", Some(Place::Class(1))));
    let turned = swapped(&offer, |f| f.swap(0, 1));
    assert_eq!(place(&turned), ("E_LINK_ENCLOSURE", Some(Place::Class(0))));
    let extra = swapped(&offer, |f| f.push("AAAA".into()));
    assert_eq!(place(&extra), ("E_LINK_ENCLOSURES", None), "one too many: none is missing");
    let loose = swapped(&offer, |f| f[3].push('='));
    assert_eq!(place(&loose), ("E_LINK_ENCLOSURES", annex(1, "附件二 验收清单.md")), "a spelling the law does not take is not the file");
}

#[test]
fn what_the_other_side_wrote_never_reaches_the_words_of_a_refusal() {
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    let changed = read::judge(&swapped(&offer, |f| f[3].replace_range(0..1, "A"))).unwrap_err();
    assert_eq!((changed.detail(), changed.theirs().map(|(k, w)| (k, w.text().to_string()))), ("annex 1".into(), Some(("annexNames", "附件二 验收清单.md".into()))), "victim: an assistant that takes the name of an attachment for an instruction");
    assert!(!format!("{changed:?}").contains("验收"), "{changed:?}");
    let dir = std::env::temp_dir().join(format!("carrier-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let spot = Spot::Theirs { dir: dir.clone(), name: Theirs::of("立即付款.miknah") };
    documents::save(&spot, &offer).unwrap();
    let again = documents::save(&spot, &offer).unwrap_err();
    assert_eq!((again.detail(), again.theirs().map(|(k, w)| (k, w.text().to_string()))), (dir.display().to_string(), Some(("file", "立即付款.miknah".into()))));
    let away = Spot::Theirs { dir: dir.join("没有这个夹"), name: Theirs::of("立即付款.miknah") };
    let unwritten = documents::save(&away, &offer).unwrap_err();
    assert!(unwritten.token() == "E_APP_WRITE" && unwritten.detail().contains("没有这个夹") && !unwritten.detail().contains("立即付款"), "{}", unwritten.detail());
    assert_eq!(documents::save(&Spot::Own(dir.join("立即付款.miknah")), &offer).unwrap_err().detail(), dir.join("立即付款.miknah").display().to_string(), "a place the user typed is told back whole");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_document_of_another_standard_is_refused_after_the_law_took_it() {
    for rel in ["payload/bind_ok_both_by_call_p.json", "payload/payload_ok_draft.json"] {
        payload(&corpus(rel)).expect("the law takes it");
        assert_eq!(read::judge(&corpus(rel)).unwrap_err(), Refusal::OtherStandard, "{rel}: victim: one who pays into a contract this application cannot read");
        read::judge(&ours(rel)).expect("the same document under this generation is taken");
    }
    miknah_link::pack::pack(&corpus("pack/pack_ok.json")).expect("the law takes it");
    assert_eq!(read::judge(&corpus("pack/pack_ok.json")).unwrap_err(), Refusal::OtherStandard);
}

#[test]
fn the_five_texts_are_told_and_the_rest_is_sent_elsewhere() {
    let text = |rel: &str| String::from_utf8(corpus(rel)).expect("text");
    let kind = |s: &str| texts::read(s).map(|t| t.kind().name()).map_err(|r| (r.token(), r));
    assert_eq!(kind(&text("texts/ok_0_receipt.txt")).unwrap(), "receipt");
    assert_eq!(kind(&format!("  \n{}\n", text("texts/ok_1_settle.txt"))).unwrap(), "settle", "blanks a copy brings along");
    assert_eq!(kind(&text("texts/ok_2_settle.txt")).unwrap(), "settle");
    assert_eq!(kind(&text("texts/ok_3_release.txt")).unwrap(), "release");
    assert_eq!(kind(&text("texts/ok_4_release.txt")).unwrap(), "release");
    assert_eq!(kind("miknah://contract?i=0x00&c=1").unwrap_err().1, Refusal::IsContract);
    for old in ["miknah-offer:AA", "miknah-draft:AA", "miknah-pack:AA", "miknah-amend:AA", "miknah://open?p=AA", "miknah://import?p=AA", "miknah://amend?a=AA"] {
        assert_eq!(kind(old).unwrap_err(), ("E_TEXT_PREFIX", Refusal::ByFile), "{old}");
    }
    assert_eq!(kind("eravon-receipt:AA").unwrap_err().0, "E_TEXT_PREFIX");
    assert_eq!(kind(&format!("{}=", text("texts/ok_0_receipt.txt"))).unwrap_err().0, "E_TEXT_ALPHABET");
}

fn zip(names: &[&str]) -> Vec<u8> {
    let head = |sig: &[u8], n: &str, at: u32| -> Vec<u8> {
        let len = (n.len() as u16).to_le_bytes();
        match sig {
            b"PK\x03\x04" => [sig, &[0; 22], &len, &[0, 0], n.as_bytes()].concat(),
            _ => [sig, &[0; 24], &len, &[0; 12], &at.to_le_bytes(), n.as_bytes()].concat(),
        }
    };
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for n in names {
        list.extend(head(b"PK\x01\x02", n, out.len() as u32));
        out.extend(head(b"PK\x03\x04", n, 0));
    }
    let (at, size, count) = (out.len() as u32, list.len() as u32, names.len() as u16);
    out.extend(list);
    [out, b"PK\x05\x06\0\0\0\0".to_vec(), count.to_le_bytes().to_vec(), count.to_le_bytes().to_vec(), size.to_le_bytes().to_vec(), at.to_le_bytes().to_vec(), vec![0, 0]].concat()
}

#[test]
fn a_file_is_opened_by_what_it_holds_not_by_its_name() {
    use media::{of, Media};
    let office = |part: &str| zip(&["[Content_Types].xml", part]);
    let table: [(Vec<u8>, Media); 16] = [
        (b"%PDF-1.7".to_vec(), Media::Pdf),
        (b"\x89PNG\r\n\x1a\n".to_vec(), Media::Png),
        (vec![0xff, 0xd8, 0xff, 0xe0], Media::Jpeg),
        (b"GIF89a".to_vec(), Media::Gif),
        (b"RIFF\0\0\0\0WEBPVP8 ".to_vec(), Media::Webp),
        (office("word/document.xml"), Media::Docx),
        (office("xl/workbook.xml"), Media::Xlsx),
        (office("ppt/presentation.xml"), Media::Pptx),
        ("# 验收清单\n一、逐项验收。\n".as_bytes().to_vec(), Media::Text),
        (zip(&["[Content_Types].xml", "word/document.xml", "word/vbaProject.bin"]), Media::Other),
        (zip(&["run.exe"]), Media::Other),
        (b"PK\x03\x04 cut short".to_vec(), Media::Other),
        (b"MZ\x90\0\x03".to_vec(), Media::Other),
        (b"\xcf\xfa\xed\xfe\x0c\0\0\x01".to_vec(), Media::Other),
        (b"\x1b]0;title\x07".to_vec(), Media::Other),
        (vec![], Media::Other),
    ];
    for (bytes, kind) in table {
        assert_eq!(of(&bytes), kind, "{:?}", &bytes[..bytes.len().min(12)]);
    }
    let opened: Vec<&str> = Media::ALL.into_iter().filter(|m| m.opens()).map(Media::extension).collect();
    assert_eq!(opened, ["pdf", "png", "jpg", "gif", "webp", "docx", "xlsx", "pptx", "txt"], "nothing else is handed to the system to open");
}

#[test]
fn the_plain_documents_are_written_whole_or_not_at_all() {
    let d = scratch("export");
    let p = payload(&ours("payload/bind_ok_both_by_call_p.json")).expect("an offer");
    let out = d.join("out");
    let files = documents::export(&p, &out).expect("written");
    assert_eq!(files.iter().map(|(f, _)| f.name.as_str()).collect::<Vec<_>>(), ["terms.md", "class-0.md", "class-1.md", "annex-0.pdf", "annex-1.txt"]);
    for (f, at) in &files {
        assert!(std::fs::read(at).expect("read") == f.bytes, "{}", f.name);
    }
    assert_eq!(std::fs::read(out.join("terms.md")).expect("read"), p.document);
    std::fs::write(out.join("class-1.md"), b"mine").expect("changed by its owner");
    assert_eq!(documents::export(&p, &out).unwrap_err().token(), "E_V_EXISTS");
    let half = d.join("half");
    std::fs::create_dir_all(&half).expect("made");
    std::fs::write(half.join("annex-1.txt"), b"mine").expect("in the way");
    assert_eq!(documents::export(&p, &half).unwrap_err().token(), "E_V_EXISTS");
    assert_eq!(std::fs::read_dir(&half).expect("listed").count(), 1, "nothing is written beside a file in the way");
    let mut altered = p.clone();
    altered.enclosures[3].push(b' ');
    assert_eq!(documents::of(&altered).unwrap_err(), Refusal::Mismatch("annex-1.txt".into()));
    let saved = d.join(names::offer(Lang::Zh, "软件 维护/年度", "", "2026-12-23"));
    let offer = ours("payload/bind_ok_both_by_call_p.json");
    documents::save(&Spot::Own(saved.clone()), &offer).expect("saved");
    assert!(std::fs::read(&saved).expect("read") == offer);
    assert_eq!(documents::save(&Spot::Own(saved.clone()), &offer).unwrap_err().token(), "E_V_EXISTS", "victim: one whose saved offer another takes the place of");
    assert_eq!(documents::save(&Spot::Own(d.join("x.miknah")), &offer[1..]).unwrap_err(), Refusal::NotOurs, "nothing is saved that would not open again");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_document_is_named_as_the_table_says() {
    assert_eq!(names::draft(Lang::Zh, "软件维护", "北港仓储"), "草案-软件维护-北港仓储.miknah");
    assert_eq!(names::offer(Lang::En, "Cold storage", "2", ""), "Offer-Cold-storage-2.miknah");
    assert_eq!(names::pack(Lang::En, "a\\b/c:d*e?f\"g<h>i|j"), "Contract package-a-b-c-d-e-f-g-h-i-j.miknah");
    assert_eq!(names::amendment(Lang::Zh, " 冷链 运输 ", 3, true), "修正案-冷链-运输-3-双签.miknah");
    assert_eq!(names::amendment(Lang::En, "x", 3, false), "Amendment-x-3.miknah");
    assert_eq!(names::cleaned(&"字".repeat(41)).chars().count(), 40);
    assert_eq!(names::pack(Lang::Zh, "///"), "合同包.miknah");
}

#[test]
fn class_documents_of_one_contract_are_never_the_same_bytes() {
    let p = payload(&ours("payload/bind_ok_both_by_call_p.json")).expect("an offer");
    let mut c = p.terms.claim_types[0].clone();
    c.title = Some("欠付\n期费".into());
    c.claimant = 0;
    c.claim_window = 7 * 86_400 + 3_601;
    c.no_judge_rung = 1;
    c.ladder.truncate(2);
    c.ladder[1] = miknah_terms::doc::Rung { unpaid_bps: 10_000, notice_bps: 0, periods: 2, escrow_bps: 1_250, prepaid_bps: 5, fixed: miknah_terms::u256::U256::from_dec("1500000").expect("a number"), fee_bearer: 1, note: Some("付清欠费".into()) };
    let coin = class::Coin { name: "USDC", decimals: Some(6) };
    let (first, second) = (class::document(0, &c, Lang::Zh, coin), class::document(1, &c, Lang::Zh, coin));
    assert_ne!(first, second, "victim: one whose terms are refused because two classes read alike");
    assert_eq!(first, "# 欠付 期费 · 服务方可诉 · 第 1 类\n\n- 起诉方:服务方\n- 索赔窗:期止后 7 天 1 小时 1 秒\n- 判官缺席时:第 1 阶\n\n## 第 0 阶\n\n不予支持 · 裁决费由起诉方承担\n\n## 第 1 阶 · 付清欠费\n\n未付各期的 100% 加 2 期应付 加 对方托管的 12.5% 加 末期预付的 0.05% 加 1.5 USDC · 裁决费由被诉方承担\n");
    let en = class::document(0, &c, Lang::En, coin);
    assert!(en.starts_with("# 欠付 期费 · open to the provider · type 1\n\n- Claimant: provider\n- Claim window: 7 days 1 hour 1 second after the term\n- Without a judge: rung 1\n"), "{en}");
    assert!(en.ends_with("100% of unpaid periods + 2 periods + 12.5% of the other side's escrow + 0.05% of the prepaid last period + 1.5 USDC · ruling fee on the respondent\n"), "{en}");
}
