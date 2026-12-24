use miknah_literals::constants::{UNITS_EN, UNITS_ZH};
use miknah_literals::misuse::Lang;
use miknah_literals::units::{amount, Form};
use miknah_terms::doc::{ClaimType, Rung};

#[derive(Clone, Copy, Debug)]
pub struct Coin<'a> {
    pub name: &'a str,
    pub decimals: Option<u8>,
}

fn line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn percent(bps: u64) -> String {
    let (whole, rest) = (bps / 100, bps % 100);
    match rest {
        0 => format!("{whole}%"),
        r if r % 10 == 0 => format!("{whole}.{}%", r / 10),
        r => format!("{whole}.{r:02}%"),
    }
}

fn lasts(secs: u64, l: Lang) -> String {
    let parts = [(secs / 86_400, " 天", "day"), (secs % 86_400 / 3_600, " 小时", "hour"), (secs % 3_600 / 60, " 分钟", "minute"), (secs % 60, " 秒", "second")];
    let said: Vec<String> = parts
        .iter()
        .filter(|(n, ..)| *n > 0)
        .map(|(n, zh, en)| match l {
            Lang::Zh => format!("{n}{zh}"),
            Lang::En => format!("{n} {en}{}", if *n == 1 { "" } else { "s" }),
        })
        .collect();
    match (said.is_empty(), l) {
        (false, _) => said.join(" "),
        (true, Lang::Zh) => "0 分钟".into(),
        (true, Lang::En) => "0 minutes".into(),
    }
}

fn rung_said(g: &Rung, l: Lang, coin: Coin<'_>) -> (String, &'static str) {
    let zh = l == Lang::Zh;
    let share = |bps: u64, zh_of: &str, en_of: &str| (bps > 0).then(|| if zh { format!("{zh_of} {}", percent(bps)) } else { format!("{} {en_of}", percent(bps)) });
    let periods = (g.periods > 0).then(|| if zh { format!("{} 期应付", g.periods) } else { format!("{} period{}", g.periods, if g.periods == 1 { "" } else { "s" }) });
    let fixed = (!g.fixed.is_zero()).then(|| amount(&g.fixed.to_dec(), coin.decimals, coin.name, Form::Full, if zh { &UNITS_ZH } else { &UNITS_EN }));
    let parts = [
        share(g.unpaid_bps, "未付各期的", "of unpaid periods"),
        share(g.notice_bps, "通知期的", "of the notice"),
        periods,
        share(g.escrow_bps, "对方托管的", "of the other side's escrow"),
        share(g.prepaid_bps, "末期预付的", "of the prepaid last period"),
        fixed,
    ];
    (parts.into_iter().flatten().collect::<Vec<_>>().join(if zh { " 加 " } else { " + " }), bearer(g, zh))
}

fn bearer(g: &Rung, zh: bool) -> &'static str {
    match (zh, g.fee_bearer == 0) {
        (true, true) => " · 裁决费由起诉方承担",
        (true, false) => " · 裁决费由被诉方承担",
        (false, true) => " · ruling fee on the claimant",
        (false, false) => " · ruling fee on the respondent",
    }
}

pub fn document(index: usize, c: &ClaimType, l: Lang, coin: Coin<'_>) -> String {
    let zh = l == Lang::Zh;
    let side = match (zh, c.claimant == 0) {
        (true, true) => "服务方",
        (true, false) => "付款方",
        (false, true) => "provider",
        (false, false) => "payer",
    };
    let title = c.title.as_deref().map(line).filter(|t| !t.is_empty()).unwrap_or_else(|| if zh { "未命名" } else { "Untitled" }.into());
    let window = lasts(c.claim_window, l);
    let nth = index + 1;
    let mut out = if zh {
        vec![format!("# {title} · {side}可诉 · 第 {nth} 类"), String::new(), format!("- 起诉方:{side}"), format!("- 索赔窗:期止后 {window}"), format!("- 判官缺席时:第 {} 阶", c.no_judge_rung)]
    } else {
        vec![format!("# {title} · open to the {side} · type {nth}"), String::new(), format!("- Claimant: {side}"), format!("- Claim window: {window} after the term"), format!("- Without a judge: rung {}", c.no_judge_rung)]
    };
    for (r, g) in c.ladder.iter().enumerate() {
        let note = g.note.as_deref().map(line).filter(|n| !n.is_empty()).map_or(String::new(), |n| format!(" · {n}"));
        let head = if zh { format!("## 第 {r} 阶{note}") } else { format!("## Rung {r}{note}") };
        let said = match (r, zh) {
            (0, true) => ("不予支持".into(), bearer(g, zh)),
            (0, false) => ("Not upheld".into(), bearer(g, zh)),
            _ => rung_said(g, l, coin),
        };
        out.extend([String::new(), head, String::new(), said.0 + said.1]);
    }
    out.join("\n") + "\n"
}
