use miknah_literals::misuse::Misuse;
use miknah_literals::units;
use miknah_terms::u256::U256;

use crate::fault::{Fault, R};

#[derive(Clone, Debug)]
pub struct Flags {
    pairs: Vec<(String, String)>,
}

pub const WAIT: u64 = 60;

pub const CTX_REQUIRED: &[&str] = &["--data", "--now"];

pub fn ctx_musts() -> &'static [&'static str] {
    CTX_REQUIRED
}

pub fn flag_on(f: &Flags, k: &str) -> R<bool> {
    match f.need(k)?.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        x => Err(Fault::Arg(format!("{k} 只收 true 或 false,给的是 {x:?}"))),
    }
}

impl Flags {
    pub fn read(args: &[String]) -> Result<Flags, Misuse> {
        let pairs = miknah_literals::schema::read_pairs(args)?;
        Ok(Flags { pairs })
    }

    pub fn none() -> Flags {
        Flags { pairs: Vec::new() }
    }

    pub fn with(&self, k: &str, v: &str) -> Flags {
        let mut pairs: Vec<(String, String)> = self.pairs.iter().filter(|(a, _)| a != k).cloned().collect();
        pairs.push((k.to_string(), v.to_string()));
        Flags { pairs }
    }

    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }

    pub fn one(&self, k: &str) -> Option<&str> {
        self.pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }

    pub fn many(&self, k: &str) -> Vec<String> {
        self.pairs.iter().filter(|(a, _)| a == k).map(|(_, v)| v.clone()).collect()
    }

    pub fn need(&self, k: &str) -> R<&str> {
        self.one(k).ok_or_else(|| Fault::Arg(format!("要 {k}")))
    }

    pub fn int(&self, k: &str) -> R<Option<u64>> {
        self.one(k).map(|v| v.parse().map_err(|_| Fault::Arg(format!("{k} 要是十进制整数")))).transpose()
    }

    pub fn need_int(&self, k: &str) -> R<u64> {
        self.int(k)?.ok_or_else(|| Fault::Arg(format!("要 {k}")))
    }

    pub fn place(&self, k: &str) -> R<Option<u64>> {
        match self.int(k)? {
            Some(0) => Err(Fault::Arg(format!("{k} 从 1 起"))),
            n => Ok(n.map(|n| n - 1)),
        }
    }

    pub fn on(&self, k: &str) -> bool {
        self.one(k) == Some("true")
    }

    pub fn sends(&self) -> bool {
        self.on("--send")
    }

    pub fn wait(&self) -> R<u64> {
        Ok(self.int("--wait")?.unwrap_or(WAIT))
    }

    pub fn amount(&self, decimals: impl FnOnce() -> R<u8>) -> R<Option<U256>> {
        if let Some(raw) = self.one("--amount") {
            return U256::from_dec(raw).map(Some).ok_or_else(|| Fault::Arg("--amount 要是最小单位的十进制整数".into()));
        }
        let Some(text) = self.one("--amount-text") else { return Ok(None) };
        let raw = units::units_of(text, decimals()?).map_err(|why| Fault::Arg(format!("金额 {text:?} 无效:{why}")))?;
        U256::from_dec(&raw).map(Some).ok_or_else(|| Fault::Arg("--amount-text 的数超出范围".into()))
    }
}

const SWITCHES: [&str; 8] = ["--send", "--hidden", "--auto-resign", "--continue", "--leave-coins", "--on", "--own", "--deploy"];

const ONLY_ON: [&str; 12] = ["--all-due", "--anyway", "--audit", "--check", "--dossier", "--gasless", "--pay-periods", "--queue", "--raise", "--scan", "--units-text", "--unread"];

pub const NUMBERS: [&str; 24] = ["--deadline-mins", "--from-chain", "--slippage-bps", "--to-chain", "--now", "--after", "--count", "--since", "--through", "--until", "--asks", "--from-block", "--chain", "--wait", "--period", "--index", "--seq", "--claim", "--seat", "--copies", "--valid-days", "--expiry", "--floor-block", "--gas-limit"];

pub const WEI: [&str; 2] = ["--max-fee", "--priority-fee"];

const PAST_WEI: (&str, &str) = ("过了整数上界 18446744073709551615", "past the whole-number ceiling 18446744073709551615");

fn whole(flag: &str, given: &str, most: u64, (zh, en): (&'static str, &'static str)) -> Result<(), Misuse> {
    let digits = given.strip_prefix('+').unwrap_or(given);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Misuse::not_int(flag, given));
    }
    match given.parse::<u64>() {
        Ok(n) if n <= most => Ok(()),
        _ => Err(bad(flag, zh, en)),
    }
}

fn bad(flag: &str, zh: &'static str, en: &'static str) -> Misuse {
    Misuse::new(miknah_literals::misuse::Reason::Args, miknah_literals::misuse::Subject::flag(flag), miknah_literals::misuse::Said { zh, en })
}

fn tabs(name: &str) -> &'static [&'static str] {
    match name.split_once('-').map(|(_, v)| v) {
        Some("export") => &["dossier", "statement", "documents"],
        Some("draft-list") => &["out", "in"],
        Some("offer-list") => &["active", "done", "out", "in"],
        _ => &["active", "done"],
    }
}

pub fn shape(name: &str, f: &Flags) -> Result<(), Misuse> {
    miknah_literals::schema::one_value(f.pairs(), |k| crate::verbs_own::many(name, k.trim_start_matches('-')))?;
    for (k, v) in f.pairs() {
        if SWITCHES.contains(&k.as_str()) && !matches!(v.as_str(), "true" | "false") {
            return Err(bad(k, "只收 true 或 false", "takes true or false"));
        }
        if ONLY_ON.contains(&k.as_str()) && v != "true" {
            return Err(bad(k, "只收 true;不要它时不写这一枚", "takes true; leave it out otherwise"));
        }
        if k == "--kind" && !matches!(v.as_str(), "judge" | "guild") {
            return Err(bad(k, "只收 judge 或 guild", "takes judge or guild"));
        }
        if k == "--test-mode" && !matches!(v.as_str(), "on" | "off") {
            return Err(bad(k, "只收 on 或 off", "takes on or off"));
        }
        if k == "--part" && !matches!(v.as_str(), "terms" | "classes" | "annexes" | "pack") {
            return Err(bad(k, "只收 terms、classes、annexes 或 pack", "takes terms, classes, annexes or pack"));
        }
        if k == "--time-check" && !matches!(v.as_str(), "on" | "off") {
            return Err(bad(k, "只收 on 或 off", "takes on or off"));
        }
        if name.ends_with("-vault-rotate") && matches!(k.as_str(), "--to" | "--was") && !miknah_galeed::hexform::is_hex20(&v.to_ascii_lowercase()) {
            return Err(bad(k, "不是一个地址", "is not an address"));
        }
        if k == "--tab" && !tabs(name).contains(&v.as_str()) {
            return Err(bad(k, "不是这张列表的一栏", "is not a tab of this list"));
        }
        if k == "--line" && !matches!(v.as_str(), "all" | "judge") {
            return Err(bad(k, "只收 all 或 judge", "takes all or judge"));
        }
        if k == "--format" && !matches!(v.as_str(), "pdf" | "json") {
            return Err(bad(k, "只收 pdf 或 json", "takes pdf or json"));
        }
        if k == "--acknowledge" && !miknah_galeed::hexform::is_hex32(&v.to_ascii_lowercase()) {
            return Err(bad(k, "不是一条登记的摘要", "is not the digest of a registration"));
        }
        if k == "--reason" && crate::renew::Why::of(v).is_none() {
            return Err(bad(k, "只收 covenant、quote、payout、fund、key 或 expiry", "takes covenant, quote, payout, fund, key or expiry"));
        }
        if k == "--by" && v != "consent" {
            return Err(bad(k, "只收 consent", "takes consent"));
        }
        if NUMBERS.contains(&k.as_str()) {
            whole(k, v, miknah::json::MAX_INT, crate::out::Said::PastIntCeiling.words())?;
        }
        if WEI.contains(&k.as_str()) {
            whole(k, v, u64::MAX, PAST_WEI)?;
        }
        if matches!(k.as_str(), "--contract" | "--address" | "--company" | "--judge" | "--who" | "--token" | "--former") && !miknah_galeed::hexform::is_hex20(&v.to_ascii_lowercase()) {
            return Err(bad(k, "不是一个地址", "is not an address"));
        }
        if k == "--fees-seen" && !miknah_galeed::hexform::is_hex32(&v.to_ascii_lowercase()) {
            return Err(bad(k, "不是一份费用摘要", "is not a digest of fees"));
        }
        if k == crate::seen::FLAG && !miknah_galeed::hexform::is_hex32(&v.to_ascii_lowercase()) {
            return Err(bad(k, "不是一份数目摘要", "is not a digest of figures"));
        }
    }
    let nodes_given = ["--endpoint", "--table", "--log-index"].iter().any(|k| f.one(k).is_some());
    if ["contract-list", "offer-list", "candidate-list", "candidate-show"].iter().any(|v| name.ends_with(v)) && nodes_given && f.one("--chain").is_none() {
        return Err(bad("--chain", "给了节点时要写明是哪一条链的", "name the chain the nodes given belong to"));
    }
    if f.one("--max-fee").is_some() != f.one("--priority-fee").is_some() {
        return Err(Misuse::both(&["--max-fee", "--priority-fee"], miknah_literals::misuse::Said { zh: "两枚要么同给,要么都不给", en: "give both or neither" }));
    }
    Ok(())
}
