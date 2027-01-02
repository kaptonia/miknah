use miknah_chain::multi::{self, Ask};
use miknah_chain::view::{self, Now};
use miknah_chain::{Agreement, Net};
use miknah_literals::constants as k7;
use miknah_terms::derive::{keccak, Party};
use miknah_terms::doc::Rung;
use miknah_terms::u256::U256;

use crate::abi::{self, Val};
use crate::call;
use crate::fault::{Fault, Refusal, NO_CODE, STANDARD_ABSENT, R};
use crate::order::{address, amount, hex_of, rung_of, who, Deal};
use crate::sol::{self, src_abi as at, Fun};

pub use miknah_chain::view::Read;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub phase: u64,
    pub terminal: u64,
    pub no_judge: bool,
    pub t0: u64,
    pub last_set: bool,
    pub last_period: u64,
    pub t_stop: u64,
    pub settled: u64,
    pub open_claims: u64,
    pub standing: u64,
    pub seats: u64,
    pub claims: u64,
    pub pending_draw: bool,
    pub draw_block: u64,
    pub draw_deadline: u64,
    pub paid_through: u64,
    pub held_period: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Escrow {
    pub deposit: U256,
    pub reserve: U256,
    pub bond: U256,
    pub row_paying: U256,
    pub row_serving: U256,
    pub lf: U256,
    pub deposit_target: U256,
    pub bond_target: U256,
    pub locked: U256,
    pub once_held: U256,
    pub standby_held: U256,
    pub unpaid: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub hash: [u8; 32],
    pub seq: u64,
    pub dues: U256,
    pub counted: U256,
    pub notice: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Own {
    pub amount: U256,
    pub period: u64,
    pub start: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub from: u64,
    pub dues: U256,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Once {
    pub amount: U256,
    pub at: u64,
    pub to_serving: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Items {
    pub own: Vec<Own>,
    pub steps: Vec<Step>,
    pub once: Vec<Once>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Type {
    pub claimant: u64,
    pub claim_window: u64,
    pub no_judge_rung: u64,
    pub filed: bool,
    pub class_hash: [u8; 32],
    pub ladder: Vec<Rung>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claim {
    pub ctype: u64,
    pub rung: u64,
    pub step: u64,
    pub outcome: u64,
    pub ruled_rung: u64,
    pub seat: u64,
    pub respond_by: u64,
    pub follow_by: u64,
    pub demand: U256,
    pub lf_respondent: U256,
    pub lf_claimant: U256,
    pub executed: U256,
    pub standby: U256,
    pub ruling: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub judge: String,
    pub terms_hash: [u8; 32],
    pub window_start: u64,
    pub window_end: u64,
    pub accepted: u64,
    pub state: u64,
    pub amount: U256,
    pub standby_credited: U256,
    pub ruling_credited: U256,
    pub parties: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub root: String,
    pub index: u64,
    pub hash: [u8; 32],
    pub size: u64,
    pub router: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub state: u64,
    pub shares: Vec<U256>,
    pub ruling_fee_from: Vec<U256>,
    pub standby_fee: U256,
    pub ruling_fee: U256,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Live {
    pub now: Now,
    pub agreement: Agreement,
    pub status: Status,
    pub escrow: Escrow,
    pub head: Head,
    pub items: Items,
    pub types: Vec<Type>,
    pub claims: Vec<Claim>,
    pub seats: Vec<Seat>,
    pub panel: Panel,
    pub paid_out: [U256; 3],
    pub serving: String,
    pub paying: String,
    pub balance: U256,
}

impl Live {
    pub fn current(&self, p: Party) -> &str {
        match p {
            Party::Serving => &self.serving,
            Party::Paying => &self.paying,
        }
    }

    pub fn standing_seat(&self) -> Option<&Seat> {
        usize::try_from(self.status.standing.checked_sub(1)?).ok().and_then(|i| self.seats.get(i))
    }

    pub fn judge_stands(&self) -> bool {
        self.standing_seat().is_some_and(|s| s.accepted != 0)
    }

    pub fn running(&self) -> bool {
        self.status.phase == 2 && !self.stopped()
    }

    pub fn stopped(&self) -> bool {
        self.status.last_set && self.now.timestamp >= self.status.t_stop
    }

    pub fn spare(&self) -> U256 {
        let e = &self.escrow;
        let held = [e.deposit, e.reserve, e.bond, e.row_paying, e.row_serving, e.locked, e.once_held, e.standby_held, e.unpaid].iter().fold(U256::ZERO, |s, x| crate::ladder::plus(&s, x));
        let (left, below) = self.balance.overflowing_sub(&held);
        if below { U256::ZERO } else { left }
    }
}

pub fn returned(f: &Fun, bytes: &[u8]) -> R<Vec<Val>> {
    if bytes.is_empty() {
        return Err(Fault::refused(NO_CODE, None, None, f.name));
    }
    let vals = abi::decode(&abi::tuple_types(f.returns)?, bytes)?;
    abi::fits(f.returns, &vals)?;
    Ok(vals)
}

pub fn status_of(b: &[u8]) -> R<Status> {
    use crate::sol::src_abi::{
        MIKNAH_STORE_T_STATUS_COL_CLAIMS as CLAIMS, MIKNAH_STORE_T_STATUS_COL_DRAW_BLOCK as DRAW_BLOCK, MIKNAH_STORE_T_STATUS_COL_DRAW_DEADLINE as DRAW_DEADLINE, MIKNAH_STORE_T_STATUS_COL_HELD_PERIOD as HELD,
        MIKNAH_STORE_T_STATUS_COL_LAST_PERIOD as LAST, MIKNAH_STORE_T_STATUS_COL_LAST_SET as LAST_SET, MIKNAH_STORE_T_STATUS_COL_NO_JUDGE as NO_JUDGE, MIKNAH_STORE_T_STATUS_COL_OPEN_CLAIMS as OPEN,
        MIKNAH_STORE_T_STATUS_COL_PAID_THROUGH as THROUGH, MIKNAH_STORE_T_STATUS_COL_PENDING_DRAW as PENDING, MIKNAH_STORE_T_STATUS_COL_PHASE as PHASE, MIKNAH_STORE_T_STATUS_COL_SEATS as SEATS,
        MIKNAH_STORE_T_STATUS_COL_SETTLED as SETTLED, MIKNAH_STORE_T_STATUS_COL_STANDING as STANDING, MIKNAH_STORE_T_STATUS_COL_T0 as T0, MIKNAH_STORE_T_STATUS_COL_TERMINAL as TERMINAL,
        MIKNAH_STORE_T_STATUS_COL_T_STOP as T_STOP,
    };
    let v = returned(&sol::STATUS, b)?;
    let c = v[0].items()?;
    let n = |i: usize| c[i].small();
    Ok(Status {
        phase: n(PHASE)?,
        terminal: n(TERMINAL)?,
        no_judge: c[NO_JUDGE].boolean()?,
        t0: n(T0)?,
        last_set: c[LAST_SET].boolean()?,
        last_period: n(LAST)?,
        t_stop: n(T_STOP)?,
        settled: n(SETTLED)?,
        open_claims: n(OPEN)?,
        standing: n(STANDING)?,
        seats: n(SEATS)?,
        claims: n(CLAIMS)?,
        pending_draw: c[PENDING].boolean()?,
        draw_block: n(DRAW_BLOCK)?,
        draw_deadline: n(DRAW_DEADLINE)?,
        paid_through: n(THROUGH)?,
        held_period: n(HELD)?,
    })
}

pub fn escrow_of(b: &[u8]) -> R<Escrow> {
    use crate::sol::src_abi::{
        MIKNAH_STORE_T_ESCROW_COL_BOND as BOND, MIKNAH_STORE_T_ESCROW_COL_BOND_TARGET as BOND_TARGET, MIKNAH_STORE_T_ESCROW_COL_DEPOSIT as DEPOSIT, MIKNAH_STORE_T_ESCROW_COL_DEPOSIT_TARGET as DEPOSIT_TARGET,
        MIKNAH_STORE_T_ESCROW_COL_LF as LF, MIKNAH_STORE_T_ESCROW_COL_LOCKED as LOCKED, MIKNAH_STORE_T_ESCROW_COL_ONCE_HELD as ONCE, MIKNAH_STORE_T_ESCROW_COL_RESERVE as RESERVE,
        MIKNAH_STORE_T_ESCROW_COL_ROW_PAYING as ROW_PAYING, MIKNAH_STORE_T_ESCROW_COL_ROW_SERVING as ROW_SERVING, MIKNAH_STORE_T_ESCROW_COL_STANDBY_HELD as STANDBY, MIKNAH_STORE_T_ESCROW_COL_UNPAID as UNPAID,
    };
    let v = returned(&sol::ESCROW, b)?;
    let c = v[0].items()?;
    let n = |i: usize| amount(&c[i]);
    Ok(Escrow {
        deposit: n(DEPOSIT)?,
        reserve: n(RESERVE)?,
        bond: n(BOND)?,
        row_paying: n(ROW_PAYING)?,
        row_serving: n(ROW_SERVING)?,
        lf: n(LF)?,
        deposit_target: n(DEPOSIT_TARGET)?,
        bond_target: n(BOND_TARGET)?,
        locked: n(LOCKED)?,
        once_held: n(ONCE)?,
        standby_held: n(STANDBY)?,
        unpaid: n(UNPAID)?,
    })
}

pub fn head_of(b: &[u8]) -> R<Head> {
    let v = returned(&sol::HEAD, b)?;
    Ok(Head {
        hash: v[at::MIKNAH_BENCH_HEAD_COL_HASH].word()?,
        seq: v[at::MIKNAH_BENCH_HEAD_COL_SEQ].small()?,
        dues: amount(&v[at::MIKNAH_BENCH_HEAD_COL_DUES])?,
        counted: amount(&v[at::MIKNAH_BENCH_HEAD_COL_COUNTED])?,
        notice: v[at::MIKNAH_BENCH_HEAD_COL_NOTICE].small()?,
    })
}

pub fn items_of(b: &[u8]) -> R<Items> {
    let v = returned(&sol::ITEMS, b)?;
    let rows = |i: usize| v[i].items();
    Ok(Items {
        own: rows(at::MIKNAH_BENCH_ITEMS_COL_OWN)?
            .iter()
            .map(|r| r.items().and_then(|c| Ok(Own { amount: amount(&c[at::MIKNAH_STORE_T_OWN_COL_AMOUNT])?, period: c[at::MIKNAH_STORE_T_OWN_COL_PERIOD].small()?, start: c[at::MIKNAH_STORE_T_OWN_COL_START].small()? })))
            .collect::<R<_>>()?,
        steps: rows(at::MIKNAH_BENCH_ITEMS_COL_STEPS)?
            .iter()
            .map(|r| r.items().and_then(|c| Ok(Step { from: c[at::MIKNAH_STORE_T_STEP_COL_FROM].small()?, dues: amount(&c[at::MIKNAH_STORE_T_STEP_COL_DUES])? })))
            .collect::<R<_>>()?,
        once: rows(at::MIKNAH_BENCH_ITEMS_COL_ONCE)?
            .iter()
            .map(|r| r.items().and_then(|c| Ok(Once { amount: amount(&c[at::MIKNAH_STORE_T_ONCE_COL_AMOUNT])?, at: c[at::MIKNAH_STORE_T_ONCE_COL_AT].small()?, to_serving: c[at::MIKNAH_STORE_T_ONCE_COL_TO_SERVING].boolean()? })))
            .collect::<R<_>>()?,
    })
}

pub fn type_of(b: &[u8]) -> R<Type> {
    let v = returned(&sol::TYPE_OF, b)?;
    Ok(Type {
        claimant: v[at::MIKNAH_BENCH_TYPE_OF_COL_CLAIMANT].small()?,
        claim_window: v[at::MIKNAH_BENCH_TYPE_OF_COL_CLAIM_WINDOW].small()?,
        no_judge_rung: v[at::MIKNAH_BENCH_TYPE_OF_COL_NO_JUDGE_RUNG].small()?,
        filed: v[at::MIKNAH_BENCH_TYPE_OF_COL_FILED].boolean()?,
        class_hash: v[at::MIKNAH_BENCH_TYPE_OF_COL_CLASS_HASH].word()?,
        ladder: v[at::MIKNAH_BENCH_TYPE_OF_COL_LADDER].items()?.iter().map(rung_of).collect::<R<_>>()?,
    })
}

pub fn claim_of(b: &[u8]) -> R<Claim> {
    use crate::sol::src_abi::{
        MIKNAH_STORE_T_CLAIM_COL_CTYPE as CTYPE, MIKNAH_STORE_T_CLAIM_COL_DEMAND as DEMAND, MIKNAH_STORE_T_CLAIM_COL_EXECUTED as EXECUTED, MIKNAH_STORE_T_CLAIM_COL_FOLLOW_BY as FOLLOW_BY,
        MIKNAH_STORE_T_CLAIM_COL_LF_CLAIMANT as LF_CLAIMANT, MIKNAH_STORE_T_CLAIM_COL_LF_RESPONDENT as LF_RESPONDENT, MIKNAH_STORE_T_CLAIM_COL_OUTCOME as OUTCOME, MIKNAH_STORE_T_CLAIM_COL_RESPOND_BY as RESPOND_BY,
        MIKNAH_STORE_T_CLAIM_COL_RULED_RUNG as RULED_RUNG, MIKNAH_STORE_T_CLAIM_COL_RULING as RULING, MIKNAH_STORE_T_CLAIM_COL_RUNG as RUNG, MIKNAH_STORE_T_CLAIM_COL_SEAT as SEAT,
        MIKNAH_STORE_T_CLAIM_COL_STANDBY as STANDBY, MIKNAH_STORE_T_CLAIM_COL_STEP as STEP,
    };
    let v = returned(&sol::CLAIM_OF, b)?;
    let c = v[0].items()?;
    Ok(Claim {
        ctype: c[CTYPE].small()?,
        rung: c[RUNG].small()?,
        step: c[STEP].small()?,
        outcome: c[OUTCOME].small()?,
        ruled_rung: c[RULED_RUNG].small()?,
        seat: c[SEAT].small()?,
        respond_by: c[RESPOND_BY].small()?,
        follow_by: c[FOLLOW_BY].small()?,
        demand: amount(&c[DEMAND])?,
        lf_respondent: amount(&c[LF_RESPONDENT])?,
        lf_claimant: amount(&c[LF_CLAIMANT])?,
        executed: amount(&c[EXECUTED])?,
        standby: amount(&c[STANDBY])?,
        ruling: amount(&c[RULING])?,
    })
}

pub fn seat_of(b: &[u8]) -> R<Seat> {
    use crate::sol::src_abi::{
        I_GALEED_VENUE_T_SEAT_COL_ACCEPTED as ACCEPTED, I_GALEED_VENUE_T_SEAT_COL_AMOUNT as AMOUNT, I_GALEED_VENUE_T_SEAT_COL_JUDGE as JUDGE, I_GALEED_VENUE_T_SEAT_COL_PARTIES as PARTIES,
        I_GALEED_VENUE_T_SEAT_COL_RULING_CREDITED as RULING, I_GALEED_VENUE_T_SEAT_COL_STANDBY_CREDITED as STANDBY, I_GALEED_VENUE_T_SEAT_COL_STATE as STATE, I_GALEED_VENUE_T_SEAT_COL_WINDOW_END as END,
        I_GALEED_VENUE_T_SEAT_COL_TERMS_HASH as TERMS, I_GALEED_VENUE_T_SEAT_COL_WINDOW_START as START,
    };
    let v = returned(&sol::SEAT_OF, b)?;
    let c = v[0].items()?;
    Ok(Seat {
        judge: who(&c[JUDGE])?,
        terms_hash: c[TERMS].word()?,
        window_start: c[START].small()?,
        window_end: c[END].small()?,
        accepted: c[ACCEPTED].small()?,
        state: c[STATE].small()?,
        amount: amount(&c[AMOUNT])?,
        standby_credited: amount(&c[STANDBY])?,
        ruling_credited: amount(&c[RULING])?,
        parties: c[PARTIES].items()?.iter().map(who).collect::<R<_>>()?,
    })
}

pub fn panel_frozen(b: &[u8]) -> R<Panel> {
    let v = returned(&sol::PANEL, b)?;
    Ok(Panel {
        root: who(&v[at::MIKNAH_BENCH_PANEL_COL_ROOT])?,
        index: v[at::MIKNAH_BENCH_PANEL_COL_INDEX].small()?,
        hash: v[at::MIKNAH_BENCH_PANEL_COL_HASH].word()?,
        size: v[at::MIKNAH_BENCH_PANEL_COL_SIZE].small()?,
        router: who(&v[at::MIKNAH_BENCH_PANEL_COL_ROUTER])?,
    })
}

pub fn outcome_in(f: &Fun, b: &[u8]) -> R<Outcome> {
    use crate::sol::src_abi::{
        I_GALEED_VENUE_T_OUTCOME_COL_RULING_FEE as FEE, I_GALEED_VENUE_T_OUTCOME_COL_RULING_FEE_FROM as FROM, I_GALEED_VENUE_T_OUTCOME_COL_SHARES as SHARES, I_GALEED_VENUE_T_OUTCOME_COL_STANDBY_FEE as STANDBY,
        I_GALEED_VENUE_T_OUTCOME_COL_STATE as STATE,
    };
    let v = returned(f, b)?;
    let c = v[0].items()?;
    let list = |i: usize| c[i].items()?.iter().map(amount).collect::<R<Vec<_>>>();
    Ok(Outcome { state: c[STATE].small()?, shares: list(SHARES)?, ruling_fee_from: list(FROM)?, standby_fee: amount(&c[STANDBY])?, ruling_fee: amount(&c[FEE])? })
}

pub fn number(f: &Fun, b: &[u8]) -> R<U256> {
    amount(&returned(f, b)?[0])
}

pub fn flag(f: &Fun, b: &[u8]) -> R<bool> {
    returned(f, b)?[0].boolean()
}

pub fn holder(f: &Fun, b: &[u8]) -> R<String> {
    who(&returned(f, b)?[0])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyAt {
    pub current: String,
    pub pending: Option<String>,
    pub entered: bool,
    pub coins: Vec<(String, U256)>,
}

fn coin(token: &str, said: &[u8], by: Agreement) -> R<Option<U256>> {
    match (said.is_empty(), by) {
        (false, _) => number(&sol::ERC20_BALANCE_OF, said).map(Some),
        (true, Agreement::Single) => Err(miknah_chain::Fault::Unread(format!("single 只有一处节点说 {token} 没有代码")).into()),
        (true, _) => Ok(None),
    }
}

pub struct Asked<'a> {
    pub net: &'a Net,
    pub at: u64,
}

impl Asked<'_> {
    pub fn all(&self, asks: &[(String, Vec<u8>)]) -> R<(Vec<Vec<u8>>, Agreement)> {
        let asks: Vec<Ask> = asks.iter().map(|(to, data)| Ask { to: to.clone(), data: data.clone() }).collect();
        let got = multi::read(self.net, &asks, self.at)?;
        let rows = got.value.into_iter().map(|r| r.map_err(|bytes| refused_view(&bytes))).collect::<R<_>>()?;
        Ok((rows, got.agreement))
    }

    pub fn one(&self, to: &str, data: Vec<u8>) -> R<Vec<u8>> {
        let (mut rows, _) = self.all(&[(to.to_string(), data)])?;
        rows.pop().ok_or_else(|| Fault::Form("合批的答是空的".into()))
    }

    pub fn keys_at(&self, keys: &[String], tokens: &[String]) -> R<Vec<KeyAt>> {
        let mut asks = Vec::new();
        for k in keys {
            let book = [call::succession_current(k)?, call::succession_pending(k)?, call::view(&sol::SUCCESSION_ENTERED, &[address("钥", k)?])?];
            asks.extend(book.into_iter().map(|data| (k7::SUCCESSION_BOOK.to_string(), data)));
            for t in tokens {
                asks.push((t.clone(), call::balance_of(k)?));
            }
        }
        let (said, by) = self.all(&asks)?;
        let of = |one: &[Vec<u8>]| {
            let pending = holder(&sol::SUCCESSION_PENDING, &one[1])?;
            let held = tokens.iter().zip(&one[3..]).filter_map(|(t, b)| coin(t, b, by).transpose().map(|x| x.map(|n| (t.clone(), n))));
            Ok(KeyAt { current: holder(&sol::SUCCESSION_CURRENT, &one[0])?, pending: Some(pending).filter(|t| !crate::order::is_zero(t)), entered: flag(&sol::SUCCESSION_ENTERED, &one[2])?, coins: held.collect::<R<_>>()? })
        };
        said.chunks(3 + tokens.len()).map(of).collect()
    }

    pub fn current(&self, key: &str) -> R<String> {
        holder(&sol::SUCCESSION_CURRENT, &self.one(k7::SUCCESSION_BOOK, call::succession_current(key)?)?)
    }

    pub fn entered(&self, key: &str) -> R<bool> {
        flag(&sol::SUCCESSION_ENTERED, &self.one(k7::SUCCESSION_BOOK, call::view(&sol::SUCCESSION_ENTERED, &[address("钥", key)?])?)?)
    }

    pub fn held(&self, tokens: &[String], who: &str) -> R<Vec<R<Option<U256>>>> {
        let asks = tokens.iter().map(|t| Ok(Ask { to: t.clone(), data: call::balance_of(who)? })).collect::<R<Vec<_>>>()?;
        let got = multi::read(self.net, &asks, self.at)?;
        Ok(got.value.into_iter().zip(tokens).map(|(b, t)| coin(t, &b.map_err(|bytes| refused_view(&bytes))?, got.agreement)).collect())
    }

    pub fn held_one(&self, token: &str, who: &str) -> R<Option<U256>> {
        self.held(&[token.to_string()], who)?.pop().ok_or_else(|| Fault::Form("合批的答是空的".into()))?
    }

    pub fn balance(&self, token: &str, of: &str) -> R<U256> {
        number(&sol::ERC20_BALANCE_OF, &self.one(token, call::balance_of(of)?)?)
    }

    pub fn allowance(&self, token: &str, fund: &str) -> R<U256> {
        number(&sol::ERC20_ALLOWANCE, &self.one(token, call::allowance(fund)?)?)
    }

    pub fn on_logic(&self, f: &Fun, vals: &[Val]) -> R<bool> {
        recorded(f, &self.one(k7::LOGIC, call::view(f, vals)?)?)
    }

    pub fn consented(&self, key: &str, digest: &[u8; 32]) -> R<bool> {
        self.on_logic(&sol::CONSENTED, &[address("钥", key)?, Val::B32(*digest)])
    }

    pub fn bound(&self, key: &str, fund: &str) -> R<bool> {
        self.on_logic(&sol::FUNDS, &[address("钥", key)?, address("金库", fund)?])
    }

    pub fn taken(&self, offer_hash: &[u8; 32]) -> R<bool> {
        self.on_logic(&sol::TAKEN, &[Val::B32(*offer_hash)])
    }

    pub fn opened(&self, instances: &[String]) -> R<Vec<bool>> {
        let asks = instances.iter().map(|i| Ok((k7::LOGIC.to_string(), call::view(&sol::IS_OPENED, &[address("合同", i)?])?))).collect::<R<Vec<_>>>()?;
        let (said, _) = self.all(&asks)?;
        said.iter().map(|b| recorded(&sol::IS_OPENED, b)).collect()
    }

    pub fn standing(&self, addr: &str) -> R<Standing> {
        let (code, _) = view::code(self.net, addr, self.at)?;
        Ok(standing_of(&code))
    }

    pub fn instance(&self, addr: &str) -> R<Standing> {
        let by_code = self.standing(addr)?;
        if by_code != Standing::Ours {
            return Ok(by_code);
        }
        Ok(if self.opened(&[addr.to_string()])?[0] { Standing::Ours } else { Standing::Other(NOT_OPENED.to_string()) })
    }

    pub fn outcome_of(&self, deal: &Deal, seat: u64, rung: u64) -> R<Outcome> {
        outcome_in(&sol::OUTCOME_OF, &self.one(&deal.instance, call::view(&sol::OUTCOME_OF, &[Val::B32(deal.id), Val::u64(seat), Val::u64(rung), Val::Bytes(Vec::new())])?)?)
    }

    pub fn owed(&self, deal: &Deal, who: &str) -> R<U256> {
        number(&sol::OWED, &self.one(&deal.instance, call::view(&sol::OWED, &[address("地址", who)?, address("币", &deal.offer().token)?])?)?)
    }

    pub fn account_of(&self, deal: &Deal, who: &str, token: &str) -> R<(String, U256)> {
        let v = returned(&sol::ACCOUNT_OF, &self.one(&deal.instance, call::view(&sol::ACCOUNT_OF, &[address("地址", who)?, address("币", token)?])?)?)?;
        Ok((crate::order::who(&v[at::MIKNAH_ACCOUNT_OF_COL_PAYOUT])?, amount(&v[at::MIKNAH_ACCOUNT_OF_COL_CLAIMABLE])?))
    }

    pub fn due_of(&self, deal: &Deal, n: u64) -> R<(U256, U256, u64)> {
        let v = returned(&sol::DUE_OF, &self.one(&deal.instance, call::view(&sol::DUE_OF, &[Val::u64(n)])?)?)?;
        Ok((amount(&v[at::MIKNAH_BENCH_DUE_OF_COL_D])?, amount(&v[at::MIKNAH_BENCH_DUE_OF_COL_STANDBY])?, v[at::MIKNAH_BENCH_DUE_OF_COL_DUE_AT].small()?))
    }
}

fn recorded(f: &Fun, said: &[u8]) -> R<bool> {
    if said.is_empty() {
        return Err(Fault::refused(STANDARD_ABSENT, None, None, f.name));
    }
    flag(f, said)
}

fn refused_view(bytes: &[u8]) -> Fault {
    let r = Refusal::of(&miknah_chain::said::revert_in(bytes), None);
    Fault::refused(r.name, r.arg, None, "视图拒答")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Ours,
    Absent,
    Other(String),
}

pub const NOT_OPENED: &str = "这个地址上的合约不是由标准合约开出的";

pub fn standing_of(code: &[u8]) -> Standing {
    let got = hex_of(&keccak(code));
    match code {
        [] => Standing::Absent,
        _ if got == k7::PROXY_CODE_HASH => Standing::Ours,
        _ => Standing::Other(got),
    }
}

pub fn live(net: &Net, deal: &Deal, at_block: u64) -> R<Live> {
    crate::mark::mark(crate::mark::FEATURE);
    let asked = Asked { net, at: at_block };
    match asked.standing(&deal.instance)? {
        Standing::Ours => {}
        Standing::Absent => return Err(Fault::refused(NO_CODE, None, None, format!("{} 上还没有这份合同", deal.instance))),
        Standing::Other(got) => return Err(Fault::CodeHash { want: k7::PROXY_CODE_HASH.to_string(), got }),
    }
    let (now, _) = view::now(net, at_block)?;
    let on = |f: &Fun, vals: &[Val]| Ok::<_, Fault>((deal.instance.clone(), call::view(f, vals)?));
    let o = deal.offer();
    let (first, a) = asked.all(&[
        on(&sol::STATUS, &[])?,
        (k7::SUCCESSION_BOOK.to_string(), call::succession_current(&o.serving_key)?),
        (k7::SUCCESSION_BOOK.to_string(), call::succession_current(&deal.terms.paying_key)?),
        (o.token.clone(), call::balance_of(&deal.instance)?),
    ])?;
    let status = status_of(&first[0])?;
    let mut asks = vec![on(&sol::ESCROW, &[])?, on(&sol::HEAD, &[])?, on(&sol::ITEMS, &[])?, on(&sol::PAID_OUT, &[])?, on(&sol::PANEL, &[])?];
    let types = if status.phase == 0 { 0 } else { o.claim_types.len() as u64 };
    for i in 0..types {
        asks.push(on(&sol::TYPE_OF, &[Val::u64(i)])?);
    }
    for i in 0..status.claims {
        asks.push(on(&sol::CLAIM_OF, &[Val::u64(i)])?);
    }
    for i in 0..status.seats {
        asks.push(on(&sol::SEAT_OF, &[Val::B32(deal.id), Val::u64(i)])?);
    }
    let (rest, b) = asked.all(&asks)?;
    let paid = returned(&sol::PAID_OUT, &rest[3])?;
    let (from_claims, from_seats) = (5 + types as usize, 5 + (types + status.claims) as usize);
    Ok(Live {
        now,
        agreement: if a == Agreement::Single || b == Agreement::Single { Agreement::Single } else { Agreement::Agreed },
        escrow: escrow_of(&rest[0])?,
        head: head_of(&rest[1])?,
        items: items_of(&rest[2])?,
        paid_out: [amount(&paid[0])?, amount(&paid[1])?, amount(&paid[2])?],
        panel: panel_frozen(&rest[4])?,
        types: rest[5..from_claims].iter().map(|b| type_of(b)).collect::<R<_>>()?,
        claims: rest[from_claims..from_seats].iter().map(|b| claim_of(b)).collect::<R<_>>()?,
        seats: rest[from_seats..].iter().map(|b| seat_of(b)).collect::<R<_>>()?,
        serving: holder(&sol::SUCCESSION_CURRENT, &first[1])?,
        paying: holder(&sol::SUCCESSION_CURRENT, &first[2])?,
        balance: number(&sol::ERC20_BALANCE_OF, &first[3])?,
        status,
    })
}

#[derive(Clone, Debug)]
pub struct Bytes {
    pub value: Vec<u8>,
    pub agreement: &'static str,
}

pub fn call_raw(net: &Net, to: &str, data: &[u8], at_block: u64) -> R<Bytes> {
    let (hex, r) = view::call(net, to, &hex_of(data), at_block)?;
    Ok(Bytes { value: crate::order::bytes_of("答", &hex)?, agreement: r.agreement.word() })
}

pub fn reverted(f: &Fault) -> bool {
    matches!(f, Fault::Chain { token, detail } if miknah_chain::said::reverted_word(token, detail))
}
