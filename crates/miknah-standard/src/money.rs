use miknah_chain::send::{Again, Deed};
use miknah_chain::Net;
use miknah_literals::constants as k7;
use miknah_terms::derive::keccak;
use miknah_terms::u256::U256;

use crate::abi::{self, Val};
use crate::chain::{call_raw, number, reverted, Asked};
use crate::fault::{Fault, R};
use crate::order::{addr_of, address, args, hex_of, uint};
use crate::sol::{self, Fun};

pub const ERC20_PERMIT: Fun = Fun { name: "permit", sig: "permit(address,address,uint256,uint256,uint8,bytes32,bytes32)", returns: "()" };
pub const ERC20_NONCES: Fun = Fun { name: "nonces", sig: "nonces(address)", returns: "(uint256)" };
pub const ERC20_DOMAIN_SEPARATOR: Fun = Fun { name: "DOMAIN_SEPARATOR", sig: "DOMAIN_SEPARATOR()", returns: "(bytes32)" };
pub const UNI_QUOTE: Fun = Fun { name: "quoteExactInputSingle", sig: "quoteExactInputSingle((address,address,uint256,uint24,uint160))", returns: "(uint256,uint160,uint32,uint256)" };
pub const UNI_SWAP: Fun = Fun { name: "exactInputSingle", sig: "exactInputSingle((address,address,uint24,address,uint256,uint256,uint160))", returns: "(uint256)" };
pub const UNI_MULTICALL: Fun = Fun { name: "multicall", sig: "multicall(uint256,bytes[])", returns: "(bytes[])" };
pub const UNI_UNWRAP: Fun = Fun { name: "unwrapWETH9", sig: "unwrapWETH9(uint256,address)", returns: "()" };
pub const UNI_SELF_PERMIT: Fun = Fun { name: "selfPermitIfNecessary", sig: "selfPermitIfNecessary(address,uint256,uint256,uint8,bytes32,bytes32)", returns: "()" };
pub const WETH_DEPOSIT: Fun = Fun { name: "deposit", sig: "deposit()", returns: "()" };
pub const WETH_WITHDRAW: Fun = Fun { name: "withdraw", sig: "withdraw(uint256)", returns: "()" };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub to: String,
    pub data: Vec<u8>,
}

impl Call {
    pub fn hex(&self) -> String {
        hex_of(&self.data)
    }

    pub fn deed(&self, value: u128, again: Again) -> R<Deed> {
        Ok(Deed { to: addr_of("收件", &self.to)?, value, data: self.data.clone(), again, pushes: 0, route: false })
    }
}

pub fn at(what: &str, addr: &str) -> R<String> {
    Ok(hex_of(&addr_of(what, addr)?))
}

pub fn wei(x: &U256) -> R<u128> {
    x.to_dec().parse().map_err(|_| Fault::Form(format!("{} 超出一笔能带的数额", k7::ether(&x.to_dec()))))
}

pub fn transfer(token: &str, to: &str, amount: &U256) -> R<Call> {
    Ok(Call { to: at("代币", token)?, data: crate::call::transfer(to, amount)? })
}

pub const E_SPENDER_UNLISTED: &str = "不在能被授权的合约之列";

pub fn approve(chain: u64, token: &str, spender: &str, amount: &U256) -> R<Call> {
    if !k7::spender_known(chain, spender) {
        return Err(Fault::Form(format!("{spender} {E_SPENDER_UNLISTED}(第 {chain} 条链)")));
    }
    Ok(Call { to: at("代币", token)?, data: args(&sol::ERC20_APPROVE, &[address("被授权人", spender)?, uint(amount)])? })
}

pub fn allowance(net: &Net, block: u64, token: &str, owner: &str, spender: &str) -> R<U256> {
    let data = args(&sol::ERC20_ALLOWANCE, &[address("持有人", owner)?, address("被授权人", spender)?])?;
    number(&sol::ERC20_ALLOWANCE, &Asked { net, at: block }.one(token, data)?)
}

pub const ROUTER_ITSELF: &str = "0x0000000000000000000000000000000000000002";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Single {
    pub token_in: String,
    pub token_out: String,
    pub fee: u32,
    pub amount_in: U256,
}

fn nonzero(amount: &U256) -> R<()> {
    if amount.is_zero() { Err(Fault::Form("兑换的数额不许为零".into())) } else { Ok(()) }
}

fn ends(s: &Single) -> R<(Val, Val)> {
    Ok((address("付出的币", &s.token_in)?, address("换得的币", &s.token_out)?))
}

pub fn uni_quote(quoter: &str, s: &Single) -> R<Call> {
    nonzero(&s.amount_in)?;
    let (a, b) = ends(s)?;
    Ok(Call { to: at("报价合约", quoter)?, data: args(&UNI_QUOTE, &[Val::Tuple(vec![a, b, uint(&s.amount_in), Val::u64(u64::from(s.fee)), Val::u64(0)])])? })
}

pub fn uni_quoted(out: &[u8]) -> R<(U256, u64)> {
    let v = abi::decode(&abi::tuple_types(UNI_QUOTE.returns)?, out)?;
    let word = |i: usize| v.get(i).ok_or_else(|| Fault::Abi("报价答缺一格".into())).and_then(Val::word);
    Ok((U256::from_be(&word(0)?), v[3].small().unwrap_or(u64::MAX)))
}

pub fn uni_swap_step(s: &Single, recipient: &str, min_out: &U256) -> R<Vec<u8>> {
    nonzero(&s.amount_in)?;
    let (a, b) = ends(s)?;
    args(&UNI_SWAP, &[Val::Tuple(vec![a, b, Val::u64(u64::from(s.fee)), address("收款人", recipient)?, uint(&s.amount_in), uint(min_out), Val::u64(0)])])
}

pub fn uni_unwrap_step(min_out: &U256, recipient: &str) -> R<Vec<u8>> {
    args(&UNI_UNWRAP, &[uint(min_out), address("收款人", recipient)?])
}

pub fn uni_self_permit_step(token: &str, p: &Permit) -> R<Vec<u8>> {
    let [v, r, s] = p.vrs()?;
    args(&UNI_SELF_PERMIT, &[address("币", token)?, uint(&p.value), Val::u64(p.deadline), v, r, s])
}

pub fn uni_multicall(router: &str, deadline: u64, steps: Vec<Vec<u8>>) -> R<Call> {
    if steps.is_empty() {
        return Err(Fault::Form("路由的一笔至少要一步".into()));
    }
    Ok(Call { to: at("路由合约", router)?, data: args(&UNI_MULTICALL, &[Val::u64(deadline), Val::Arr(steps.into_iter().map(Val::Bytes).collect())])? })
}

pub fn weth_deposit(weth: &str) -> R<Call> {
    Ok(Call { to: at("WETH", weth)?, data: args(&WETH_DEPOSIT, &[])? })
}

pub fn weth_withdraw(weth: &str, amount: &U256) -> R<Call> {
    nonzero(amount)?;
    Ok(Call { to: at("WETH", weth)?, data: args(&WETH_WITHDRAW, &[uint(amount)])? })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permit {
    pub owner: String,
    pub spender: String,
    pub value: U256,
    pub deadline: u64,
    pub sig: Vec<u8>,
}

impl Permit {
    fn vrs(&self) -> R<[Val; 3]> {
        let word = |i: usize| self.sig.get(i..i + 32).and_then(|x| <[u8; 32]>::try_from(x).ok());
        match (word(0), word(32), self.sig.get(64), self.sig.len()) {
            (Some(r), Some(s), Some(v), 65) => Ok([Val::u64(if *v < 27 { u64::from(*v) + 27 } else { u64::from(*v) }), Val::B32(r), Val::B32(s)]),
            _ => Err(Fault::Form(format!("permit 签名要 65 字节,给的是 {}", self.sig.len()))),
        }
    }
}

pub const PERMIT_TYPE: &str = "Permit(address owner,address spender,uint256 value,uint256 nonce,uint256 deadline)";

pub fn permit_digest(domain: &[u8; 32], owner: &str, spender: &str, value: &U256, nonce: &[u8; 32], deadline: u64) -> R<[u8; 32]> {
    let body = abi::encode(&[Val::B32(keccak(PERMIT_TYPE.as_bytes())), address("授权人", owner)?, address("被授权人", spender)?, uint(value), Val::B32(*nonce), Val::u64(deadline)]);
    Ok(keccak(&[&[0x19u8, 0x01][..], domain, &keccak(&body)].concat()))
}

pub fn permit(token: &str, p: &Permit) -> R<Call> {
    let [v, r, s] = p.vrs()?;
    Ok(Call { to: at("代币", token)?, data: args(&ERC20_PERMIT, &[address("授权人", &p.owner)?, address("被授权人", &p.spender)?, uint(&p.value), Val::u64(p.deadline), v, r, s])? })
}

pub fn permit_facts(net: &Net, block: u64, token: &str, owner: &str) -> R<Option<([u8; 32], [u8; 32])>> {
    let word = |data: Vec<u8>| -> R<Option<[u8; 32]>> {
        match call_raw(net, token, &data, block) {
            Ok(b) if b.value.len() == 32 => Ok(b.value.try_into().ok()),
            Ok(_) => Ok(None),
            Err(e) if reverted(&e) => Ok(None),
            Err(e) => Err(e),
        }
    };
    let Some(domain) = word(args(&ERC20_DOMAIN_SEPARATOR, &[])?)? else { return Ok(None) };
    Ok(word(args(&ERC20_NONCES, &[address("授权人", owner)?])?)?.map(|nonce| (domain, nonce)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: &str = "0x00000000000000000000000000000000000000c1";
    const COIN: &str = "0x00000000000000000000000000000000000000b1";

    #[test]
    fn the_selectors_are_the_ones_the_pools_the_router_and_weth_answer_to() {
        let hex = |f: Fun| hex_of(&f.selector());
        for (f, want) in [(UNI_QUOTE, "0xc6a5026a"), (UNI_SWAP, "0x04e45aaf"), (UNI_MULTICALL, "0x5ae401dc"), (UNI_UNWRAP, "0x49404b7c"), (UNI_SELF_PERMIT, "0xc2e3140a"), (WETH_DEPOSIT, "0xd0e30db0"), (WETH_WITHDRAW, "0x2e1a7d4d"), (ERC20_PERMIT, "0xd505accf"), (ERC20_NONCES, "0x7ecebe00"), (ERC20_DOMAIN_SEPARATOR, "0x3644e515")] {
            assert_eq!(hex(f), want, "{}", f.name);
        }
    }

    #[test]
    fn a_swap_of_nothing_is_never_built_since_the_router_reads_zero_as_its_own_balance() {
        let one = U256::from_u64;
        let s = Single { token_in: HERE.into(), token_out: COIN.into(), fee: 500, amount_in: U256::ZERO };
        assert!(uni_quote(HERE, &s).is_err() && uni_swap_step(&s, HERE, &one(1)).is_err() && weth_withdraw(HERE, &U256::ZERO).is_err(), "victim: one whose swap of zero would spend the router's whole balance");
        let s = Single { amount_in: one(7), ..s };
        let step = uni_swap_step(&s, ROUTER_ITSELF, &one(5)).expect("built");
        let back = abi::decode(&abi::tuple_types("((address,address,uint24,address,uint256,uint256,uint160))").expect("types"), &step[4..]).expect("decodes");
        let cols = back[0].items().expect("tuple");
        assert_eq!((cols[2].small().expect("fee"), cols[4].word().expect("in")), (500, one(7).to_be()));
        let m = uni_multicall(HERE, 99, vec![step.clone(), uni_unwrap_step(&one(5), HERE).expect("unwrap")]).expect("multicall");
        let got = abi::decode(&abi::tuple_types("(uint256,bytes[])").expect("types"), &m.data[4..]).expect("decodes");
        assert_eq!((m.data[..4].to_vec(), got[1].items().expect("steps").len()), (UNI_MULTICALL.selector().to_vec(), 2));
        let answer = [&one(42).to_be()[..], &[0u8; 64], &one(120_000).to_be()].concat();
        assert_eq!(uni_quoted(&answer).expect("reads"), (one(42), 120_000));
    }

    #[test]
    fn a_wallet_allowance_goes_only_to_a_contract_of_the_closed_list_and_never_to_the_standard() {
        let usdc = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
        for s in k7::spenders(1) {
            assert!(approve(1, usdc, s, &U256::from_u64(5)).is_ok(), "{s}");
        }
        for s in [HERE, k7::LOGIC] {
            assert!(approve(1, usdc, s, &U256::from_u64(5)).is_err(), "victim: one whose coins can be drawn by a contract nobody listed: {s}");
        }
    }

    #[test]
    fn a_permit_signature_is_taken_whole_or_not_at_all() {
        let p = |n: usize, v: u8| Permit { owner: HERE.into(), spender: COIN.into(), value: U256::from_u64(1), deadline: 9, sig: { let mut s = vec![7u8; n]; if let Some(x) = s.last_mut() { *x = v; } s } };
        assert!(permit(COIN, &p(64, 27)).is_err() && permit(COIN, &p(66, 27)).is_err());
        let of = |v: u8| permit(COIN, &p(65, v)).expect("built").data[4 + 32 * 4 + 31];
        assert_eq!((of(0), of(1), of(28)), (27, 28, 28), "victim: one whose signature is refused for the way its last byte is written");
    }
}
