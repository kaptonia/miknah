use miknah_amend::doc::{Amendment, Form, Item};
use miknah_literals::constants as k7;
use miknah_terms as k2;
use miknah_terms::derive::{Offer, Standing};
use miknah_terms::doc::{ClaimType, Rung};
use miknah_terms::num::Signed;
use miknah_terms::quote::{self, Quote};
use miknah_terms::u256::U256;

use crate::abi::{self, Val};
use crate::fault::{Fault, R};
use crate::sol::{self, src_abi as at};

pub fn hex_of(b: &[u8]) -> String {
    let mut s = String::with_capacity(2 + b.len() * 2);
    s.push_str("0x");
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}

pub fn bytes_of(what: &str, s: &str) -> R<Vec<u8>> {
    let d = s.strip_prefix("0x").ok_or_else(|| Fault::Form(format!("{what} 要以 0x 起头")))?;
    k2::doc::lower_hex(&d.to_ascii_lowercase()).ok_or_else(|| Fault::Form(format!("{what} 要是偶数位十六进制")))
}

pub fn addr_of(what: &str, s: &str) -> R<[u8; 20]> {
    bytes_of(what, s)?.try_into().map_err(|_| Fault::Form(format!("{what} 要是 0x 加四十位十六进制:{s:?}")))
}

pub fn b32_of(what: &str, s: &str) -> R<[u8; 32]> {
    bytes_of(what, s)?.try_into().map_err(|_| Fault::Form(format!("{what} 要是 0x 加六十四位十六进制:{s:?}")))
}

pub fn is_zero(addr: &str) -> bool {
    k2::form::is_zero_hex(addr)
}

pub fn uint(n: &U256) -> Val {
    Val::U256(n.to_be())
}

pub fn address(what: &str, a: &str) -> R<Val> {
    addr_of(what, a).map(Val::Addr)
}

fn addresses(what: &str, all: &[String]) -> R<Val> {
    all.iter().map(|a| address(what, a)).collect::<R<Vec<_>>>().map(Val::Arr)
}

pub fn panel_of(members: &[String], amanah_hashes: &[[u8; 32]]) -> R<[Val; 2]> {
    Ok([addresses("名册成员", members)?, Val::Arr(amanah_hashes.iter().map(|h| Val::B32(*h)).collect())])
}

pub fn who(v: &Val) -> R<String> {
    v.addr().map(|a| hex_of(&a))
}

pub fn amount(v: &Val) -> R<U256> {
    v.word().map(|w| U256::from_be(&w))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContractTerms {
    pub offer: Offer,
    pub paying_key: String,
    pub paying_fund: String,
    pub pick: u64,
}

fn rung_val(r: &Rung) -> Val {
    Val::Tuple(vec![Val::u64(r.unpaid_bps), Val::u64(r.notice_bps), Val::u64(r.periods), Val::u64(r.escrow_bps), Val::u64(r.prepaid_bps), uint(&r.fixed), Val::u64(r.fee_bearer)])
}

pub(crate) fn rung_of(v: &Val) -> R<Rung> {
    let c = v.items()?;
    Ok(Rung {
        unpaid_bps: c[at::INTERFACES_T_RUNG_COL_UNPAID_BPS].small()?,
        notice_bps: c[at::INTERFACES_T_RUNG_COL_NOTICE_BPS].small()?,
        periods: c[at::INTERFACES_T_RUNG_COL_PERIODS].small()?,
        escrow_bps: c[at::INTERFACES_T_RUNG_COL_ESCROW_BPS].small()?,
        prepaid_bps: c[at::INTERFACES_T_RUNG_COL_PREPAID_BPS].small()?,
        fixed: amount(&c[at::INTERFACES_T_RUNG_COL_FIXED])?,
        fee_bearer: c[at::INTERFACES_T_RUNG_COL_FEE_BEARER].small()?,
        note: None,
    })
}

impl ContractTerms {
    pub fn contract_id(&self) -> [u8; 32] {
        k2::derive::contract_id(&self.offer.struct_hash(), &self.paying_key, &self.paying_fund, self.pick)
    }

    fn val(&self) -> R<Val> {
        let o = &self.offer;
        let claims = o
            .claim_types
            .iter()
            .map(|c| Ok(Val::Tuple(vec![Val::u64(c.claimant), Val::u64(c.claim_window), Val::B32(b32_of("类别文书的摘要", &c.class_hash)?), Val::u64(c.no_judge_rung), Val::Arr(c.ladder.iter().map(rung_val).collect())])))
            .collect::<R<Vec<_>>>()?;
        let candidates = o.candidates.iter().map(|c| Ok(Val::Tuple(vec![address("候选判官", &c.judge)?, address("候选行会", &c.guild)?, Val::B32(c.amanah_hash), Val::B32(c.quote_hash)]))).collect::<R<Vec<_>>>()?;
        let offer = Val::Tuple(vec![
            address("服务方钥", &o.serving_key)?,
            address("服务方收款地址", &o.serving_payout)?,
            address("服务方金库", &o.serving_fund)?,
            address("要约写的付款方钥", &o.paying_key)?,
            address("要约写的付款方金库", &o.paying_fund)?,
            address("结算币", &o.token)?,
            uint(&o.fee),
            Val::u64(o.period),
            Val::Bool(o.in_advance),
            Val::u64(o.due_offset),
            Val::u64(o.deposit_periods),
            Val::U256(o.deposit_extra.word()),
            uint(&o.bond),
            Val::u64(o.notice),
            Val::u64(o.serving_row_by),
            Val::u64(o.response_window),
            Val::u64(o.follow_up_window),
            Val::Arr(claims),
            Val::Arr(candidates),
            Val::u64(o.nonce),
            Val::u64(o.expiry),
            Val::B32(o.terms_hash),
        ]);
        Ok(Val::Tuple(vec![offer, address("付款方钥", &self.paying_key)?, address("付款方金库", &self.paying_fund)?, Val::u64(self.pick)]))
    }

    fn of(v: &Val) -> R<ContractTerms> {
        use crate::sol::src_abi::{
            INTERFACES_T_CANDIDATE_COL_AMANAH_HASH as C_AMANAH, INTERFACES_T_CANDIDATE_COL_GUILD as C_GUILD, INTERFACES_T_CANDIDATE_COL_JUDGE as C_JUDGE, INTERFACES_T_CANDIDATE_COL_QUOTE_HASH as C_QUOTE,
            INTERFACES_T_CLAIM_TYPE_COL_CLAIMANT as T_CLAIMANT, INTERFACES_T_CLAIM_TYPE_COL_CLAIM_WINDOW as T_WINDOW, INTERFACES_T_CLAIM_TYPE_COL_CLASS_HASH as T_CLASS, INTERFACES_T_CLAIM_TYPE_COL_LADDER as T_LADDER,
            INTERFACES_T_CLAIM_TYPE_COL_NO_JUDGE_RUNG as T_DEFAULT, INTERFACES_T_OFFER_COL_BOND as BOND, INTERFACES_T_OFFER_COL_CANDIDATES as CANDIDATES, INTERFACES_T_OFFER_COL_CLAIM_TYPES as CLAIMS,
            INTERFACES_T_OFFER_COL_DEPOSIT_EXTRA as EXTRA, INTERFACES_T_OFFER_COL_DEPOSIT_PERIODS as PERIODS, INTERFACES_T_OFFER_COL_DUE_OFFSET as OFFSET, INTERFACES_T_OFFER_COL_EXPIRY as EXPIRY,
            INTERFACES_T_OFFER_COL_FEE as FEE, INTERFACES_T_OFFER_COL_FOLLOW_UP_WINDOW as FOLLOW, INTERFACES_T_OFFER_COL_IN_ADVANCE as ADVANCE, INTERFACES_T_OFFER_COL_NONCE as NONCE,
            INTERFACES_T_OFFER_COL_NOTICE as NOTICE, INTERFACES_T_OFFER_COL_PAYING_FUND as P_FUND, INTERFACES_T_OFFER_COL_PAYING_KEY as P_KEY, INTERFACES_T_OFFER_COL_PERIOD as PERIOD,
            INTERFACES_T_OFFER_COL_RESPONSE_WINDOW as RESPONSE, INTERFACES_T_OFFER_COL_SERVING_FUND as S_FUND, INTERFACES_T_OFFER_COL_SERVING_KEY as S_KEY, INTERFACES_T_OFFER_COL_SERVING_PAYOUT as S_PAYOUT,
            INTERFACES_T_OFFER_COL_SERVING_ROW_BY as ROW_BY, INTERFACES_T_OFFER_COL_TERMS_HASH as TERMS, INTERFACES_T_OFFER_COL_TOKEN as TOKEN,
        };
        let c = v.items()?;
        let o = c[at::INTERFACES_T_CONTRACT_TERMS_COL_OFFER].items()?;
        let claim_types = o[CLAIMS]
            .items()?
            .iter()
            .map(|t| {
                let t = t.items()?;
                Ok(ClaimType {
                    claimant: t[T_CLAIMANT].small()?,
                    claim_window: t[T_WINDOW].small()?,
                    class_hash: hex_of(&t[T_CLASS].word()?),
                    no_judge_rung: t[T_DEFAULT].small()?,
                    ladder: t[T_LADDER].items()?.iter().map(rung_of).collect::<R<_>>()?,
                    title: None,
                })
            })
            .collect::<R<Vec<_>>>()?;
        let candidates = o[CANDIDATES]
            .items()?
            .iter()
            .map(|s| {
                let s = s.items()?;
                Ok(Standing { judge: who(&s[C_JUDGE])?, guild: who(&s[C_GUILD])?, amanah_hash: s[C_AMANAH].word()?, quote_hash: s[C_QUOTE].word()? })
            })
            .collect::<R<Vec<_>>>()?;
        Ok(ContractTerms {
            offer: Offer {
                serving_key: who(&o[S_KEY])?,
                serving_payout: who(&o[S_PAYOUT])?,
                serving_fund: who(&o[S_FUND])?,
                paying_key: who(&o[P_KEY])?,
                paying_fund: who(&o[P_FUND])?,
                token: who(&o[TOKEN])?,
                fee: amount(&o[FEE])?,
                period: o[PERIOD].small()?,
                in_advance: o[ADVANCE].boolean()?,
                due_offset: o[OFFSET].small()?,
                deposit_periods: o[PERIODS].small()?,
                deposit_extra: Signed::from_word(&o[EXTRA].word()?),
                bond: amount(&o[BOND])?,
                notice: o[NOTICE].small()?,
                serving_row_by: o[ROW_BY].small()?,
                response_window: o[RESPONSE].small()?,
                follow_up_window: o[FOLLOW].small()?,
                claim_types,
                candidates,
                nonce: o[NONCE].small()?,
                expiry: o[EXPIRY].small()?,
                terms_hash: o[TERMS].word()?,
            },
            paying_key: who(&c[at::INTERFACES_T_CONTRACT_TERMS_COL_PAYING_KEY])?,
            paying_fund: who(&c[at::INTERFACES_T_CONTRACT_TERMS_COL_PAYING_FUND])?,
            pick: c[at::INTERFACES_T_CONTRACT_TERMS_COL_PICK].small()?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Init {
    pub terms: ContractTerms,
    pub quote: Vec<u8>,
    pub serving: Vec<u8>,
    pub paying: Vec<u8>,
    pub members: Vec<String>,
    pub amanah_hashes: Vec<[u8; 32]>,
}

pub(crate) fn args(f: &sol::Fun, vals: &[Val]) -> R<Vec<u8>> {
    let open = f.sig.find('(').unwrap_or(0);
    abi::fits(&f.sig[open..], vals)?;
    Ok([&f.selector()[..], &abi::encode(vals)].concat())
}

fn arguments(f: &sol::Fun, data: &[u8]) -> R<Vec<Val>> {
    match data.strip_prefix(&f.selector()[..]) {
        Some(rest) => {
            let vals = abi::decode(&abi::args_of(f.sig)?, rest)?;
            let open = f.sig.find('(').unwrap_or(0);
            abi::fits(&f.sig[open..], &vals)?;
            Ok(vals)
        }
        None => Err(Fault::Abi(format!("这段调用数据的选择子不是 {}", f.name))),
    }
}

pub fn encode_init(i: &Init) -> R<Vec<u8>> {
    let [members, words] = panel_of(&i.members, &i.amanah_hashes)?;
    args(&sol::INIT, &[i.terms.val()?, Val::Bytes(i.quote.clone()), Val::Bytes(i.serving.clone()), Val::Bytes(i.paying.clone()), members, words])
}

pub fn decode_init(data: &[u8]) -> R<Init> {
    let v = arguments(&sol::INIT, data)?;
    let [terms, quote, serving, paying, members, words] = v.as_slice() else { return Err(Fault::Abi("init 的参数不是六个".into())) };
    Ok(Init {
        terms: ContractTerms::of(terms)?,
        quote: quote.bytes()?.to_vec(),
        serving: serving.bytes()?.to_vec(),
        paying: paying.bytes()?.to_vec(),
        members: members.items()?.iter().map(who).collect::<R<_>>()?,
        amanah_hashes: words.items()?.iter().map(Val::word).collect::<R<_>>()?,
    })
}

fn amendment_val(a: &Amendment) -> Val {
    let item = |i: &Item| {
        let (period, at) = match i.form {
            Form::Once { at } => (0, at),
            Form::Base => (0, 0),
            Form::Own { period } => (period, 0),
        };
        Val::Tuple(vec![Val::U256(i.amount.word()), Val::u64(i.form.number()), Val::u64(period), Val::u64(at)])
    };
    Val::Tuple(vec![
        Val::B32(a.prev),
        Val::u64(a.seq),
        Val::Arr(a.items.iter().map(item).collect()),
        Val::u64(a.deposit_periods),
        Val::U256(a.deposit_extra.word()),
        uint(&a.bond),
        Val::u64(a.notice),
        Val::B32(a.hash),
    ])
}

pub fn encode_register(a: &Amendment, serving: &[u8], paying: &[u8]) -> R<Vec<u8>> {
    args(&sol::REGISTER, &[amendment_val(a), Val::Bytes(serving.to_vec()), Val::Bytes(paying.to_vec())])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registered {
    pub amendment: Amendment,
    pub serving: Vec<u8>,
    pub paying: Vec<u8>,
}

pub fn decode_register(chain: u64, instance: &str, data: &[u8]) -> R<Registered> {
    use crate::sol::src_abi::{
        INTERFACES_T_AMENDMENT_COL_AMENDMENT_HASH as HASH, INTERFACES_T_AMENDMENT_COL_BOND as BOND, INTERFACES_T_AMENDMENT_COL_DEPOSIT_EXTRA as EXTRA, INTERFACES_T_AMENDMENT_COL_DEPOSIT_PERIODS as PERIODS,
        INTERFACES_T_AMENDMENT_COL_ITEMS as ITEMS, INTERFACES_T_AMENDMENT_COL_NOTICE as NOTICE, INTERFACES_T_AMENDMENT_COL_PREV as PREV, INTERFACES_T_AMENDMENT_COL_SEQ as SEQ, INTERFACES_T_ITEM_COL_AMOUNT as I_AMOUNT,
        INTERFACES_T_ITEM_COL_AT as I_AT, INTERFACES_T_ITEM_COL_FORM as I_FORM, INTERFACES_T_ITEM_COL_PERIOD as I_PERIOD,
    };
    let v = arguments(&sol::REGISTER, data)?;
    let [a, serving, paying] = v.as_slice() else { return Err(Fault::Abi("register 的参数不是三个".into())) };
    let c = a.items()?;
    let items = c[ITEMS]
        .items()?
        .iter()
        .map(|i| {
            let i = i.items()?;
            let form = match i[I_FORM].small()? {
                0 => Form::Once { at: i[I_AT].small()? },
                1 => Form::Base,
                2 => Form::Own { period: i[I_PERIOD].small()? },
                n => return Err(Fault::Abi(format!("条目的形 {n} 不在三种之内"))),
            };
            Ok(Item { amount: Signed::from_word(&i[I_AMOUNT].word()?), form, title: None })
        })
        .collect::<R<Vec<_>>>()?;
    Ok(Registered {
        amendment: Amendment {
            hash: c[HASH].word()?,
            chain_id: chain,
            instance: instance.to_ascii_lowercase(),
            prev: c[PREV].word()?,
            seq: c[SEQ].small()?,
            items,
            deposit_periods: c[PERIODS].small()?,
            deposit_extra: Signed::from_word(&c[EXTRA].word()?),
            bond: amount(&c[BOND])?,
            notice: c[NOTICE].small()?,
            refs_add: Vec::new(),
            refs_remove: Vec::new(),
            note: None,
        },
        serving: serving.bytes()?.to_vec(),
        paying: paying.bytes()?.to_vec(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frozen {
    pub fixed: U256,
    pub min: U256,
    pub max: U256,
    pub cap: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deal {
    pub chain: u64,
    pub terms: ContractTerms,
    pub quote: Quote,
    pub frozen: Option<Frozen>,
    pub id: [u8; 32],
    pub instance: String,
}

impl Deal {
    pub fn of(chain: u64, terms: ContractTerms, quote_bytes: &[u8]) -> R<Deal> {
        let picked = usize::try_from(terms.pick).ok().and_then(|p| terms.offer.candidates.get(p)).ok_or_else(|| Fault::Form(format!("所选候选的序号 {} 不在候选之内", terms.pick)))?;
        let quote = quote::decode(quote_bytes)?;
        if quote.hash() != picked.quote_hash {
            return Err(Fault::Form("报价的字节对不上所选候选的摘要".into()));
        }
        let id = terms.contract_id();
        let instance = k2::derive::instance_of(&k7::LOGIC.to_ascii_lowercase(), &id);
        Ok(Deal { chain, terms, quote, frozen: None, id, instance })
    }

    pub fn of_contract(c: &k2::derive::Contract<'_>) -> R<Deal> {
        if !c.terms.logic.eq_ignore_ascii_case(k7::LOGIC) {
            return Err(Fault::Form(format!("条款写的标准合约是 {},不是本代那一份", c.terms.logic)));
        }
        let terms = ContractTerms { offer: k2::derive::offer(c.terms)?, paying_key: c.paying_key.clone(), paying_fund: c.paying_fund.clone(), pick: c.pick };
        Deal::of(c.terms.chain_id, terms, &c.quote.bytes)
    }

    pub fn offer(&self) -> &Offer {
        &self.terms.offer
    }

    pub fn picked(&self) -> &Standing {
        &self.terms.offer.candidates[self.terms.pick as usize]
    }

    pub fn by_guild(&self) -> bool {
        is_zero(&self.picked().judge)
    }

    pub fn settled_quote(&self) -> Option<Quote> {
        if self.quote.direct() {
            return Some(self.quote.clone());
        }
        let f = self.frozen?;
        Some(Quote { fee_unit: k2::derive::zero_address(), fee_fixed: f.fixed, fee_min: f.min, fee_max: f.max, amount_cap: f.cap, ..self.quote.clone() })
    }

    pub fn digest(&self, struct_hash: &[u8; 32]) -> [u8; 32] {
        k2::derive::digest(self.chain, &self.instance, struct_hash)
    }

    pub fn offer_digest(&self) -> [u8; 32] {
        self.offer().digest(self.chain, &k7::LOGIC.to_ascii_lowercase())
    }

    pub fn contract_digest(&self) -> [u8; 32] {
        self.digest(&self.id)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn a(n: u8) -> String {
        hex_of(&[n; 20])
    }

    pub(crate) fn quote_bytes(token: &str, edit: impl Fn(&mut [[u8; 32]; 14])) -> Vec<u8> {
        let mut w = [[0u8; 32]; 14];
        w[0][12..].copy_from_slice(&addr_of("币", token).unwrap());
        edit(&mut w);
        w.concat()
    }

    pub(crate) fn small(n: u64) -> [u8; 32] {
        U256::from_u64(n).to_be()
    }

    pub(crate) fn rung(unpaid: u64, notice: u64, periods: u64, escrow: u64, prepaid: u64, fixed: u64, bearer: u64) -> Rung {
        Rung { unpaid_bps: unpaid, notice_bps: notice, periods, escrow_bps: escrow, prepaid_bps: prepaid, fixed: U256::from_u64(fixed), fee_bearer: bearer, note: None }
    }

    pub(crate) fn deal(edit: impl Fn(&mut Offer)) -> Deal {
        let quote = quote_bytes(&a(9), |w| {
            w[1] = small(100);
            w[7] = small(1000);
            w[8] = small(5);
            w[11] = small(1000);
            w[12] = small(500);
            w[13] = small(1);
        });
        let mut offer = Offer {
            serving_key: a(1),
            serving_payout: a(1),
            serving_fund: a(1),
            paying_key: k2::derive::zero_address(),
            paying_fund: k2::derive::zero_address(),
            token: a(9),
            fee: U256::from_u64(100),
            period: 1000,
            in_advance: false,
            due_offset: 50,
            deposit_periods: 3,
            deposit_extra: Signed::from_dec("-20").unwrap(),
            bond: U256::from_u64(60),
            notice: 1,
            serving_row_by: 0,
            response_window: 100,
            follow_up_window: 100,
            claim_types: vec![
                ClaimType { claimant: 0, claim_window: 300, class_hash: hex_of(&[0xc0; 32]), no_judge_rung: 1, ladder: vec![rung(0, 0, 0, 0, 0, 0, 1), rung(10000, 0, 0, 0, 0, 0, 1), rung(10000, 10000, 0, 0, 0, 7, 0)], title: None },
                ClaimType { claimant: 1, claim_window: 300, class_hash: hex_of(&[0xc1; 32]), no_judge_rung: 0, ladder: vec![rung(0, 0, 0, 0, 0, 0, 1), rung(0, 0, 1, 5000, 0, 3, 1)], title: None },
            ],
            candidates: vec![Standing { judge: a(3), guild: k2::derive::zero_address(), amanah_hash: [4; 32], quote_hash: k2::derive::keccak(&quote) }],
            nonce: 1,
            expiry: 5_000_000,
            terms_hash: [5; 32],
        };
        edit(&mut offer);
        Deal::of(31_337, ContractTerms { offer, paying_key: a(2), paying_fund: a(2), pick: 0 }, &quote).unwrap()
    }

    #[test]
    fn an_activation_reads_back_to_the_terms_it_was_written_from() {
        let d = deal(|_| {});
        let i = Init { terms: d.terms.clone(), quote: d.quote.bytes.clone(), serving: vec![1; 65], paying: vec![], members: vec![a(7), a(8)], amanah_hashes: vec![[4; 32]; 2] };
        let data = encode_init(&i).unwrap();
        assert_eq!(hex_of(&data[..4]), "0xb2131b50");
        let back = decode_init(&data).unwrap();
        assert_eq!(back, i, "victim: one whose contract is rebuilt from the chain with another figure");
        assert_eq!(back.terms.contract_id(), d.id);
        for cut in [0, 3, 4, 400, data.len() - 1] {
            assert!(decode_init(&data[..cut]).is_err(), "{cut}");
        }
    }

    #[test]
    fn a_registration_reads_back_to_the_amendment_it_was_written_from() {
        let d = deal(|_| {});
        let item = |n: &str, form: Form| Item { amount: Signed::from_dec(n).unwrap(), form, title: None };
        let a = Amendment {
            hash: [7; 32],
            chain_id: d.chain,
            instance: d.instance.clone(),
            prev: d.offer().terms_hash,
            seq: 1,
            items: vec![item("-3", Form::Base), item("50", Form::Once { at: 9 }), item("12", Form::Own { period: 700 })],
            deposit_periods: 2,
            deposit_extra: Signed::from_dec("-1").unwrap(),
            bond: U256::from_u64(61),
            notice: 2,
            refs_add: vec![],
            refs_remove: vec![],
            note: None,
        };
        let back = decode_register(d.chain, &d.instance, &encode_register(&a, &[1; 65], &[]).unwrap()).unwrap();
        assert_eq!((back.amendment.digest(), &back.amendment, back.serving.len(), back.paying.len()), (a.digest(), &a, 65, 0));
    }

    #[test]
    fn a_quote_that_is_not_the_picked_candidates_is_not_taken() {
        let d = deal(|_| {});
        let other = quote_bytes(&a(9), |w| w[1] = small(101));
        assert!(Deal::of(d.chain, d.terms.clone(), &other).is_err());
        assert!(Deal::of(d.chain, ContractTerms { pick: 1, ..d.terms.clone() }, &d.quote.bytes).is_err());
    }
}
