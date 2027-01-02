use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::docs::Args;
use crate::house::term::Of;
use crate::shell::Shell;
use crate::task::Kind;

fn of(a: &Act) -> Result<Of, String> {
    let chain = a.arg("chain")?;
    Ok(Of::new(chain.parse().map_err(|_| format!("链号不是整数:{chain}"))?, &a.arg("contract")?))
}

fn on(sh: &mut Shell, a: &Act, kind: Kind, verb: &str, names: &[&'static str]) -> Said {
    let mut args: Args = of(a)?.args();
    args.extend(super::docs::all(a, names));
    sh.post_act(a, kind, verb, args)
}

fn send(sh: &mut Shell, a: &Act, file: bool) -> Said {
    let k = of(a)?;
    let line = a.arg("line")?;
    let path = if file { Some(a.arg("file")?) } else { None };
    if let Some(why) = sh.write_why(crate::house::shell::Write::Local) {
        return Err(why);
    }
    sh.post_press(&k, &line, a.opt("text").unwrap_or_default(), path.as_deref(), a.opt("hidden") == Some("true"))
}

fn pick(sh: &mut Shell, a: &Act) -> Said {
    let h = sh.post();
    match (a.opt("on"), a.opt("message")) {
        (Some(on), _) => {
            h.picking = on == "true";
            h.picked.clear();
        }
        (None, Some(id)) if h.picking => match h.picked.iter().position(|x| x == id) {
            Some(i) => drop(h.picked.remove(i)),
            None => h.picked.push(id.to_string()),
        },
        _ => {}
    }
    Ok(h.picked.len().to_string())
}

fn set(sh: &mut Shell, a: &Act, verb: &str, name: &'static str) -> Said {
    let v = a.arg(name)?;
    if a.step == Step::SetMessages {
        sh.post().setting_up = v == "true";
    }
    sh.post_act(a, Kind::Post, verb, vec![(name, v)])
}

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::MsgLine => of(a).and_then(|k| {
            let line = a.arg("line")?;
            let h = sh.post();
            h.picked.clear();
            h.line.insert(k, line.clone());
            Ok(line)
        }),
        Step::MsgOpen => of(a).and_then(|k| {
            sh.chat_go(&k, &a.arg("line")?);
            Ok(k.contract)
        }),
        Step::MsgTalks => {
            let open = a.opt("open") != Some("false");
            sh.post().talks_open = open;
            Ok(open.to_string())
        }
        Step::MsgPick => pick(sh, a),
        Step::MsgRead => on(sh, a, Kind::PostFetch, "message-read", &["line", "through"]),
        Step::MsgSend => send(sh, a, false),
        Step::MsgSendFile => send(sh, a, true),
        Step::MsgResend => {
            sh.post().resending = Some((a.opt("message").unwrap_or_default().to_string(), a.opt("to").unwrap_or_default().to_string()));
            on(sh, a, Kind::Post, "message-resend", &["message", "to"])
        }
        Step::MsgFetch => {
            let id = a.opt("message").unwrap_or_default().to_string();
            sh.post().fetching.insert(id);
            on(sh, a, Kind::PostFetch, "message-fetch", &["message"])
        }
        Step::MsgMute => on(sh, a, Kind::Post, "message-mute", &["on"]),
        Step::MsgReceiving => on(sh, a, Kind::Post, "message-receiving", &["on"]),
        Step::MsgEvidence if a.opt("send") == Some("true") => of(a).and_then(|k| {
            let mut args: Args = k.args();
            args.extend(super::docs::all(a, &["messages", "claim", "send"]));
            sh.deal(a.clone(), "message-evidence", args, Some(crate::house::post::SHEET_EVIDENCE), Some(k.chain))
        }),
        Step::MsgEvidence => on(sh, a, Kind::PostLook, "message-evidence", &["messages", "claim"]),
        Step::MsgExport => {
            let args = super::docs::all(a, &["contract", "chain", "tab", "since", "until", "format", "out"]);
            sh.post_act(a, Kind::Post, "message-export", args)
        }
        Step::SetMessages => set(sh, a, "settings-messages", "on"),
        Step::SetInboxAdd => set(sh, a, "settings-inbox-add", "url"),
        Step::SetInboxRemove => set(sh, a, "settings-inbox-remove", "url"),
        Step::SetFilesAdd => set(sh, a, "settings-files-add", "url"),
        Step::SetFilesRemove => set(sh, a, "settings-files-remove", "url"),
        _ => return None,
    })
}
