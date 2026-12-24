use core::cmp::Ordering::{Greater, Less};

use miknah_link::pack::{pack, Pack};
use miknah_literals::constants::OWN_PERIOD_ITEMS_MAX;
use miknah_terms::derive::Party;
use miknah_terms::fee::{escrow, escrow_of, periodic, Escrow, Held};
use miknah_terms::num::{product, sum};
use miknah_terms::quote::Quote;
use miknah_terms::sig::{verify, Answer};
use miknah_terms::u256::U256;

use crate::doc::{Amendment, Form};
use crate::envelope::envelope;
use crate::token::{up, Fault, Token};
use crate::wide::Wide;

#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub quote: &'a Quote,
    pub period: u64,
    pub in_advance: bool,
    pub serving_row_by: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head {
    pub seq: u64,
    pub hash: [u8; 32],
    pub dues: U256,
    pub own: Vec<(U256, u64)>,
    pub refs: u64,
    pub paying_total: Option<U256>,
    pub serving_total: Option<U256>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Figures {
    pub dues: U256,
    pub counted: U256,
    pub escrow: Escrow,
    pub paying_net: Option<Wide>,
    pub serving_net: Option<Wide>,
}

fn counted_dues(dues: &U256, own: &[(U256, u64)], period: u64) -> Option<U256> {
    own.iter().try_fold(*dues, |so_far, (amount, each)| sum(&so_far, &periodic(amount, *each, period).ok()?))
}

fn net(total: Option<U256>, before: Option<U256>, brought: &Wide) -> Result<Option<Wide>, Token> {
    let (Some(total), Some(before)) = (total, before) else { return Ok(None) };
    let brought = brought.or_zero();
    let net = Wide::of(&total).less(&Wide::of(&before)).plus(&brought);
    if net.is_negative() || net.narrow().is_some() { Ok(Some(net)) } else { Err(Token::ChainOverflow) }
}

pub fn register(g: &Ground<'_>, head: &Head, a: &Amendment) -> Result<(Head, Figures), Token> {
    if a.seq != head.seq + 1 {
        return Err(Token::ChainSeq);
    }
    if a.prev != head.hash {
        return Err(Token::ChainPrev);
    }
    if a.refs_remove.iter().any(|i| *i >= head.refs) {
        return Err(Token::ChainRefs);
    }
    let mut own = head.own.clone();
    let (mut dues, mut once) = (Wide::of(&head.dues), Wide::ZERO);
    for item in &a.items {
        match item.form {
            Form::Once { .. } => once = once.plus(&Wide::signed(&item.amount)),
            Form::Base => dues = dues.plus(&Wide::signed(&item.amount)),
            Form::Own { period } => own.push((item.amount.size(), period)),
        }
    }
    if own.len() > OWN_PERIOD_ITEMS_MAX {
        return Err(Token::ChainItems);
    }
    if dues.is_negative() {
        return Err(Token::ChainDues);
    }
    let counted_on = &own[..];
    let held = dues.narrow().and_then(|dues| {
        let counted = counted_dues(&dues, counted_on, g.period)?;
        let deposit = a.deposit_extra.added_to(&product(&counted, a.deposit_periods)?)?;
        (deposit.cmp_u(&counted) != Less).then_some((dues, counted))
    });
    let (dues, counted) = held.ok_or(Token::ChainDeposit)?;
    if g.in_advance && a.bond.is_zero() {
        return Err(Token::ChainBond);
    }
    if g.quote.direct() && !g.quote.amount_cap.is_zero() && dues.cmp_u(&g.quote.amount_cap) == Greater {
        return Err(Token::ChainCap);
    }
    let escrow = escrow_of(&Held { quote: g.quote, fee: &dues, counted: &counted, deposit_periods: a.deposit_periods, deposit_extra: &a.deposit_extra, bond: &a.bond, serving_row_by: g.serving_row_by })
        .map_err(|_| Token::ChainOverflow)?;
    if !once.is_int256() {
        return Err(Token::ChainOverflow);
    }
    let paying_net = net(escrow.paying_total, head.paying_total, &once)?;
    let serving_net = net(escrow.serving_total, head.serving_total, &once.negated())?;
    let after = Head {
        seq: a.seq,
        hash: a.hash,
        dues,
        own,
        refs: head.refs - a.refs_remove.len() as u64 + a.refs_add.len() as u64,
        paying_total: escrow.paying_total,
        serving_total: escrow.serving_total,
    };
    Ok((after, Figures { dues, counted, escrow, paying_net, serving_net }))
}

#[derive(Clone, Copy, Debug)]
pub struct Link<'a> {
    pub envelope: &'a [u8],
    pub serving_key: &'a str,
    pub paying_key: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub seq: u64,
    pub hash: Option<[u8; 32]>,
    pub digest: Option<[u8; 32]>,
    pub serving: Option<Answer>,
    pub paying: Option<Answer>,
    pub figures: Figures,
    pub refs: u64,
}

#[derive(Clone, Debug)]
pub struct Chain {
    pub pack: Pack,
    pub rows: Vec<Row>,
    pub head: Head,
}

pub fn chain(p: &[u8], links: &[Link<'_>]) -> Result<Chain, Fault> {
    over(pack(p).map_err(|f| Fault::new(Token::ChainPack).with_inner(up(f)))?, links)
}

pub fn over(pack: Pack, links: &[Link<'_>]) -> Result<Chain, Fault> {
    let (rows, head) = walked(&pack, links)?;
    Ok(Chain { pack, rows, head })
}

fn walked(pack: &Pack, links: &[Link<'_>]) -> Result<(Vec<Row>, Head), Fault> {
    let t = &pack.payload.terms;
    let g = Ground { quote: pack.quote(), period: t.period, in_advance: t.in_advance, serving_row_by: t.serving_row_by };
    let held = escrow(t, pack.receipt.pick).map_err(|f| Fault::new(Token::ChainPack).with_inner(up(f)))?;
    let mut head = Head { seq: 0, hash: t.terms_hash, dues: t.fee, own: Vec::new(), refs: t.refs.len() as u64, paying_total: held.paying_total, serving_total: held.serving_total };
    let at_the_head = |x: Option<U256>| x.map(|x| Wide::of(&x));
    let mut rows = vec![Row {
        seq: 0,
        hash: None,
        digest: None,
        serving: Some(pack.bound.serving),
        paying: Some(pack.bound.paying),
        figures: Figures { dues: t.fee, counted: t.fee, escrow: held, paying_net: at_the_head(held.paying_total), serving_net: at_the_head(held.serving_total) },
        refs: head.refs,
    }];
    for (i, link) in links.iter().enumerate() {
        let (row, after) = linked(pack, &g, &head, link, i + 1 == links.len()).map_err(|f| f.with_index(i))?;
        rows.push(row);
        head = after;
    }
    Ok((rows, head))
}

fn linked(pack: &Pack, g: &Ground<'_>, head: &Head, link: &Link<'_>, last: bool) -> Result<(Row, Head), Fault> {
    let e = envelope(link.envelope).map_err(|f| Fault::new(Token::ChainEnvelope).with_inner(f))?;
    let a = &e.amendment;
    if a.chain_id != pack.chain_id() || a.instance != pack.bound.instance {
        return Err(Fault::new(Token::ChainInstance));
    }
    let (after, figures) = register(g, head, a).map_err(Fault::new)?;
    let digest = a.digest();
    let consent = |side: Party, slot: &Option<String>, key: &str| match slot {
        Some(slot) => verify(&digest, slot, key).map(Some).map_err(|f| Fault { side: Some(side), ..Fault::new(Token::ChainSig).with_inner(up(f)) }),
        _ => Ok(None),
    };
    let serving = consent(Party::Serving, &e.serving_sig, link.serving_key)?;
    let paying = consent(Party::Paying, &e.paying_sig, link.paying_key)?;
    if !e.is_complete() && !last {
        return Err(Fault::new(Token::ChainOpen));
    }
    Ok((Row { seq: a.seq, hash: Some(a.hash), digest: Some(digest), serving, paying, figures, refs: after.refs }, after))
}
