use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::docs::Args;
use crate::house::term::{At, Of, Sheet, Tab, SHEET_NOTICE, SHEET_PAY, SHEET_REGISTER, SHEET_RELEASE};
use crate::shell::Shell;

fn of(a: &Act) -> Result<Of, String> {
    let chain = a.arg("chain")?;
    Ok(Of::new(chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?, &a.arg("contract")?))
}

fn send(sh: &mut Shell, a: &Act, verb: &str, names: &[&'static str], sheet: Option<&'static str>) -> Said {
    let k = of(a)?;
    let mut args: Args = k.args();
    args.extend(names.iter().filter_map(|n| a.opt(n).map(|v| (*n, v.to_string()))));
    args.push(("send", "true".into()));
    sh.deal(a.clone(), verb, args, sheet, Some(k.chain))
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
        Step::Credit => send(sh, a, "contract-credit", &["period"], None),
        Step::ClaimOnce => send(sh, a, "contract-claim-once", &["index"], None),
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
        Step::Advance => send(sh, a, "advance", &[], None),
        Step::Redraw => send(sh, a, "redraw", &[], None),
        Step::ContractsTab => a.arg("tab").map(|x| {
            sh.term().tab = Tab::of(&x);
            x
        }),
        Step::Sweep => send(sh, a, "sweep", &["who", "token"], None),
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
    let k = of(a)?;
    match form.as_str() {
        "contract" => sh.contract_open(k, Tab::of(a.opt("tab").unwrap_or_default())),
        "bench" => sh.contract_page_of(At::Bench(k)),
        "terms" => sh.contract_page_of(At::Terms(k)),
        "event" => sh.term_sheet(Sheet::Event { of: k, line: numbered("line")? as usize }),
        "period" => {
            let n = numbered("period")?.checked_sub(1).ok_or("期从 1 起")?;
            sh.term_go(At::Period(k, n));
        }
        "amend" => sh.contract_page_of(At::Amend(k, numbered("seq")?)),
        "amend-new" => sh.term_go(At::Draft(k)),
        "pay" => sh.term_sheet(Sheet::Pay(k)),
        "terminate" => sh.term_sheet(Sheet::Notice(k)),
        "draw" => sh.term_sheet(Sheet::Draw { of: k, settle: a.opt("settle") == Some("true") }),
        "release" => sh.term_sheet(Sheet::Release { of: k, theirs: None }),
        "register" => sh.term_sheet(Sheet::Register { of: k, seq: numbered("seq")? }),
        other => return Err(format!("没有这一种:{other}")),
    }
    Ok(form)
}
