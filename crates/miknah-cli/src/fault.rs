use miknah_literals::json::Out;
use miknah_standard::fault::Words;
use miknah_standard::gate::Gate;

pub type Rows = Vec<(&'static str, Out)>;

#[derive(Clone, Debug)]
pub enum Fault {
    Io(String),
    Missing(String),
    Exists(String),
    State(String),
    Arg(String),
    Named { name: &'static str, why: String },
    Precheck { gate: &'static str, why: Words, contract: Option<&'static str> },
    Down { layer: &'static str, token: String, why: String, index: Option<u64> },
    Reverted { tx: String },
    Unconfirmed { tx: String, why: String },
    Refused { tx: String, why: String },
    NotYet { tx: String, waited: u64 },
    Void { tx: String, nonce: u64 },
    With { stop: Box<Fault>, more: Rows },
}

pub type R<T> = Result<T, Fault>;

pub const E_STANDARD_ABSENT: &str = "E_STANDARD_ABSENT";
pub const E_VIEW_REFUSED: &str = "E_VIEW_REFUSED";

pub const GASLESS: &str = "wallet-swap --gasless true";

pub const SEND_REFUSED: &str = "E_SEND_REFUSED";

impl Fault {
    pub fn down(layer: &'static str, token: impl Into<String>, why: impl Into<String>) -> Fault {
        Fault::Down { layer, token: token.into(), why: why.into(), index: None }
    }

    pub fn named(name: &'static str, why: impl Into<String>) -> Fault {
        Fault::Named { name, why: why.into() }
    }

    pub fn with(self, more: Rows) -> Fault {
        Fault::With { stop: Box::new(self), more }
    }

    pub fn in_coins(self, c: &crate::home::Ctx) -> Fault {
        match self {
            Fault::Precheck { gate, why, contract } => {
                let one = |x: &miknah_standard::fault::Sum| crate::book::raw_said(c, x.chain, &x.token, &x.raw);
                Fault::Precheck { gate, why: why.said(&one).into(), contract }
            }
            Fault::With { stop, more } => Fault::With { stop: Box::new(stop.in_coins(c)), more },
            other => other,
        }
    }

    pub fn of_a_read(self) -> Fault {
        match self {
            Fault::Precheck { gate, why, .. } if ![Gate::Company, Gate::Holder, Gate::Time].map(Gate::word).contains(&gate) => {
                let why = why.plain();
                let absent = why.starts_with(miknah_standard::fault::STANDARD_ABSENT);
                Fault::down("A1", if absent { E_STANDARD_ABSENT } else { E_VIEW_REFUSED }, why)
            }
            Fault::With { stop, more } => Fault::With { stop: Box::new(stop.of_a_read()), more },
            other => other,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Fault::Io(_) => "E_V_IO",
            Fault::Missing(_) => "E_V_MISSING",
            Fault::Exists(_) => "E_V_EXISTS",
            Fault::State(_) => "E_V_STATE",
            Fault::Arg(_) => "E_V_ARG",
            Fault::Named { name, .. } => name,
            Fault::Precheck { .. } => "E_V_PRECHECK",
            Fault::Down { .. } => "E_V_DOWN",
            Fault::Reverted { .. } => "E_V_REVERTED",
            Fault::Unconfirmed { .. } => "E_V_UNCONFIRMED",
            Fault::Refused { .. } => SEND_REFUSED,
            Fault::NotYet { .. } => "E_TX_NOT_YET",
            Fault::Void { .. } => "E_V_SENT_VOID",
            Fault::With { stop, .. } => stop.name(),
        }
    }

    pub fn token(&self) -> &str {
        match self {
            Fault::Down { token, .. } => token,
            Fault::With { stop, .. } => stop.token(),
            other => other.name(),
        }
    }

    pub fn detail(&self) -> String {
        match self {
            Fault::Io(s) | Fault::Missing(s) | Fault::Exists(s) | Fault::State(s) | Fault::Arg(s) => s.clone(),
            Fault::Precheck { why, .. } => why.plain(),
            Fault::Named { why, .. } | Fault::Down { why, .. } | Fault::Unconfirmed { why, .. } | Fault::Refused { why, .. } => why.clone(),
            Fault::Reverted { tx } => format!("{tx} 已上链,但链上没有执行"),
            Fault::NotYet { tx, waited } => format!("{tx} 已发出,等了 {waited} 秒还没有上链;再跑同一条命令会先核对它,还没有上链的接着等或加价顶替"),
            Fault::Void { tx, nonce } => format!("先前发的 {tx}(序号 {nonce})已不可能上链,这一次没有发送;已记为作废,再跑同一条命令即重新发送"),
            Fault::With { stop, .. } => stop.detail(),
        }
    }

    pub fn extra(&self) -> Rows {
        let s = |x: &str| Out::S(x.to_string());
        match self {
            Fault::Precheck { gate, contract, .. } => {
                let mut m = vec![("gate", s(gate))];
                m.extend(contract.map(|c| ("contractError", s(c))));
                m.extend((*gate == Gate::Fee.word()).then(|| ("next", s(GASLESS))));
                m
            }
            Fault::Down { layer, token, why, index } => {
                let mut m = vec![("downToken", s(token)), ("layer", s(layer))];
                m.extend(index.map(|i| ("index", Out::N(i))));
                if let Some(miknah_chain::fault::Contract::Named(n)) = miknah_chain::fault::contract_said(why) {
                    m.push(("contractError", s(n)));
                }
                m
            }
            Fault::Reverted { tx } | Fault::Unconfirmed { tx, .. } | Fault::Refused { tx, .. } => vec![("txHash", s(tx))],
            Fault::NotYet { tx, waited } => vec![("count", Out::N(*waited)), ("tx", s(tx))],
            Fault::Void { tx, nonce } => vec![("nonce", Out::N(*nonce)), ("txHash", s(tx))],
            Fault::With { stop, more } => {
                let mut m = stop.extra();
                for (k, v) in more {
                    if m.iter().all(|(x, _)| x != k) {
                        m.push((k, v.clone()));
                    }
                }
                m
            }
            _ => Vec::new(),
        }
    }
}

pub fn present<T, E: Into<Fault>>(r: Result<T, E>) -> R<Option<T>> {
    match r.map_err(Into::into) {
        Ok(v) => Ok(Some(v)),
        Err(e) if matches!(e.token(), "E_V_MISSING" | "E_STORE_MISSING") => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn store_down(name: &str, why: String) -> Fault {
    if name == miknah_store::fault::Fault::NoKey(String::new()).name() {
        return Fault::down("H2", "E_VAULT_LOCKED", why);
    }
    Fault::down("A5", name, why)
}

impl From<miknah_store::fault::Fault> for Fault {
    fn from(f: miknah_store::fault::Fault) -> Fault {
        store_down(f.name(), f.detail())
    }
}

impl From<miknah_vault::vfault::Fault> for Fault {
    fn from(e: miknah_vault::vfault::Fault) -> Fault {
        let down = Fault::down("H2", crate::said::headed(e.name()), e.detail());
        match e {
            miknah_vault::vfault::Fault::Rule(rule) => down.with(vec![("rule", Out::S(rule.to_string()))]),
            _ => down,
        }
    }
}

impl From<miknah_vault::fault::Fault> for Fault {
    fn from(e: miknah_vault::fault::Fault) -> Fault {
        miknah_vault::vfault::Fault::from(e).into()
    }
}

impl From<miknah_fundset::fault::Fault> for Fault {
    fn from(f: miknah_fundset::fault::Fault) -> Fault {
        match &f {
            miknah_fundset::fault::Fault::Store { name, detail } => store_down(name, detail.clone()),
            miknah_fundset::fault::Fault::Address(_) => Fault::down("H2", f.name(), f.detail()),
        }
    }
}

impl From<miknah_chain::Fault> for Fault {
    fn from(f: miknah_chain::Fault) -> Fault {
        Fault::down("A2", f.name(), f.detail())
    }
}

impl From<miknah_standard::fault::Fault> for Fault {
    fn from(f: miknah_standard::fault::Fault) -> Fault {
        if let Some(r) = f.refusal() {
            let gate = Gate::of(r.name).word();
            return Fault::Precheck { gate, why: f.words(), contract: r.by_contract().then_some(r.name) };
        }
        Fault::down("A1", f.name(), f.detail())
    }
}

impl From<miknah_scan::fault::Fault> for Fault {
    fn from(f: miknah_scan::fault::Fault) -> Fault {
        Fault::down("A3", f.name(), f.detail())
    }
}

impl From<miknah_zikaron::fault::Fault> for Fault {
    fn from(f: miknah_zikaron::fault::Fault) -> Fault {
        Fault::down("A4", f.name(), f.detail())
    }
}

fn of_law<T: Copy>(layer: &'static str, f: &miknah_terms::token::Fault<T>, name: impl Fn(T) -> &'static str) -> Fault {
    let inner = f.inner.as_ref().map_or(String::new(), |i| format!(",其中 {}", name(i.token)));
    let place = f.index.map_or(String::new(), |i| format!(",第 {} 项", i + 1));
    let token = name(f.token);
    Fault::Down { layer, token: token.to_string(), why: format!("文书没有通过核对:{token}{place}{inner}"), index: f.index.map(|i| i as u64) }
}

impl From<miknah_terms::token::Fault> for Fault {
    fn from(f: miknah_terms::token::Fault) -> Fault {
        of_law("K2", &f, |t| t.name())
    }
}

impl From<miknah_link::token::Fault> for Fault {
    fn from(f: miknah_link::token::Fault) -> Fault {
        of_law("K3", &f, |t| t.name())
    }
}

impl From<miknah_amend::token::Fault> for Fault {
    fn from(f: miknah_amend::token::Fault) -> Fault {
        of_law("K8", &f, |t| t.name())
    }
}

impl Fault {
    pub fn of_paper(r: miknah_file::refusal::Refusal, me: miknah_terms::derive::Party, by: miknah_terms::derive::Party) -> Fault {
        let words = r.theirs().map(|(k, w)| (k, if k == "file" { Out::S(w.text().to_string()) } else { Out::A(vec![Out::S(w.text().to_string())]) }));
        let stop = Fault::from(r);
        match words {
            Some(w) => stop.with(crate::theirs::said(me, by, vec![w])),
            None => stop,
        }
    }
}

impl From<miknah_file::refusal::Refusal> for Fault {
    fn from(r: miknah_file::refusal::Refusal) -> Fault {
        use miknah_file::refusal::Refusal as F;
        match &r {
            F::Link { fault, .. } => match Fault::from(fault.clone()) {
                Fault::Down { layer, token, index, .. } => Fault::Down { layer, token, why: r.detail(), index },
                other => other,
            },
            F::Amendment(f) => Fault::from(f.clone()),
            _ => Fault::Named { name: r.token(), why: r.detail() },
        }
    }
}
