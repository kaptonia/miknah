use crate::action::{Action, Applied};
use crate::shell::Shell;
use miknah_cli::deskport::Asked;
use miknah_cli::fault::{Fault as Cf, R};
use miknah_literals::json::Out;

fn arg<'a>(a: &'a Asked, k: &str) -> Option<&'a str> {
    a.args.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty())
}

fn need<'a>(a: &'a Asked, k: &str) -> R<&'a str> {
    arg(a, k).ok_or_else(|| Cf::Arg(format!("要 --{k}")))
}

fn on(a: &Asked) -> R<bool> {
    Ok(need(a, "on")? == "true")
}

fn usage(why: String) -> Cf {
    Cf::down("desk", "E_CHAIN_USAGE", why)
}

fn nodes(a: &Asked) -> R<String> {
    let chain = need(a, "chain")?;
    let given: Vec<String> = a.args.iter().filter(|(k, _)| k == "nodes").flat_map(|(_, v)| miknah_cli::deskops::chain::nodes_in(v)).collect();
    if given.is_empty() {
        return Err(Cf::Arg("要 --nodes".into()));
    }
    let specs: Vec<String> = given.iter().map(|u| format!("{chain}={u}")).collect();
    match specs.iter().find_map(|x| crate::house::settings::node_typed(x).err()) {
        Some(why) => Err(usage(why)),
        None => Ok(specs.join(" ")),
    }
}

fn rest_key(a: &Asked) -> R<crate::secret::Secret> {
    let Some(path) = arg(a, "rest-key-file") else { return Ok(crate::secret::Secret::default()) };
    let text = std::fs::read_to_string(path).map_err(|e| Cf::Io(format!("{path}:{e}")))?;
    Ok(crate::secret::Secret::of(text.trim()))
}

pub fn action_of(a: &Asked) -> R<Action> {
    let chain = || need(a, "chain").map(str::to_string);
    Ok(match a.verb.as_str() {
        "self-check" => Action::SelfCheck,
        "settings-endpoints" => Action::SetEndpoints { specs: nodes(a)? },
        "settings-rest-add" => Action::AddRest { chain: chain()?, base: need(a, "base")?.to_string(), key: rest_key(a)? },
        "settings-rest-remove" => Action::RemoveRest { chain: chain()?, base: need(a, "base")?.to_string() },
        "settings-log-index-add" => Action::AddLogIndex { chain: chain()?, url: need(a, "url")?.to_string() },
        "settings-log-index-remove" => Action::RemoveLogIndex { chain: chain()?, url: need(a, "url")?.to_string() },
        "settings-rest-mode" => Action::SetRestMode { on: on(a)? },
        "settings-log-asks" => {
            let n = need(a, "asks")?.trim().parse().ok().filter(|n| miknah_chain::action::asks_within(*n));
            Action::SetLogAsks { n: n.ok_or_else(|| Cf::Arg("--asks 要是 1 至 1000 的整数".into()))? }
        }
        "settings-zone" => {
            let typed = need(a, "zone")?;
            Action::SetZone { zone: crate::when::Zone::parse(typed.trim()).ok_or_else(|| Cf::Arg(format!("--zone 不认得:{typed}")))? }
        }
        "settings-cli-path" => Action::SetCliPath { on: on(a)? },
        "settings-proxy" => {
            let choice = need(a, "way")?.trim().to_string();
            crate::machine::proxy::choose(&choice, None).map_err(|f| usage(f.tail().to_string()))?;
            Action::SetProxy { choice: choice }
        }
        "update-check" => Action::CheckUpdate,
        "update-fetch" => Action::FetchUpdate,
        "update-cancel" => Action::CancelUpdate,
        "update-install" => Action::OpenUpdate,
        "settings-update-check" => Action::SetUpdateCheck { on: on(a)? },
        "settings-update-fetch" => Action::SetUpdateFetch { on: on(a)? },
        "settings-update-small" => Action::SetUpdateSmall { on: on(a)? },
        other => return Err(Cf::down("desk", "E_DOOR_UNREAD", other.to_string())),
    })
}

pub fn settle(shell: &mut Shell, act: Action) -> Applied {
    let got = crate::action::apply_settled(shell, act);
    let Applied::Started(kind) = got else { return got };
    while shell.tasks.in_flight(kind) {
        let _ = shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Applied::Started(kind)
}

pub fn refused(f: &crate::fault::Fault) -> Cf {
    let token = f.which().map_or_else(|| format!("E_{}", f.class().as_str()), |k| miknah_cli::said::headed(k.as_str()));
    Cf::down("desk", token, if f.tail().is_empty() { f.human() } else { f.tail() }.to_string())
}

pub fn lost(verb: &str) -> Cf {
    Cf::down("desk", miknah_cli::deskops::underway::OUTCOME_LOST, verb.to_string())
}

pub fn update_cancellable(shell: &Shell) -> bool {
    matches!(shell.update.phase, crate::update::Phase::Fetching(_)) && crate::task::stage(crate::task::Kind::UpdateFetch).unwrap_or_default().at != crate::update::VERIFYING
}

pub const E_UPDATE_NONE: &str = "E_UPDATE_NONE";

fn update_phase(shell: &Shell) -> (&'static str, Option<crate::update::Version>, Option<String>) {
    use crate::update::Phase;
    let at = |p: &std::path::Path| Some(p.display().to_string());
    match &shell.update.phase {
        Phase::Unknown => ("unknown", None, None),
        Phase::Current => ("current", None, None),
        Phase::Unreached => ("unreached", None, None),
        Phase::NoPackage(v) => ("noPackage", Some(*v), None),
        Phase::Found(r) => ("found", Some(r.version), None),
        Phase::Fetching(r) => ("fetching", Some(r.version), None),
        Phase::Ready(r) => ("ready", Some(r.version), at(&r.path)),
        Phase::Summed(r) => ("summed", Some(r.version), at(&r.path)),
        Phase::Failed { release, sums } => (if *sums { "sumsFailed" } else { "chainFailed" }, Some(release.version), None),
        Phase::Unverified(r) => ("unverified", Some(r.version), None),
    }
}

fn update_out(shell: &Shell, did: Option<&crate::update::Did>) -> Out {
    let (phase, version, path) = update_phase(shell);
    let mut m = vec![
        ("autoCheck", Out::B(shell.machine.update_check)),
        ("autoFetch", Out::B(shell.machine.update_fetch)),
        ("checking", Out::B(shell.tasks.in_flight(crate::task::Kind::UpdateCheck))),
        ("package", path.map_or(Out::Null, Out::S)),
        ("phase", Out::S(phase.to_string())),
        ("takesPreview", Out::B(shell.machine.takes_small())),
        ("version", version.map_or(Out::Null, |v| Out::S(crate::update::shown(v)))),
    ];
    m.extend(did.map(|d| ("did", Out::S(d.word().to_string()))));
    miknah_cli::answer::ok(m)
}

fn refused_for(a: &Asked, f: &crate::fault::Fault) -> Cf {
    use crate::fault::Known;
    let shaped = matches!(f.which(), Some(Known::SettingsShape | Known::NetworkListed)) && a.verb.starts_with("settings-");
    let said = if f.tail().is_empty() { f.human() } else { f.tail() };
    if shaped { usage(said.to_string()) } else { refused(f) }
}

fn told(shell: &Shell, a: &Asked, got: &Applied) -> Option<Vec<(&'static str, Out)>> {
    let s = |x: &str| Out::S(x.to_string());
    let chain = arg(a, "chain").and_then(|c| c.trim().parse::<u64>().ok());
    let on_chain = ("chainId", chain.map_or(Out::Null, Out::N));
    let given = |k: &str| miknah_chain::deploy::said(arg(a, k).unwrap_or_default().trim());
    Some(match got {
        Applied::Endpoints(_) => vec![("address", s(&a.who)), on_chain, ("endpointCount", Out::N(chain.and_then(|c| shell.settings.chain(c)).map_or(0, |c| c.nodes.len()) as u64))],
        Applied::RestAdded { base } | Applied::RestKeyed { base } => vec![("added", Out::B(matches!(got, Applied::RestAdded { .. }))), ("base", Out::S(miknah_chain::deploy::said(base))), on_chain],
        Applied::RestRemoved { left } => vec![("base", Out::S(miknah_chain::rest::base_of(arg(a, "base").unwrap_or_default()).map_or_else(|_| given("base"), |t| miknah_chain::deploy::said(&t.url())))), on_chain, ("left", Out::N(*left as u64))],
        Applied::LogIndexAdded { url, added } => vec![("added", Out::B(*added)), on_chain, ("url", Out::S(miknah_chain::deploy::said(url)))],
        Applied::LogIndexRemoved { left } => vec![on_chain, ("left", Out::N(*left as u64)), ("url", Out::S(given("url")))],
        Applied::RestMode(on) => vec![("on", Out::B(*on))],
        Applied::LogAsks(n) => vec![("asks", Out::N(*n))],
        Applied::Zoned(z) => vec![("address", s(&a.who)), ("zone", s(z.as_str()))],
        Applied::ProxySet(way) => vec![("way", s(way))],
        _ => return None,
    })
}

fn cli_path_out(shell: &Shell, a: &Asked) -> R<Out> {
    use miknah_os::cli_path::{State, WITHOUT_PATH};
    if let Some(f) = shell.failed.get(&crate::task::Kind::CliPath) {
        return Err(refused(f));
    }
    let (word, says) = match shell.cli_path.as_ref().ok_or_else(|| lost(&a.verb))? {
        State::On => ("on", String::new()),
        State::Off => ("off", String::new()),
        State::Taken(what) => ("taken", what.clone()),
        State::Provided => ("provided", String::new()),
        State::InstalledWithoutPath => ("unsupported", WITHOUT_PATH.to_string()),
        State::Unsupported(why) => ("unsupported", why.clone()),
    };
    Ok(miknah_cli::answer::ok(vec![("on", Out::B(on(a)?)), ("state", Out::S(word.to_string())), ("stateSays", Out::S(says))]))
}

pub fn answer(shell: &Shell, a: &Asked, got: &Applied) -> R<Out> {
    use crate::task::Kind;
    if let Some(m) = told(shell, a, got) {
        return Ok(miknah_cli::answer::ok(m));
    }
    match got {
        Applied::Started(Kind::CliPath) => cli_path_out(shell, a),
        Applied::Started(k @ (Kind::UpdateCheck | Kind::UpdateFetch)) => match shell.failed.get(k) {
            Some(f) => Err(refused(f)),
            None => Ok(update_out(shell, None)),
        },
        Applied::Update(crate::update::Did::Nothing) => Err(Cf::down("desk", E_UPDATE_NONE, update_phase(shell).0)),
        Applied::Update(did) => Ok(update_out(shell, Some(did))),
        Applied::Trouble(f) => Err(refused_for(a, f)),
        Applied::Refused(k) => Err(Cf::down("desk", "E_IN_FLIGHT", k.as_str().to_string())),
        Applied::Started(crate::task::Kind::SelfCheck) => checked(shell, a),
        _ => Err(lost(&a.verb)),
    }
}

fn checked(shell: &Shell, a: &Asked) -> R<Out> {
    if let Some(f) = shell.failed.get(&crate::task::Kind::SelfCheck) {
        return Err(refused(f));
    }
    let r = shell.last.as_ref().ok_or_else(|| lost(&a.verb))?;
    let s = |x: &str| Out::S(x.to_string());
    let faces = r.faces.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("file", s(f.file)), ("place", s(f.place)), ("role", s(f.role))])).collect();
    Ok(miknah_cli::answer::ok(vec![
        ("faces", Out::A(faces)),
        ("marks", Out::N(r.marks as u64)),
        ("missing", Out::A(r.missing.iter().map(|m| s(m)).collect())),
        ("pid", Out::N(u64::from(std::process::id()))),
        ("process", s(if a.at_desk { "desktop" } else { "command-line" })),
        ("sink", s(&r.sink)),
        ("traceLines", r.trace_lines.map_or(Out::Null, |n| Out::N(n as u64))),
    ]))
}
