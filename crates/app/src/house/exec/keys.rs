use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::KeyRotate => sh.key_rotate(a),
        Step::KeySettle => sh.key_settle(a),
        Step::KeyAllow => sh.key_allow(a),
        Step::AllowZero => sh.allow_zero(a),
        Step::ConsentAccept => sh.consent_accept(a),
        Step::OfferResign => sh.offer_resign(a),
        _ => return None,
    })
}
