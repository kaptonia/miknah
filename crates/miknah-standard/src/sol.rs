use miknah_terms as k2;

pub mod src_abi {
    include!(concat!(env!("OUT_DIR"), "/abi_gen.rs"));
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fun {
    pub name: &'static str,
    pub sig: &'static str,
    pub returns: &'static str,
}

impl Fun {
    pub fn selector(&self) -> [u8; 4] {
        let h = k2::derive::keccak(self.sig.as_bytes());
        [h[0], h[1], h[2], h[3]]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ev {
    pub name: &'static str,
    pub sig: &'static str,
    pub indexed: &'static [bool],
}

impl Ev {
    pub fn topic0(&self) -> [u8; 32] {
        k2::derive::keccak(self.sig.as_bytes())
    }

    pub fn topics(&self) -> usize {
        self.indexed.iter().filter(|x| **x).count()
    }
}

const fn named(sig: &'static str) -> &'static str {
    let b = sig.as_bytes();
    let mut i = 0;
    while i < b.len() && b[i] != b'(' {
        i += 1;
    }
    sig.split_at(i).0
}

macro_rules! funs {
    ($($at:ident = $sig:ident, $returns:ident;)*) => {
        $(pub const $at: Fun = Fun { name: named(src_abi::$sig), sig: src_abi::$sig, returns: src_abi::$returns };)*
    };
}

macro_rules! evs {
    ($($at:ident = $sig:ident, $indexed:ident;)*) => {
        $(pub const $at: Ev = Ev { name: named(src_abi::$sig), sig: src_abi::$sig, indexed: src_abi::$indexed };)*
    };
}

funs! {
    CONSENT = MIKNAH_CONSENT, MIKNAH_CONSENT_RETURNS;
    ACCEPT_FUNDING = MIKNAH_ACCEPT_FUNDING, MIKNAH_ACCEPT_FUNDING_RETURNS;
    INIT = MIKNAH_INIT, MIKNAH_INIT_RETURNS;
    REDRAW = MIKNAH_REDRAW, MIKNAH_REDRAW_RETURNS;
    COMMIT = MIKNAH_COMMIT, MIKNAH_COMMIT_RETURNS;
    ADVANCE = MIKNAH_ADVANCE, MIKNAH_ADVANCE_RETURNS;
    SWEEP = MIKNAH_SWEEP, MIKNAH_SWEEP_RETURNS;
    PAY = MIKNAH_TERM_PAY, MIKNAH_TERM_PAY_RETURNS;
    CREDIT = MIKNAH_TERM_CREDIT, MIKNAH_TERM_CREDIT_RETURNS;
    REGISTER = MIKNAH_TERM_REGISTER, MIKNAH_TERM_REGISTER_RETURNS;
    CLAIM_ONCE = MIKNAH_TERM_CLAIM_ONCE, MIKNAH_TERM_CLAIM_ONCE_RETURNS;
    FILE_CLAIM = MIKNAH_TERM_FILE_CLAIM, MIKNAH_TERM_FILE_CLAIM_RETURNS;
    RESPOND_PAY = MIKNAH_TERM_RESPOND_PAY, MIKNAH_TERM_RESPOND_PAY_RETURNS;
    CONTEST = MIKNAH_TERM_CONTEST, MIKNAH_TERM_CONTEST_RETURNS;
    FOLLOW_UP = MIKNAH_TERM_FOLLOW_UP, MIKNAH_TERM_FOLLOW_UP_RETURNS;
    SETTLE = MIKNAH_TERM_SETTLE, MIKNAH_TERM_SETTLE_RETURNS;
    ADVANCE_CLAIM = MIKNAH_TERM_ADVANCE_CLAIM, MIKNAH_TERM_ADVANCE_CLAIM_RETURNS;
    TERMINATE = MIKNAH_TERM_TERMINATE, MIKNAH_TERM_TERMINATE_RETURNS;
    RELEASE = MIKNAH_TERM_RELEASE, MIKNAH_TERM_RELEASE_RETURNS;

    STATUS = MIKNAH_BENCH_STATUS, MIKNAH_BENCH_STATUS_RETURNS;
    ESCROW = MIKNAH_BENCH_ESCROW, MIKNAH_BENCH_ESCROW_RETURNS;
    HEAD = MIKNAH_BENCH_HEAD, MIKNAH_BENCH_HEAD_RETURNS;
    ITEMS = MIKNAH_BENCH_ITEMS, MIKNAH_BENCH_ITEMS_RETURNS;
    DUE_OF = MIKNAH_BENCH_DUE_OF, MIKNAH_BENCH_DUE_OF_RETURNS;
    CLAIM_OF = MIKNAH_BENCH_CLAIM_OF, MIKNAH_BENCH_CLAIM_OF_RETURNS;
    TYPE_OF = MIKNAH_BENCH_TYPE_OF, MIKNAH_BENCH_TYPE_OF_RETURNS;
    PANEL = MIKNAH_BENCH_PANEL, MIKNAH_BENCH_PANEL_RETURNS;
    PAID_OUT = MIKNAH_BENCH_PAID_OUT, MIKNAH_BENCH_PAID_OUT_RETURNS;
    SEAT_OF = MIKNAH_SEAT_OF, MIKNAH_SEAT_OF_RETURNS;
    OUTCOME_OF = MIKNAH_OUTCOME_OF, MIKNAH_OUTCOME_OF_RETURNS;
    ADVANCE_OF = MIKNAH_ADVANCE_OF, MIKNAH_ADVANCE_OF_RETURNS;
    OWED = MIKNAH_OWED, MIKNAH_OWED_RETURNS;
    ACCOUNT_OF = MIKNAH_ACCOUNT_OF, MIKNAH_ACCOUNT_OF_RETURNS;
    CONSENTED = MIKNAH_CONSENTED, MIKNAH_CONSENTED_RETURNS;
    FUNDS = MIKNAH_FUNDS, MIKNAH_FUNDS_RETURNS;
    TAKEN = MIKNAH_TAKEN, MIKNAH_TAKEN_RETURNS;
    IS_OPENED = MIKNAH_OPENED, MIKNAH_OPENED_RETURNS;
    QUOTE_TYPE = MIKNAH_QUOTE_TYPE, MIKNAH_QUOTE_TYPE_RETURNS;
    EXTRA_TYPE = MIKNAH_EXTRA_TYPE, MIKNAH_EXTRA_TYPE_RETURNS;
    PARTY_ROLES = MIKNAH_PARTY_ROLES, MIKNAH_PARTY_ROLES_RETURNS;
    SUCCESSION_BOOK = MIKNAH_SUCCESSION_BOOK, MIKNAH_SUCCESSION_BOOK_RETURNS;
    ROUTE_GAS = MIKNAH_ROUTE_GAS, MIKNAH_ROUTE_GAS_RETURNS;
    PANEL_BOOK = MIKNAH_PANEL_BOOK, MIKNAH_PANEL_BOOK_RETURNS;
    MODULES = MIKNAH_MODULES, MIKNAH_MODULES_RETURNS;
    LOGIC = MIKNAH_LOGIC, MIKNAH_LOGIC_RETURNS;
    PROXY_CODEHASH = MIKNAH_PROXY_CODEHASH, MIKNAH_PROXY_CODEHASH_RETURNS;

    VERIFIER_PANEL = MIKNAH_VERIFIER_PANEL, MIKNAH_VERIFIER_PANEL_RETURNS;
    BOOK_COUNT = MIKNAH_PANEL_BOOK_COUNT, MIKNAH_PANEL_BOOK_COUNT_RETURNS;
    BOOK_PANEL_AT = MIKNAH_PANEL_BOOK_PANEL_AT, MIKNAH_PANEL_BOOK_PANEL_AT_RETURNS;

    SUCCESSION_CURRENT = GALEED_SUCCESSION_BOOK_CURRENT, GALEED_SUCCESSION_BOOK_CURRENT_RETURNS;
    SUCCESSION_ROOT = GALEED_SUCCESSION_BOOK_ROOT, GALEED_SUCCESSION_BOOK_ROOT_RETURNS;
    SUCCESSION_PENDING = GALEED_SUCCESSION_BOOK_PENDING, GALEED_SUCCESSION_BOOK_PENDING_RETURNS;
    SUCCESSION_ENTERED = GALEED_SUCCESSION_BOOK_ENTERED, GALEED_SUCCESSION_BOOK_ENTERED_RETURNS;
    SUCCESSION_DECLARE = GALEED_SUCCESSION_BOOK_DECLARE, GALEED_SUCCESSION_BOOK_DECLARE_RETURNS;
    SUCCESSION_ACCEDE = GALEED_SUCCESSION_BOOK_ACCEDE, GALEED_SUCCESSION_BOOK_ACCEDE_RETURNS;

    ERC20_BALANCE_OF = IERC20_BALANCE_OF, IERC20_BALANCE_OF_RETURNS;
    ERC20_DECIMALS = IERC20_DECIMALS, IERC20_DECIMALS_RETURNS;
    ERC20_TRANSFER = IERC20_TRANSFER, IERC20_TRANSFER_RETURNS;
    FEED_DECIMALS = I_PRICE_FEED_DECIMALS, I_PRICE_FEED_DECIMALS_RETURNS;
    FEED_LATEST_ROUND = I_PRICE_FEED_LATEST_ROUND_DATA, I_PRICE_FEED_LATEST_ROUND_DATA_RETURNS;
}

pub const LOGIC_ACTS: [Fun; 1] = [CONSENT];
pub const INSTANCE_ACTS: [Fun; 9] = [CREDIT, FILE_CLAIM, RESPOND_PAY, CONTEST, FOLLOW_UP, SETTLE, TERMINATE, RELEASE, COMMIT];
pub const BOOK_ACTS: [Fun; 2] = [SUCCESSION_DECLARE, SUCCESSION_ACCEDE];

pub const ERC20_ALLOWANCE: Fun = Fun { name: "allowance", sig: "allowance(address,address)", returns: "(uint256)" };
pub const ERC20_APPROVE: Fun = Fun { name: "approve", sig: "approve(address,uint256)", returns: "(bool)" };

evs! {
    OPENED = MIKNAH_STORE_EV_OPENED, MIKNAH_STORE_EV_OPENED_INDEXED;
    PRICED = MIKNAH_STORE_EV_PRICED, MIKNAH_STORE_EV_PRICED_INDEXED;
    PANEL_FROZEN = MIKNAH_STORE_EV_PANEL_FROZEN, MIKNAH_STORE_EV_PANEL_FROZEN_INDEXED;
    DRAW_ARMED = MIKNAH_STORE_EV_DRAW_ARMED, MIKNAH_STORE_EV_DRAW_ARMED_INDEXED;
    ACTIVATED = MIKNAH_STORE_EV_ACTIVATED, MIKNAH_STORE_EV_ACTIVATED_INDEXED;
    PERIOD_PAID = MIKNAH_STORE_EV_PERIOD_PAID, MIKNAH_STORE_EV_PERIOD_PAID_INDEXED;
    STANDBY_SETTLED = MIKNAH_STORE_EV_STANDBY_SETTLED, MIKNAH_STORE_EV_STANDBY_SETTLED_INDEXED;
    REGISTERED = MIKNAH_STORE_EV_REGISTERED, MIKNAH_STORE_EV_REGISTERED_INDEXED;
    ONCE_CREDITED = MIKNAH_STORE_EV_ONCE_CREDITED, MIKNAH_STORE_EV_ONCE_CREDITED_INDEXED;
    NOTICED = MIKNAH_STORE_EV_NOTICED, MIKNAH_STORE_EV_NOTICED_INDEXED;
    TERM_STOPPED = MIKNAH_STORE_EV_TERM_STOPPED, MIKNAH_STORE_EV_TERM_STOPPED_INDEXED;
    CLAIM_FILED = MIKNAH_STORE_EV_CLAIM_FILED, MIKNAH_STORE_EV_CLAIM_FILED_INDEXED;
    CLAIM_CONTESTED = MIKNAH_STORE_EV_CLAIM_CONTESTED, MIKNAH_STORE_EV_CLAIM_CONTESTED_INDEXED;
    CLAIM_FOLLOWED_UP = MIKNAH_STORE_EV_CLAIM_FOLLOWED_UP, MIKNAH_STORE_EV_CLAIM_FOLLOWED_UP_INDEXED;
    CLAIM_ENDED = MIKNAH_STORE_EV_CLAIM_ENDED, MIKNAH_STORE_EV_CLAIM_ENDED_INDEXED;
    OVERDUE_PAID = MIKNAH_STORE_EV_OVERDUE_PAID, MIKNAH_STORE_EV_OVERDUE_PAID_INDEXED;
    JUDGE_LEFT = MIKNAH_STORE_EV_JUDGE_LEFT, MIKNAH_STORE_EV_JUDGE_LEFT_INDEXED;
    NO_JUDGE = MIKNAH_STORE_EV_NO_JUDGE, MIKNAH_STORE_EV_NO_JUDGE_INDEXED;
    CLOSED = MIKNAH_STORE_EV_CLOSED, MIKNAH_STORE_EV_CLOSED_INDEXED;
    SWEPT = MIKNAH_STORE_EV_SWEPT, MIKNAH_STORE_EV_SWEPT_INDEXED;
    CONSENTED_EV = MIKNAH_STORE_EV_CONSENTED, MIKNAH_STORE_EV_CONSENTED_INDEXED;
    PULLED_EV = MIKNAH_STORE_EV_PULLED, MIKNAH_STORE_EV_PULLED_INDEXED;
    FUND_BOUND_EV = MIKNAH_STORE_EV_FUND_BOUND, MIKNAH_STORE_EV_FUND_BOUND_INDEXED;
    SEATED = I_GALEED_VENUE_EV_SEATED, I_GALEED_VENUE_EV_SEATED_INDEXED;
    COMMITTED = I_GALEED_VENUE_EV_COMMITTED, I_GALEED_VENUE_EV_COMMITTED_INDEXED;
    ANCHORED = I_GALEED_VENUE_EV_ANCHORED, I_GALEED_VENUE_EV_ANCHORED_INDEXED;
    ENGAGED = MIKNAH_PANEL_BOOK_EV_ENGAGED, MIKNAH_PANEL_BOOK_EV_ENGAGED_INDEXED;
    PUBLISHED = GALEED_REGISTRY_EV_PUBLISHED, GALEED_REGISTRY_EV_PUBLISHED_INDEXED;
    STATUS_CHANGED = GALEED_REGISTRY_EV_STATUS_CHANGED, GALEED_REGISTRY_EV_STATUS_CHANGED_INDEXED;
    BOOK_DECLARED = GALEED_SUCCESSION_BOOK_EV_DECLARED, GALEED_SUCCESSION_BOOK_EV_DECLARED_INDEXED;
    BOOK_ACCEDED = GALEED_SUCCESSION_BOOK_EV_ACCEDED, GALEED_SUCCESSION_BOOK_EV_ACCEDED_INDEXED;
}

pub const STANDARD_EVENTS: [Ev; 27] = [
    OPENED, PRICED, PANEL_FROZEN, DRAW_ARMED, ACTIVATED, PERIOD_PAID, STANDBY_SETTLED, REGISTERED, ONCE_CREDITED, NOTICED, TERM_STOPPED, CLAIM_FILED, CLAIM_CONTESTED, CLAIM_FOLLOWED_UP,
    CLAIM_ENDED, OVERDUE_PAID, JUDGE_LEFT, NO_JUDGE, CLOSED, SWEPT, CONSENTED_EV, PULLED_EV, FUND_BOUND_EV, SEATED, COMMITTED, ANCHORED, ENGAGED,
];

pub const RECORD_EVENTS: [Ev; 4] = [PUBLISHED, STATUS_CHANGED, BOOK_DECLARED, BOOK_ACCEDED];

pub fn event_by_topic(t0: &[u8; 32]) -> Option<Ev> {
    STANDARD_EVENTS.into_iter().chain(RECORD_EVENTS).find(|e| &e.topic0() == t0)
}


#[cfg(test)]
#[path = "../solsrc.rs"]
#[allow(dead_code)]
mod solsrc;

#[cfg(test)]
mod tests {
    use super::*;

    fn source(rel: &str) -> String {
        let at = concat!(env!("CARGO_MANIFEST_DIR"), "/../../base/");
        std::fs::read_to_string(format!("{at}{rel}")).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    const OWN: [&str; 6] = ["Miknah", "MiknahStore", "MiknahVerifier", "MiknahPanelBook", "MiknahTerm", "MiknahBench"];

    fn declared(kind: &str, contract: &str) -> Vec<String> {
        let plain = solsrc::blank(&source(&format!("miknah-standard/src/{contract}.sol")));
        let words: Vec<&str> = plain.split(|c: char| c.is_whitespace() || c == '(').filter(|w| !w.is_empty()).collect();
        let mut out = Vec::new();
        for (i, w) in words.windows(2).enumerate() {
            if w[0] == kind && w[1].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                let upto = words[i..].iter().position(|x| x.ends_with('{') || x.ends_with(';')).map_or(words.len(), |n| i + n + 1);
                let head = &words[i..upto];
                if kind != "function" || head.iter().any(|x| matches!(x.trim_end_matches(['{', ';']), "external" | "public")) {
                    out.push(w[1].to_string());
                }
            }
        }
        out.sort();
        out
    }

    fn generated(kind: &str, contract: &str) -> Vec<String> {
        let mut v: Vec<String> = src_abi::ITEMS.iter().filter(|(c, k, _, _)| *c == contract && *k == kind).map(|(_, _, sig, _)| sig.split('(').next().unwrap().to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn every_function_event_and_error_the_sources_declare_is_in_the_table_once() {
        let count = |kind: &str| -> Vec<usize> { OWN.iter().map(|c| generated(kind, c).len()).collect() };
        assert_eq!(count("function"), [33, 0, 13, 5, 12, 15], "the logic's thirty-one and its two constants, the verifier, the panel book, the two modules");
        assert_eq!(count("event"), [0, 23, 0, 1, 0, 0]);
        assert_eq!(count("error"), [0, 41, 10, 8, 0, 0]);
        for c in OWN {
            for kind in ["function", "event", "error"] {
                let mut read = declared(kind, c);
                if (kind, c) == ("function", "Miknah") {
                    read.extend(["LOGIC".to_string(), "PROXY_CODEHASH".to_string()]);
                    read.sort();
                }
                assert_eq!(generated(kind, c), read, "{c}: {kind}");
            }
        }
        let venue: Vec<&str> = src_abi::ITEMS.iter().filter(|(c, k, _, _)| *c == "IGaleedVenue" && *k == "event").map(|(_, _, s, _)| *s).collect();
        assert_eq!(venue, [SEATED.sig, COMMITTED.sig, ANCHORED.sig]);
        let mut events: Vec<&str> = src_abi::ITEMS.iter().filter(|(c, k, _, _)| *k == "event" && (OWN.contains(c) || *c == "IGaleedVenue")).map(|(_, _, s, _)| *s).collect();
        let mut listed: Vec<&str> = STANDARD_EVENTS.iter().map(|e| e.sig).collect();
        events.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, events, "victim: one whose contract did something the event reader has no name for");
        let mut errors: Vec<&str> = src_abi::ITEMS.iter().filter(|(c, k, _, _)| *k == "error" && OWN.contains(c)).map(|(_, _, s, _)| *s).collect();
        errors.sort_unstable();
        errors.dedup();
        assert_eq!(errors.len(), 58);
    }

    #[test]
    fn each_name_carries_the_signature_and_the_topics_of_its_own_item() {
        for e in STANDARD_EVENTS.iter().chain(&RECORD_EVENTS) {
            assert_eq!(e.sig.split('(').next(), Some(e.name));
            let row = src_abi::ITEMS.iter().find(|(_, k, s, _)| *k == "event" && *s == e.sig).expect("in the table");
            assert_eq!(row.3, e.indexed, "{}", e.name);
            assert_eq!(event_by_topic(&e.topic0()), Some(*e));
        }
        for (selector, f) in [("b2131b50", INIT), ("89655e7d", REDRAW), ("a115280c", CONSENT), ("68f165f0", PAY), ("6d390ebd", REGISTER), ("f5ae8080", FILE_CLAIM), ("ffadc646", SETTLE), ("200d2ed2", STATUS), ("091dc3e2", SEAT_OF)] {
            assert_eq!(f.sig.split('(').next(), Some(f.name));
            assert_eq!(f.selector().iter().map(|b| format!("{b:02x}")).collect::<String>(), selector, "{}: victim: a call that lands on another function", f.name);
        }
    }

    #[test]
    fn the_two_places_that_read_events_from_the_sources_read_the_same_ones() {
        use miknah_literals::literals as lit;
        for (e, sig) in [(OPENED, lit::EVENT_OPENED), (CONSENTED_EV, lit::EVENT_CONSENTED), (PULLED_EV, lit::EVENT_PULLED), (FUND_BOUND_EV, lit::EVENT_FUND_BOUND), (ENGAGED, lit::EVENT_ENGAGED)] {
            assert_eq!(e.sig, sig, "victim: one whose contracts are asked for by an event the decoder reads as another");
        }
    }
}
