use std::path::Path;

use miknah_galeed::canon::{canonical, read_open};
use miknah_galeed::hash::hex_encode;
use miknah_galeed::Value;
use miknah_literals::literals as lit;
use miknah_terms::derive::{contract, contract_id, digest, hash32, instance_of, Action, Offer, Standing};
use miknah_terms::doc::{terms, ClaimType, Rung};
use miknah_terms::fee::escrow;
use miknah_terms::num::Signed;
use miknah_terms::quote;
use miknah_terms::token::Token;
use miknah_terms::u256::U256;

const ZERO: &str = "0x0000000000000000000000000000000000000000";

fn vectors(name: &str) -> Value {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/miknah-standard/test/vectors").join(name);
    read_open(&std::fs::read(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))).expect("JSON")
}

fn get<'a>(v: &'a Value, key: &str) -> &'a Value {
    match v {
        Value::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, x)| x).unwrap_or_else(|| panic!("no {key}")),
        _ => panic!("no object around {key}"),
    }
}

fn s(v: &Value, key: &str) -> String {
    match get(v, key) {
        Value::Str(x) => x.clone(),
        other => panic!("{key}: {other:?}"),
    }
}

fn n(v: &Value, key: &str) -> u64 {
    match get(v, key) {
        Value::Int(x) => *x,
        Value::Str(x) => x.parse().unwrap_or_else(|_| panic!("{key}: {x}")),
        other => panic!("{key}: {other:?}"),
    }
}

fn b(v: &Value, key: &str) -> bool {
    matches!(get(v, key), Value::Bool(true))
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    match get(v, key) {
        Value::Arr(a) => a,
        other => panic!("{key}: {other:?}"),
    }
}

fn big(v: &Value, key: &str) -> U256 {
    U256::from_dec(&s(v, key)).expect("a dec256")
}

fn hx(x: &[u8; 32]) -> String {
    hex_encode(x)
}

fn claim_types(v: &Value, fixed: &str) -> Vec<ClaimType> {
    list(v, "claimTypes")
        .iter()
        .map(|c| ClaimType {
            claimant: n(c, "claimant"),
            claim_window: n(c, "claimWindow"),
            class_hash: s(c, "classHash"),
            no_judge_rung: n(c, "noJudgeRung"),
            title: None,
            ladder: list(c, "ladder")
                .iter()
                .map(|r| Rung { unpaid_bps: n(r, "unpaidBps"), notice_bps: n(r, "noticeBps"), periods: n(r, "periods"), escrow_bps: n(r, "escrowBps"), prepaid_bps: n(r, "prepaidBps"), fixed: big(r, fixed), fee_bearer: n(r, "feeBearer"), note: None })
                .collect(),
        })
        .collect()
}

#[test]
fn the_digests_are_the_ones_the_contract_answers() {
    let file = vectors("terms-eip712.json");
    let all = list(&file, "vectors");
    assert_eq!(all.len(), 11);
    for v in all {
        let (doc, o) = (s(v, "doc"), get(v, "offer"));
        let offer = Offer {
            serving_key: s(o, "servingKey"),
            serving_payout: s(o, "servingPayout"),
            serving_fund: s(o, "servingFund"),
            paying_key: s(o, "payingKey"),
            paying_fund: s(o, "payingFund"),
            token: s(o, "token"),
            fee: big(o, "fee"),
            period: n(o, "period"),
            in_advance: b(o, "inAdvance"),
            due_offset: n(o, "dueOffset"),
            deposit_periods: n(o, "depositPeriods"),
            deposit_extra: Signed::from_dec(&s(o, "depositExtra")).expect("an sdec256"),
            bond: big(o, "bond"),
            notice: n(o, "notice"),
            serving_row_by: n(o, "servingRowBy"),
            response_window: n(o, "responseWindow"),
            follow_up_window: n(o, "followUpWindow"),
            claim_types: claim_types(o, "fixed"),
            candidates: list(o, "candidates").iter().map(|c| Standing { judge: s(c, "judge"), guild: s(c, "guild"), amanah_hash: hash32(&s(c, "amanahHash")), quote_hash: hash32(&s(c, "quoteHash")) }).collect(),
            nonce: n(o, "nonce"),
            expiry: n(o, "expiry"),
            terms_hash: hash32(&s(o, "termsHash")),
        };
        let (chain, logic) = (n(v, "chainId"), s(v, "logic"));
        assert_eq!(hx(&offer.struct_hash()), s(v, "offerStructHash"), "{doc}");
        assert_eq!(hx(&offer.digest(chain, &logic)), s(v, "offerDigest"), "{doc}");
        let id = contract_id(&offer.struct_hash(), &s(v, "payingKey"), &s(v, "payingFund"), n(v, "pick"));
        let instance = instance_of(&logic, &id);
        assert_eq!((hx(&id), instance.clone()), (s(v, "contractId"), s(v, "instance")), "{doc}: victim: one who pays a contract that stands at another address");
        assert_eq!(hx(&digest(chain, &instance, &id)), s(v, "contractDigest"), "{doc}");
        let q = quote::decode(&miknah_terms::doc::hexbytes(&s(v, "quote")).expect("hexbytes")).expect("a quote");
        assert_eq!(q.hash(), offer.candidates[n(v, "pick") as usize].quote_hash, "{doc}");
        let acts = [
            Action::FileClaim { claim_type: 0, rung: 1 },
            Action::RespondPay { claim: 0 },
            Action::Contest { claim: 0 },
            Action::FollowUp { claim: 0 },
            Action::Settle { claim: 0, amount: U256::from_u64(5000), expiry: 1_860_000_000 },
            Action::Terminate,
            Action::Release,
        ];
        for act in acts {
            let want = get(get(v, "actions"), act.name());
            assert_eq!(hx(&act.struct_hash()), s(want, "structHash"), "{doc} {}", act.name());
            assert_eq!(hx(&digest(chain, &instance, &act.struct_hash())), s(want, "digest"), "{doc} {}", act.name());
        }
    }
}

fn obj(rows: Vec<(&str, Value)>) -> Value {
    Value::Obj(rows.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

fn st(x: impl Into<String>) -> Value {
    Value::Str(x.into())
}

fn plain_quote(token: &str) -> String {
    format!("0x{}{}{}", "0".repeat(24), &token[2..], "0".repeat(13 * 64))
}

#[derive(Clone, Copy, PartialEq)]
enum Blank {
    Neither,
    ZeroJudge,
}

fn document(g: &Value, blank: Blank) -> Vec<u8> {
    let candidates = list(g, "candidates");
    let pick = (n(g, "pick") as usize).min(candidates.len().saturating_sub(1));
    let seated: Vec<Value> = candidates
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut rows = vec![("amanahHash", st(s(c, "amanahHash"))), ("quote", st(if i == pick { s(g, "quote") } else { plain_quote(&s(g, "token")) }))];
            for who in ["judge", "guild"] {
                if s(c, who) != ZERO {
                    rows.push((who, st(s(c, who))));
                }
            }
            if rows.len() == 2 && blank == Blank::ZeroJudge {
                rows.push(("judge", st(ZERO)));
            }
            obj(rows)
        })
        .collect();
    let claims: Vec<Value> = claim_types(g, "fixedAmount")
        .into_iter()
        .map(|c| {
            let rungs = c
                .ladder
                .iter()
                .map(|r| {
                    obj(vec![
                        ("escrowBps", Value::Int(r.escrow_bps)),
                        ("feeBearer", Value::Int(r.fee_bearer)),
                        ("fixed", st(r.fixed.to_dec())),
                        ("noticeBps", Value::Int(r.notice_bps)),
                        ("periods", Value::Int(r.periods)),
                        ("prepaidBps", Value::Int(r.prepaid_bps)),
                        ("unpaidBps", Value::Int(r.unpaid_bps)),
                    ])
                })
                .collect();
            obj(vec![("claimWindow", Value::Int(c.claim_window)), ("claimant", Value::Int(c.claimant)), ("classHash", st(c.class_hash)), ("ladder", Value::Arr(rungs)), ("noJudgeRung", Value::Int(c.no_judge_rung))])
        })
        .collect();
    let int = |k: &str| Value::Int(n(g, k));
    let same = |k: &str| st(s(g, k));
    let block = obj(vec![
        ("annexes", Value::Arr(vec![])),
        ("bond", same("bond")),
        ("candidates", Value::Arr(seated)),
        ("chainId", Value::Int(1)),
        ("claimTypes", Value::Arr(claims)),
        ("depositExtra", same("depositExtra")),
        ("depositPeriods", int("depositPeriods")),
        ("dueOffset", int("dueOffset")),
        ("expiry", int("expiry")),
        ("fee", same("fee")),
        ("followUpWindow", int("followUpWindow")),
        ("inAdvance", Value::Bool(b(g, "inAdvance"))),
        ("logic", st("0x00000000000000000000000000000000000000a1")),
        ("nonce", int("nonce")),
        ("notice", int("notice")),
        ("payingFund", same("offerPayingFund")),
        ("payingKey", same("offerPayingKey")),
        ("period", int("period")),
        ("refs", Value::Arr(vec![])),
        ("responseWindow", int("responseWindow")),
        ("servingFund", same("servingFund")),
        ("servingKey", same("servingKey")),
        ("servingPayout", same("servingPayout")),
        ("servingRowBy", int("servingRowBy")),
        ("token", same("token")),
        ("v", st(lit::DOC_TERMS)),
    ]);
    let mut doc = format!("{}\n", lit::TERMS_FENCE_OPEN).into_bytes();
    doc.extend(canonical(&block).expect("a canonical block"));
    doc.extend(format!("\n{}\n", lit::TERMS_FENCE_CLOSE).bytes());
    doc
}

fn decided(g: &Value, blank: Blank) -> Result<miknah_terms::fee::Escrow, Token> {
    let t = terms(&document(g, blank)).map_err(|f| f.token)?;
    contract(&t, &s(g, "payingKey"), &s(g, "payingFund"), n(g, "pick")).map_err(|f| f.token)?;
    escrow(&t, n(g, "pick")).map_err(|f| f.token)
}

#[test]
fn the_four_hundred_guard_samples_are_taken_refused_and_priced_as_the_contract_does() {
    let file = vectors("terms-guards.json");
    let all = list(&file, "samples");
    assert_eq!(all.len(), 400);
    let mut taken = 0;
    for g in all {
        let doc = s(g, "doc");
        let blank = list(g, "candidates").iter().any(|c| s(c, "judge") == ZERO && s(c, "guild") == ZERO);
        if blank {
            let neither = decided(g, Blank::Neither).expect_err("a candidate naming nobody").name();
            let zero = decided(g, Blank::ZeroJudge).expect_err("a judge at the zero address").name();
            assert!([neither, zero].contains(&s(g, "lawToken").as_str()), "{doc}: {neither}, {zero}, not {}: the contract sees two zero addresses either way", s(g, "lawToken"));
            continue;
        }
        match decided(g, Blank::Neither) {
            Ok(e) => {
                taken += 1;
                assert!(b(g, "lawOk"), "{doc}: taken; victim: one who signs terms the contract refuses with {}", s(g, "lawToken"));
                assert_eq!((e.deposit.to_dec(), e.reserve.to_dec(), e.lf.map(|x| x.to_dec())), (s(g, "deposit"), s(g, "reserve"), Some(s(g, "lf"))), "{doc}: victim: one whose deposit, standby reserve or litigation fee is shown as another figure than the contract pulls");
            }
            Err(t) => assert_eq!((false, s(g, "lawToken").as_str()), (b(g, "lawOk"), t.name()), "{doc}"),
        }
    }
    assert_eq!(taken, 110);
}
