use miknah_literals::json::In;

use super::{arg, said_of};
use crate::action::{Action as Fam, ImportForm, RestoreHow};
use crate::house::action::Action;
use crate::secret::Secret;
use crate::shell::Shell;

fn opt(st: &In, key: &str) -> String {
    st.get(key).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn secret(st: &In, key: &str) -> Result<Secret, String> {
    Ok(Secret::of(&arg(st, key)?))
}

pub(crate) fn id_of(addr: &str) -> Result<String, String> {
    miknah_vault::records::seat_of(addr).map(|(row, _)| row.id).map_err(|f| format!("{} · {}", f.said(), f.tail()))
}

fn seat_said(sh: &Shell, role: &str) -> Result<crate::roles::Role, String> {
    use crate::roles::Role;
    if role.trim().is_empty() {
        return Ok(miknah_vault::vault::role_of(sh.desk.seat().store()));
    }
    Role::ALL.into_iter().find(|r| crate::action::consent_role(*r) == role.trim()).ok_or_else(|| format!("认不出这一种角色:{role}"))
}

fn on_off(v: &str) -> Result<bool, String> {
    match v {
        "on" | "true" => Ok(true),
        "off" | "false" => Ok(false),
        other => Err(format!("开关只收 on 或 off:{other}")),
    }
}

fn new_chain(sh: &mut Shell, st: &In) -> Result<(), String> {
    sh.desk.new_test = match opt(st, "test").as_str() {
        "" => None,
        v => Some(on_off(v)?),
    };
    let c = opt(st, "chain");
    sh.desk.new_chain = match c.trim() {
        "" => None,
        t => Some(t.parse::<u64>().map_err(|_| format!("{} · {t}", "E_NETWORK_UNKNOWN"))?),
    };
    sh.landing_now().map(|_| ()).map_err(|s| {
        sh.desk.new_chain = None;
        sh.desk.new_test = None;
        format!("{} · {}", s.name, s.detail)
    })
}

pub(super) fn applied_step(sh: &mut Shell, act: Action, f: Fam) -> Result<String, String> {
    let got = crate::house::drive::applied(sh, f);
    Ok(format!("{} · {}", act.name(), said_of(&got)))
}

pub(crate) fn fam_of(sh: &mut Shell, act: Action, st: &In) -> Option<Result<Fam, String>> {
    let fam = (|| -> Result<Fam, String> {
        Ok(match act {
            Action::SetSwitch => Fam::SwitchIdentity { id: id_of(&arg(st, "a")?)? },
            Action::SetRename => Fam::NameIdentity { id: id_of(&arg(st, "a")?)?, label: opt(st, "label") },
            Action::SetRemove => Fam::DeleteIdentity { id: id_of(&arg(st, "a")?)?, pin: secret(st, "pin")? },
            Action::SetPrimary => Fam::SetPrimary { id: id_of(&arg(st, "a")?)?, pin: secret(st, "pin")? },
            Action::SetAutolock => {
                let on = match opt(st, "on").as_str() {
                    "" => sh.machine.auto_lock,
                    v => on_off(v)?,
                };
                let secs = match opt(st, "minutes").as_str() {
                    "" => sh.machine.auto_lock_secs,
                    m => m.parse::<u64>().map_err(|_| format!("闲置时长要是整数:{m}"))? * 60,
                };
                Fam::SetAutoLock { on, secs }
            }
            Action::SetBackup => Fam::ExportBackup { pin: secret(st, "pin")?, password: secret(st, "pw")?, again: secret(st, "again")?, dir: arg(st, "dir")? },
            Action::SetBackupRestore => Fam::RestoreBackup { path: arg(st, "path")?, password: secret(st, "pw")?, how: RestoreHow::Settings { pin: secret(st, "pin")? } },
            Action::SetCliDesktop => Fam::SetCliDesktop { on: on_off(&arg(st, "v")?)? },
            Action::SetCliAnchor => {
                let v = arg(st, "v")?;
                let to = crate::machine::CliAnchor::ALL.into_iter().find(|x| x.as_str() == v).ok_or_else(|| format!("v 只认 send 或 queue:{v}"))?;
                Fam::SetCliAnchor { to }
            }
            Action::SetNew => {
                sh.new_label = Some(opt(st, "label"));
                new_chain(sh, st)?;
                Fam::NewIdentity
            }
            Action::SetNewVerify => {
                if st.get("label").is_some() {
                    sh.new_label = Some(opt(st, "label"));
                }
                if st.get("test").is_some() || st.get("chain").is_some() {
                    new_chain(sh, st)?;
                }
                let fresh = sh.new_words.as_ref().ok_or_else(|| "新钥的十二词没生成".to_string())?;
                let picks = fresh.picks;
                let words: Vec<Secret> = match st.get("w").and_then(|v| v.as_str()) {
                    Some(v) => v.split(',').map(|s| Secret::of(s.trim())).collect(),
                    None => {
                        let all = fresh.words();
                        picks.iter().map(|i| all.get(*i).cloned().unwrap_or_default()).collect()
                    }
                };
                let answers = picks.iter().copied().zip(words).collect();
                Fam::ConfirmIdentity { answers, label: sh.new_label.clone().unwrap_or_default() }
            }
            Action::SetNewClose => Fam::DropFresh,
            Action::SetImport => {
                new_chain(sh, st)?;
                Fam::ImportIdentity { form: ImportForm::Words(secret(st, "words")?), label: opt(st, "label") }
            }
            Action::SetRestore => {
                new_chain(sh, st)?;
                Fam::ImportIdentity { form: ImportForm::Keystore { path: arg(st, "path")?, password: secret(st, "fp")? }, label: opt(st, "label") }
            }
            Action::SetPasscode => Fam::ChangePin { old: secret(st, "cur")?, pin: secret(st, "next")?, again: secret(st, "again")? },
            Action::SetPhrase => Fam::RevealWords { pin: secret(st, "pin")? },
            Action::SetPhraseClose => Fam::HideWords,
            Action::SetExport => Fam::BackupKey { pin: secret(st, "pin")?, password: secret(st, "fp")?, again: secret(st, "again")?, dir: arg(st, "dir")? },
            Action::SetLang => {
                let v = arg(st, "v")?;
                Fam::SetLang { lang: crate::lang::Lang::ALL.into_iter().find(|l| l.as_str() == v).ok_or_else(|| format!("认不出这一种语言:{v}"))? }
            }
            Action::SetZone => {
                let v = arg(st, "v")?;
                Fam::SetZone { zone: crate::when::Zone::parse(&v).ok_or_else(|| format!("认不出这一种时区:{v}"))? }
            }
            Action::SetEvery => Fam::SetRefreshEvery { typed: arg(st, "v")? },
            Action::SetLook => Fam::SetAppearance { appearance: arg(st, "v")? },
            Action::Selfcheck => Fam::SelfCheck,
            Action::TakeOver => Fam::TakeWriter,
            Action::Consent => Fam::FaceConsent { identity: arg(st, "identity")?, seat: seat_said(sh, &opt(st, "role"))?, pin: secret(st, "pin")? },
            Action::SetEndpoints => Fam::SetEndpoints { specs: arg(st, "v")? },
            _ => return Err(String::new()),
        })
    })();
    match fam {
        Err(e) if e.is_empty() => None,
        other => Some(other),
    }
}
