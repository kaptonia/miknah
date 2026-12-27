use crate::args::Args;
use crate::out::Answer;
use crate::verbs::Need::{self, AnyOf, Flag, OneOf};

pub const PROGRAM: &str = "miknah";

pub const WRITE: [&str; 2] = [DATA, "passcode"];

pub const DATA: &str = "data";

pub const KEYED_TOO: [&str; 0] = [];

pub const SERVING: &str = "serving";
pub const PAYING: &str = "paying";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Read,
    Write,
    Sign,
    Send,
    Consent,
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub name: &'static str,
    pub verb: &'static str,
    pub kind: Kind,
    pub shared: &'static [&'static str],
    pub own: &'static [&'static str],
    pub needs: &'static [Need],
}

const SHARED: &[&str] = &["data", "now", "writer", "address", "chain", "endpoint", "table", "log-index", "roots", "proxy", "rest-keys", "passcode"];
const LOCAL: &[&str] = &["data", "now", "writer", "address", "chain", "endpoint", "table", "log-index", "roots", "proxy", "rest-keys"];
const SENDING: &[&str] =
    &["data", "now", "writer", "address", "chain", "endpoint", "table", "log-index", "roots", "proxy", "rest-keys", "passcode", "send", "wait", "gas-limit", "max-fee", "priority-fee"];

macro_rules! row {
    ($seat:literal $v:literal $kind:ident $shared:ident [$($own:literal)*] [$($need:expr),*]) => {
        Row { name: concat!($seat, "-", $v), verb: $v, kind: Kind::$kind, shared: $shared, own: &[$($own,)* "desktop"], needs: &[$($need),*] }
    };
    (here $seat:literal $v:literal $kind:ident $shared:ident [$($own:literal)*] [$($need:expr),*]) => {
        Row { name: concat!($seat, "-", $v), verb: $v, kind: Kind::$kind, shared: $shared, own: &[$($own),*], needs: &[$($need),*] }
    };
}

macro_rules! both {
    ($s:literal) => {
        [
            row!($s "vault-init" Write SHARED ["phrase" "mnemonic-out" "label" "test-mode"] []),
            row!($s "vault-import" Write SHARED ["label" "test-mode"] []),
            row!($s "vault-derive" Read SHARED ["role"] []),
            row!(here $s "vault-lock" Read SHARED [] []),
            row!($s "vault-unlock" Write SHARED [] []),
            row!($s "vault-passcode" Write SHARED ["new-passcode" "again"] [Flag("new-passcode"), Flag("again")]),
            row!($s "vault-recover" Write LOCAL ["phrase" "new-passcode" "again"] [Flag("phrase"), Flag("new-passcode"), Flag("again")]),
            row!(here $s "vault-list" Read SHARED [] []),
            row!($s "vault-accounts" Read SHARED [] []),
            row!($s "vault-backup" Write SHARED ["out" "file-passcode" "again"] [Flag("out"), Flag("file-passcode"), Flag("again")]),
            row!($s "vault-import-words" Write SHARED ["phrase" "label" "test-mode"] [Flag("phrase")]),
            row!($s "vault-new-key" Write SHARED ["mnemonic-out" "label" "test-mode"] [Flag("mnemonic-out")]),
            row!($s "vault-phrase" Write SHARED ["mnemonic-out"] [Flag("mnemonic-out")]),
            row!($s "vault-rebuild" Write LOCAL ["file" "file-passcode" "new-passcode" "again" "label"] [Flag("file"), Flag("file-passcode"), Flag("new-passcode"), Flag("again")]),
            row!($s "vault-remove" Write SHARED [] [Flag("address")]),
            row!($s "vault-primary" Write SHARED [] []),
            row!($s "vault-reset" Write SHARED ["phrase" "mnemonic-out" "label" "test-mode"] [OneOf(&["phrase", "mnemonic-out"])]),
            row!($s "vault-restore" Write SHARED ["file" "file-passcode" "label" "test-mode"] [Flag("file")]),
            row!($s "vault-switch" Write SHARED [] [Flag("address")]),
            row!($s "vault-rename" Write SHARED ["label"] [Flag("label")]),
            row!(here $s "home-stand" Read SHARED [] []),
            row!($s "home-measure" Read SHARED [] []),
            row!($s "home-change" Write SHARED ["new-home" "forget"] [OneOf(&["new-home", "forget"])]),
            row!($s "home-move" Write SHARED ["new-home"] [Flag("new-home")]),
            row!($s "backup-export" Write SHARED ["out" "file-passcode" "again"] [Flag("out"), Flag("file-passcode"), Flag("again")]),
            row!($s "backup-restore" Write SHARED ["file" "file-passcode"] [Flag("file"), Flag("file-passcode")]),
            row!($s "seat-set" Write SHARED [] []),
            row!($s "self-check" Read SHARED [] []),
            row!($s "settings-endpoints" Write SHARED ["nodes"] [Flag("chain"), Flag("nodes")]),
            row!($s "settings-rest-add" Write SHARED ["base" "rest-key-file"] [Flag("chain"), Flag("base")]),
            row!($s "settings-rest-remove" Write SHARED ["base"] [Flag("chain"), Flag("base")]),
            row!($s "settings-log-index-add" Write SHARED ["url"] [Flag("chain"), Flag("url")]),
            row!($s "settings-log-index-remove" Write SHARED ["url"] [Flag("chain"), Flag("url")]),
            row!($s "settings-rest-mode" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-log-asks" Write SHARED ["asks"] [Flag("asks")]),
            row!($s "settings-zikaron" Write SHARED ["zikaron-dir"] []),
            row!($s "settings-zikaron-link" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-zone" Write SHARED ["zone"] [Flag("zone")]),
            row!($s "settings-cli-path" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-update-check" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-update-fetch" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-update-small" Write SHARED ["on"] [Flag("on")]),
            row!($s "settings-proxy" Write SHARED ["way"] [Flag("way")]),
            row!($s "settings-token-add" Write SHARED ["token" "label" "decimals"] [Flag("token")]),
            row!($s "settings-token-remove" Write SHARED ["token"] [Flag("token")]),
            row!($s "settings-token-decimals" Write SHARED ["token" "decimals"] [Flag("token"), Flag("decimals")]),
            row!($s "chain-list" Read SHARED [] []),
            row!($s "chain-check" Read SHARED ["preset" "chain-kind" "label" "from-block" "nodes" "token" "coins"] [OneOf(&["preset", "chain"])]),
            row!($s "chain-add" Send SENDING ["preset" "chain-kind" "label" "from-block" "nodes" "token" "coins" "deploy"] [OneOf(&["preset", "chain"])]),
            row!($s "chain-remove" Write SHARED [] [Flag("chain")]),
            row!($s "chain-home" Write SHARED [] [Flag("chain")]),
            row!($s "update-check" Write SHARED [] []),
            row!($s "update-fetch" Write SHARED [] []),
            row!($s "update-cancel" Write SHARED [] []),
            row!($s "update-install" Write SHARED [] []),
            row!($s "zikaron-status" Read SHARED ["machine"] []),
            row!($s "zikaron-kits" Read SHARED ["machine"] []),
            row!($s "face-consent" Consent SHARED ["identity" "role"] [Flag("identity")]),
            row!($s "fund-show" Read SHARED ["token"] []),
            row!($s "fund-set" Write SHARED ["fund" "own" "again"] [OneOf(&["fund", "own"])]),
            row!($s "fund-bind" Write SHARED [] []),
            row!($s "fund-allow" Send SENDING ["token" "amount" "amount-text"] [Flag("token"), OneOf(&["amount", "amount-text"])]),
            row!($s "history" Read SHARED ["who"] []),
            row!($s "direct-check" Read SHARED ["tx"] [Flag("tx")]),
            row!($s "direct-give-up" Write SHARED ["tx"] [Flag("tx")]),
            row!($s "direct-handled" Write SHARED ["tx"] [Flag("tx")]),
            row!($s "direct-resend" Send SENDING ["tx" "raise"] [Flag("tx")]),
            row!($s "book-list" Read SHARED ["q"] []),
            row!($s "book-add" Write SHARED ["to" "contract" "label"] [OneOf(&["to", "contract"]), Flag("label")]),
            row!($s "book-rename" Write SHARED ["to" "label"] [Flag("to"), Flag("label")]),
            row!($s "book-readdress" Write SHARED ["was" "to"] [Flag("was"), Flag("to")]),
            row!($s "book-remove" Write SHARED ["to"] [Flag("to")]),
            row!($s "candidate-add" Write SHARED ["candidate" "kind" "label"] [Flag("candidate"), Flag("kind"), Flag("label")]),
            row!($s "candidate-list" Read SHARED [] []),
            row!($s "candidate-show" Read SHARED ["candidate" "token" "audit"] [Flag("candidate")]),
            row!($s "candidate-remove" Write SHARED ["candidate"] [Flag("candidate")]),
            row!($s "candidate-rename" Write SHARED ["candidate" "label"] [Flag("candidate"), Flag("label")]),
            row!($s "template-new" Write SHARED ["file" "from" "set" "body-file" "annex" "candidate"] []),
            row!($s "template-edit" Write SHARED ["id" "file" "set" "body-file" "annex" "annex-remove" "auto-resign" "candidate" "candidate-remove"] [Flag("id")]),
            row!($s "template-save" Write SHARED ["id" "contract" "file" "title"] [OneOf(&["id", "contract", "file"])]),
            row!($s "template-list" Read SHARED [] []),
            row!($s "template-show" Read SHARED ["id" "units-text"] [Flag("id")]),
            row!($s "template-delete" Write SHARED ["id"] [Flag("id")]),
            row!(here $s "terms-hash" Read SHARED ["file"] [Flag("file")]),
            row!(here $s "terms-check" Read SHARED ["file"] [Flag("file")]),
            row!($s "draft-list" Read SHARED ["tab"] []),
            row!($s "draft-show" Read SHARED ["id" "units-text"] [Flag("id")]),
            row!($s "draft-export" Write SHARED ["template" "id" "serving" "paying" "out"] [OneOf(&["template", "id"])]),
            row!($s "draft-import" Write SHARED ["file"] [Flag("file")]),
            row!($s "offer-list" Read SHARED ["tab" "q"] []),
            row!($s "offer-show" Read SHARED ["id" "units-text"] [Flag("id")]),
            row!($s "contract-activate" Send SENDING ["id" "candidate" "receipt" "fees-seen"] [Flag("id")]),
            row!($s "contract-list" Read SHARED ["tab" "q"] []),
            row!($s "contract-show" Read SHARED ["contract" "units-text" "floor-tx" "floor-block"] [Flag("contract"), Flag("chain")]),
            row!($s "contract-import" Write SHARED ["file" "contract"] [OneOf(&["file", "contract"])]),
            row!($s "contract-export" Write SHARED ["contract" "out"] [Flag("contract"), Flag("chain"), Flag("out")]),
            row!($s "contract-label" Write SHARED ["contract" "label" "role"] [Flag("contract"), Flag("chain"), Flag("label")]),
            row!($s "contract-credit" Send SENDING ["contract" "period"] [Flag("contract"), Flag("chain"), Flag("period")]),
            row!($s "contract-claim-once" Send SENDING ["contract" "index"] [Flag("contract"), Flag("chain"), Flag("index")]),
            row!($s "amend-draft" Write SHARED ["contract" "file" "set" "note-md"] [Flag("contract"), Flag("chain"), AnyOf(&["file", "set"])]),
            row!($s "amend-show" Read SHARED ["contract" "seq" "units-text"] [Flag("contract"), Flag("chain")]),
            row!($s "amend-sign" Sign SENDING ["contract" "seq" "by"] [Flag("contract"), Flag("chain"), Flag("seq")]),
            row!($s "amend-export" Write SHARED ["contract" "seq" "out"] [Flag("contract"), Flag("chain"), Flag("seq"), Flag("out")]),
            row!($s "amend-import" Write SHARED ["file"] [Flag("file")]),
            row!($s "amend-register" Send SENDING ["contract" "seq" "figures-seen"] [Flag("contract"), Flag("chain"), Flag("seq")]),
            row!($s "claim-file" Send SENDING ["contract" "type" "manifest-dir" "note"] [Flag("contract"), Flag("chain"), Flag("type")]),
            row!($s "claim-show" Read SHARED ["contract" "claim" "units-text" "floor-tx" "floor-block"] [Flag("contract"), Flag("chain")]),
            row!($s "claim-pay" Send SENDING ["contract" "claim" "pay-periods"] [Flag("contract"), Flag("chain"), Flag("claim")]),
            row!($s "claim-contest" Send SENDING ["contract" "claim" "manifest-dir" "note"] [Flag("contract"), Flag("chain"), Flag("claim")]),
            row!($s "claim-follow" Send SENDING ["contract" "claim" "manifest-dir" "note"] [Flag("contract"), Flag("chain"), Flag("claim")]),
            row!($s "claim-advance" Send SENDING ["contract" "claim"] [Flag("contract"), Flag("chain"), Flag("claim")]),
            row!($s "settle-offer" Sign SENDING ["contract" "claim" "amount" "amount-text" "valid-days" "expiry" "by"] [Flag("contract"), Flag("chain"), Flag("claim"), OneOf(&["amount", "amount-text"]), OneOf(&["valid-days", "expiry"])]),
            row!($s "settle" Send SENDING ["contract" "settle"] [Flag("contract"), Flag("chain"), Flag("settle")]),
            row!($s "release-offer" Sign SENDING ["contract" "by" "figures-seen"] [Flag("contract"), Flag("chain")]),
            row!($s "release" Send SENDING ["contract" "release" "figures-seen"] [Flag("contract"), Flag("chain")]),
            row!($s "terminate" Send SENDING ["contract" "figures-seen"] [Flag("contract"), Flag("chain")]),
            row!($s "commit" Send SENDING ["contract" "manifest" "manifest-file" "manifest-dir" "file" "kit" "machine" "note" "claim" "dossier"] [Flag("contract"), Flag("chain"), AnyOf(&["manifest", "manifest-file", "manifest-dir", "file", "kit", "dossier"])]),
            row!($s "seal" Write SHARED ["contract" "out" "manifest" "manifest-file" "manifest-dir" "file" "kit" "machine" "note" "claim" "dossier"] [Flag("contract"), Flag("chain"), Flag("out"), AnyOf(&["manifest", "manifest-file", "manifest-dir", "file", "kit", "dossier"])]),
            row!($s "advance" Send SENDING ["contract" "seat"] [Flag("contract"), Flag("chain")]),
            row!($s "redraw" Send SENDING ["contract" "member" "amanah"] [Flag("contract"), Flag("chain")]),
            row!($s "sweep" Send SENDING ["contract" "who" "token"] [Flag("contract"), Flag("chain")]),
        ]
    };
}

const BARE: [Row; 6] = [
    Row { name: "contract", verb: "contract", kind: Kind::Read, shared: &[], own: &[], needs: &[] },
    Row { name: "mcp", verb: "mcp", kind: Kind::Read, shared: &[], own: &["passcode-file", "rest-keys", "endpoint", "proxy"], needs: &[] },
    Row { name: "file-read", verb: "file-read", kind: Kind::Read, shared: &[], own: &["file"], needs: &[Flag("file")] },
    Row { name: "text-read", verb: "text-read", kind: Kind::Read, shared: &[], own: &["text"], needs: &[Flag("text")] },
    Row { name: "contract-link-read", verb: "contract-link-read", kind: Kind::Read, shared: &[], own: &["link"], needs: &[Flag("link")] },
    Row { name: "documents-export", verb: "documents-export", kind: Kind::Write, shared: &[], own: &["file", "out", "contract", "chain", "endpoint", "table", "log-index"], needs: &[Flag("file"), Flag("out")] },
];
const SERVING_BOTH: [Row; 121] = both!("serving");
const PAYING_BOTH: [Row; 121] = both!("paying");
const SERVING_OWN: [Row; 5] = [
    row!("serving" "offer-sign" Sign SENDING ["template" "draft" "candidate" "paying" "copies" "batch" "valid-days" "fees-seen" "by"] [OneOf(&["template", "draft"]), Flag("valid-days")]),
    row!("serving" "offer-export" Write SHARED ["id" "out"] [Flag("id"), Flag("out")]),
    row!("serving" "receipt-paste" Write SHARED ["receipt" "id"] [Flag("receipt")]),
    row!("serving" "payout-set" Write SHARED ["own" "payout" "again"] [OneOf(&["own", "payout"])]),
    row!("serving" "payout-show" Read SHARED [] []),
];
const PAYING_OWN: [Row; 4] = [
    row!("paying" "offer-import" Write SHARED ["file"] [Flag("file")]),
    row!("paying" "offer-choose" Write SHARED ["id" "candidate"] [Flag("id"), Flag("candidate")]),
    row!("paying" "receipt-sign" Sign SENDING ["id" "candidate" "fees-seen" "by"] [Flag("id")]),
    row!("paying" "pay" Send SENDING ["contract" "period" "all-due" "units-text" "figures-seen"] [Flag("contract"), Flag("chain"), OneOf(&["period", "all-due"])]),
];

const COUNT: usize = BARE.len() + SERVING_BOTH.len() + SERVING_OWN.len() + PAYING_BOTH.len() + PAYING_OWN.len();

const fn gathered() -> [Row; COUNT] {
    let mut out = [BARE[0]; COUNT];
    let parts: [&[Row]; 5] = [&BARE, &SERVING_BOTH, &SERVING_OWN, &PAYING_BOTH, &PAYING_OWN];
    let (mut at, mut p) = (0, 0);
    while p < parts.len() {
        let mut i = 0;
        while i < parts[p].len() {
            out[at] = parts[p][i];
            at += 1;
            i += 1;
        }
        p += 1;
    }
    out
}

pub static BOOK: [Row; COUNT] = gathered();

type Accepted = (&'static str, &'static [&'static str], &'static [&'static str], &'static [Need]);

const fn accepted() -> [Accepted; COUNT] {
    let rows = gathered();
    let mut out: [Accepted; COUNT] = [("", &[], &[], &[]); COUNT];
    let mut i = 0;
    while i < COUNT {
        out[i] = (rows[i].name, rows[i].shared, rows[i].own, rows[i].needs);
        i += 1;
    }
    out
}

pub(crate) const ACCEPTS: [Accepted; COUNT] = accepted();

pub fn row(name: &str) -> Option<&'static Row> {
    BOOK.iter().find(|r| r.name == name)
}

pub fn split(name: &str) -> Option<(&'static str, &'static str)> {
    let r = row(name)?;
    let seat = [SERVING, PAYING].into_iter().find(|s| r.name.strip_prefix(s).and_then(|x| x.strip_prefix('-')) == Some(r.verb))?;
    Some((seat, r.verb))
}

const MANY: [(&str, &str); 22] = [
    ("template-new", "set"),
    ("template-new", "annex"),
    ("template-edit", "set"),
    ("template-edit", "annex"),
    ("template-edit", "annex-remove"),
    ("template-new", "candidate"),
    ("template-edit", "candidate"),
    ("template-edit", "candidate-remove"),
    ("draft-export", "serving"),
    ("offer-sign", "candidate"),
    ("offer-sign", "paying"),
    ("offer-export", "id"),
    ("amend-draft", "set"),
    ("claim-file", "type"),
    ("redraw", "member"),
    ("settings-endpoints", "nodes"),
    ("chain-check", "nodes"),
    ("chain-check", "coins"),
    ("chain-add", "nodes"),
    ("chain-add", "coins"),
    ("commit", "file"),
    ("seal", "file"),
];

pub fn many(name: &str, flag: &str) -> bool {
    if matches!(flag, "endpoint" | "log-index") {
        return true;
    }
    let verb = row(name).map_or(name, |r| r.verb);
    MANY.contains(&(verb, flag)) || (verb, flag) == ("redraw", "amanah")
}

pub const REPEATED: Repeated = Repeated;

pub struct Repeated;

impl Repeated {
    pub fn contains(&self, (verb, flag): &(&str, &str)) -> bool {
        crate::verbs::accepts(verb, false).is_some_and(|row| row.contains(flag)) && many(verb, flag)
    }
}

pub fn required(verb: &str, homed: bool) -> Vec<Need> {
    if homed && crate::doorverbs::HOME.iter().any(|(name, _)| *name == verb) {
        return Vec::new();
    }
    let Some(r) = row(verb) else { return Vec::new() };
    let mut out: Vec<Need> = crate::shared::ctx_musts().iter().map(|f| f.trim_start_matches("--")).filter(|f| r.shared.contains(f)).map(Need::Flag).collect();
    out.extend(r.needs.iter().copied());
    out
}

pub const BY_HAND: [&str; 0] = [];

pub const AT_DESK: [&str; 0] = [];

pub fn at_desk(verb: &str) -> bool {
    AT_DESK.contains(&verb)
}

pub(crate) const ALL_FLAGS: [&str; 102] = [
    "address", "again", "all-due", "amanah", "amount", "amount-text", "annex", "annex-remove", "asks", "audit", "auto-resign", "base", "batch", "body-file", "by", "candidate", "candidate-remove", "chain", "chain-kind", "claim", "coins",
    "contract", "copies", "data", "decimals", "deploy", "dossier", "draft", "endpoint", "expiry", "fees-seen", "figures-seen", "file", "file-passcode", "floor-block", "floor-tx", "from", "from-block", "fund", "gas-limit", "id", "identity",
    "index", "kind", "kit", "label", "link", "log-index", "machine", "manifest", "manifest-dir", "manifest-file", "max-fee", "member", "mnemonic-out", "new-home", "new-passcode", "nodes", "note", "note-md",
    "now", "on", "out", "own", "passcode", "pay-periods", "paying", "payout", "period", "phrase", "preset", "priority-fee", "proxy", "q", "raise", "receipt", "release", "rest-key-file", "rest-keys",
    "role", "roots", "seat", "send", "seq", "serving", "set", "settle", "tab", "table", "template", "test-mode", "text", "title", "to", "token", "tx", "type", "url", "was", "way", "zikaron-dir", "zone",
];

pub(crate) const MORE_FLAGS: [&str; 12] = ["forget", "passcode-file", "new-passcode-file", "file-passcode-file", "again-file", "phrase-file", "desktop", "units-text", "valid-days", "wait", "who", "writer"];

pub(crate) fn dispatch(a: &Args) -> Answer {
    match a.verb() {
        "contract" => crate::verbs::contract(a),
        "mcp" => crate::mcp::serve(a, &crate::mcptools::TABLE),
        "file-read" => crate::loose::file_read(a),
        "text-read" => crate::loose::text_read(a),
        "contract-link-read" => crate::loose::link_read(a),
        "documents-export" => crate::loose::documents_export(a),
        _ => crate::verbwire::run(a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_verbs_are_the_papers_and_each_seat_has_its_own_prefix() {
        assert_eq!((BOOK.len(), SERVING_BOTH.len() + SERVING_OWN.len(), PAYING_BOTH.len() + PAYING_OWN.len()), (257, 126, 125));
        let mut names: Vec<&str> = BOOK.iter().map(|r| r.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 257);
        assert_eq!(split("serving-pay"), None, "paying is the paying seat's");
        assert_eq!(split("paying-pay"), Some((PAYING, "pay")));
        let of = |k: Kind| BOOK.iter().filter(|r| r.kind == k).count();
        assert_eq!((of(Kind::Sign), of(Kind::Send), of(Kind::Consent)), (8, 39, 2));
    }

    #[test]
    fn the_flags_named_are_the_flags_taken() {
        let mut taken: Vec<&str> = BOOK.iter().flat_map(|r| r.shared.iter().chain(r.own)).copied().collect();
        taken.extend(crate::args::STANDS_FOR.iter().map(|(f, _)| *f));
        taken.sort_unstable();
        taken.dedup();
        let mut named: Vec<&str> = ALL_FLAGS.iter().chain(&MORE_FLAGS).copied().collect();
        named.sort_unstable();
        assert_eq!(named, taken);
        for r in &BOOK {
            for n in r.needs {
                assert!(n.flags().iter().all(|f| r.shared.contains(f) || r.own.contains(f)), "{} needs what it does not take: {n:?}", r.name);
            }
            assert_eq!(r.shared.contains(&"send"), matches!(r.kind, Kind::Sign | Kind::Send), "{}", r.name);
        }
        for (verb, flag) in MANY {
            assert!(BOOK.iter().any(|r| r.verb == verb && r.own.contains(&flag)), "{verb} {flag}");
        }
    }
}
