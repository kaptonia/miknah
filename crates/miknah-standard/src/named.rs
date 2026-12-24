use miknah_chain::Net;

use crate::chain::{live, Claim, Live};
use crate::fault::{self, Fault, Refusal, PANIC};
use crate::gate::Act;
use crate::ladder;
use crate::order::Deal;
use crate::periods;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub name: &'static str,
    pub why: String,
    pub index: Option<u64>,
}

fn told(name: &'static str, why: impl Into<String>) -> Option<Told> {
    Some(Told { name, why: why.into(), index: None })
}

fn at(name: &'static str, n: u64, why: impl Into<String>) -> Option<Told> {
    Some(Told { name, why: why.into(), index: Some(n) })
}

pub fn standing(l: &Live) -> Option<Told> {
    match l.status.phase {
        0 => told("E_CONTRACT_PENDING", "合同尚未上链"),
        1 => told("E_CONTRACT_NOT_BEGUN", if l.status.pending_draw { "awaitingDraw" } else { "awaitingAccept" }),
        3 => told("E_CONTRACT_ENDED", if l.status.terminal == 2 { "voided" } else { "released" }),
        _ => None,
    }
}

pub fn period(d: &Deal, l: &Live, n: u64) -> Option<Told> {
    let s = &l.status;
    let said = n + 1;
    if n < s.settled {
        return at("E_PAY_SETTLED", n, format!("第 {said} 期已结"));
    }
    if s.last_set && n > s.last_period {
        return at("E_PAY_AFTER_END", n, format!("期已止,末期是第 {} 期,没有第 {said} 期", s.last_period + 1));
    }
    if let Some(o) = ladder::landing(d, l, false).overdue {
        if n <= o.through {
            return at("E_PAY_BY_DEPOSIT", n, format!("第 {said} 期已逾期,由押金补付到第 {} 期,无须付款", o.through + 1));
        }
    }
    let next = periods::next_payable(d, l);
    if n > next && periods::begun(d, l, next) {
        return at("E_PAY_EARLIER_DUE", next, format!("请先付第 {} 期", next + 1));
    }
    if !periods::begun(d, l, n) {
        return at("E_PAY_NOT_BEGUN", n, format!("第 {said} 期尚未开始"));
    }
    if n > next {
        return at("E_PAY_EARLIER_DUE", next, format!("请先付第 {} 期", next + 1));
    }
    None
}

pub fn periods_first(d: &Deal, l: &Live, c: &Claim) -> bool {
    let after = ladder::landing(d, l, false).live;
    let s = &after.status;
    let refunds = l.types.iter().any(|t| t.claimant == 1 && t.ladder.iter().any(|g| g.prepaid_bps != 0));
    if !d.offer().in_advance || !refunds || !s.last_set || s.settled > s.last_period || crate::state::claimant(l, c) != 0 {
        return false;
    }
    let part = usize::try_from(c.ctype).ok().and_then(|t| l.types.get(t)).and_then(|t| t.ladder.get(c.rung as usize)).map_or(0, |g| g.unpaid_bps);
    (1..10_000).contains(&part)
}

fn ended(l: &Live, n: u64) -> bool {
    usize::try_from(n).ok().and_then(|i| l.claims.get(i)).is_some_and(|c| c.step == 4)
}

pub fn claim(l: &Live, n: u64) -> Result<&Claim, Told> {
    match usize::try_from(n).ok().and_then(|i| l.claims.get(i)) {
        None => Err(Told { name: "E_SUIT_NONE", why: format!("没有第 {} 起索赔", n + 1), index: Some(n) }),
        Some(c) if c.step == 4 => Err(Told { name: "E_SUIT_ENDED", why: "该项索赔已了结".into(), index: Some(n) }),
        Some(c) => Ok(c),
    }
}

pub fn others_open(l: &Live, me: u64) -> Option<Told> {
    let theirs = l.claims.iter().any(|c| matches!(c.step, 1..=3) && crate::state::claimant(l, c) != me);
    if theirs { told("E_RELEASE_OTHER_OPEN", "对方有在审的索赔") } else { None }
}

fn side(p: u64) -> &'static str {
    if p == 0 { "服务方" } else { "付款方" }
}

fn on_claim(l: &Live, act: &Act, r: &Refusal) -> Option<Told> {
    let (n, answers) = match act {
        Act::RespondPay { claim, .. } | Act::Contest { claim, .. } => (*claim, true),
        Act::FollowUp { claim, .. } => (*claim, false),
        Act::Settle { claim, .. } | Act::AdvanceClaim { claim } => (*claim, false),
        _ => return None,
    };
    let c = usize::try_from(n).ok().and_then(|i| l.claims.get(i));
    let who = c.map(|c| crate::state::claimant(l, c));
    Some(match (r.name, act) {
        ("BadClaim", Act::Settle { .. }) if c.is_some() => Told { name: "E_V_ARG", why: "和解数额超过请求额".into(), index: None },
        ("BadClaim", _) => return at("E_SUIT_NONE", n, format!("没有第 {} 起索赔", n + 1)),
        ("NotOpen", Act::Settle { .. }) => return at("E_SUIT_ENDED", n, "该项索赔已了结"),
        ("NotOpen", _) => return at("E_SUIT_STEP", n, if ended(l, n) { "该项索赔已了结" } else { "这一起此刻不在这一步" }),
        ("NotYet", _) if ended(l, n) => return at("E_SUIT_ENDED", n, "该项索赔已了结"),
        ("NotYet", _) => return at("E_SUIT_NOT_DUE", n, "尚无到期事项"),
        ("WindowClosed", _) => return at("E_SUIT_LATE", n, "期限已过,链上不再接受;请到期结清该项索赔"),
        ("BadConsent", _) => {
            let turn = who.map_or(0, |w| if answers { 1 - w } else { w });
            return told("E_SUIT_SIDE", format!("这一步由{}办理", side(turn)));
        }
        _ => return None,
    })
}

pub fn word(d: &Deal, l: Option<&Live>, act: &Act, r: &Refusal) -> Option<Told> {
    match (r.name, act) {
        ("FundUnbound", _) => return told("E_FUND_UNBOUND", "外部金库尚未绑定"),
        ("PullShort", _) => return told("E_FUND_TOKEN_FEE", "该代币转账时收费,不能用于合同"),
        ("Expired", _) => return told("E_OFFER_EXPIRED", "该要约已过期"),
        ("OfferTaken", _) => return told("E_OFFER_TAKEN", "该要约已被接受"),
        ("AlreadyInitialized" | fault::INSTANCE_STANDS, Act::Init(_)) => return told("E_OFFER_TAKEN", "该要约已被接受"),
        ("BadServingSig", Act::Init(_)) => return told("E_OFFER_KEY_RETIRED", "服务方的签名不成立,又没有登记过同意"),
        ("BadPayingSig", Act::Init(_)) => return told("E_ACTIVATE_BY_PAYER", "须由付款方自行激活"),
        (fault::FUND_IS_KEY, _) => return told("E_FUND_OWN", "金库就是本席的钥,无须绑定"),
        ("SettleExpired", _) => return told("E_SETTLE_EXPIRED", "和解要约已过期"),
        ("DrawPending", _) => return told("E_DRAW_BLOCK", "本块不能抽签,请等待下一个区块"),
        ("PanelMismatch", Act::Redraw { .. }) => return told("E_POOL_PANEL_HASH", "名册不是冻结的那一份"),
        ("Underfunded", _) => return told("E_CREDIT_SHORT", "合同地址收到的款不足一期"),
        ("RungOutOfRange", _) => return told("E_V_ARG", "没有这一阶"),
        ("TypeFiled", _) => return told("E_SUIT_TYPE_USED", "该索赔类型已起诉"),
        ("BadClaim", Act::FileClaim { .. }) => return told("E_V_ARG", "没有这一类索赔"),
        ("WindowClosed", Act::FileClaim { .. }) => return told("E_SUIT_WINDOW", "索赔窗已过"),
        ("BadConsent", Act::FileClaim { .. }) => return told("E_SUIT_SIDE", "这一类由对方起诉"),
        ("BadAmendment", _) if matches!(r.arg, Some(1 | 2)) => return told("E_AMENDMENT_STALE", "序号或上一份与链头不合"),
        ("BadServingSig", Act::Register { .. }) => return told("E_AMENDMENT_ONE_SIDED", "还缺服务方的同意"),
        ("BadPayingSig", Act::Register { .. }) => return told("E_AMENDMENT_ONE_SIDED", "还缺付款方的同意"),
        ("BadServingSig" | "BadPayingSig", Act::Settle { .. }) => return told("E_TEXT_KEY_RETIRED", "签署的钥已更换,或文字不是对方签的"),
        ("BadServingSig" | "BadPayingSig", Act::Release { serving, paying }) => {
            let bare = if r.name == "BadServingSig" { serving } else { paying };
            return if bare.is_empty() { told("E_RELEASE_NOT_YET", "尚未到放行的时候,提前放行须两方同意") } else { told("E_TEXT_KEY_RETIRED", "签署的钥已更换,或文字不是对方签的") };
        }
        ("NotOpen", Act::Release { .. }) => return told("E_RELEASE_OTHER_OPEN", "对方有在审的索赔"),
        (PANIC, Act::ClaimOnce { index }) => return at("E_ONCE_DONE", *index, "没有这一笔"),
        _ => {}
    }
    let l = l?;
    if matches!(r.name, "WrongPhase" | "NotOpen" | "NotPendingDraw") {
        if let Some(t) = standing(l).filter(|_| !matches!(act, Act::Redraw { .. })) {
            return Some(t);
        }
    }
    match (r.name, act) {
        ("BadPeriod", Act::Pay { period: n } | Act::Credit { period: n }) => period(d, l, *n),
        ("WrongPhase", Act::Terminate { .. }) => told("E_NOTICE_GIVEN", "该合同的末期已定,不能再通知终止"),
        ("WrongPhase", Act::Register { .. }) => told("E_AMENDMENT_STOPPED", "期已止,链上不再登记修正案"),
        ("NotPendingDraw", _) if l.status.pending_draw => told("E_DRAW_LATE", "抽签期限已过,请到期结清"),
        ("NotPendingDraw", _) => told("E_DRAW_NONE", "当前没有待抽的签"),
        ("NotYet", Act::ClaimOnce { index }) => {
            let gone = usize::try_from(*index).ok().and_then(|i| l.items.once.get(i)).is_none_or(|o| o.amount.is_zero());
            if gone { at("E_ONCE_DONE", *index, "该笔一次性款已记入") } else { at("E_ONCE_NOT_YET", *index, "该笔一次性款尚未到时") }
        }
        _ => on_claim(l, act, r),
    }
}

pub fn of(net: &Net, d: &Deal, act: &Act, at: u64, f: &Fault) -> Option<Told> {
    let r = f.refusal()?;
    if let Some(t) = word(d, None, act, r) {
        return Some(t);
    }
    if matches!(act, Act::Init(_) | Act::Deploy | Act::Consent { .. } | Act::AcceptFunding { .. }) {
        return None;
    }
    word(d, live(net, d, at).ok().as_ref(), act, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::Name;
    use crate::ladder::tests::live as state_at;
    use crate::order::tests::deal;

    fn why(l: &Live, n: u64) -> Option<(&'static str, Option<u64>)> {
        period(&deal(|_| {}), l, n).map(|t| (t.name, t.index))
    }

    #[test]
    fn a_period_that_cannot_be_paid_is_told_by_what_stands_in_its_way() {
        let d = deal(|_| {});
        let mut l = state_at(&d, 10_500);
        assert_eq!(why(&l, 0), None);
        assert_eq!(why(&l, 2), Some(("E_PAY_EARLIER_DUE", Some(0))), "victim: one who pays the third month while the first stands unpaid");
        l.status.settled = 1;
        assert_eq!(why(&l, 0), Some(("E_PAY_SETTLED", Some(0))), "victim: one who pays the same month twice");
        assert_eq!(why(&l, 1), Some(("E_PAY_NOT_BEGUN", Some(1))));
        assert_eq!(why(&l, 3), Some(("E_PAY_NOT_BEGUN", Some(3))), "nothing earlier can be paid yet either");
        l.status.last_set = true;
        l.status.last_period = 2;
        assert_eq!(why(&l, 3), Some(("E_PAY_AFTER_END", Some(3))));
        let mut l = state_at(&d, 12_500);
        l.status.no_judge = true;
        l.status.last_period = 2;
        assert_eq!(why(&l, 0), Some(("E_PAY_BY_DEPOSIT", Some(0))));
        assert_eq!(why(&l, 2), None, "the period running is still paid by hand");
    }

    #[test]
    fn each_refusal_of_an_action_has_the_name_the_command_line_says() {
        let d = deal(|_| {});
        let l = state_at(&d, 10_500);
        let of = |act: &Act, name: &'static str| word(&d, Some(&l), act, &Refusal::new(name, None, Some(act.name()))).map(|t| t.name);
        assert_eq!(of(&Act::ClaimOnce { index: 0 }, "NotYet"), Some("E_ONCE_DONE"));
        assert_eq!(of(&Act::Terminate { by: miknah_terms::derive::Party::Serving, sig: Vec::new() }, "WrongPhase"), Some("E_NOTICE_GIVEN"));
        assert_eq!(of(&Act::Redraw { members: Vec::new(), amanah_hashes: Vec::new() }, "NotPendingDraw"), Some("E_DRAW_NONE"));
        assert_eq!(of(&Act::Release { serving: Vec::new(), paying: Vec::new() }, "BadPayingSig"), Some("E_RELEASE_NOT_YET"));
        assert_eq!(of(&Act::Release { serving: Vec::new(), paying: vec![1] }, "BadPayingSig"), Some("E_TEXT_KEY_RETIRED"));
        assert_eq!(of(&Act::Contest { claim: 0, sig: Vec::new() }, "BadClaim"), Some("E_SUIT_NONE"));
        assert_eq!(of(&Act::Pay { period: 0 }, "NotCurrent"), None, "a gate the adapter names itself");
        let mut ended = l.clone();
        ended.status.phase = 3;
        assert_eq!(word(&d, Some(&ended), &Act::Pay { period: 0 }, &Refusal::new("WrongPhase", None, Some(Name::Pay))).map(|t| t.name), Some("E_CONTRACT_ENDED"));
        ended.status.phase = 1;
        ended.status.pending_draw = true;
        assert_eq!(word(&d, Some(&ended), &Act::Pay { period: 0 }, &Refusal::new("WrongPhase", None, Some(Name::Pay))).map(|t| (t.name, t.why)), Some(("E_CONTRACT_NOT_BEGUN", "awaitingDraw".into())));
    }

    #[test]
    fn the_months_are_paid_first_when_the_claim_takes_only_a_part_of_them() {
        let d = deal(|o| {
            o.in_advance = true;
            o.claim_types[1].ladder[1].prepaid_bps = 5_000;
            o.claim_types[0].ladder[1].unpaid_bps = 5_000;
            o.claim_types[0].ladder[1].periods = 3;
        });
        let mut l = state_at(&d, 12_500);
        l.status = crate::chain::Status { last_set: true, last_period: 2, t_stop: 12_500, settled: 2, ..l.status };
        assert!(periods_first(&d, &l, &crate::ladder::tests::claim(0, 1, 1, 900)), "victim: one who pays the claim, more than the month owed, and can no longer claim back the month he paid ahead");
        assert!(!periods_first(&d, &l, &crate::ladder::tests::claim(0, 2, 1, 900)), "a claim that takes the whole counts the months as paid");
    }
}
