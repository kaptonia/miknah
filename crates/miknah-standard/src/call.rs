use miknah_terms::derive;
use miknah_terms::u256::U256;

use crate::abi::Val;
use crate::fault::R;
use crate::gate::Act;
use crate::order::{address, args, encode_init, encode_register, panel_of, uint, Deal};
use crate::sol::{self, Fun};

fn slot(b: &[u8]) -> Val {
    Val::Bytes(b.to_vec())
}

fn by(p: derive::Party) -> Val {
    Val::u64(p.number())
}

fn claim(f: &Fun, n: u64, sig: &[u8]) -> R<Vec<u8>> {
    args(f, &[Val::u64(n), slot(sig)])
}

pub fn deploy(id: &[u8; 32]) -> Vec<u8> {
    [&id[..], &derive::initcode(&miknah_literals::constants::LOGIC.to_ascii_lowercase())].concat()
}

pub fn of(act: &Act, deal: &Deal) -> R<Vec<u8>> {
    match act {
        Act::Consent { party, digest } => args(&sol::CONSENT, &[address("登记的一方", party)?, Val::B32(*digest)]),
        Act::AcceptFunding { key } => args(&sol::ACCEPT_FUNDING, &[address("绑定到的钥", key)?]),
        Act::Deploy => Ok(deploy(&deal.id)),
        Act::Init(i) => encode_init(i),
        Act::Redraw { members, amanah_hashes } => args(&sol::REDRAW, &panel_of(members, amanah_hashes)?),
        Act::Pay { period } => args(&sol::PAY, &[Val::u64(*period)]),
        Act::Credit { period } => args(&sol::CREDIT, &[Val::u64(*period)]),
        Act::Register { amendment, serving, paying } => encode_register(amendment, serving, paying),
        Act::ClaimOnce { index } => args(&sol::CLAIM_ONCE, &[Val::u64(*index)]),
        Act::FileClaim { filings } => {
            let list = |f: fn(&crate::gate::Filing) -> Val| Val::Arr(filings.iter().map(f).collect());
            args(&sol::FILE_CLAIM, &[list(|f| Val::u64(f.claim_type)), list(|f| Val::u64(f.rung)), list(|f| slot(&f.sig))])
        }
        Act::RespondPay { claim: n, sig } => claim(&sol::RESPOND_PAY, *n, sig),
        Act::Contest { claim: n, sig } => claim(&sol::CONTEST, *n, sig),
        Act::FollowUp { claim: n, sig } => claim(&sol::FOLLOW_UP, *n, sig),
        Act::Settle { claim, amount, expiry, serving, paying } => args(&sol::SETTLE, &[Val::u64(*claim), uint(amount), Val::u64(*expiry), slot(serving), slot(paying)]),
        Act::AdvanceClaim { claim } => args(&sol::ADVANCE_CLAIM, &[Val::u64(*claim)]),
        Act::Advance { seat } => args(&sol::ADVANCE, &[Val::B32(deal.id), Val::u64(*seat)]),
        Act::Terminate { by: side, sig } => args(&sol::TERMINATE, &[by(*side), slot(sig)]),
        Act::Release { serving, paying } => args(&sol::RELEASE, &[slot(serving), slot(paying)]),
        Act::Sweep { who, token } => args(&sol::SWEEP, &[address("取回给谁", who)?, address("取回的币", token)?]),
        Act::Commit { manifest } => args(&sol::COMMIT, &[Val::B32(deal.id), Val::B32(*manifest)]),
    }
}

pub fn view(f: &Fun, vals: &[Val]) -> R<Vec<u8>> {
    args(f, vals)
}

pub fn feed_latest_round() -> R<Vec<u8>> {
    args(&sol::FEED_LATEST_ROUND, &[])
}

pub fn feed_decimals() -> R<Vec<u8>> {
    args(&sol::FEED_DECIMALS, &[])
}

pub fn succession_current(who: &str) -> R<Vec<u8>> {
    args(&sol::SUCCESSION_CURRENT, &[address("钥", who)?])
}

pub fn succession_root(who: &str) -> R<Vec<u8>> {
    args(&sol::SUCCESSION_ROOT, &[address("钥", who)?])
}

pub fn succession_pending(who: &str) -> R<Vec<u8>> {
    args(&sol::SUCCESSION_PENDING, &[address("钥", who)?])
}

pub fn succession_declare(to: &str) -> R<Vec<u8>> {
    args(&sol::SUCCESSION_DECLARE, &[address("新钥", to)?])
}

pub fn succession_accede(holder: &str) -> R<Vec<u8>> {
    args(&sol::SUCCESSION_ACCEDE, &[address("旧钥", holder)?])
}

pub fn approve(amount: &U256) -> R<Vec<u8>> {
    args(&sol::ERC20_APPROVE, &[address("标准合约", miknah_literals::constants::LOGIC)?, uint(amount)])
}

pub fn transfer(to: &str, amount: &U256) -> R<Vec<u8>> {
    args(&sol::ERC20_TRANSFER, &[address("收款", to)?, uint(amount)])
}

pub fn allowance(owner: &str) -> R<Vec<u8>> {
    args(&sol::ERC20_ALLOWANCE, &[address("金库", owner)?, address("标准合约", miknah_literals::constants::LOGIC)?])
}

pub fn balance_of(who: &str) -> R<Vec<u8>> {
    args(&sol::ERC20_BALANCE_OF, &[address("持有人", who)?])
}
