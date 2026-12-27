use miknah_addrbook::{same, Entry, Hit, Related};

const HEAD: usize = 6;
const TAIL: usize = 4;

fn looks(a: &str) -> Option<(String, String)> {
    let a = a.trim().to_ascii_lowercase();
    (miknah_addrbook::shape_ok(&a)).then(|| (a[..HEAD].to_string(), a[a.len() - TAIL..].to_string()))
}

pub fn near<'a>(book: &'a [Entry], seen: &'a [Related], address: &str) -> Option<(&'a str, &'a str)> {
    let mine = looks(address)?;
    let like = |a: &str| !same(a, address) && looks(a).is_some_and(|x| x == mine);
    if miknah_addrbook::named(book, address).is_some() {
        return None;
    }
    let named = book.iter().find(|e| like(&e.address)).map(|e| (e.address.as_str(), e.label.as_str()));
    named.or_else(|| seen.iter().find(|r| like(&r.address)).map(|r| (r.address.as_str(), r.number.as_str())))
}

pub fn unlabelled(book: &[Entry], seen: &[Related], q: &str) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for r in seen.iter().filter(|r| miknah_addrbook::named(book, &r.address).is_none()) {
        match out.iter_mut().find(|h| same(&h.entry.address, &r.address)) {
            Some(h) => h.orders.push(r.clone()),
            None => out.push(Hit { entry: Entry { address: r.address.to_ascii_lowercase(), label: String::new() }, orders: vec![r.clone()] }),
        }
    }
    let said = |h: &Hit| h.orders.iter().any(|r| crate::table::hit(q, &[&r.number, &r.instance])) || crate::table::hit(q, &[&h.entry.address]);
    out.retain(|h| q.trim().is_empty() || said(h));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "0x1234567890abcdef1234567890abcdef12345678";

    #[test]
    fn an_address_that_only_looks_like_a_known_one_is_named_beside_it() {
        let like = "0x1234ffffffffffffffffffffffffffffffff5678";
        let book = [Entry { address: A.into(), label: "小林".into() }];
        assert_eq!(near(&book, &[], like), Some((A, "小林")), "victim: one who pastes an address made to look like the one he paid before");
        assert_eq!((near(&book, &[], A), near(&book, &[], "0x12"), near(&book, &[], "0x1234ffffffffffffffffffffffffffffffff5679")), (None, None, None));
        let seen = [Related { address: A.into(), chain: 1, instance: "0xcc".into(), number: "OP · 0xcc".into() }];
        assert_eq!(near(&[], &seen, like), Some((A, "OP · 0xcc")));
    }

    #[test]
    fn an_address_met_in_a_contract_stands_apart_until_it_has_a_name() {
        let r = |a: &str, n: &str| Related { address: a.into(), chain: 1, instance: format!("0x{n}"), number: n.into() };
        let seen = [r(A, "one"), r(A, "two"), r("0x9999999999999999999999999999999999999999", "three")];
        let rows = unlabelled(&[], &seen, "");
        assert_eq!(rows.iter().map(|h| h.orders.len()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(unlabelled(&[Entry { address: A.into(), label: "小林".into() }], &seen, "").len(), 1);
        assert_eq!(unlabelled(&[], &seen, "THREE").len(), 1);
    }
}
