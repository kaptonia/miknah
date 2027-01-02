use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::docs::{At, Batch, SHEET_ACTIVATE, SHEET_COMMIT, SHEET_RECEIPT, SHEET_SIGN};
use crate::shell::Shell;

pub(super) fn all(a: &Act, names: &[&'static str]) -> Vec<(&'static str, String)> {
    a.args.iter().filter_map(|(k, v)| names.iter().find(|n| *n == k).map(|n| (*n, v.clone()))).collect()
}

const SIGNED: [&str; 8] = ["template", "draft", "candidate", "paying", "copies", "batch", "valid-days", "fees-seen"];

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::CandAudit => a.arg("a").map(|x| sh.cand_audit(&x, true)),
        Step::DocOpen => open(sh, a),
        Step::DocPick => pick(sh, a),
        Step::DocCand => cand(sh, a),
        Step::DocTemplate => a.arg("id").and_then(|id| sh.deal(a.clone(), "template-save", vec![("id", id)], None, None)),
        Step::TermsSave => terms(sh, a),
        Step::DocImport => sh.doc_import(a.args.iter().filter(|(k, _)| k == "file").flat_map(|(_, v)| v.split('\n').map(str::to_string)).collect()),
        Step::ImportRun => sh.import_run(),
        Step::OfferSign => sign(sh, a),
        Step::BatchHalt => Ok(match sh.deal_stop() {
            Some(s) => {
                s.halt();
                "停"
            }
            None => "没有在签的",
        }
        .into()),
        Step::OfferSave => sh.deal(a.clone(), "offer-export", all(a, &["id", "out"]), None, None),
        Step::ReceiptSign => send(sh, a, "receipt-sign", &["id", "candidate", "fees-seen"], SHEET_RECEIPT),
        Step::TextIn => a.arg("text").and_then(|x| sh.text_in(&x)),
        Step::Activate => send(sh, a, "contract-activate", &["id", "candidate", "fees-seen"], SHEET_ACTIVATE),
        Step::PackSave => sh.deal(a.clone(), "contract-export", all(a, &["contract", "chain", "out"]), None, None),
        Step::EvidenceOpen => sh.evidence_open(a),
        Step::EvidenceSend => send(sh, a, "commit", &["chain", "contract", "dossier", "file", "kit", "claim", "note", "manifest"], SHEET_COMMIT),
        Step::EvidenceSeal => sh.deal(a.clone(), "seal", all(a, &["chain", "contract", "dossier", "manifest", "out"]), Some(SHEET_COMMIT), None),
        _ => return None,
    })
}

fn send(sh: &mut Shell, a: &Act, verb: &str, names: &[&'static str], sheet: &'static str) -> Said {
    let mut args = all(a, names);
    args.push(("send", "true".into()));
    let chain = a.opt("on-chain").or(a.opt("chain")).and_then(|c| c.parse().ok());
    sh.deal(a.clone(), verb, args, Some(sheet), chain)
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    if a.opt("open") == Some("false") {
        sh.doc_back(a.opt("all") == Some("true"));
        return Ok("false".into());
    }
    let (kind, id) = (a.arg("kind")?, a.opt("id").unwrap_or_default().to_string());
    let at = At::of(&kind, &id).ok_or_else(|| format!("没有这一种:{kind}"))?;
    sh.doc_go(at);
    Ok(kind)
}

fn pick(sh: &mut Shell, a: &Act) -> Said {
    let (id, i) = (a.arg("id")?, a.arg("i")?);
    let n: u64 = i.parse().map_err(|_| format!("第几位不是整数:{i}"))?;
    sh.docs().pick.insert(id, n);
    sh.plan_again();
    Ok(i)
}

fn cand(sh: &mut Shell, a: &Act) -> Said {
    let (id, who) = (a.arg("id")?, a.arg("a")?);
    let held = sh.docs().cands.entry(id).or_default();
    held.retain(|x| !x.eq_ignore_ascii_case(&who));
    if a.opt("on") != Some("false") {
        if held.len() >= miknah_literals::constants::CANDIDATES_MAX {
            let head = crate::house::i18n::t(crate::house::i18n::Key::TpMostCands);
            sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: head.clone(), next: String::new(), detail: None });
            return Err(head);
        }
        held.push(who.clone());
    }
    sh.plan_again();
    sh.docs().fees.clear();
    Ok(who)
}

fn terms(sh: &mut Shell, a: &Act) -> Said {
    let out = a.arg("out")?;
    let (d, came) = sh.docs().doc.as_ref().map(|d| (d.payload.document.clone(), !matches!(d.at, At::Sent(_)))).ok_or_else(|| "没有开着的文书".to_string())?;
    let at = std::path::Path::new(&out).join("terms.md");
    match miknah_file::documents::lay(&at, &d) {
        Ok(()) => {
            if came {
                sh.mark_received(&at);
            }
            crate::house::docs::note(sh, crate::house::i18n::t(crate::house::i18n::Key::OfTermsSaved), at.display().to_string());
            Ok(at.display().to_string())
        }
        Err(e) => {
            let e = miknah_cli::fault::Fault::from(e);
            let s = crate::house::parts::Said::bad(e.token(), e.detail());
            sh.desk.sh.toast(crate::house::shell::Toast::refused(&s));
            Err(s.name)
        }
    }
}

fn sign(sh: &mut Shell, a: &Act) -> Said {
    let args = all(a, &SIGNED);
    let to: Vec<String> = a.args.iter().filter(|(k, v)| k == "paying" && v != miknah_cli::offers::ANYONE).map(|(_, v)| v.clone()).collect();
    let copies: usize = a.opt("copies").and_then(|c| c.parse().ok()).unwrap_or(1);
    let n = if to.is_empty() { copies } else { to.len() };
    let on = a.opt("on") == Some("true");
    if !on {
        let left = if to.is_empty() { (0..n).map(|_| String::new()).collect() } else { to };
        let base = a.args.iter().filter(|(k, v)| !matches!(k.as_str(), "copies" | "title" | "until") && (k != "paying" || v == miknah_cli::offers::ANYONE)).cloned().collect();
        let until = a.opt("until").and_then(|u| u.parse().ok()).unwrap_or_default();
        sh.docs().batch = if n > 1 { Batch { id: String::new(), title: a.opt("title").unwrap_or_default().into(), until, args: base, made: Vec::new(), left, why: None, all: n } } else { Batch::default() };
    }
    let mut given = args;
    if a.opt("by") == Some("consent") {
        given.push(("by", "consent".into()));
    }
    given.push(("send", "true".into()));
    let chain = a.opt("on-chain").and_then(|c| c.parse().ok());
    let many = n > 1 || on;
    let said = sh.deal(a.clone(), "offer-sign", given, (!many).then_some(SHEET_SIGN), chain)?;
    if many && said != "忙" {
        sh.desk.held.done += u64::from(!on);
        sh.doc_go(At::Batch);
    }
    Ok(said)
}
