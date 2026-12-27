use std::sync::OnceLock;

use miknah_literals::json::Out;
use miknah_store::vault::Seat;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub const ON_DESKTOP: [&str; 7] = ["update-check", "update-fetch", "update-cancel", "update-install", "settings-update-check", "settings-update-fetch", "settings-update-small"];

pub const LOCAL: [&str; 11] = [
    "self-check",
    "settings-endpoints",
    "settings-rest-add",
    "settings-rest-remove",
    "settings-log-index-add",
    "settings-log-index-remove",
    "settings-rest-mode",
    "settings-log-asks",
    "settings-zone",
    "settings-cli-path",
    "settings-proxy",
];

pub const E_V_ON_DESKTOP: &str = "E_V_ON_DESKTOP";

pub const E_NO_DESK: &str = "E_NO_DESK";

#[derive(Clone, Debug)]
pub struct Asked {
    pub seat: Seat,
    pub verb: String,
    pub data: String,
    pub who: String,
    pub now: u64,
    pub args: Vec<(String, String)>,
    pub at_desk: bool,
}

pub trait Port: Send + Sync {
    fn act(&self, a: &Asked) -> R<Out>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub fn local(verb: &str) -> bool {
    LOCAL.contains(&verb) || ON_DESKTOP.contains(&verb) 
}

pub fn local_seated(name: &str) -> bool {
    crate::verbwire::split(name).is_some_and(|(_, v)| local(v))
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    if !local(verb) {
        return None;
    }
    if ON_DESKTOP.contains(&verb) {
        return Some(Err(Fault::down("desk", E_V_ON_DESKTOP, verb)));
    }
    let Some(p) = PORT.get() else { return Some(Err(Fault::down("desk", E_NO_DESK, "这个程序没有接上桌面的本机动作"))) };
    let args = f.pairs().iter().map(|(k, v)| (k.trim_start_matches("--").to_string(), v.clone())).collect();
    let who = if verb == "self-check" { Ok(String::new()) } else { c.who() };
    Some(who.and_then(|who| p.act(&Asked { seat: c.seat, verb: verb.to_string(), data: c.data.clone(), who, now: c.now, args, at_desk: false })))
}
