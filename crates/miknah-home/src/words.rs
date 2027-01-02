use miknah_claims::outbox::At;
use miknah_contracts::when;
use miknah_terms::u256::U256;
use miknah_vault::lang::{fill1, fill2, t, Key};

use crate::notes::{Kind, Note, What};

pub trait Names {
    fn chain(&self, chain: u64) -> String;
    fn sum(&self, chain: u64, token: &str, amount: &U256) -> String;
    fn party(&self, address: &str) -> String;
    fn renew(&self, why: &str, address: &str, guild: bool) -> String;
    fn undelivered(&self, at: At) -> String;
    fn flow(&self, id: &str) -> String;
    fn act(&self, what: &str, period: Option<u64>) -> String;
    fn unread(&self, why: &str) -> String;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub sub: String,
}

fn nth(n: u64) -> String {
    (n + 1).to_string()
}

fn due(at: u64) -> String {
    fill1(Key::KwDueAt, &when::minute(at))
}

fn also(a: String, b: String) -> String {
    [a, b].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

fn titled(n: &Note) -> String {
    if n.title.trim().is_empty() { t(Key::Unnamed).to_string() } else { n.title.clone() }
}

pub fn of(n: &Note, names: &dyn Names) -> Line {
    let chain = n.chain.unwrap_or_default();
    let sum = |a: &U256| names.sum(chain, &n.token, a);
    let on = |say: String| format!("{} \u{b7} {say}", titled(n));
    let until = n.until.map(due).unwrap_or_default();
    let (text, sub) = match (&n.what, n.kind) {
        (What::Unread { why }, _) => (fill1(Key::NtUnread, &names.chain(chain)), names.unread(why)),
        (What::Due { claim }, kind) => {
            let say = match kind {
                Kind::AcceptOverdue => Key::KsAcceptLate,
                Kind::DrawOverdue => Key::KsDrawLate,
                Kind::ResponseOverdue => Key::TmSuitRespondLate,
                Kind::FollowUpOverdue => Key::TmSuitFollowLate,
                Kind::RulingOverdue => Key::TmSuitRulingLate,
                _ => Key::NtClaimToClose,
            };
            (on(t(say).to_string()), also(claim.map(|c| fill1(Key::CardClaimN, &nth(c))).unwrap_or_default(), t(Key::NtDueSub).to_string()))
        }
        (What::Turn { claim, lapses }, kind) => {
            let say = if kind == Kind::AwaitingResponse { Key::TmSuitRespond } else { Key::TmSuitFollow };
            let first = if *lapses { t(Key::SuLapsing).to_string() } else { fill1(Key::CardClaimN, &nth(*claim)) };
            (on(t(say).to_string()), also(first, until))
        }
        (What::Settle { claim, amount }, _) => (on(t(Key::SuOfferGot).to_string()), also(fill1(Key::CardClaimN, &nth(*claim)), fill2(Key::SuOfferSay, &sum(amount), &when::minute(n.until.unwrap_or_default())))),
        (What::Amend { seq, note }, kind) => (on(fill1(if kind == Kind::AmendToSign { Key::NtToSign } else { Key::NtToRegister }, &seq.to_string())), note.clone()),
        (What::Period { n: p, total }, kind) => (on(fill1(if kind == Kind::PeriodToPay { Key::NtToPay } else { Key::NtUnpaid }, &nth(*p))), also(sum(total), until)),
        (What::Release, Kind::Releasable) => (on(t(Key::KsReleasable).to_string()), t(Key::NtReleasableSub).to_string()),
        (What::Release, _) => (on(t(Key::ReOtherSigned).to_string()), String::new()),
        (What::DossierNotSent { accept_by }, _) => (fill1(Key::NtDossier, &titled(n)), accept_by.map_or_else(|| t(Key::AcAwaitsDraw).to_string(), |at| fill1(Key::NtAcceptBy, &when::minute(at)))),
        (What::DossierChanged, _) => (fill1(Key::NtRedossier, &titled(n)), t(Key::NtRedossierSub).to_string()),
        (What::Undelivered { dossier, at, .. }, _) => (fill2(Key::NtUndelivered, &titled(n), t(if *dossier { Key::AcDossierRow } else { Key::OrdersEvidence })), names.undelivered(*at)),
        (What::Once { amount, .. }, _) => (on(t(Key::NtOnce).to_string()), sum(amount)),
        (What::Draw, _) => (on(t(Key::AcAwaitsDraw).to_string()), t(Key::KwDrawNext).to_string()),
        (What::Owed { who, amount }, _) => (on(fill1(Key::NtOwed, &sum(amount))), fill1(Key::RoHeldFor, &miknah_contracts::table::short(who))),
        (What::Consent { .. }, Kind::KnownConsent) => (fill1(Key::NtConsent, &titled(n)), t(Key::NtConsentSub).to_string()),
        (What::Consent { .. }, _) => (t(Key::NtStranger).to_string(), t(Key::NtStrangerSub).to_string()),
        (What::Draft { from }, _) => (fill1(Key::NtDraft, &titled(n)), if from.is_empty() { String::new() } else { names.party(from) }),
        (What::Renew { why, address, guild, count }, kind) => (names.renew(why, address, *guild), if kind == Kind::OffersToResign { fill1(Key::NtToResign, &count.to_string()) } else { fill1(Key::UpAutoN, &count.to_string()) }),
        (What::Offer { .. }, Kind::OfferMoved) => (fill1(Key::NtMoved, &titled(n)), t(Key::NtMovedSub).to_string()),
        (What::Offer { .. }, _) => (fill1(Key::NtExpiring, &titled(n)), fill1(Key::SnUntil, &when::minute(n.until.unwrap_or_default()))),
        (What::Flow { to }, kind) => {
            let id = if let crate::notes::To::Flow { id, .. } = &n.to { names.flow(id) } else { String::new() };
            (fill1(if kind == Kind::BridgeClaimable { Key::NoteClaim } else { Key::NoteProve }, &id), fill1(Key::NtOneTx, &names.chain(*to)))
        }
        (What::Sent { what, period, .. }, kind) => (format!("{} \u{b7} {}", names.act(what, *period), t(if kind == Kind::TxLost { Key::LostHead } else { Key::QueueLandedDidNothing })), t(if kind == Kind::TxLost { Key::NtLostSub } else { Key::NtRevertedSub }).to_string()),
        (What::Taken { by }, _) => (fill1(Key::NtTaken, &titled(n)), names.party(by)),
        (What::Ruled { claim, rung, executed }, _) => (on(fill1(Key::NtRuled, &nth(*claim))), fill2(Key::NtRuledSub, &rung.to_string(), &sum(executed))),
        (What::Backup, _) => (t(Key::NtBackup).to_string(), t(Key::NtBackupSub).to_string()),
    };
    let sub = if n.stale { also(sub, fill1(Key::NtNotRead, &names.chain(chain))) } else { sub };
    Line { text, sub }
}
