pub use miknah_seal::machine::proxy::{NONE, SYSTEM};

pub fn choose(choice: &str, saved: Option<&str>) -> Result<String, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let c = choice.trim();
    let shown_typed = miknah_net::proxy_text_shown(c).0;
    Ok(match c {
        SYSTEM | NONE => c.to_string(),
        typed => match miknah_net::proxy_of(typed) {
            Ok(mut p) => {
                let before = saved.and_then(|w| miknah_net::proxy_of(w).ok()).filter(|b| password_stays(b, &p));
                if let (Some(a), Some(b)) = (p.auth.as_mut(), before.and_then(|b| b.auth)) {
                    a.pass = b.pass;
                }
                p.written()
            }
            Err(miknah_net::NotAProxy::Credentials) => return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailProxyCredentials, &[&shown_typed])))),
            Err(miknah_net::NotAProxy::Shape) => return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::TailProxyShape, &[&shown_typed])))),
        },
    })
}

pub fn password_stays(saved: &miknah_net::Proxy, typed: &miknah_net::Proxy) -> bool {
    let same_proxy = (saved.kind, &saved.host, saved.port) == (typed.kind, &typed.host, typed.port);
    let same_user = match (&saved.auth, &typed.auth) {
        (Some(s), Some(t)) => s.user == t.user && s.pass.is_some() && t.pass.is_none(),
        _ => false,
    };
    typed.kind != miknah_net::Kind::Socks4 && same_proxy && same_user
}

pub fn shown(written: &str) -> String {
    miknah_net::proxy_text_shown(written).0
}
