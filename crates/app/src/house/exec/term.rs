use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::docs::Args;
use crate::house::term::{At, Of, Due, Sheet, Tab, SHEET_ACCEPT, SHEET_DUE, SHEET_FOLLOW, SHEET_NOTICE, SHEET_PAY, SHEET_REGISTER, SHEET_RELEASE, SHEET_RESPOND, SHEET_SETTLE};
use crate::shell::Shell;

fn of(a: &Act) -> Result<Of, String> {
    let chain = a.arg("chain")?;
    Ok(Of::new(chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?, &a.arg("contract")?))
}

fn send(sh: &mut Shell, a: &Act, verb: &str, names: &[&'static str], sheet: Option<&'static str>) -> Said {
    let k = of(a)?;
    let mut args: Args = k.args();
    args.extend(super::docs::all(a, names));
    args.push(("send", "true".into()));
    sh.deal(a.clone(), verb, args, sheet, Some(k.chain))
}

fn sign(sh: &mut Shell, a: &Act) -> Said {
    let mut args = of(a)?.args();
    args.extend(super::docs::all(a, &["claim", "amount", "amount-text", "valid-days"]));
    args.push(("send", "true".into()));
    sh.deal(a.clone(), "settle-offer", args, Some(SHEET_SETTLE), None)
}

fn save(sh: &mut Shell, a: &Act) -> Said {
    let mut args = of(a)?.args();
    args.extend([("seq", a.arg("seq")?), ("out", a.arg("out")?)]);
    sh.deal(a.clone(), "amend-export", args, None, None)
}

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::TermOpen => open(sh, a),
        Step::Pay => send(sh, a, "pay", &["period", "figures-seen"], Some(SHEET_PAY)),
        Step::Credit => send(sh, a, "contract-credit", &["period"], Some(SHEET_DUE)),
        Step::ClaimOnce => send(sh, a, "contract-claim-once", &["index"], Some(SHEET_DUE)),
        Step::AmendMake => of(a).and_then(|k| {
            let cells: Vec<String> = a.args.iter().filter(|(n, _)| n == "set").map(|(_, v)| v.clone()).collect();
            sh.amend_make(a, &k, cells)
        }),
        Step::AmendSign => {
            let k = of(a);
            k.and_then(|k| {
                let mut args = k.args();
                args.extend([("seq", a.arg("seq")?), ("send", "true".into())]);
                sh.deal(a.clone(), "amend-sign", args, None, None)
            })
        }
        Step::AmendSave => save(sh, a),
        Step::AmendRegister => send(sh, a, "amend-register", &["seq", "figures-seen"], Some(SHEET_REGISTER)),
        Step::ClaimFile => send(sh, a, "claim-file", &["type", "dossier", "file", "figures-seen"], None),
        Step::ClaimPay => send(sh, a, "claim-pay", &["claim", "pay-periods", "figures-seen"], Some(SHEET_RESPOND)),
        Step::ClaimContest => send(sh, a, "claim-contest", &["claim", "dossier", "file", "figures-seen"], Some(SHEET_RESPOND)),
        Step::ClaimFollow => send(sh, a, "claim-follow", &["claim", "dossier", "file", "figures-seen"], Some(SHEET_FOLLOW)),
        Step::ClaimAdvance => send(sh, a, "claim-advance", &["claim"], Some(SHEET_DUE)),
        Step::SettleSign => sign(sh, a),
        Step::SettleTake => send(sh, a, "settle", &["settle", "figures-seen"], Some(SHEET_ACCEPT)),
        Step::Terminate => send(sh, a, "terminate", &["figures-seen"], Some(SHEET_NOTICE)),
        Step::ReleaseSign => {
            let k = of(a);
            k.and_then(|k| {
                let mut args = k.args();
                args.extend(a.opt("figures-seen").map(|v| ("figures-seen", v.to_string())));
                args.push(("send", "true".into()));
                sh.deal(a.clone(), "release-offer", args, Some(SHEET_RELEASE), None)
            })
        }
        Step::Release => send(sh, a, "release", &["release", "figures-seen"], Some(SHEET_RELEASE)),
        Step::Advance => send(sh, a, "advance", &[], Some(SHEET_DUE)),
        Step::Redraw => send(sh, a, "redraw", &[], None),
        Step::ContractsTab => a.arg("tab").map(|x| {
            sh.term().tab = Tab::of(&x);
            x
        }),
        Step::Sweep => send(sh, a, "sweep", &["who", "token"], Some(SHEET_DUE)),
        _ => return None,
    })
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    if a.opt("open") == Some("false") {
        sh.term_back(a.opt("all") == Some("true"));
        return Ok("false".into());
    }
    let form = a.arg("form")?;
    let numbered = |name: &str| a.arg(name).and_then(|n| n.parse::<u64>().map_err(|_| format!("{name} 不是整数:{n}")));
    if let Some(id) = a.opt("id") {
        let at = At::read(&form, id).ok_or_else(|| format!("没有这一处:{form} {id}"))?;
        sh.term_go(at);
        return Ok(form);
    }
    let claim = || numbered("claim").and_then(|n| n.checked_sub(1).ok_or_else(|| "索赔从 1 起".to_string()));
    let k = of(a)?;
    match form.as_str() {
        "contract" => sh.contract_open(k, Tab::of(a.opt("tab").unwrap_or_default())),
        "bench" => sh.contract_page_of(At::Bench(k)),
        "terms" => sh.contract_page_of(At::Terms(k)),
        "event" => {
            let n = numbered("line")? as usize;
            let line = sh.desk.held.term.stands(&k).and_then(|s| s.records.lines.get(n).cloned()).ok_or_else(|| format!("没有第 {n} 条"))?;
            sh.term_sheet(Sheet::Event { of: k, line: Box::new(line) });
        }
        "period" => {
            let n = numbered("period")?.checked_sub(1).ok_or("期从 1 起")?;
            sh.term_go(At::Period(k, n));
        }
        "amend" => sh.contract_page_of(At::Amend(k, numbered("seq")?)),
        "amend-new" => sh.term_go(At::Draft(k)),
        "file" => sh.contract_page_of(At::File(k)),
        "respond" => sh.term_sheet(Sheet::Respond { of: k, claim: claim()? }),
        "follow" => sh.term_sheet(Sheet::Follow { of: k, claim: claim()? }),
        "settle" => sh.term_sheet(Sheet::Settle { of: k, claim: claim()? }),
        "type" => sh.term_sheet(Sheet::Type { of: k, at: numbered("type")?.checked_sub(1).ok_or("类型从 1 起")? as usize }),
        "pay" => sh.term_sheet(Sheet::Pay(k)),
        "terminate" => sh.term_sheet(Sheet::Notice(k)),
        "draw" => sh.term_sheet(Sheet::Due { of: k, due: if a.opt("settle") == Some("true") { Due::Advance } else { Due::Redraw } }),
        "release" => sh.term_sheet(Sheet::Release { of: k, theirs: None }),
        "register" => sh.term_sheet(Sheet::Register { of: k, seq: numbered("seq")? }),
        other => return Err(format!("没有这一种:{other}")),
    }
    Ok(form)
}
