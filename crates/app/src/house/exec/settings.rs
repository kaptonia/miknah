use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::shell::Shell;

const FLAGS: [&str; 42] = [
    "again", "amount", "amount-text", "anyway", "candidate", "chain", "chain-kind", "coins", "company", "contract", "deadline-mins", "decimals", "deploy", "flow", "former", "from-block", "from-chain", "from-token", "fund", "gasless", "kind", "label", "min-out", "nodes", "on", "own", "payout", "preset", "scan", "send", "slippage-bps", "to", "to-again", "to-chain", "to-token", "token", "tx", "via", "wait", "who", "zikaron-dir", "reminder",
];

fn given(a: &Act) -> Result<Vec<(&'static str, String)>, String> {
    a.args.iter().map(|(k, v)| FLAGS.iter().find(|f| **f == k).map(|f| (*f, v.clone())).ok_or_else(|| format!("{} 不收 {k}", a.step.name()))).collect()
}

fn fund_open(sh: &mut Shell, a: &Act) -> Said {
    let (chain, token) = (a.arg("chain")?, a.arg("token")?);
    let id = chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?;
    Ok(if sh.fund_open(id, &token) { "额度" } else { "忙" }.into())
}

fn notify_others(sh: &mut Shell, a: &Act) -> Said {
    let on = match a.arg("v")?.as_str() {
        "on" => true,
        "off" => false,
        v => return Err(format!("v 只收 on 或 off,给的是 {v:?}")),
    };
    crate::house::write_global(|g| g.others_off = !on).map_err(|f| f.human().to_string())?;
    sh.desk.held.others = Some(on);
    sh.home_held().others.clear();
    sh.home_held().slow_at = None;
    sh.desk.tr.push(a.step, miknah_literals::trace::Feature::G1, on.to_string());
    Ok(on.to_string())
}

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::SetResetup => {
            sh.reread_ready();
            if let Some((name, detail)) = sh.desk.ready.unread.clone() {
                return Some(Err(crate::house::refusal::said(crate::lang::lang(), &name, &detail)));
            }
            sh.desk.wizard_asked = true;
            Ok("向导".into())
        }
        Step::ChainDeploy => {
            return Some(a.arg("cells").map(|c| if sh.chain_deploy(c.split('\u{1f}').map(str::to_string).collect()) { "部署" } else { "忙" }.to_string()));
        }
        Step::FundsRead => {
            sh.funds_read();
            Ok("额度".into())
        }
        Step::FundOpen => return Some(fund_open(sh, a)),
        Step::FundClose => {
            sh.desk.held.allow = None;
            sh.desk.held.said = None;
            Ok("关".into())
        }
        Step::FundBind => return Some(given(a).map(|args| if sh.fund_calls(args) { "逐笔" } else { "忙" }.to_string())),
        Step::SetNotifyOthers => return Some(notify_others(sh, a)),
        s if crate::house::purse::verb_of(s).is_some() => return Some(given(a).and_then(|args| sh.purse_step(s, args))),
        s if crate::house::ours::verb_of(s).is_some() => return Some(given(a).and_then(|args| sh.own_step(s, args))),
        _ => return None,
    })
}
