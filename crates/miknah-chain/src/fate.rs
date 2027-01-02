use zikaron_anchor::endpoints::{distinct_places, every, until_enough};
use zikaron_anchor::send::{earlier, Earlier};

use crate::form::topic;
use crate::nodes::Net;
use crate::said::{Fault, R};
use crate::seam::NodeAt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    Included { tx: String, block: u64 },
    Reverted { tx: String, block: u64 },
    Held { tx: String },
    Unused { nonce: u64 },
    Void,
}

pub type Told = Vec<(NodeAt, R<Fate>)>;

pub fn fate(net: &Net, from: &[u8; 20], sent: &[(u64, [u8; 32])]) -> R<Told> {
    crate::seam();
    let (who, txs) = (*from, sent.to_vec());
    let nodes = net.opened()?;
    let names: Vec<NodeAt> = nodes.iter().map(|(url, _)| NodeAt::new(url.as_str())).collect();
    let told = until_enough(nodes, move |(_, mut ep)| Some(earlier(ep.as_mut(), &who, &txs)), || None, every, |t: &Option<Earlier>| t.is_some());
    Ok(names.into_iter().zip(told).map(|(n, t)| (n, one(t.flatten()))).collect())
}

fn one(t: Option<Earlier>) -> R<Fate> {
    Ok(match t {
        Some(Earlier::Included { tx, status: 1, block_number }) => Fate::Included { tx: topic(&tx), block: block_number },
        Some(Earlier::Included { tx, block_number, .. }) => Fate::Reverted { tx: topic(&tx), block: block_number },
        Some(Earlier::Held { tx }) => Fate::Held { tx: topic(&tx) },
        Some(Earlier::Unused { nonce }) => Fate::Unused { nonce },
        Some(Earlier::Void) => Fate::Void,
        Some(Earlier::Unread { said, .. }) => return Err(Fault::Unread(said)),
        None => return Err(Fault::Unread("没等到这一台的答".into())),
    })
}

fn places_saying(told: &Told, of: impl Fn(&Fate) -> bool) -> usize {
    distinct_places(told.iter().filter(|(_, f)| f.as_ref().is_ok_and(&of)).map(|(n, _)| n.written()))
}

pub fn settle(told: &Told, places: usize) -> Option<Fate> {
    let first = |of: fn(&Fate) -> bool| told.iter().filter_map(|(_, f)| f.as_ref().ok()).find(|f| of(f)).cloned();
    if let Some(f) = first(|f| matches!(f, Fate::Included { .. } | Fate::Reverted { .. })) {
        return Some(f);
    }
    if let Some(f) = first(|f| matches!(f, Fate::Held { .. })) {
        return Some(f);
    }
    let need = crate::view::needed(places);
    let (void, unused) = (places_saying(told, |f| *f == Fate::Void), places_saying(told, |f| matches!(f, Fate::Unused { .. })));
    match (void, unused) {
        (v, 0) if v > 0 && v >= need => Some(Fate::Void),
        (0, u) if u > 0 && u >= need => first(|f| matches!(f, Fate::Unused { .. })),
        _ => None,
    }
}

pub fn settle_fate(net: &Net, from: &[u8; 20], sent: &[(u64, [u8; 32])]) -> R<Option<Fate>> {
    Ok(settle(&fate(net, from, sent)?, net.places()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(rows: &[Option<Fate>]) -> Told {
        rows.iter().enumerate().map(|(i, f)| (NodeAt::new(format!("http://127.0.0.1:{}", 9_000 + i)), f.clone().ok_or_else(|| Fault::Unread("x".into())))).collect()
    }

    #[test]
    fn a_send_is_void_only_when_two_places_say_so() {
        let (void, unused, held) = (Some(Fate::Void), Some(Fate::Unused { nonce: 4 }), Some(Fate::Held { tx: "0x1".into() }));
        let landed = Some(Fate::Included { tx: "0x1".into(), block: 7 });
        let reverted = Some(Fate::Reverted { tx: "0x1".into(), block: 7 });
        assert_eq!(settle(&told(&[void.clone(), void.clone()]), 2), void);
        assert_eq!(settle(&told(&[void.clone(), None]), 2), None, "victim: one who pays twice because a single node lost sight of the first payment");
        assert_eq!(settle(&told(&[void.clone(), unused.clone(), unused.clone()]), 3), None, "the nodes differ");
        assert_eq!(settle(&told(&[void.clone()]), 1), void, "one node in the list: its word stands");
        assert_eq!(settle(&told(&[unused.clone(), unused.clone(), None]), 3), unused);
        assert_eq!(settle(&told(&[unused.clone(), None]), 2), None);
        assert_eq!(settle(&told(&[void.clone(), void.clone(), held.clone()]), 3), held, "one node still holds it");
        assert_eq!(settle(&told(&[held, landed.clone(), None]), 3), landed);
        assert_eq!(settle(&told(&[void, reverted.clone()]), 2), reverted);
        assert_eq!(settle(&told(&[None, None]), 2), None);
        for f in [Fate::Void, Fate::Unused { nonce: 4 }] {
            assert_eq!(settle(&told(&[Some(f.clone()), None, Some(f.clone()), None]), 4), Some(f), "two of four say so, and the silent two hold nothing up");
        }
    }
}
