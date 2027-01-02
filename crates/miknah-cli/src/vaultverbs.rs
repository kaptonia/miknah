use std::path::Path;

use miknah_literals::json::Out;
use miknah_vault::accounts::Words;
use miknah_vault::acts::{Asked, Dest};
use miknah_vault::paper::Paper;
use miknah_zikaron as a4;

use crate::answer::{ok, s, with_trouble};
use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

fn asked<'a>(c: &Ctx, f: &'a Flags) -> Asked<'a> {
    Asked { label: f.one("--label"), chain: c.asked_chain, testing: f.one("--test-mode").map(|v| v == "on") }
}

fn paper(f: &Flags) -> R<Paper> {
    Ok(Paper::at(f.need("--mnemonic-out")?)?)
}

fn dest<'a>(f: &'a Flags, flag: &str) -> R<Dest<'a>> {
    let out = f.need(flag)?;
    let at = Path::new(out);
    if at.is_dir() || at.extension().is_none() {
        return Ok(Dest::Folder(out));
    }
    if std::fs::symlink_metadata(at).is_ok() {
        return Err(Fault::Exists(out.to_string()));
    }
    Ok(Dest::File(out))
}

pub const E_PHRASE_BY_PROGRAM: &str = "E_PHRASE_BY_PROGRAM";

fn looks(c: &Ctx) -> R<miknah_vault::acts::Desk> {
    c.session()?;
    Ok(miknah_vault::acts::Desk { lent: true, ..c.desk() })
}

fn vault(verb: &str, c: &Ctx, f: &Flags) -> R<Out> {
    let d = c.desk();
    let (address, a) = (f.one("--address"), asked(c, f));
    let words = |f: &Flags| -> R<Option<Paper>> { f.one("--mnemonic-out").map(|p| Paper::at(p).map_err(Fault::from)).transpose() };
    let file = |k: &str| -> R<Vec<u8>> { crate::book::read_file(f.need(k)?, 16 << 20) };
    let rows = match verb {
        "vault-init" | "vault-reset" => {
            if f.one("--phrase").is_some() && f.one("--mnemonic-out").is_some() {
                return Err(Fault::Arg("--phrase 与 --mnemonic-out 只给一个".into()));
            }
            let out = words(f)?;
            let given = f.one("--phrase").map(Words::Given).or(out.as_ref().map(Words::Fresh));
            match (verb, given) {
                ("vault-reset", Some(w)) => d.reset(w, &a, c.passcode()?)?,
                ("vault-reset", None) => return Err(Fault::Arg("要 --phrase-file 或 --mnemonic-out".into())),
                (_, w) => match d.init(w, &a, c.passcode()?) {
                    Err(miknah_vault::vfault::Fault::Mnemonic(_)) if w.is_none() => return Err(Fault::Arg("本机还没有密钥库:要 --phrase-file,或用 --mnemonic-out 新生一组助记词".into())),
                    got => got?,
                },
            }
        }
        "vault-import" => d.import(&a, c.passcode()?)?,
        "vault-import-words" => d.import_words(f.need("--phrase")?, &a, c.passcode()?)?,
        "vault-new-key" => d.new_key(&paper(f)?, &a, c.passcode()?)?,
        "vault-derive" => looks(c)?.derive(address, f.one("--role"), "")?,
        "vault-lock" => d.lock()?,
        "vault-unlock" => d.unlock(c.passcode()?)?,
        "vault-passcode" => d.passcode(c.passcode()?, f.need("--new-passcode")?, f.need("--again")?)?,
        "vault-recover" => d.recover(f.need("--phrase")?, f.need("--new-passcode")?, f.need("--again")?)?,
        "vault-list" => {
            let open = f.one("--passcode");
            d.list(open)?.into_iter().filter(|(k, _)| open.is_some() || *k != "count").collect()
        }
        "vault-accounts" => looks(c)?.accounts("")?,
        "vault-backup" => d.backup(address, dest(f, "--out")?, f.need("--file-passcode")?, f.need("--again")?, c.passcode()?)?,
        "vault-phrase" => {
            if c.by_program() {
                return Err(Fault::named(E_PHRASE_BY_PROGRAM, "凭程序钥不给助记词"));
            }
            d.phrase(address, &paper(f)?, c.passcode()?)?
        }
        "vault-rebuild" => {
            let next = f.need("--new-passcode")?;
            let mut rows = d.rebuild(&file("--file")?, f.need("--file-passcode")?, next, f.need("--again")?)?;
            if let Some(label) = f.one("--label") {
                let who = rows.iter().find_map(|(k, v)| if let (&"address", Out::S(a)) = (k, v) { Some(a.clone()) } else { None });
                match d.rename(who.as_deref(), label, next) {
                    Ok(_) => rows.push(("label", s(label.trim()))),
                    Err(e) => rows = with_trouble(rows, vec![miknah_vault::acts::said_of(&e)]),
                }
            }
            rows
        }
        "vault-remove" => d.remove(f.need("--address")?, c.passcode()?)?,
        "vault-primary" => d.primary(address, c.passcode()?)?,
        "vault-restore" => d.restore()?,
        "vault-switch" => d.switch(f.need("--address")?, c.passcode()?)?,
        "vault-rename" => d.rename(address, f.need("--label")?, c.passcode()?)?,
        "home-stand" => d.stand()?,
        "home-measure" => looks(c)?.measure(address, "")?,
        "home-change" => match f.one("--forget") {
            Some(at) => d.forget_home(at, c.passcode()?)?,
            None => d.change_home(address, f.need("--new-home")?, c.passcode()?)?,
        },
        "home-move" => d.move_home(address, f.need("--new-home")?, c.passcode()?)?,
        "backup-export" => d.export(dest(f, "--out")?, f.need("--file-passcode")?, f.need("--again")?, c.passcode()?)?,
        "backup-restore" => d.bring_back(f.need("--file")?, f.need("--file-passcode")?, c.passcode()?)?,
        "seat-set" => d.seat_set(address, &a, c.passcode()?)?,
        "face-consent" => {
            if let Some(role) = f.one("--role").filter(|r| *r != miknah_literals::literals::CONSENT_ROLES[usize::from(c.seat == miknah_store::vault::Seat::Paying)]) {
                return Err(Fault::Arg(format!("{role} 不是这一席的角色")));
            }
            let (identity, passcode) = (f.need("--identity")?, c.passcode()?);
            c.left_to_the_desktop()?;
            looks(c)?.consent(address, identity, passcode)?
        }
        _ => return Err(Fault::State(format!("{verb} 没有接上"))),
    };
    Ok(ok(rows))
}

pub fn zikaron_dir(c: &Ctx, f: &Flags) -> R<(String, Option<String>)> {
    let typed = f.one("--machine").map(str::to_string);
    let set = crate::fault::present(miknah_vault::store::read_identity(&c.data, &c.who()?))?;
    if set.as_ref().is_some_and(|i| i.zikaron_link == Some(false)) {
        return Err(Fault::named("E_S9_ZK_OFF", "与 ZIKARON 的连接在本机关着"));
    }
    let manual = typed.or_else(|| set.map(|i| i.zikaron_dir).filter(|d| !d.is_empty()));
    Ok((a4::place::base()?, manual))
}

fn zikaron(verb: &str, c: &Ctx, f: &Flags) -> R<Out> {
    c.session()?;
    let (home, manual) = zikaron_dir(c, f)?;
    let got = match a4::survey(&home, manual.as_deref()) {
        Ok(v) => v,
        Err(e) => match e.absent() {
            Some(a) => {
                return Ok(ok(vec![("absent", absent(a)), ("at", a.at().map_or(Out::Null, s)), ("connected", Out::B(false)), ("layer", Out::Null), if verb == "zikaron-kits" { ("kits", Out::A(Vec::new())) } else { ("count", Out::N(0)) }]));
            }
            None => return Err(e.into()),
        },
    };
    let mut m = vec![("absent", got.absent.as_ref().map_or(Out::Null, absent)), ("at", s(&got.link.at)), ("connected", Out::B(true)), ("layer", s(got.link.layer.name()))];
    if verb == "zikaron-kits" {
        m.push(("kits", Out::A(got.kits.iter().map(kit).collect())));
    } else {
        m.push(("count", Out::N(got.kits.len() as u64)));
    }
    Ok(ok(m))
}

fn absent(a: &a4::fault::Absent) -> Out {
    Out::O(vec![("detail", s(a.detail())), ("name", s(a.name()))])
}

fn kit(k: &a4::index::Kit) -> Out {
    Out::O(vec![
        ("created", Out::N(k.created)),
        ("files", Out::N(k.contents.len() as u64)),
        ("id", s(&k.id)),
        ("note", s(&k.note_md)),
        ("path", s(&k.path)),
        ("root", s(&k.root)),
        ("sealed", Out::B(k.sealed)),
    ])
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> Option<R<Out>> {
    match verb {
        "zikaron-status" | "zikaron-kits" => Some(zikaron(verb, c, f)),
        "home-stand" | "home-measure" | "home-change" | "home-move" | "backup-export" | "backup-restore" | "seat-set" | "face-consent" => Some(vault(verb, c, f)),
        _ if verb.starts_with("vault-") => Some(vault(verb, c, f)),
        _ => None,
    }
}
