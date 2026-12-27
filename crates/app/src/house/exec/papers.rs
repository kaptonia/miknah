use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::cands::At;
use crate::house::papers::{coin_of, TypeEd};
use crate::shell::Shell;
use miknah_draft::form::{self, TypeForm};
use miknah_terms::compose;

fn writes(step: Step) -> bool {
    matches!(step, Step::TplNew | Step::TplCopy | Step::TplCoin | Step::TplPick | Step::TplFile | Step::TplRemove | Step::AnnexAdd | Step::TypeSave | Step::TypeRemove | Step::DraftMake | Step::DraftSave)
}

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    if writes(a.step) && sh.tasks.in_flight(crate::task::Kind::Paper) {
        let line = &mut sh.papers().waiting;
        if line.back() != Some(a) {
            line.push_back(a.clone());
        }
        return Some(Ok("等前一笔存完".into()));
    }
    Some(match a.step {
        Step::CandsRead => Ok(if sh.cands_read(a.opt("told") == Some("true")) { "候选" } else { "忙" }.into()),
        Step::CandOpen => cand_open(sh, a),
        Step::PapersRead => Ok(if sh.papers_read() { "要约" } else { "忙" }.into()),
        Step::TplOpen => tpl_open(sh, a),
        Step::TplNew => sh.paper_run(a.step, "template-new", Vec::new(), String::new(), None),
        Step::TplCopy => a.arg("id").and_then(|id| {
            let _ = sh.paper_flush();
            let title = a.arg("title")?;
            sh.paper_run(a.step, "template-new", vec![("from", id.clone()), ("set", format!("title={title}"))], id, None)
        }),
        Step::TplSave if a.opt("id").is_some() => {
            let args = a.args.iter().filter_map(|(k, v)| ["id", "set"].into_iter().find(|x| x == k).map(|x| (x, v.clone()))).collect();
            sh.paper_run(a.step, "template-edit", args, a.opt("id").unwrap_or_default().to_string(), None)
        }
        Step::TplSave => sh.paper_edit(a.step, a.args.iter().filter(|(k, _)| k == "set").map(|(_, v)| ("set", v.clone())).collect()),
        Step::TplCoin => tpl_coin(sh, a),
        Step::TplPick => a.arg("candidate").and_then(|c| sh.paper_edit(a.step, vec![(if a.opt("on") == Some("false") { "candidate-remove" } else { "candidate" }, c)])),
        Step::AnnexAdd => sh.annex_add(a.args.iter().filter(|(k, _)| k == "file").map(|(_, v)| v.clone()).collect()),
        Step::AnnexOpen => a.arg("sha").and_then(|sha| told(sh, |sh| sh.annex_out(&sha, None))),
        Step::AnnexSave => a.arg("sha").and_then(|sha| {
            let out = a.arg("out")?;
            told(sh, |sh| sh.annex_out(&sha, Some(&out))).inspect(|at| {
                let head = crate::house::i18n::t(crate::house::i18n::Key::SettingSaved);
                sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Note, head, next: at.clone(), detail: None });
            })
        }),
        Step::TypeOpen => type_open(sh, a),
        Step::TypeSave => type_save(sh, a),
        Step::TypeRemove => type_remove(sh, a),
        Step::TplFile => a.arg("id").and_then(|id| sh.paper_run(a.step, "draft-export", vec![("template", id.clone()), ("out", a.arg("out")?)], id, None)),
        Step::TplRemove => a.arg("id").and_then(|id| sh.paper_run(a.step, "template-delete", vec![("id", id.clone())], id, None)),
        Step::DraftMake => a.arg("id").and_then(|id| {
            let mut args = vec![("template", id.clone())];
            args.extend(a.args.iter().filter(|(k, _)| k == "serving").map(|(_, v)| ("serving", v.clone())));
            sh.paper_run(a.step, "draft-export", args, id, None)
        }),
        Step::DraftSave => a.arg("out").and_then(|out| {
            let ids: Vec<String> = a.args.iter().filter(|(k, _)| k == "id").map(|(_, v)| v.clone()).collect();
            sh.draft_save(&ids, &out)
        }),
        _ => return None,
    })
}

fn told(sh: &mut Shell, go: impl FnOnce(&mut Shell) -> Said) -> Said {
    go(sh).inspect_err(|why| sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: why.clone(), next: String::new(), detail: None }))
}

fn cand_open(sh: &mut Shell, a: &Act) -> Said {
    if a.opt("open") == Some("false") {
        let up = sh.cands().open.clone().and_then(|o| match (o.quote.is_some(), o.member.is_empty()) {
            (true, _) => Some(At { quote: None, ..o }),
            (false, false) => Some(At { address: o.address, ..At::default() }),
            (false, true) => None,
        });
        sh.cand_open(if a.opt("all") == Some("true") { None } else { up });
        return Ok("false".into());
    }
    let quote = a.opt("token").map(|t| (a.opt("chain").and_then(|c| c.parse().ok()).unwrap_or_default(), t.to_string()));
    let at = At { address: a.arg("a")?, member: a.opt("member").unwrap_or_default().to_string(), quote };
    let said = at.address.clone();
    sh.cand_open(Some(at));
    Ok(said)
}

fn tpl_open(sh: &mut Shell, a: &Act) -> Said {
    if a.opt("open") == Some("false") {
        sh.paper_leave();
        sh.papers_read();
        return Ok("false".into());
    }
    let (id, draft) = (a.arg("id")?, a.opt("draft") == Some("true"));
    let same = sh.papers().ed.as_ref().is_some_and(|e| e.held.id == id);
    if same {
        if let Some(e) = sh.papers().ed.as_mut() {
            e.kind = None;
        }
        return Ok(id);
    }
    sh.paper_open(&id, draft);
    Ok(id)
}

fn tpl_coin(sh: &mut Shell, a: &Act) -> Said {
    let data = sh.desk.data.clone();
    let e = sh.papers().ed.as_ref().ok_or_else(|| "没有开着的模板".to_string())?;
    let chain: u64 = match a.opt("chain") {
        Some(c) => c.parse().map_err(|_| format!("链号不是整数:{c}"))?,
        None => e.chain(),
    };
    let token = match a.opt("token") {
        Some(t) => t.to_string(),
        None => miknah_vault::tokens::list(&data).into_iter().find(|t| t.chain == chain).map(|t| t.address).ok_or_else(|| crate::house::i18n::t(crate::house::i18n::Key::TpNoQuoteHere))?,
    };
    let (_, to) = coin_of(chain, &token, &data);
    let mut more = Vec::new();
    if chain != e.chain() {
        more.push(("set", format!("chainId={chain}")));
    }
    more.push(("set", format!("token={token}")));
    if to != e.decimals {
        more.extend(e.recoined(to));
    }
    sh.paper_edit(a.step, more)
}

fn type_open(sh: &mut Shell, a: &Act) -> Said {
    let serving = sh.desk.seat() == crate::house::shell::Seat::Serving;
    let e = sh.papers().ed.as_mut().ok_or_else(|| "没有开着的模板".to_string())?;
    if a.opt("open") == Some("false") {
        e.kind = None;
        return Ok("false".into());
    }
    let at = a.arg("i")?;
    e.kind = Some(if at == "new" {
        TypeEd { at: None, form: TypeForm::new(u64::from(!serving), &crate::house::i18n::t(crate::house::i18n::Key::TyNotUpheld)) }
    } else {
        let i: usize = at.parse().map_err(|_| format!("第几类不是整数:{at}"))?;
        let types = compose::claim_types(e.cells()).map_err(|f| f.token.name().to_string())?;
        TypeEd { at: Some(i), form: TypeForm::of(types.get(i).ok_or_else(|| format!("没有第 {i} 类"))?, e.decimals) }
    });
    Ok(at)
}

fn type_save(sh: &mut Shell, a: &Act) -> Said {
    let e = sh.papers().ed.as_ref().ok_or_else(|| "没有开着的模板".to_string())?;
    let k = e.kind.as_ref().ok_or_else(|| "没有开着的索赔类型".to_string())?;
    let v = form::with_type(e.cells(), k.at, k.form.value(e.form.in_advance, e.decimals));
    sh.paper_edit(a.step, vec![("set", format!("claimTypes={v}"))])
}

fn type_remove(sh: &mut Shell, a: &Act) -> Said {
    use crate::house::i18n::{t, Key};
    let e = sh.papers().ed.as_ref().ok_or_else(|| "没有开着的模板".to_string())?;
    let i = e.kind.as_ref().and_then(|k| k.at).ok_or_else(|| "没有开着的索赔类型".to_string())?;
    let Some(v) = form::without_type(e.cells(), i) else {
        sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::parts::Tone::Bad, head: t(Key::TyLast), next: t(Key::TyLastNext), detail: None });
        return Err(t(Key::TyLast));
    };
    sh.paper_edit(a.step, vec![("set", format!("claimTypes={v}"))])
}
