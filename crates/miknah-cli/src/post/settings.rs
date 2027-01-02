use miknah_casepost::post;
use miknah_literals::json::Out;
use miknah_store::settings::PostSet;

use super::host::{as_set, defaults, fault, Voice};
use super::ops::stations_down;
use crate::answer::{ok, s, strs};
use crate::fault::R;
use crate::home::Ctx;
use crate::shared::{flag_on, Flags};

fn change(c: &Ctx, f: impl FnOnce(&mut PostSet) -> R<()>) -> R<PostSet> {
    c.write()?;
    let (_, got) = miknah_vault::store::change_global(&c.data, |g| {
        let mut p = g.post.clone().unwrap_or_else(defaults);
        let done = f(&mut p);
        if done.is_ok() {
            g.post = Some(p.clone());
        }
        Ok(done.map(|()| p))
    })?;
    got
}

fn publish(c: &Ctx, v: &Voice<'_>, p: &PostSet) -> R<Vec<(String, bool)>> {
    super::host::reach(c)?;
    let told = post::publish_every(&**v, &as_set(p), true);
    super::facts::ring();
    Ok(told)
}

pub fn again(c: &Ctx) -> R<Option<bool>> {
    c.session()?;
    let Some(p) = super::host::set_of(&c.data).filter(|p| p.on) else { return Ok(None) };
    Ok(Some(publish(c, &Voice::every(c)?, &p)?.iter().any(|(_, taken)| *taken)))
}

fn told_rows(told: &[(String, bool)]) -> Out {
    Out::A(told.iter().map(|(u, taken)| Out::O(vec![("ok", Out::B(*taken)), ("url", s(u))])).collect())
}

fn messages(c: &Ctx, f: &Flags) -> R<Out> {
    let (on, v) = (flag_on(f, "--on")?, Voice::every(c)?);
    let p = change(c, |p| {
        p.on = on;
        Ok(())
    })?;
    let told = publish(c, &v, &p)?;
    let m = vec![("on", Out::B(p.on)), ("published", told_rows(&told))];
    if !told.iter().any(|(_, taken)| *taken) {
        return Err(stations_down().with(m));
    }
    Ok(ok(m))
}

fn station(c: &Ctx, f: &Flags, add: bool, relay: bool) -> R<Out> {
    let (url, v) = (f.need("--url")?.trim().to_string(), Voice::every(c)?);
    let p = change(c, |p| post::station(if relay { &mut p.inbox } else { &mut p.files }, &url, add, relay).map_err(fault))?;
    let told = publish(c, &v, &p)?;
    Ok(ok(vec![("files", strs(&p.files)), ("inbox", strs(&p.inbox)), ("published", told_rows(&told))]))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    Some(match verb {
        "settings-messages" => messages(c, f),
        "settings-inbox-add" => station(c, f, true, true),
        "settings-inbox-remove" => station(c, f, false, true),
        "settings-files-add" => station(c, f, true, false),
        "settings-files-remove" => station(c, f, false, false),
        _ => return None,
    })
}
