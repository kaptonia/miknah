use miknah_literals::constants as k7;
use miknah_literals::json::{self, Out};
use miknah_literals::literals::DOC_CHELEK_PROPOSAL;
use miknah_terms::derive::keccak;
use miknah_terms::u256::U256;

use crate::abi::{self, Val};
use crate::fault::{Fault, R};
use crate::gate::Act;
use crate::order::{addr_of, address, hex_of, uint, Deal};
use crate::sol::{self, Fun};

pub const ABI: &str = "abi";
pub const EVIDENCE: &str = "evidence";
pub const PROPOSAL_NAME: &str = "proposal.json";
pub const WALLET_ABI_NAME: &str = "chelek-wallet.abi.json";
pub const COMPANY_ABI_NAME: &str = "chelek-company.abi.json";
pub const LOGIC_ABI_NAME: &str = "miknah-logic.abi.json";
pub const INSTANCE_ABI_NAME: &str = "miknah-instance.abi.json";
pub const BOOK_ABI_NAME: &str = "galeed-succession-book.abi.json";
pub const EVIDENCE_NAME: &str = "evidence.json";
pub const PAYLOAD_NAME: &str = "payload.json";
pub const RECEIPT_NAME: &str = "receipt.json";
pub const AMENDMENT_NAME: &str = "amendment.json";
pub const SETTLE_NAME: &str = "settle-offer.json";
pub const RELEASE_NAME: &str = "release-offer.json";

const SET_SUCCESSOR: Fun = Fun { name: "setSuccessor", sig: "setSuccessor(address)", returns: "" };
const WALLET_FUND: Fun = Fun { name: "fund", sig: "fund(address)", returns: "" };
const WALLET_ALLOW: Fun = Fun { name: "allow", sig: "allow(address,address,uint256)", returns: "" };
const WALLET_PAY: Fun = Fun { name: "pay", sig: "pay(address,address,uint256)", returns: "" };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub to: String,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Original {
    pub kind: String,
    pub name: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Doc {
    pub sha256: [u8; 32],
    pub kind: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub chain: u64,
    pub calls: Vec<Call>,
    pub documents: Vec<Doc>,
    pub tags: Vec<String>,
    pub note_md: String,
}

pub const E_FORM: &str = "E_PROPOSAL";

fn bad(why: impl std::fmt::Display) -> Fault {
    Fault::Form(format!("{E_FORM}:{why}"))
}

fn printable(s: &str, space: bool) -> bool {
    !s.is_empty() && s.bytes().all(|b| (0x21..=0x7e).contains(&b) || space && b == b' ')
}

impl Proposal {
    fn check(&self) -> R<()> {
        if self.chain > miknah_terms::form::INT_MAX || self.calls.is_empty() {
            return Err(bad("链号过大,或一条调用也没有"));
        }
        if self.calls.iter().any(|c| crate::order::is_zero(&c.to)) {
            return Err(bad("有一条调用的收件是零地址"));
        }
        for (i, d) in self.documents.iter().enumerate() {
            let twice = self.documents[..i].iter().any(|x| x.sha256 == d.sha256);
            if twice || d.sha256 == [0; 32] || !printable(&d.kind, false) || !printable(&d.name, true) {
                return Err(bad(format!("第 {} 份原件", i + 1)));
            }
        }
        if self.tags.iter().any(|t| !printable(t, true)) {
            return Err(bad("标签"));
        }
        Ok(())
    }

    pub fn bytes(&self) -> R<Vec<u8>> {
        self.check()?;
        let s = |x: &str| Out::S(x.to_string());
        let calls = self.calls.iter().map(|c| Out::O(vec![("data", Out::S(hex_of(&c.data))), ("to", Out::S(c.to.to_ascii_lowercase())), ("value", s("0"))]));
        let docs = self.documents.iter().map(|d| Out::O(vec![("kind", s(&d.kind)), ("name", s(&d.name)), ("sha256", Out::S(hex_of(&d.sha256)))]));
        Ok(json::write(&Out::O(vec![
            ("calls", Out::A(calls.collect())),
            ("chain", Out::N(self.chain)),
            ("documents", Out::A(docs.collect())),
            ("note_md", s(&self.note_md)),
            ("tags", Out::A(self.tags.iter().map(|t| s(t)).collect())),
            ("v", s(DOC_CHELEK_PROPOSAL)),
        ])))
    }

    pub fn digest(&self) -> R<[u8; 32]> {
        const CALL: &str = "Call(address to,uint256 value,bytes data)";
        const ISSUE: &str = "Issue(address holder,address payer,uint256 seats,uint256 amount)";
        let main = "Proposal(uint256 chain,uint256 window,Call[] calls,address token,uint256 share,Issue[] issue)";
        let word = |b: [u8; 32]| Val::B32(b);
        let of = |ty: &str, rest: &[Val]| keccak(&abi::encode(&[&[word(keccak(ty.as_bytes()))], rest].concat()));
        let mut calls = Vec::new();
        for c in &self.calls {
            calls.extend(of(CALL, &[address("收件", &c.to)?, Val::u64(0), word(keccak(&c.data))]));
        }
        Ok(of(&format!("{main}{CALL}{ISSUE}"), &[Val::u64(self.chain), Val::u64(0), word(keccak(&calls)), Val::Addr([0; 20]), Val::u64(0), word(keccak(&[]))]))
    }

    pub fn structural(&self) -> bool {
        const ALL: [&str; 8] = [
            "setSchedule(uint256,uint256,uint256[40])",
            "setSuccessor(address)",
            "appoint(address,string[])",
            "setRetention(address,uint16,uint256,uint32)",
            "affirm(uint256)",
            "transferSeats(address,uint256)",
            "bindWallet(address,address)",
            "allow(address,address,uint256)",
        ];
        self.calls.iter().any(|c| ALL.iter().any(|s| c.data.starts_with(&keccak(s.as_bytes())[..4])))
    }
}

pub struct Step {
    pub call: Call,
    pub abi: Original,
}

fn chelek(name: &str, bytes: &str) -> Original {
    Original { kind: ABI.into(), name: name.into(), bytes: bytes.as_bytes().to_vec() }
}

fn step(to: &str, f: &Fun, vals: &[Val], abi: Original) -> R<Step> {
    addr_of("收件", to)?;
    Ok(Step { call: Call { to: to.to_ascii_lowercase(), data: crate::call::view(f, vals)? }, abi })
}

fn wallet(to: &str, f: &Fun, vals: &[Val]) -> R<Step> {
    step(to, f, vals, chelek(WALLET_ABI_NAME, k7::CHELEK_ABI.wallet))
}

pub fn wallet_fund(at: &str) -> R<Step> {
    wallet(at, &WALLET_FUND, &[address("标准合约", k7::LOGIC)?])
}

pub fn wallet_allow(at: &str, token: &str, amount: &U256) -> R<Step> {
    wallet(at, &WALLET_ALLOW, &[address("币", token)?, address("标准合约", k7::LOGIC)?, uint(amount)])
}

pub fn wallet_pay(at: &str, token: &str, to: &str, amount: &U256) -> R<Step> {
    wallet(at, &WALLET_PAY, &[address("币", token)?, address("合同", to)?, uint(amount)])
}

pub fn declare(to: &str) -> R<Step> {
    step(k7::SUCCESSION_BOOK, &sol::SUCCESSION_DECLARE, &[address("新公司", to)?], abi_doc(&sol::BOOK_ACTS, BOOK_ABI_NAME)?)
}

pub fn accede(from: &str) -> R<Step> {
    step(k7::SUCCESSION_BOOK, &sol::SUCCESSION_ACCEDE, &[address("旧公司", from)?], abi_doc(&sol::BOOK_ACTS, BOOK_ABI_NAME)?)
}

pub fn set_successor(company: &str, to: &str) -> R<Step> {
    step(company, &SET_SUCCESSOR, &[address("新公司", to)?], chelek(COMPANY_ABI_NAME, k7::CHELEK_ABI.company_acts))
}

pub fn of_act(d: &Deal, act: &Act) -> R<Step> {
    let on_logic = matches!(act, Act::Consent { .. } | Act::AcceptFunding { .. });
    let abi = if on_logic { abi_doc(&sol::LOGIC_ACTS, LOGIC_ABI_NAME)? } else { abi_doc(&sol::INSTANCE_ACTS, INSTANCE_ABI_NAME)? };
    let to = act.to(d);
    addr_of("收件", &to)?;
    Ok(Step { call: Call { to: to.to_ascii_lowercase(), data: act.data(d)? }, abi })
}

fn abi_doc(funs: &[Fun], name: &str) -> R<Original> {
    let mut items = Vec::new();
    for f in funs {
        let inner = f.sig.strip_prefix(f.name).and_then(|r| r.strip_prefix('(')).and_then(|r| r.strip_suffix(')')).ok_or_else(|| Fault::Abi(f.sig.into()))?;
        items.push(Out::O(vec![
            ("inputs", Out::A(params(inner)?)),
            ("name", Out::S(f.name.into())),
            ("outputs", Out::A(Vec::new())),
            ("stateMutability", Out::S("nonpayable".into())),
            ("type", Out::S("function".into())),
        ]));
    }
    Ok(Original { kind: ABI.into(), name: name.to_string(), bytes: json::write(&Out::A(items)) })
}

fn params(list: &str) -> R<Vec<Out>> {
    let (mut out, mut depth, mut from) = (Vec::new(), 0i32, 0usize);
    for (i, c) in list.bytes().enumerate() {
        match c {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b',' if depth == 0 => {
                out.push(param(&list[from..i])?);
                from = i + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err(Fault::Abi(list.into()));
    }
    if from < list.len() {
        out.push(param(&list[from..])?);
    }
    Ok(out)
}

fn param(ty: &str) -> R<Out> {
    let named = |t: String| vec![("name", Out::S(String::new())), ("type", Out::S(t))];
    let Some(rest) = ty.strip_prefix('(') else { return Ok(Out::O(named(ty.to_string()))) };
    let close = rest.rfind(')').ok_or_else(|| Fault::Abi(ty.into()))?;
    let mut m = named(format!("tuple{}", &rest[close + 1..]));
    m.push(("components", Out::A(params(&rest[..close])?)));
    Ok(Out::O(m))
}

pub fn assemble(chain: u64, steps: Vec<Step>, more: Vec<Original>, verb: &str, note_md: String, sha256: &dyn Fn(&[u8]) -> [u8; 32]) -> R<(Proposal, Vec<Original>)> {
    let (mut documents, mut kept): (Vec<Doc>, Vec<Original>) = (Vec::new(), Vec::new());
    let mut calls = Vec::new();
    let mut originals = Vec::new();
    for s in steps {
        calls.push(s.call);
        originals.push(s.abi);
    }
    for o in originals.into_iter().chain(more) {
        let h = sha256(&o.bytes);
        if documents.iter().any(|d| d.sha256 == h) {
            continue;
        }
        if kept.iter().any(|k| k.name == o.name) {
            return Err(bad(format!("两份原件同名:{}", o.name)));
        }
        documents.push(Doc { sha256: h, kind: o.kind.clone(), name: o.name.clone() });
        kept.push(o);
    }
    let p = Proposal { chain, calls, documents, tags: vec!["miknah".into(), verb.into()], note_md };
    p.check()?;
    Ok((p, kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(b: &[u8]) -> [u8; 32] {
        miknah_galeed::hash::sha256(b)
    }

    fn a(n: u8) -> String {
        format!("0x{}", hex_of(&[n; 20]).trim_start_matches("0x"))
    }

    #[test]
    fn the_file_is_the_one_spelling_the_proposal_law_reads() {
        let p = Proposal { chain: 1, calls: vec![Call { to: a(0x11), data: vec![0xab, 0xcd] }], documents: vec![], tags: vec!["miknah".into(), "pay".into()], note_md: "é\n\"x\"".into() };
        let want = "{\"calls\":[{\"data\":\"0xabcd\",\"to\":\"0x1111111111111111111111111111111111111111\",\"value\":\"0\"}],\"chain\":1,\"documents\":[],\"note_md\":\"é\\n\\\"x\\\"\",\"tags\":[\"miknah\",\"pay\"],\"v\":\"chelek.proposal/1\"}";
        assert_eq!(String::from_utf8(p.bytes().unwrap()).unwrap(), want);
        assert!(Proposal { calls: vec![], ..p.clone() }.bytes().is_err() && Proposal { calls: vec![Call { to: a(0), data: vec![] }], ..p }.bytes().is_err());
    }

    #[test]
    fn each_contract_called_leaves_one_interface_and_an_original_is_kept_once() {
        let (w, t, i) = (a(1), a(2), a(3));
        let n = U256::from_u64(5);
        let steps = vec![wallet_allow(&w, &t, &U256::ZERO).unwrap(), wallet_allow(&w, &t, &n).unwrap(), wallet_pay(&w, &t, &i, &n).unwrap()];
        let paper = |name: &str, b: &[u8]| Original { kind: "miknah.link/1".into(), name: name.into(), bytes: b.to_vec() };
        let (p, kept) = assemble(1, steps, vec![paper("payload.json", b"x"), paper("payload-2.json", b"x")], "fund-allow", String::new(), &sha).unwrap();
        assert_eq!((p.calls.len(), kept.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), p.structural()), (3, vec![WALLET_ABI_NAME, "payload.json"], true));
        assert!(!assemble(1, vec![wallet_pay(&w, &t, &i, &n).unwrap()], vec![], "pay", String::new(), &sha).unwrap().0.structural(), "victim: a company told a majority is needed where silence is enough");
        assert!(assemble(1, vec![wallet_fund(&w).unwrap()], vec![paper("a.json", b"x"), paper("a.json", b"y")], "pay", String::new(), &sha).is_err());
        assert_eq!(set_successor(&w, &i).unwrap().abi.name, COMPANY_ABI_NAME);
        assert_eq!(&wallet_fund(&w).unwrap().call.data[..4], &keccak(b"fund(address)")[..4]);
    }

    #[test]
    fn every_interface_written_names_what_the_call_takes() {
        for (funs, name) in [(&sol::LOGIC_ACTS[..], LOGIC_ABI_NAME), (&sol::INSTANCE_ACTS[..], INSTANCE_ABI_NAME), (&sol::BOOK_ACTS[..], BOOK_ABI_NAME)] {
            let doc: serde_json::Value = serde_json::from_slice(&abi_doc(funs, name).unwrap().bytes).unwrap();
            let sig = |x: &serde_json::Value| format!("{}({})", x["name"].as_str().unwrap(), x["inputs"].as_array().unwrap().iter().map(ty).collect::<Vec<_>>().join(","));
            fn ty(p: &serde_json::Value) -> String {
                match p.get("components") {
                    Some(c) => format!("({}){}", c.as_array().unwrap().iter().map(ty).collect::<Vec<_>>().join(","), p["type"].as_str().unwrap().trim_start_matches("tuple")),
                    None => p["type"].as_str().unwrap().to_string(),
                }
            }
            assert_eq!(doc.as_array().unwrap().iter().map(sig).collect::<Vec<_>>(), funs.iter().map(|f| f.sig.to_string()).collect::<Vec<_>>());
        }
    }
}
