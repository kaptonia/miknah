use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::export::{Tab, SHEET_COMPLAIN, SHEET_DOCS};
use crate::house::term::Of;
use crate::shell::Shell;

fn of(a: &Act) -> Result<Of, String> {
    let chain = a.arg("chain")?;
    Ok(Of::new(chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?, &a.arg("contract")?))
}

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::ExTab => a.arg("v").and_then(|v| {
            sh.exports().tab = Tab::of(&v).ok_or_else(|| format!("没有这一页签:{v}"))?;
            Ok(v)
        }),
        Step::ExPick => of(a).map(|k| {
            let id = k.contract.clone();
            sh.exports().sel = Some(k);
            id
        }),
        Step::ExOne => of(a).map(|k| {
            let id = k.contract.clone();
            sh.export_of(k);
            id
        }),
        Step::ExRun => a.arg("out").and_then(|dir| sh.export_run(dir)),
        Step::DocsSave => {
            let mut args = super::docs::all(a, &["chain", "contract", "out", "part"]);
            args.push(("tab", "documents".into()));
            sh.deal(a.clone(), "export", args, Some(SHEET_DOCS), None)
        }
        Step::ComplaintWrite => {
            sh.exports().written = None;
            sh.deal(a.clone(), "complaint-write", super::docs::all(a, &["chain", "contract", "judge", "guild", "text", "out", "attach"]), Some(SHEET_COMPLAIN), None)
        }
        Step::CoCheck => Ok(if sh.company_look(true) { "核对" } else { "忙" }.into()),
        Step::CoLate => sh.propose_late(),
        Step::CoBind => a.arg("chain").and_then(|c| {
            let chain = c.parse().map_err(|_| format!("链号不是整数:{c}"))?;
            sh.propose(a.clone(), "fund-bind", vec![("chain", c)], None, Some(chain), false)
        }),
        Step::CoSucceed => a.arg("chain").and_then(|c| {
            let chain = c.parse().map_err(|_| format!("链号不是整数:{c}"))?;
            sh.propose(a.clone(), "vault-rotate", super::docs::all(a, &["chain", "to", "was"]), Some(crate::house::company::SHEET), Some(chain), false)
        }),
        _ => return None,
    })
}
