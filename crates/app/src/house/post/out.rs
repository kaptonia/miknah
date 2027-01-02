use miknah_literals::json::Out;

pub fn get<'a>(o: &'a Out, k: &str) -> Option<&'a Out> {
    match o {
        Out::O(m) => m.iter().find(|(n, _)| *n == k).map(|(_, v)| v),
        _ => None,
    }
}

pub fn part(o: &Out, k: &str) -> Out {
    get(o, k).cloned().unwrap_or(Out::Null)
}

pub fn text(o: &Out, k: &str) -> String {
    match get(o, k) {
        Some(Out::S(x)) => x.clone(),
        _ => String::new(),
    }
}

pub fn num(o: &Out, k: &str) -> u64 {
    match get(o, k) {
        Some(Out::N(n)) => *n,
        _ => 0,
    }
}

pub fn flag(o: &Out, k: &str) -> bool {
    matches!(get(o, k), Some(Out::B(true)))
}

pub fn list<'a>(o: &'a Out, k: &str) -> &'a [Out] {
    match get(o, k) {
        Some(Out::A(v)) => v,
        _ => &[],
    }
}
