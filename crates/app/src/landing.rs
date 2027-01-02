use crate::task::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Said,
    Vault,
    Gate,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnOk {
    Toast,
    Quiet,
    Back(Back),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnErr {
    Said,
    Back(Back),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Last,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Nothing,
}

#[derive(Clone, Copy, Debug)]
pub struct Landing {
    pub kind: Kind,
    pub ok: OnOk,
    pub err: OnErr,
    pub kept: Kept,
    pub then: Then,
}

const fn row(kind: Kind, ok: OnOk, err: OnErr) -> Landing {
    Landing { kind, ok, err, kept: Kept::Last, then: Then::Nothing }
}

const TOAST: OnOk = OnOk::Toast;
const QUIET: OnOk = OnOk::Quiet;
const SAID: OnErr = OnErr::Said;

pub const TABLE: [Landing; 48] = [
    row(Kind::SelfCheck, TOAST, SAID),
    row(Kind::Archive, TOAST, SAID),
    row(Kind::Keystore, TOAST, SAID),
    row(Kind::Vault, OnOk::Back(Back::Vault), OnErr::Back(Back::Vault)),
    row(Kind::Backup, TOAST, SAID),
    row(Kind::Path, OnOk::Back(Back::Path), SAID),
    row(Kind::CliPath, TOAST, SAID),
    row(Kind::Sync, QUIET, SAID),
    row(Kind::Queue, QUIET, SAID),
    row(Kind::QueueAct, QUIET, SAID),
    row(Kind::Settings, QUIET, SAID),
    row(Kind::Funds, QUIET, SAID),
    row(Kind::First, QUIET, SAID),
    row(Kind::Door, QUIET, SAID),
    row(Kind::Card, QUIET, SAID),
    row(Kind::Seat, OnOk::Back(Back::Said), OnErr::Back(Back::Said)),
    row(Kind::Keep, QUIET, SAID),
    row(Kind::ChainCheck, TOAST, SAID),
    row(Kind::ChainGas, QUIET, SAID),
    row(Kind::UpdateCheck, QUIET, SAID),
    row(Kind::UpdateFetch, QUIET, SAID),
    row(Kind::Migrate, TOAST, SAID),
    row(Kind::Cands, QUIET, SAID),
    row(Kind::Papers, QUIET, SAID),
    row(Kind::Paper, QUIET, SAID),
    row(Kind::Audit, QUIET, SAID),
    row(Kind::Docs, QUIET, SAID),
    row(Kind::Plan, QUIET, SAID),
    row(Kind::Deal, QUIET, SAID),
    row(Kind::Term, QUIET, SAID),
    row(Kind::Dues, QUIET, SAID),
    row(Kind::Contracts, QUIET, SAID),
    row(Kind::Draw, QUIET, SAID),
    row(Kind::Addrbook, QUIET, SAID),
    row(Kind::Post, QUIET, SAID),
    row(Kind::PostRead, QUIET, SAID),
    row(Kind::PostLook, QUIET, SAID),
    row(Kind::PostFetch, QUIET, SAID),
    row(Kind::Watch, QUIET, SAID),
    row(Kind::Keys, QUIET, SAID),
    row(Kind::Renew, QUIET, SAID),
    row(Kind::Wallet, QUIET, SAID),
    row(Kind::Flows, QUIET, SAID),
    row(Kind::Quote, QUIET, SAID),
    row(Kind::Export, QUIET, SAID),
    row(Kind::Company, QUIET, SAID),
    row(Kind::Others, QUIET, SAID),
    row(Kind::Remind, QUIET, SAID),
];

pub fn of(k: Kind) -> &'static Landing {
    TABLE.iter().find(|r| r.kind == k).unwrap_or(&TABLE[0])
}

pub fn goes_back(k: Kind, back: Back) -> bool {
    of(k).ok == OnOk::Back(back)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_one_row() {
        assert_eq!(TABLE.len(), Kind::ALL.len());
        for (r, k) in TABLE.iter().zip(Kind::ALL) {
            assert_eq!(r.kind, k, "row out of order or missing");
        }
    }

    #[test]
    fn what_goes_back_goes_back_both_ways() {
        for r in TABLE {
            if let OnOk::Back(b) = r.ok {
                if b != Back::Path {
                    assert_eq!(r.err, OnErr::Back(b), "{:?}", r.kind);
                }
            }
            if let OnErr::Back(b) = r.err {
                assert_eq!(r.ok, OnOk::Back(b), "{:?}", r.kind);
            }
        }
    }
}
