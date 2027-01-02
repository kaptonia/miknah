use super::*;
use crate::fault::{Fault, Known};

pub const fn consent_role(seat: crate::roles::Role) -> &'static str {
    match seat {
        crate::roles::Role::Author => miknah_literals::literals::CONSENT_ROLES[0],
        crate::roles::Role::Grantee => miknah_literals::literals::CONSENT_ROLES[1],
    }
}

pub(super) fn face_consent(shell: &Shell, identity: &str, seat: crate::roles::Role) -> Result<(String, &'static str), Fault> {
    let role = consent_role(seat);
    let own = shell.desk.seat().store();
    if miknah_vault::vault::seat_of(seat) != own {
        return Err(Fault::known(Known::SignFailed, role.to_string()));
    }
    let who = shell.desk.addr.clone();
    let signer = miknah_vault::sign::Signer::of(&shell.desk.session, own, &who, miknah_vault::sign::Purpose::Consent).map_err(Fault::from)?;
    if Some(signer.address()) != shell.anchor {
        return Err(Fault::known(Known::SignFailed, who));
    }
    signer.consent(identity.trim()).map(|c| (c.text(), role)).map_err(Fault::from)
}
