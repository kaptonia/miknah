use crate::roles::Role;
use crate::vfault::{Fault, R};

pub fn of_global(g: &miknah_store::settings::Global, id: &str) -> Option<Role> {
    let (_, seat) = g.first_seats.iter().find(|(i, _)| i.eq_ignore_ascii_case(id))?;
    Role::ALL.into_iter().find(|r| r.as_str() == seat)
}

pub fn of(data: &str, id: &str) -> Result<Option<Role>, miknah_store::fault::Fault> {
    match crate::store::read_global(data) {
        Ok(g) => Ok(of_global(&g, id)),
        Err(miknah_store::fault::Fault::Missing(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

pub fn put(g: &mut miknah_store::settings::Global, id: &str, seat: Role) {
    if of_global(g, id).is_none() {
        g.first_seats.retain(|(i, _)| !i.eq_ignore_ascii_case(id));
        g.first_seats.push((id.to_ascii_lowercase(), seat.as_str().to_string()));
    }
}

pub fn drop_from(g: &mut miknah_store::settings::Global, id: &str) {
    g.first_seats.retain(|(i, _)| !i.eq_ignore_ascii_case(id));
}

pub fn mark(data: &str, address: &str) -> R<()> {
    crate::records::bind(data)?;
    let (row, seat) = crate::records::seat_of(address).map_err(Fault::from)?;
    let known = |g: &miknah_store::settings::Global| of_global(g, &row.id).is_some();
    if known(&crate::store::global_to_change(data)?) {
        return Ok(());
    }
    crate::store::change_global(data, |g| {
        put(g, &row.id, seat);
        Ok(())
    })?;
    Ok(())
}

pub fn forget(data: &str, id: &str) -> R<()> {
    crate::store::change_global(data, |g| {
        drop_from(g, id);
        Ok(())
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_seat_is_kept_once_and_read_back_through_the_settings_bytes() {
        let mut g = miknah_store::settings::Global::default();
        put(&mut g, "0xAB", Role::Grantee);
        put(&mut g, "0xab", Role::Author);
        assert_eq!(of_global(&g, "0xab"), Some(Role::Grantee), "victim: an identity first used as the paying side renamed by a later switch to the serving seat");
        let back = miknah_store::settings::Global::open(&g.seal()).expect("reads back");
        assert_eq!(of_global(&back, "0xAB"), Some(Role::Grantee));
        assert_eq!(of_global(&back, "0xcd"), None, "an identity from before the record has none");
        let mut g = back;
        drop_from(&mut g, "0xab");
        assert_eq!(of_global(&g, "0xab"), None, "a deleted identity imported again starts over");
        assert!(miknah_store::settings::Global::open(&miknah_store::settings::Global::default().seal()).expect("reads").first_seats.is_empty());
    }
}
