use miknah_literals::json::{In, Out};

use crate::doc;
use crate::fault::R;
use crate::seam;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Global {
    pub serving_ready: bool,
    pub paying_ready: bool,
    pub last_writer: String,
    pub export_dir: String,
    pub tokens: Option<Vec<TokenRow>>,
    pub refresh_every: Option<u64>,
    pub past_cases: bool,
    pub first_seats: Vec<(String, String)>,
    pub notify_all: bool,
    pub others_off: bool,
    pub post: Option<PostSet>,
    pub extra: Vec<(String, In)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PostSet {
    pub on: bool,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TokenRow {
    pub chain: u64,
    pub address: String,
    pub label: String,
    pub decimals: Option<u8>,
    pub source: String,
}

impl TokenRow {
    fn face(&self) -> Out {
        Out::O(vec![
            ("address", Out::S(self.address.clone())),
            ("chainId", Out::N(self.chain)),
            ("decimals", self.decimals.map_or(Out::Null, |d| Out::N(u64::from(d)))),
            ("decimalsSource", Out::S(self.source.clone())),
            ("label", Out::S(self.label.clone())),
        ])
    }

    fn of(v: &In) -> R<TokenRow> {
        let decimals = match v.get("decimals") {
            None | Some(In::Null) => None,
            Some(In::Int(d)) if *d >= 0 => Some(u8::try_from(*d).unwrap_or(u8::MAX)),
            Some(other) => return Err(crate::fault::Fault::Form(format!("tokens 一行的 decimals 要是非负整数或 null,档上是 {other:?}"))),
        };
        Ok(TokenRow {
            chain: doc::need_u64(v, "chainId")?,
            address: doc::need_str(v, "address")?,
            label: doc::need_str(v, "label")?,
            decimals,
            source: doc::need_str(v, "decimalsSource")?,
        })
    }
}

impl Default for Global {
    fn default() -> Global {
        Global {
            serving_ready: false,
            paying_ready: false,
            last_writer: String::new(),
            export_dir: String::new(),
            tokens: None,
            refresh_every: None,
            past_cases: false,
            first_seats: Vec::new(),
            notify_all: false,
            others_off: false,
            post: None,
            extra: Vec::new(),
        }
    }
}

const GLOBAL_MEMBERS: [&str; 12] = ["casePost", "exportDir", "firstSeats", "lastWriter", "notifyAll", "notifyOthers", "pastCases", "payingReady", "refreshEvery", "servingReady", "tokens", "v"];

const IDENTITY_MEMBERS: [&str; 16] = ["company", "companyMode", "companyPast", "flows", "former", "formerOn", "handOn", "payingFund", "payout", "rotation", "servingFund", "swept", "timeCheck", "v", "zikaronDir", "zikaronLink"];

fn unknown_members(v: &In, known: &[&str]) -> Vec<(String, In)> {
    match v {
        In::Obj(m) => m.iter().filter(|(k, _)| !known.contains(&k.as_str())).cloned().collect(),
        _ => Vec::new(),
    }
}

fn with_extra(bytes: Vec<u8>, extra: &[(String, In)]) -> Vec<u8> {
    if extra.is_empty() {
        return bytes;
    }
    let Ok(In::Obj(mut m)) = miknah_literals::json::read(&bytes) else { return bytes };
    for (k, v) in extra {
        if !m.iter().any(|(n, _)| n == k) {
            m.push((k.clone(), v.clone()));
        }
    }
    miknah_literals::json::write_in(&In::Obj(m))
}

impl Global {
    pub fn seal(&self) -> Vec<u8> {
        let mut m = vec![
            ("payingReady", Out::B(self.paying_ready)),
            ("lastWriter", Out::S(self.last_writer.clone())),
            ("servingReady", Out::B(self.serving_ready)),
        ];
        if !self.export_dir.is_empty() {
            m.push(("exportDir", Out::S(self.export_dir.clone())));
        }
        if let Some(rows) = &self.tokens {
            m.push(("tokens", Out::A(rows.iter().map(TokenRow::face).collect())));
        }
        if let Some(n) = self.refresh_every {
            m.push(("refreshEvery", Out::N(n)));
        }
        if self.past_cases {
            m.push(("pastCases", Out::B(true)));
        }
        if self.notify_all {
            m.push(("notifyAll", Out::B(true)));
        }
        if self.others_off {
            m.push(("notifyOthers", Out::B(false)));
        }
        if let Some(p) = &self.post {
            let list = |v: &[String]| Out::A(v.iter().map(|u| Out::S(u.clone())).collect());
            m.push(("casePost", Out::O(vec![("files", list(&p.files)), ("inbox", list(&p.inbox)), ("on", Out::B(p.on))])));
        }
        if !self.first_seats.is_empty() {
            m.push(("firstSeats", Out::A(self.first_seats.iter().map(|(id, seat)| Out::O(vec![("id", Out::S(id.clone())), ("seat", Out::S(seat.clone()))])).collect())));
        }
        with_extra(doc::seal(seam::V_SETTINGS, m), &self.extra)
    }

    pub fn open(bytes: &[u8]) -> R<Global> {
        Global::fields(&doc::open(seam::V_SETTINGS, bytes)?)
    }

    fn fields(v: &In) -> R<Global> {
        Ok(Global {
            serving_ready: need_bool(v, "servingReady")?,
            paying_ready: need_bool(v, "payingReady")?,
            last_writer: doc::need_str(v, "lastWriter")?,
            export_dir: match v.get("exportDir") {
                None => String::new(),
                Some(_) => doc::need_str(v, "exportDir")?,
            },
            tokens: match v.get("tokens") {
                None | Some(In::Null) => None,
                Some(_) => Some(doc::need_arr(v, "tokens")?.iter().map(TokenRow::of).collect::<R<Vec<_>>>()?),
            },
            refresh_every: match v.get("refreshEvery") {
                None => None,
                Some(_) => Some(doc::need_u64(v, "refreshEvery")?),
            },
            past_cases: match v.get("pastCases") {
                None => false,
                Some(_) => need_bool(v, "pastCases")?,
            },
            first_seats: match v.get("firstSeats") {
                None => Vec::new(),
                Some(_) => doc::need_arr(v, "firstSeats")?.iter().map(|x| Ok((doc::need_str(x, "id")?, doc::need_str(x, "seat")?))).collect::<R<Vec<_>>>()?,
            },
            notify_all: match v.get("notifyAll") {
                None => false,
                Some(_) => need_bool(v, "notifyAll")?,
            },
            others_off: match v.get("notifyOthers") {
                None => false,
                Some(_) => !need_bool(v, "notifyOthers")?,
            },
            post: match v.get("casePost") {
                None => None,
                Some(p) => {
                    let list = |k: &str| -> R<Vec<String>> { doc::need_arr(p, k)?.iter().map(|u| u.as_str().map(str::to_string).ok_or_else(|| crate::fault::Fault::Form(format!("casePost.{k} 里要是文本")))).collect() };
                    Some(PostSet { on: need_bool(p, "on")?, inbox: list("inbox")?, files: list("files")? })
                }
            },
            extra: unknown_members(v, &GLOBAL_MEMBERS),
        })
    }
}

pub(crate) fn need_bool(v: &In, key: &str) -> R<bool> {
    match v.get(key) {
        Some(In::Bool(b)) => Ok(*b),
        Some(other) => {
            Err(crate::fault::Fault::Form(format!("{key} 要是真假,档上是 {other:?}")))
        }
        None => Err(crate::fault::Fault::Form(format!("档上缺 {key}"))),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identity {
    pub payout: String,
    pub serving_fund: String,
    pub paying_fund: String,
    pub zikaron_dir: String,
    pub zikaron_link: Option<bool>,
    pub company_mode: Option<bool>,
    pub company: Vec<(u64, String)>,
    pub time_check: Option<bool>,
    pub company_past: Vec<(u64, String)>,
    pub former: Vec<String>,
    pub swept: Vec<String>,
    pub hand_on: Vec<HandOn>,
    pub rotation: Vec<Passed>,
    pub former_on: Vec<(u64, String)>,
    pub flows: Vec<Flow>,
    pub extra: Vec<(String, In)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Passed {
    pub from: String,
    pub chain: u64,
    pub done: bool,
    pub step: String,
    pub why: String,
}

impl Passed {
    fn out(&self) -> Out {
        Out::O(vec![("chain", Out::N(self.chain)), ("done", Out::B(self.done)), ("from", Out::S(self.from.clone())), ("step", Out::S(self.step.clone())), ("why", Out::S(self.why.clone()))])
    }

    fn open(x: &In) -> R<Passed> {
        let bad = |why: String| crate::fault::Fault::Form(format!("rotation 的一项{why}"));
        let chain = match x.get("chain") {
            Some(In::Int(n)) if *n > 0 => *n as u64,
            other => return Err(bad(format!("的 chain 要是正整数,档上是 {other:?}"))),
        };
        let done = match x.get("done") {
            Some(In::Bool(b)) => *b,
            other => return Err(bad(format!("的 done 要是真假,档上是 {other:?}"))),
        };
        let text = |k: &str| -> R<String> {
            match x.get(k) {
                Some(In::Str(v)) => Ok(v.clone()),
                None => Ok(String::new()),
                other => Err(bad(format!("的 {k} 要是字符串,档上是 {other:?}"))),
            }
        };
        Ok(Passed { from: text("from")?, chain, done, step: text("step")?, why: text("why")? })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandOn {
    pub chain: u64,
    pub from: String,
    pub kind: String,
    pub id: String,
    pub digest: String,
    pub logic: String,
    pub how: String,
    pub landed: bool,
}

pub mod hand_on {
    pub const CONTRACT: &str = "contract";
    pub const OFFER: &str = "offer";
    pub const TERMS: &str = "terms";
    pub const REGISTER: &str = "register";
    pub const EXPIRE: &str = "expire";
    pub const REVOKE: &str = "revoke";
    pub const RESIGN: &str = "resign";
}

impl HandOn {
    fn out(&self) -> Out {
        let mut m = vec![
            ("chain", Out::N(self.chain)),
            ("digest", Out::S(self.digest.clone())),
            ("from", Out::S(self.from.clone())),
            ("how", Out::S(self.how.clone())),
            ("id", Out::S(self.id.clone())),
            ("kind", Out::S(self.kind.clone())),
            ("landed", Out::B(self.landed)),
        ];
        if !self.logic.is_empty() {
            m.push(("logic", Out::S(self.logic.clone())));
        }
        Out::O(m)
    }

    fn open(x: &In) -> R<HandOn> {
        let bad = |why: String| crate::fault::Fault::Form(format!("handOn 的一项{why}"));
        let In::Obj(m) = x else { return Err(bad(format!("要是对象,档上是 {x:?}"))) };
        let get = |k: &str| m.iter().find(|(n, _)| n == k).map(|(_, v)| v);
        let text = |k: &str, need: bool| -> R<String> {
            match get(k) {
                Some(In::Str(s)) => Ok(s.clone()),
                None if !need => Ok(String::new()),
                other => Err(bad(format!("的 {k} 要是字符串,档上是 {other:?}"))),
            }
        };
        let chain = match get("chain") {
            Some(In::Int(n)) if *n > 0 => *n as u64,
            other => return Err(bad(format!("的 chain 要是正整数,档上是 {other:?}"))),
        };
        let landed = match get("landed") {
            Some(In::Bool(b)) => *b,
            other => return Err(bad(format!("的 landed 要是真假,档上是 {other:?}"))),
        };
        let h = HandOn { chain, from: text("from", true)?, kind: text("kind", true)?, id: text("id", true)?, digest: text("digest", true)?, logic: text("logic", false)?, how: text("how", true)?, landed };
        if ![hand_on::CONTRACT, hand_on::OFFER, hand_on::TERMS].contains(&h.kind.as_str()) || ![hand_on::REGISTER, hand_on::EXPIRE, hand_on::REVOKE, hand_on::RESIGN].contains(&h.how.as_str()) {
            return Err(bad(format!("的 kind 或 how 不认得:{} {}", h.kind, h.how)));
        }
        Ok(h)
    }
}

pub use miknah_literals::ethbridge::FlowStep;

pub type Flow = miknah_literals::ethbridge::Flow<In>;

const FLOW_MEMBERS: [&str; 13] = ["amount", "began", "coin", "from", "handed", "hands", "id", "keep", "key", "kind", "nextAt", "steps", "to"];

fn int(n: u64) -> In {
    In::Int(i64::try_from(n).unwrap_or(i64::MAX))
}

pub trait FlowClaim {
    fn proof_kept(&self) -> bool;
    fn claim_unsent(&self) -> bool;
    fn claim_due(&self) -> bool;
}

impl FlowClaim for Flow {
    fn proof_kept(&self) -> bool {
        use miknah_literals::constants as k7;
        self.kind == k7::FLOW_CCTP && self.kept(k7::FLOW_KEEP_MESSAGE).is_some_and(|x| !x.is_empty()) && self.kept(k7::FLOW_KEEP_ATTESTATION).is_some_and(|x| !x.is_empty())
    }

    fn claim_unsent(&self) -> bool {
        use miknah_literals::constants as k7;
        self.steps.iter().find(|s| s.step == k7::FLOW_STEP_CLAIM).is_none_or(|s| s.tx.is_empty() || s.state == k7::FLOW_STEP_FAILED)
    }

    fn claim_due(&self) -> bool {
        self.proof_kept() && self.claim_unsent()
    }

}

struct FlowDoc;

impl FlowDoc {
    fn to_in(f: &Flow) -> In {
        let s = |v: &str| In::Str(v.to_string());
        let steps = f.steps.iter().map(|x| In::Obj(vec![("chain".into(), int(x.chain)), ("state".into(), s(&x.state)), ("step".into(), s(&x.step)), ("tx".into(), s(&x.tx))])).collect();
        let mut m: Vec<(String, In)> = vec![
            ("amount".into(), s(&f.amount)),
            ("began".into(), int(f.began)),
            ("coin".into(), s(&f.coin)),
            ("from".into(), int(f.from)),
            ("handed".into(), In::Bool(f.handed)),
            ("hands".into(), In::Bool(f.hands)),
            ("id".into(), s(&f.id)),
            ("keep".into(), In::Obj(f.keep.iter().map(|(k, v)| (k.clone(), s(v))).collect())),
            ("key".into(), s(&f.key)),
            ("kind".into(), s(&f.kind)),
            ("steps".into(), In::Arr(steps)),
            ("to".into(), int(f.to)),
        ];
        if let Some(t) = f.next_at {
            m.push(("nextAt".into(), int(t)));
        }
        for (k, v) in &f.extra {
            if !m.iter().any(|(n, _)| n == k) {
                m.push((k.clone(), v.clone()));
            }
        }
        In::Obj(m)
    }

    fn open(x: &In) -> R<Flow> {
        let bad = |why: String| crate::fault::Fault::Form(format!("flows 的一项{why}"));
        let In::Obj(m) = x else { return Err(bad(format!("要是对象,档上是 {x:?}"))) };
        let get = |k: &str| m.iter().find(|(n, _)| n == k).map(|(_, v)| v);
        let text = |v: Option<&In>, k: &str| -> R<String> {
            match v {
                Some(In::Str(s)) => Ok(s.clone()),
                None => Ok(String::new()),
                other => Err(bad(format!("的 {k} 要是字符串,档上是 {other:?}"))),
            }
        };
        let num = |v: Option<&In>, k: &str| -> R<u64> {
            match v {
                Some(In::Int(n)) if *n >= 0 => Ok(*n as u64),
                None => Ok(0),
                other => Err(bad(format!("的 {k} 要是非负整数,档上是 {other:?}"))),
            }
        };
        let flag = |k: &str| -> R<bool> {
            match get(k) {
                Some(In::Bool(b)) => Ok(*b),
                None => Ok(false),
                other => Err(bad(format!("的 {k} 要是真假,档上是 {other:?}"))),
            }
        };
        let id = text(get("id"), "id")?;
        if id.trim().is_empty() {
            return Err(bad("缺 id".to_string()));
        }
        let steps = match get("steps") {
            None => Vec::new(),
            Some(In::Arr(a)) => a.iter().map(|y| Ok(FlowStep { step: text(y.get("step"), "steps.step")?, chain: num(y.get("chain"), "steps.chain")?, state: text(y.get("state"), "steps.state")?, tx: text(y.get("tx"), "steps.tx")? })).collect::<R<Vec<_>>>()?,
            Some(other) => return Err(bad(format!("的 steps 要是数组,档上是 {other:?}"))),
        };
        let keep = match get("keep") {
            None => Vec::new(),
            Some(In::Obj(kv)) => kv.iter().map(|(k, v)| Ok((k.clone(), text(Some(v), k)?))).collect::<R<Vec<_>>>()?,
            Some(other) => return Err(bad(format!("的 keep 要是对象,档上是 {other:?}"))),
        };
        Ok(Flow {
            id,
            kind: text(get("kind"), "kind")?,
            from: num(get("from"), "from")?,
            to: num(get("to"), "to")?,
            coin: text(get("coin"), "coin")?,
            amount: text(get("amount"), "amount")?,
            key: text(get("key"), "key")?,
            steps,
            keep,
            next_at: match get("nextAt") {
                None => None,
                v => Some(num(v, "nextAt")?),
            },
            hands: flag("hands")?,
            began: num(get("began"), "began")?,
            handed: flag("handed")?,
            extra: unknown_members(x, &FLOW_MEMBERS),
        })
    }
}

impl Identity {
    pub fn live_flows(&self) -> impl Iterator<Item = &Flow> {
        self.flows.iter().filter(|f| !f.handed)
    }

    pub fn zikaron_on(&self) -> bool {
        self.zikaron_link.unwrap_or(miknah_literals::constants::ZIKARON_LINK_DEFAULT_ON)
    }

    pub fn company_on(&self) -> bool {
        self.company_mode.unwrap_or(miknah_literals::constants::COMPANY_MODE_DEFAULT_ON)
    }

    pub fn time_check_on(&self) -> bool {
        self.time_check.unwrap_or(miknah_literals::constants::TIME_CHECK_DEFAULT_ON)
    }

    pub fn company_at(&self, chain: u64) -> Option<&str> {
        self.company.iter().find(|(c, _)| *c == chain).map(|(_, a)| a.as_str())
    }

    pub fn party(&self, me: &str, chain: u64) -> String {
        self.company_at(chain).filter(|_| self.company_on()).unwrap_or(me).to_ascii_lowercase()
    }

    pub fn move_company(&mut self, chain: u64, to: &str) {
        let to = to.to_ascii_lowercase();
        if let Some(at) = self.company.iter().position(|(c, _)| *c == chain) {
            let old = self.company.remove(at);
            if old.1 != to && !self.company_past.contains(&old) {
                self.company_past.push(old);
            }
        }
        if !to.is_empty() {
            self.company.push((chain, to));
        }
    }

    pub fn seen(&self, me: &str, chain: u64) -> Vec<String> {
        let me = me.to_ascii_lowercase();
        let mut out = vec![me.clone()];
        let past = self.company_past.iter().filter(|(c, _)| *c == chain).map(|(_, a)| a.to_ascii_lowercase());
        let more = std::iter::once(self.party(&me, chain)).chain(past).chain(self.former.iter().map(|c| c.to_ascii_lowercase()));
        for k in more {
            if !k.is_empty() && !out.contains(&k) {
                out.push(k);
            }
        }
        out
    }

    pub fn take_over(&mut self, old_key: &str, old: &Identity) {
        self.former = former_after(old_key, old, &self.former);
        for (mine, held) in [(&mut self.payout, &old.payout), (&mut self.serving_fund, &old.serving_fund), (&mut self.paying_fund, &old.paying_fund)] {
            if mine.is_empty() {
                *mine = held.clone();
            }
        }
        if self.zikaron_dir.is_empty() {
            self.zikaron_dir = old.zikaron_dir.clone();
        }
        self.zikaron_link = self.zikaron_link.or(old.zikaron_link);
        self.time_check = self.time_check.or(old.time_check);
        self.company_mode = self.company_mode.or(old.company_mode);
        for (chain, a) in &old.company {
            if self.company_at(*chain).is_none() {
                self.company.push((*chain, a.to_ascii_lowercase()));
            }
        }
        for (chain, a) in &old.company_past {
            let row = (*chain, a.to_ascii_lowercase());
            if !self.company_past.contains(&row) && self.company_at(*chain) != Some(row.1.as_str()) {
                self.company_past.push(row);
            }
        }
        for (k, v) in &old.extra {
            if !self.extra.iter().any(|(n, _)| n == k) {
                self.extra.push((k.clone(), v.clone()));
            }
        }
        for x in &old.former_on {
            if !self.former_on.contains(x) {
                self.former_on.push(x.clone());
            }
        }
        for f in old.live_flows() {
            if !self.flows.iter().any(|m| m.id == f.id) {
                self.flows.push(f.clone());
            }
        }
    }

    pub fn hand_flows_on(&mut self) {
        for f in &mut self.flows {
            f.handed = true;
        }
    }
}

fn keys_before(old_key: &str, old: &Identity) -> Vec<String> {
    old.former.iter().map(|k| k.to_ascii_lowercase()).chain(std::iter::once(old_key.to_ascii_lowercase())).collect()
}

fn former_after(old_key: &str, old: &Identity, mine: &[String]) -> Vec<String> {
    let mut former: Vec<String> = Vec::new();
    for k in keys_before(old_key, old).into_iter().chain(mine.iter().map(|k| k.to_ascii_lowercase())) {
        if !k.is_empty() && !former.contains(&k) {
            former.push(k);
        }
    }
    former
}


fn companies(v: &[(u64, String)]) -> Out {
    Out::A(v.iter().map(|(c, a)| Out::O(vec![("address", Out::S(a.clone())), ("chainId", Out::N(*c))])).collect())
}

fn need_companies(v: &In, key: &str) -> R<Vec<(u64, String)>> {
    let Some(_) = v.get(key) else { return Ok(Vec::new()) };
    doc::need_arr(v, key)?
        .iter()
        .map(|x| {
            let a = doc::need_str(x, "address")?;
            seam::need_address(&a)?;
            Ok((doc::need_u64(x, "chainId")?, a))
        })
        .collect()
}

fn opt_str(v: &In, key: &str) -> R<String> {
    match v.get(key) {
        None => Ok(String::new()),
        Some(_) => doc::need_str(v, key),
    }
}

fn strs(v: &[String]) -> Out {
    Out::A(v.iter().map(|s| Out::S(s.clone())).collect())
}

fn need_strs(v: &In, key: &str) -> R<Vec<String>> {
    let mut out = Vec::new();
    for x in doc::need_arr(v, key)? {
        match x {
            In::Str(s) => out.push(s.clone()),
            other => {
                return Err(crate::fault::Fault::Form(format!(
                    "{key} 的每一项要是字符串,档上有 {other:?}"
                )));
            }
        }
    }
    Ok(out)
}

impl Identity {
    pub fn seal(&self) -> Vec<u8> {
        let mut members = vec![("payout", Out::S(self.payout.clone()))];
        for (k, v) in [("servingFund", &self.serving_fund), ("payingFund", &self.paying_fund)] {
            if !v.is_empty() {
                members.push((k, Out::S(v.clone())));
            }
        }
        if !self.zikaron_dir.is_empty() {
            members.push(("zikaronDir", Out::S(self.zikaron_dir.clone())));
        }
        if let Some(z) = self.zikaron_link {
            members.push(("zikaronLink", Out::B(z)));
        }
        if let Some(m) = self.company_mode {
            members.push(("companyMode", Out::B(m)));
        }
        if !self.company.is_empty() {
            members.push(("company", companies(&self.company)));
        }
        if let Some(t) = self.time_check {
            members.push(("timeCheck", Out::B(t)));
        }
        if !self.company_past.is_empty() {
            members.push(("companyPast", companies(&self.company_past)));
        }
        if !self.former.is_empty() {
            members.push(("former", strs(&self.former)));
        }
        if !self.swept.is_empty() {
            members.push(("swept", strs(&self.swept)));
        }
        if !self.hand_on.is_empty() {
            members.push(("handOn", Out::A(self.hand_on.iter().map(HandOn::out).collect())));
        }
        if !self.rotation.is_empty() {
            members.push(("rotation", Out::A(self.rotation.iter().map(Passed::out).collect())));
        }
        if !self.former_on.is_empty() {
            members.push(("formerOn", Out::A(self.former_on.iter().map(|(c, k)| Out::O(vec![("chain", Out::N(*c)), ("key", Out::S(k.clone()))])).collect())));
        }
        let mut extra = self.extra.clone();
        if !self.flows.is_empty() {
            extra.push(("flows".to_string(), In::Arr(self.flows.iter().map(FlowDoc::to_in).collect())));
        }
        with_extra(doc::seal(seam::V_IDENTITY_SETTINGS, members), &extra)
    }

    pub fn open(bytes: &[u8]) -> R<Identity> {
        let v = doc::open(seam::V_IDENTITY_SETTINGS, bytes)?;
        Ok(Identity {
            payout: doc::need_str(&v, "payout")?,
            serving_fund: opt_str(&v, "servingFund")?,
            paying_fund: opt_str(&v, "payingFund")?,
            zikaron_dir: match v.get("zikaronDir") {
                None => String::new(),
                Some(In::Str(s)) => s.clone(),
                Some(other) => {
                    return Err(crate::fault::Fault::Form(format!("zikaronDir 要是字符串,档上是 {other:?}")));
                }
            },
            zikaron_link: match v.get("zikaronLink") {
                None => None,
                Some(In::Bool(b)) => Some(*b),
                Some(other) => {
                    return Err(crate::fault::Fault::Form(format!("zikaronLink 要是真假,档上是 {other:?}")));
                }
            },
            company_mode: opt_bool(&v, "companyMode")?,
            company: need_companies(&v, "company")?,
            time_check: opt_bool(&v, "timeCheck")?,
            company_past: need_companies(&v, "companyPast")?,
            former: match v.get("former") {
                None => Vec::new(),
                Some(_) => need_strs(&v, "former")?,
            },
            swept: match v.get("swept") {
                None => Vec::new(),
                Some(_) => need_strs(&v, "swept")?,
            },
            hand_on: match v.get("handOn") {
                None => Vec::new(),
                Some(_) => doc::need_arr(&v, "handOn")?.iter().map(HandOn::open).collect::<R<Vec<_>>>()?,
            },
            rotation: match v.get("rotation") {
                None => Vec::new(),
                Some(_) => doc::need_arr(&v, "rotation")?.iter().map(Passed::open).collect::<R<Vec<_>>>()?,
            },
            former_on: match v.get("formerOn") {
                None => Vec::new(),
                Some(_) => doc::need_arr(&v, "formerOn")?.iter().map(|x| Ok((doc::need_u64(x, "chain")?, doc::need_str(x, "key")?))).collect::<R<Vec<_>>>()?,
            },
            flows: match v.get("flows") {
                None => Vec::new(),
                Some(_) => doc::need_arr(&v, "flows")?.iter().map(FlowDoc::open).collect::<R<Vec<_>>>()?,
            },
            extra: unknown_members(&v, &IDENTITY_MEMBERS),
        })
    }
}

fn opt_bool(v: &In, key: &str) -> R<Option<bool>> {
    match v.get(key) {
        None => Ok(None),
        Some(In::Bool(b)) => Ok(Some(*b)),
        Some(other) => Err(crate::fault::Fault::Form(format!("{key} 要是真假,档上是 {other:?}"))),
    }
}

#[cfg(test)]
mod zikaron_link_tests {
    use super::*;

    #[test]
    fn the_company_keys_are_written_only_once_touched_and_read_back() {
        let plain = Identity::default();
        let b = plain.seal();
        let t = String::from_utf8(b.clone()).unwrap();
        assert!(!t.contains("companyMode") && !t.contains("timeCheck") && !t.contains("\"company\""));
        assert!(!plain.company_on() && plain.time_check_on());
        let set = Identity { company_mode: Some(true), company: vec![(10, "0x".to_string() + &"ab".repeat(20))], time_check: Some(false), ..Identity::default() };
        let back = Identity::open(&set.seal()).unwrap();
        assert_eq!(back, set);
        assert!(back.company_on() && !back.time_check_on());
    }

    #[test]
    fn a_record_moved_twice_reads_every_key_and_keeps_its_company() {
        let k = |b: &str| "0x".to_string() + &b.repeat(20);
        let (a, b, c, co, co0) = (k("aa"), k("bb"), k("cc"), k("c0"), k("c9"));
        let mut tb = Identity::default();
        tb.take_over(&a, &Identity { payout: k("01"), serving_fund: k("f1"), paying_fund: k("f2"), company_mode: Some(true), company: vec![(10, co.clone())], company_past: vec![(10, co0.clone())], ..Identity::default() });
        assert_eq!(tb.former, vec![a.clone()]);
        let mut tc = Identity { payout: k("02"), ..Identity::default() };
        tc.take_over(&b.to_ascii_uppercase().replace("0X", "0x"), &tb);
        assert_eq!(tc.former, vec![a.clone(), b.clone()], "root first, then each key in the order it acceded");
        assert_eq!(tc.payout, k("02"), "a member of its own stays");
        assert_eq!((tc.serving_fund.clone(), tc.paying_fund.clone()), (k("f1"), k("f2")), "victim: a party whose outside vaults are forgotten when its key changes");
        assert!(tc.company_on() && tc.company_at(10) == Some(co.as_str()) && tc.company_past == vec![(10, co0.clone())]);
        assert_eq!(tc.seen(&c, 10), vec![c.clone(), co, co0, a.clone(), b.clone()]);
        assert_eq!(tc.seen(&c, 1), vec![c.clone(), a, b], "a company on one chain is no party on another");
        let back = Identity::open(&tc.seal()).unwrap();
        assert_eq!(back, tc);
    }

    #[test]
    fn a_rotation_pass_and_what_a_former_key_holds_on_a_chain_added_later_read_back() {
        let k = |b: &str| "0x".to_string() + &b.repeat(20);
        let t = Identity {
            rotation: vec![Passed { from: k("aa"), chain: 1, done: true, ..Passed::default() }, Passed { from: k("aa"), chain: 10, done: false, step: "accede".into(), why: "E_V_STATE:付不起费".into() }],
            former_on: vec![(560048, k("aa"))],
            ..Identity::default()
        };
        let bytes = t.seal();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text.contains("\"rotation\"") && text.contains("\"formerOn\""), "{text}");
        assert_eq!(Identity::open(&bytes).unwrap(), t);
        assert!(!String::from_utf8(Identity::default().seal()).unwrap().contains("rotation"), "written only once a rotation ran");
    }

    #[test]
    fn a_flow_reads_back_whole_and_keeps_what_another_writer_put_in_it() {
        let written = r#"{"flows":[{"amount":"50000000000000000","began":7,"coin":"native","from":1,"handed":false,"hands":false,"id":"f-1","keep":{"l2Tx":"0xab","note":"其他"},"key":"0x00000000000000000000000000000000000000a1","kind":"eth-deposit","later":{"deep":[1,null]},"nextAt":9,"steps":[{"chain":1,"state":"sent","step":"deposit","tx":"0xcd"}],"to":10}],"payout":"","v":"miknah.store.identity-settings/2"}"#;
        let t = Identity::open(written.as_bytes()).expect("a flow another writer wrote reads");
        assert_eq!(t.flows.len(), 1);
        assert_eq!(t.flows[0].kept("note"), Some("其他"));
        assert_eq!(String::from_utf8(t.seal()).unwrap(), written, "victim: someone whose in-flight move loses the member a newer build put in it the first time this build writes the file");
        assert!(!String::from_utf8(Identity::default().seal()).unwrap().contains("flows"), "no flows, no member");
        let bare = r#"{"flows":[{"id":"f-2"}],"payout":"","v":"miknah.store.identity-settings/2"}"#;
        assert_eq!(Identity::open(bare.as_bytes()).expect("a flow missing our own members reads").flows[0].id, "f-2");
        assert!(Identity::open(br#"{"flows":[{"kind":"x"}],"payout":"","v":"miknah.store.identity-settings/2"}"#).is_err(), "a flow without an id is refused by name");
    }

    #[test]
    fn a_flow_goes_with_the_rotation_once_and_the_old_copy_is_marked_handed() {
        let f = |id: &str| Flow { id: id.into(), kind: "eth-deposit".into(), from: 1, to: 10, ..Flow::default() };
        let mut old = Identity { flows: vec![f("a"), f("b")], ..Identity::default() };
        let mut next = Identity { flows: vec![f("b")], ..Identity::default() };
        next.take_over("0xold", &old);
        assert_eq!(next.flows.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["b", "a"], "victim: a person who rotates mid-move and loses the move, or sees it twice");
        old.hand_flows_on();
        assert_eq!(old.live_flows().count(), 0, "the old home no longer shows the move as in flight");
        let mut again = Identity::default();
        again.take_over("0xold", &old);
        assert!(again.flows.is_empty(), "a handed copy is not taken over a second time");
    }

    #[test]
    fn what_a_former_key_holds_on_an_added_chain_goes_with_the_next_rotation() {
        let k = |b: &str| "0x".to_string() + &b.repeat(20);
        let first = Identity { former: vec![k("aa")], former_on: vec![(10, k("aa"))], ..Identity::default() };
        let mut next = Identity::default();
        next.take_over(&k("bb"), &first);
        assert_eq!(next.former_on, vec![(10, k("aa"))], "victim: a person who rotated again is still told the first former key holds something on the chain added between");
        next.take_over(&k("bb"), &first);
        assert_eq!(next.former_on.len(), 1, "taken over twice, listed once");
    }

    #[test]
    fn moving_the_company_keeps_the_old_one_and_the_scan_sees_both() {
        let me = "0x".to_string() + &"11".repeat(20);
        let (a, b) = ("0x".to_string() + &"aa".repeat(20), "0x".to_string() + &"bb".repeat(20));
        let mut t = Identity { company_mode: Some(true), ..Identity::default() };
        t.move_company(10, &a);
        assert!(t.company_past.is_empty() && !String::from_utf8(t.seal()).unwrap().contains("companyPast"));
        assert_eq!(t.seen(&me, 10), vec![me.clone(), a.clone()]);
        t.move_company(10, &a.to_ascii_uppercase().replace("0X", "0x"));
        assert!(t.company_past.is_empty());
        t.move_company(10, &b);
        assert_eq!(t.company_past, vec![(10, a.clone())]);
        assert_eq!(t.seen(&me, 10), vec![me.clone(), b.clone(), a.clone()]);
        t.move_company(1, &a);
        assert_eq!((t.party(&me, 1), t.party(&me, 10), t.party(&me, 8453)), (a.clone(), b.clone(), me.clone()), "victim: a company with a wallet on one chain whose papers on another are written in its name");
        let back = Identity::open(&t.seal()).unwrap();
        assert_eq!(back, t);
        t.move_company(10, &a);
        assert_eq!(t.company_past, vec![(10, a.clone()), (10, b.clone())]);
        assert_eq!(t.seen(&me, 10), vec![me, a, b]);
    }

    #[test]
    fn the_link_key_is_written_only_once_touched_and_reads_back() {
        let plain = Identity::default();
        let bytes = plain.seal();
        assert!(!String::from_utf8_lossy(&bytes).contains("zikaronLink"));
        assert_eq!(Identity::open(&bytes).unwrap().zikaron_on(), miknah_literals::constants::ZIKARON_LINK_DEFAULT_ON);
        let off = Identity { zikaron_link: Some(false), ..Identity::default() };
        let back = Identity::open(&off.seal()).unwrap();
        assert_eq!(back.zikaron_link, Some(false));
        assert!(!back.zikaron_on());
    }
}

#[cfg(test)]
mod generation_tests {
    use super::*;

    const OLD: &str = r#"{"activePaying":"","activeServing":"0x00000000000000000000000000000000000000a1","contractVersion":"0x0000000000000000000000000000000000000000","displayCurrency":"USD","language":"zh","lastWriter":"old","payingReady":false,"servingReady":true,"v":"miknah.store.settings/1"}"#;

    #[test]
    fn a_version_1_file_read_directly_is_refused_whole() {
        assert!(matches!(Global::open(OLD.as_bytes()), Err(crate::fault::Fault::Version { .. })));
        let two = OLD.replace("settings/1", "settings/2");
        assert!(matches!(Global::open(two.as_bytes()), Err(crate::fault::Fault::Version { .. })), "the second version, whose members went to the machine settings, too");
    }

    #[test]
    fn a_new_home_is_born_without_the_dropped_column() {
        let text = String::from_utf8(Global::default().seal()).unwrap();
        assert!(!text.contains("Currency") && !text.contains("language") && text.contains(r#""v":"miknah.store.settings/3""#), "{text}");
    }

    #[test]
    fn members_this_version_does_not_know_are_written_back() {
        let newer = r#"{"contractVersion":"x","future":{"a":[1,-2,null]},"lastWriter":"w","payingReady":false,"servingReady":false,"v":"miknah.store.settings/3"}"#;
        let mut g = Global::open(newer.as_bytes()).unwrap();
        assert_eq!(g.extra.len(), 2);
        g.last_writer = "v".into();
        let back = String::from_utf8(g.seal()).unwrap();
        assert_eq!(back, newer.replace(r#""lastWriter":"w""#, r#""lastWriter":"v""#), "the unknown member back as it came, canonical");
        let id = r#"{"later":"kept","payout":"","v":"miknah.store.identity-settings/2"}"#;
        let t = Identity::open(id.as_bytes()).unwrap();
        assert_eq!(String::from_utf8(t.seal()).unwrap(), id);
        let born = String::from_utf8(Identity::default().seal()).unwrap();
        assert_eq!(born, r#"{"payout":"","v":"miknah.store.identity-settings/2"}"#);
    }
}


#[cfg(test)]
mod notify_tests {
    #[test]
    fn the_notification_kind_is_kept_and_an_old_file_reads_as_only_what_needs_me() {
        let quiet = super::Global { others_off: true, ..Default::default() };
        assert!(super::Global::open(&quiet.seal()).expect("reads").others_off, "victim: a person who turned other identities' notifications off and gets them back");
        assert!(!String::from_utf8(super::Global::default().seal()).expect("text").contains("notifyOthers"), "a home that never touched the switch keeps its file unchanged");
        let g = super::Global { notify_all: true, ..Default::default() };
        assert!(super::Global::open(&g.seal()).expect("reads").notify_all, "victim: a paying party who asked for all activity and gets only the two that need them");
        let plain = super::Global::default().seal();
        assert!(!String::from_utf8_lossy(&plain).contains("notifyAll"));
        assert!(!super::Global::open(&plain).expect("reads").notify_all);
    }
}
