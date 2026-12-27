use super::*;
use crate::fault::{Fault, Known};

pub(super) fn face_consent(shell: &mut Shell, identity: &str, role: &str) -> Result<String, Fault> {
    let seat = shell.desk.seat().store();
    let own = miknah_literals::literals::CONSENT_ROLES[usize::from(seat == miknah_store::vault::Seat::Paying)];
    if !role.trim().is_empty() && role.trim() != own {
        return Err(Fault::known(Known::SignFailed, role.trim().to_string()));
    }
    let who = shell.desk.addr.clone();
    let signer = miknah_vault::sign::Signer::of(&shell.desk.session, seat, &who, miknah_vault::sign::Purpose::Consent).map_err(Fault::from)?;
    if Some(signer.address()) != shell.anchor {
        return Err(Fault::known(Known::SignFailed, who));
    }
    signer.consent(identity.trim()).map(|c| c.text()).map_err(Fault::from)
}
